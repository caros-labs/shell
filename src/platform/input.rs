//! Convert native panel coordinates to the shell's rotated logical coordinates.
use crate::Shell;
use caros_platform::DisplayInfo;
use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, Event, InputEvent, KeyState, KeyboardKeyEvent,
            PointerMotionEvent, TouchEvent,
        },
        libinput::LibinputInputBackend,
    },
    input::keyboard::{FilterResult, Keysym},
    utils::SERIAL_COUNTER,
};

pub(super) fn dispatch(
    shell: &mut Shell,
    event: InputEvent<LibinputInputBackend>,
    info: &DisplayInfo,
) -> Option<i32> {
    match event {
        InputEvent::TouchDown { event } => {
            let pos = info.position(event.position_transformed(info.native_size));
            shell.touch_down(event.slot(), pos, event.time());
        }
        InputEvent::TouchMotion { event } => {
            let pos = info.position(event.position_transformed(info.native_size));
            shell.touch_move(event.slot(), pos, event.time());
        }
        InputEvent::PointerMotionAbsolute { event } => {
            shell.move_pointer(
                info.position(event.position_transformed(info.native_size)),
                event.time(),
            );
        }
        InputEvent::PointerMotion { event } => {
            let pointer = shell.seat.get_pointer().unwrap();
            let pos = pointer.current_location() + event.delta();
            let size = info.logical_size();
            let pos = (
                pos.x.clamp(0., f64::from(size.w - 1)),
                pos.y.clamp(0., f64::from(size.h - 1)),
            )
                .into();
            shell.move_pointer(pos, event.time());
        }
        InputEvent::Keyboard { event } => {
            let keyboard = shell.seat.get_keyboard().unwrap();
            return keyboard.input::<i32, _>(
                shell,
                event.key_code(),
                event.state(),
                SERIAL_COUNTER.next_serial(),
                event.time(),
                |_, _, key| {
                    let symbol = key.modified_sym().raw();
                    let first = Keysym::XF86_Switch_VT_1.raw();
                    if event.state() == KeyState::Pressed && (first..first + 12).contains(&symbol) {
                        FilterResult::Intercept((symbol - first + 1) as i32)
                    } else {
                        FilterResult::Forward
                    }
                },
            );
        }
        event => shell.process_input_event(event),
    }
    None
}
