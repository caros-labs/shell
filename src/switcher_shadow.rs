//! Cached, compositor-rendered shadows: the software theme renderer has no box shadows.
use smithay::{
    backend::{allocator::Fourcc, renderer::element::memory::MemoryRenderBuffer},
    utils::Transform,
};

pub const CARD: f64 = 340.;
pub const PADDING: f64 = 48.;
pub const SIZE: i32 = 436;

pub fn create() -> MemoryRenderBuffer {
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            // Rounded-box distance; combine a broad ambient shadow and a tighter
            // contact shadow. Both are offset downwards to lift the card.
            let distance = |offset: f64| {
                let qx = (x as f64 - PADDING - CARD / 2.).abs() - (CARD / 2. - 18.);
                let qy = (y as f64 - PADDING - CARD / 2. - offset).abs() - (CARD / 2. - 18.);
                qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - 18.
            };
            let ambient = 0.28 * (-distance(10.).max(0.).powi(2) / (2. * 16_f64.powi(2))).exp();
            let contact = 0.24 * (-distance(4.).max(0.).powi(2) / (2. * 5_f64.powi(2))).exp();
            let alpha = (255. * (1. - (1. - ambient) * (1. - contact))) as u8;
            pixels.extend_from_slice(&[0, 0, 0, alpha]);
        }
    }
    MemoryRenderBuffer::from_slice(
        &pixels,
        Fourcc::Abgr8888,
        (SIZE, SIZE),
        1,
        Transform::Normal,
        None,
    )
}
