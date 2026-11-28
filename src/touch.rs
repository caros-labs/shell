//! Single-contact touch uses the same hit testing and hold actions as a pointer.
use crate::Shell;
use smithay::{
    backend::input::{ButtonState, TouchSlot},
    input::pointer::{ButtonEvent, MotionEvent},
    utils::{Logical, Point, SERIAL_COUNTER},
};
impl Shell {
    pub fn touch_down(
        &mut self,
        slot: TouchSlot,
        pos: Point<f64, Logical>,
        time: smithay::backend::input::InputTime,
    ) {
        if self.touch_slot.is_some() {
            return;
        }
        self.touch_slot = Some(slot);
        self.pointer_captured = self.owns_input(pos.x, pos.y);
        self.touch_move(slot, pos, time);
        if self.pointer_captured {
            self.begin_press(pos.x, pos.y, false);
        } else {
            if let Some(index) = self.pane_at(pos.x, pos.y) {
                self.focus_pane(index);
            }
            let focus = self.surface_under(pos).map(|(surface, _)| surface);
            self.seat
                .get_keyboard()
                .unwrap()
                .set_focus(self, focus, SERIAL_COUNTER.next_serial());
            self.touch_button(ButtonState::Pressed, time);
        }
    }
    pub fn touch_move(
        &mut self,
        slot: TouchSlot,
        pos: Point<f64, Logical>,
        time: smithay::backend::input::InputTime,
    ) {
        if self.touch_slot != Some(slot) {
            return;
        }
        self.drag_chrome(pos.x, pos.y);
        let pointer = self.seat.get_pointer().unwrap();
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
    pub fn touch_up(
        &mut self,
        slot: TouchSlot,
        time: smithay::backend::input::InputTime,
        cancelled: bool,
    ) {
        if self.touch_slot != Some(slot) {
            return;
        }
        self.touch_slot = None;
        if self.pointer_captured {
            let pos = self.seat.get_pointer().unwrap().current_location();
            if cancelled {
                self.finish_divider(false);
                if let Some(theme) = &self.panel.theme {
                    theme.cancel_pointer();
                }
            } else {
                self.end_press(pos.x, pos.y);
            }
            self.pointer_captured = false;
        } else {
            self.touch_button(ButtonState::Released, time);
        }
    }
    fn touch_button(&mut self, state: ButtonState, time: smithay::backend::input::InputTime) {
        let pointer = self.seat.get_pointer().unwrap();
        pointer.button(
            self,
            &ButtonEvent {
                button: 0x110,
                state,
                serial: SERIAL_COUNTER.next_serial(),
                time,
            },
        );
        pointer.frame(self);
    }
}
