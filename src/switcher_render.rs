use crate::{Shell, pane_render::PaneElement};
use smithay::{
    backend::renderer::{
        element::{
            AsRenderElements, Kind,
            memory::MemoryRenderBufferRenderElement,
            solid::SolidColorRenderElement,
            surface::WaylandSurfaceRenderElement,
            utils::{CropRenderElement, Relocate, RelocateRenderElement, RescaleRenderElement},
        },
        gles::GlesRenderer,
        utils::CommitCounter,
    },
    utils::Rectangle,
};

impl Shell {
    pub fn switcher_elements(&self, renderer: &mut GlesRenderer) -> Vec<PaneElement> {
        let mut elements = Vec::new();
        if let Some(theme) = &self.panel.theme {
            let mut previews = theme.switcher_previews();
            // Smithay composes front to back. Each card casts its shadow onto
            // the less prominent cards that follow it.
            previews.sort_by(|a, b| a.depth.total_cmp(&b.depth));
            for preview in previews {
                let card = preview.rect;
                if card.x + card.width <= 0
                    || card.x >= self.layout.width
                    || card.y + card.height <= 0
                {
                    continue;
                }
                let target = Rectangle::new(
                    (card.x + preview.exposed_offset, card.y).into(),
                    (preview.exposed_width, card.height).into(),
                );
                if let Some(window) = self
                    .windows
                    .iter()
                    .find(|w| self.window_app_id(w) == Some(preview.id))
                {
                    let geo = window.geometry();
                    if geo.size.w > 0 && geo.size.h > 0 {
                        let factor = (card.width as f64 / geo.size.w as f64)
                            .max(card.height as f64 / geo.size.h as f64);
                        let surfaces: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = window
                            .render_elements(
                                renderer,
                                (-geo.loc.x, -geo.loc.y).into(),
                                1.0.into(),
                                1.0,
                            );
                        for surface in surfaces {
                            if let Some(cropped) = CropRenderElement::from_element(
                                surface,
                                1.,
                                Rectangle::from_size((geo.size.w, geo.size.h).into()),
                            ) {
                                let scaled = RescaleRenderElement::from_element(
                                    cropped,
                                    (0, 0).into(),
                                    factor,
                                );
                                let location = (
                                    card.x
                                        + ((card.width as f64 - geo.size.w as f64 * factor) / 2.)
                                            as i32,
                                    card.y
                                        + ((card.height as f64 - geo.size.h as f64 * factor) / 2.)
                                            as i32,
                                );
                                let moved = RelocateRenderElement::from_element(
                                    scaled,
                                    location,
                                    Relocate::Relative,
                                );
                                if let Some(clipped) =
                                    CropRenderElement::from_element(moved, 1., target)
                                {
                                    elements.push(PaneElement::from(clipped));
                                }
                            }
                        }
                    }
                }
                if let Some(id) = self.switcher.card_ids.get(&preview.id) {
                    elements.push(PaneElement::from(SolidColorRenderElement::new(
                        id.clone(),
                        target,
                        CommitCounter::default(),
                        [0.09, 0.12, 0.19, 1.],
                        Kind::Unspecified,
                    )));
                }
                if let Some(shadow) = &self.switcher.shadow {
                    let scale = card.width as f64 / crate::switcher_shadow::CARD;
                    let padding = crate::switcher_shadow::PADDING * scale;
                    let size = (crate::switcher_shadow::SIZE as f64 * scale).round() as i32;
                    if let Ok(element) = MemoryRenderBufferRenderElement::from_buffer(
                        renderer,
                        (card.x as f64 - padding, card.y as f64 - padding),
                        shadow,
                        Some((1. - preview.depth.min(1.) * 0.25) as f32),
                        Some(Rectangle::from_size(
                            (
                                crate::switcher_shadow::SIZE as f64,
                                crate::switcher_shadow::SIZE as f64,
                            )
                                .into(),
                        )),
                        Some((size, size).into()),
                        Kind::Unspecified,
                    ) {
                        elements.push(PaneElement::from(element));
                    }
                }
            }
        }
        if let Some(background) = &self.switcher.background
            && let Ok(element) = MemoryRenderBufferRenderElement::from_buffer(
                renderer,
                (0., 0.),
                background,
                None,
                None,
                None,
                Kind::Unspecified,
            )
        {
            elements.push(PaneElement::from(element));
        }
        elements
    }
}
