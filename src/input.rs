use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent,
        KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, TouchEvent,
    },
    input::{
        keyboard::FilterResult,
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::SERIAL_COUNTER,
};

use crate::state::Shell;

impl Shell {
    pub fn move_pointer(
        &mut self,
        pos: smithay::utils::Point<f64, smithay::utils::Logical>,
        time: smithay::backend::input::InputTime,
    ) {
        let pointer = self.seat.get_pointer().unwrap();
        self.drag_chrome(pos.x, pos.y);
        let under = self.surface_under(pos);
        pointer.motion(
            self,
            under,
            &MotionEvent {
                location: pos,
                serial: SERIAL_COUNTER.next_serial(),
                time,
            },
        );
        pointer.frame(self);
    }

    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        match event {
            InputEvent::TouchDown { event } => {
                let pos =
                    event.position_transformed((self.layout.width, self.layout.height).into());
                self.touch_down(event.slot(), pos, event.time());
            }
            InputEvent::TouchMotion { event } => {
                let pos =
                    event.position_transformed((self.layout.width, self.layout.height).into());
                self.touch_move(event.slot(), pos, event.time());
            }
            InputEvent::TouchUp { event } => self.touch_up(event.slot(), event.time(), false),
            InputEvent::TouchCancel { event } => self.touch_up(event.slot(), event.time(), true),
            InputEvent::Keyboard { event, .. } => {
                let serial = SERIAL_COUNTER.next_serial();
                let time = Event::time(&event);

                self.seat.get_keyboard().unwrap().input::<(), _>(
                    self,
                    event.key_code(),
                    event.state(),
                    serial,
                    time,
                    |_, _, _| FilterResult::Forward,
                );
            }
            InputEvent::PointerMotion { .. } => {}
            InputEvent::PointerMotionAbsolute { event, .. } => {
                let output = self.space.outputs().next().unwrap();

                let output_geo = self.space.output_geometry(output).unwrap();

                let pos = event.position_transformed(output_geo.size) + output_geo.loc.to_f64();

                self.move_pointer(pos, event.time());
            }
            InputEvent::PointerButton { event, .. } => {
                let pointer = self.seat.get_pointer().unwrap();
                let keyboard = self.seat.get_keyboard().unwrap();

                let serial = SERIAL_COUNTER.next_serial();

                let button = event.button_code();

                let button_state = event.state();
                let pos = pointer.current_location();
                if button_state == ButtonState::Pressed && self.owns_input(pos.x, pos.y) {
                    self.pointer_captured = true;
                    self.begin_press(pos.x, pos.y, button == 0x111);
                    return;
                }
                if self.pointer_captured {
                    if button_state == ButtonState::Released {
                        self.pointer_captured = false;
                        self.end_press(pos.x, pos.y);
                    }
                    return;
                }

                if ButtonState::Pressed == button_state && !pointer.is_grabbed() {
                    if let Some((window, _loc)) = self
                        .pane_body_at(pos.x, pos.y)
                        .and_then(|index| self.workspace.panes[index].clone())
                        .map(|w| (w, ()))
                    {
                        if let Some(index) = self.pane_at(pos.x, pos.y) {
                            self.focus_pane(index);
                        }
                        self.space.raise_element(&window, true);
                        keyboard.set_focus(
                            self,
                            Some(window.toplevel().unwrap().wl_surface().clone()),
                            serial,
                        );
                        self.space.elements().for_each(|window| {
                            window.toplevel().unwrap().send_pending_configure();
                        });
                    } else {
                        self.space.elements().for_each(|window| {
                            window.set_activated(false);
                            window.toplevel().unwrap().send_pending_configure();
                        });
                        keyboard.set_focus(self, Option::<WlSurface>::None, serial);
                    }
                };

                pointer.button(
                    self,
                    &ButtonEvent {
                        button,
                        state: button_state,
                        serial,
                        time: event.time(),
                    },
                );
                pointer.frame(self);
            }
            InputEvent::PointerAxis { event, .. } => {
                let pos = self.seat.get_pointer().unwrap().current_location();
                if self.owns_input(pos.x, pos.y) {
                    let delta = event
                        .amount(Axis::Vertical)
                        .or_else(|| event.amount_v120(Axis::Vertical))
                        .unwrap_or(0.0);
                    self.scroll_chrome(pos.x, pos.y, delta);
                    return;
                }
                let source = event.source();

                let horizontal_amount = event.amount(Axis::Horizontal).unwrap_or_else(|| {
                    event.amount_v120(Axis::Horizontal).unwrap_or(0.0) * 15.0 / 120.
                });
                let vertical_amount = event.amount(Axis::Vertical).unwrap_or_else(|| {
                    event.amount_v120(Axis::Vertical).unwrap_or(0.0) * 15.0 / 120.
                });
                let horizontal_amount_discrete = event.amount_v120(Axis::Horizontal);
                let vertical_amount_discrete = event.amount_v120(Axis::Vertical);

                let mut frame = AxisFrame::new(event.time()).source(source);
                if horizontal_amount != 0.0 {
                    frame = frame.value(Axis::Horizontal, horizontal_amount);
                    if let Some(discrete) = horizontal_amount_discrete {
                        frame = frame.v120(Axis::Horizontal, discrete as i32);
                    }
                }
                if vertical_amount != 0.0 {
                    frame = frame.value(Axis::Vertical, vertical_amount);
                    if let Some(discrete) = vertical_amount_discrete {
                        frame = frame.v120(Axis::Vertical, discrete as i32);
                    }
                }

                if source == AxisSource::Finger {
                    if event.amount(Axis::Horizontal) == Some(0.0) {
                        frame = frame.stop(Axis::Horizontal);
                    }
                    if event.amount(Axis::Vertical) == Some(0.0) {
                        frame = frame.stop(Axis::Vertical);
                    }
                }

                let pointer = self.seat.get_pointer().unwrap();
                pointer.axis(self, frame);
                pointer.frame(self);
            }
            _ => {}
        }
    }
}
