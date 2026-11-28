//! GPU buffer sharing for external accelerated clients, including CarPlay.
use crate::Shell;
use smithay::{
    backend::{
        allocator::dmabuf::Dmabuf,
        egl::EGLDevice,
        renderer::{ImportDma, gles::GlesRenderer},
    },
    wayland::dmabuf::{
        DmabufFeedbackBuilder, DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier,
    },
};
use std::os::unix::fs::MetadataExt;
impl DmabufHandler for Shell {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }
    fn dmabuf_imported(
        &mut self,
        _global: &DmabufGlobal,
        buffer: Dmabuf,
        notifier: ImportNotifier,
    ) {
        // Validate on the render thread with its current EGL context.
        self.pending_dmabufs.push((buffer, notifier));
        self.request_frame();
    }
}
impl Shell {
    pub fn advertise_gpu_buffers(&mut self, renderer: &mut GlesRenderer) {
        let device = EGLDevice::device_for_display(renderer.egl_context().display())
            .ok()
            .and_then(|device| device.render_device_path().ok())
            .and_then(|path| std::fs::metadata(path).ok())
            .map(|metadata| metadata.rdev());
        if let Some(device) = device {
            match DmabufFeedbackBuilder::new(device, renderer.dmabuf_formats()).build() {
                Ok(feedback) => {
                    self.dmabuf_state
                        .create_global_with_default_feedback::<Self>(
                            &self.display_handle,
                            &feedback,
                        );
                }
                Err(error) => tracing::warn!(?error, "Cannot advertise GPU buffer feedback"),
            }
        } else {
            tracing::warn!(
                "No GPU render device found; accelerated client buffer sharing unavailable"
            );
        }
    }
    pub fn import_gpu_buffers(&mut self, renderer: &mut GlesRenderer) {
        for (buffer, notifier) in self.pending_dmabufs.drain(..) {
            if renderer.import_dmabuf(&buffer, None).is_ok() {
                let _ = notifier.successful::<Self>();
            } else {
                notifier.failed();
            }
        }
    }
}
