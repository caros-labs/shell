use std::{ffi::OsString, sync::Arc};

use smithay::{
    desktop::{PopupManager, Space, Window, WindowSurfaceType},
    input::{Seat, SeatState},
    reexports::{
        calloop::{EventLoop, Interest, LoopSignal, Mode, PostAction, generic::Generic},
        wayland_server::{
            Display, DisplayHandle,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
        },
    },
    utils::{Logical, Point},
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        output::OutputManagerState,
        selection::data_device::DataDeviceState,
        shell::xdg::XdgShellState,
        shm::ShmState,
        socket::ListeningSocketSource,
    },
};

pub struct Shell {
    pub platform_error: Option<String>,
    #[cfg(feature = "drm")]
    pub first_presented: bool,
    pub frame_wakeup: Option<smithay::reexports::calloop::ping::Ping>,
    pub divider_drag: Option<crate::split_view::DividerDrag>,
    pub switcher: crate::switcher::Switcher,
    pub transition: Option<crate::animation::Transition>,
    pub launch_origin: Option<crate::layout::Rect>,
    pub layout: crate::layout::Layout,
    pub window_app_ids: std::collections::BTreeMap<String, caros_sdk::AppId>,
    pub windows: Vec<Window>,
    pub workspace: caros_shell::workspace::Workspace<Window>,
    pub pane_menu: Option<usize>,
    pub panel: crate::ui::Panel,
    pub bridge: crate::bridge::Bridge,
    pub touch_slot: Option<smithay::backend::input::TouchSlot>,
    pub pointer_captured: bool,
    pub start_time: std::time::Instant,
    pub socket_name: OsString,
    pub display_handle: DisplayHandle,

    pub space: Space<Window>,
    pub loop_signal: LoopSignal,

    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    pub dmabuf_state: smithay::wayland::dmabuf::DmabufState,
    pub pending_dmabufs: Vec<(
        smithay::backend::allocator::dmabuf::Dmabuf,
        smithay::wayland::dmabuf::ImportNotifier,
    )>,
    pub _output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Shell>,
    pub data_device_state: DataDeviceState,
    pub popups: PopupManager,

    pub seat: Seat<Self>,
}

impl Shell {
    pub fn new(event_loop: &mut EventLoop<Self>, display: Display<Self>, socket: &str) -> Self {
        let start_time = std::time::Instant::now();

        let dh = display.handle();

        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let popups = PopupManager::default();

        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);

        let data_device_state = DataDeviceState::new::<Self>(&dh);

        let mut seat_state = SeatState::new();
        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "caros");

        seat.add_keyboard(Default::default(), 200, 25).unwrap();

        seat.add_pointer();

        let space = Space::default();

        let socket_name = Self::init_wayland_listener(display, event_loop, socket);

        let loop_signal = event_loop.get_signal();
        let settings = crate::settings::Settings::load();

        Self {
            platform_error: None,
            #[cfg(feature = "drm")]
            first_presented: false,
            frame_wakeup: None,
            divider_drag: None,
            switcher: Default::default(),
            transition: None,
            launch_origin: None,
            layout: crate::layout::Layout::with_side(1920, 480, settings.taskbar_side),
            window_app_ids: settings.window_app_ids,
            windows: Vec::new(),
            workspace: Default::default(),
            pane_menu: None,
            panel: crate::ui::Panel::default(),
            bridge: crate::bridge::Bridge::spawn(),
            touch_slot: None,
            pointer_captured: false,
            start_time,
            display_handle: dh,

            space,
            loop_signal,
            socket_name,

            compositor_state,
            xdg_shell_state,
            shm_state,
            dmabuf_state: smithay::wayland::dmabuf::DmabufState::new(),
            pending_dmabufs: Vec::new(),
            _output_manager_state: output_manager_state,
            seat_state,
            data_device_state,
            popups,
            seat,
        }
    }

    fn init_wayland_listener(
        display: Display<Shell>,
        event_loop: &mut EventLoop<Self>,
        socket: &str,
    ) -> OsString {
        let listening_socket =
            ListeningSocketSource::with_name(socket).expect("bind Shell Wayland socket");

        let socket_name = listening_socket.socket_name().to_os_string();

        let loop_handle = event_loop.handle();

        loop_handle
            .insert_source(listening_socket, move |client_stream, _, state| {
                state
                    .display_handle
                    .insert_client(client_stream, Arc::new(ClientState::default()))
                    .unwrap();
            })
            .expect("Failed to init the wayland event source.");

        loop_handle
            .insert_source(
                Generic::new(display, Interest::READ, Mode::Level),
                |_, display, state| {
                    // Safety: we don't drop the display
                    unsafe {
                        display.get_mut().dispatch_clients(state).unwrap();
                    }
                    // Protocol replies must not depend on redraws: the host window
                    // can be occluded while an app connects or performs a roundtrip.
                    let _ = state.display_handle.flush_clients();
                    Ok(PostAction::Continue)
                },
            )
            .unwrap();

        socket_name
    }

    pub fn request_frame(&self) {
        if let Some(wakeup) = &self.frame_wakeup {
            wakeup.ping();
        }
    }

    pub fn surface_under(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        if self.owns_input(pos.x, pos.y) {
            return None;
        }
        let index = self.pane_body_at(pos.x, pos.y)?;
        let pane_window = self.workspace.panes[index].as_ref()?;
        let location = self.space.element_location(pane_window)?;
        Some((pane_window, location)).and_then(|(window, location)| {
            window
                .surface_under(pos - location.to_f64(), WindowSurfaceType::ALL)
                .map(|(s, p)| (s, (p + location).to_f64()))
        })
    }
}

/// Data associated with a wayland client that connects to Shell.
/// One instance of this type per client.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}
