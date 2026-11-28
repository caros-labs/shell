use slint::platform::{
    Platform, WindowAdapter,
    software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
};
use std::{cell::RefCell, rc::Rc};

type WindowSlot = Rc<RefCell<Rc<MinimalSoftwareWindow>>>;
thread_local! {
    static SLOT: RefCell<Option<WindowSlot>> = const { RefCell::new(None) };
}

// Each theme gets its own adapter so a rejected reload cannot replace the live UI.
pub fn install() -> Result<Rc<MinimalSoftwareWindow>, String> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    struct SoftwarePlatform(WindowSlot);
    impl Platform for SoftwarePlatform {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(self.0.borrow().clone())
        }
    }
    SLOT.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(current) = slot.as_ref() {
            *current.borrow_mut() = window.clone();
        } else {
            let current = Rc::new(RefCell::new(window.clone()));
            slint::platform::set_platform(Box::new(SoftwarePlatform(current.clone())))
                .map_err(|e| e.to_string())?;
            *slot = Some(current);
        }
        Ok(window)
    })
}
