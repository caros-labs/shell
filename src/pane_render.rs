use crate::Shell;
use smithay::{
    backend::renderer::{
        element::{
            AsRenderElements,
            memory::MemoryRenderBufferRenderElement,
            render_elements,
            solid::SolidColorRenderElement,
            surface::WaylandSurfaceRenderElement,
            utils::{CropRenderElement, Relocate, RelocateRenderElement, RescaleRenderElement},
        },
        gles::GlesRenderer,
    },
    utils::Rectangle,
};
type AnimatedApp = RelocateRenderElement<
    RescaleRenderElement<CropRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>>,
>;
render_elements! {
    pub PaneElement<=GlesRenderer>;
    Chrome=MemoryRenderBufferRenderElement<GlesRenderer>,
    App=CropRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,
    Animated=AnimatedApp,
    Preview=CropRenderElement<AnimatedApp>,
    Solid=SolidColorRenderElement,
}
impl Shell {
    pub fn scene_elements(
        &self,
        renderer: &mut GlesRenderer,
        overlay: MemoryRenderBufferRenderElement<GlesRenderer>,
    ) -> Vec<PaneElement> {
        let mut elements = vec![PaneElement::from(overlay)];
        if self.switcher.active() {
            elements.extend(self.switcher_elements(renderer));
            return elements;
        }
        let Some(motion) = &self.transition else {
            elements.extend(self.clipped_app_elements(renderer));
            return elements;
        };
        let now = std::time::Instant::now();
        let pose = motion.pose(now);
        let body = motion.body;
        let geometry = motion.window.geometry();
        let location = (body.x - geometry.loc.x, body.y - geometry.loc.y).into();
        let crop = Rectangle::new((body.x, body.y).into(), (body.width, body.height).into());
        let surfaces: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = motion
            .window
            .render_elements(renderer, location, 1.0.into(), motion.alpha(now));
        for surface in surfaces {
            if let Some(surface) = CropRenderElement::from_element(surface, 1.0, crop) {
                let scaled = RescaleRenderElement::from_element(
                    surface,
                    (body.x, body.y).into(),
                    (
                        pose.width / body.width as f64,
                        pose.height / body.height as f64,
                    ),
                );
                let moved = RelocateRenderElement::from_element(
                    scaled,
                    (
                        (pose.x - body.x as f64).round() as i32,
                        (pose.y - body.y as f64).round() as i32,
                    ),
                    Relocate::Relative,
                );
                elements.push(PaneElement::from(moved));
            }
        }
        if let Ok(home) = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            (0., 0.),
            &motion.home,
            None,
            None,
            None,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.push(PaneElement::from(home));
        }
        elements
    }

    pub fn clipped_app_elements(&self, renderer: &mut GlesRenderer) -> Vec<PaneElement> {
        let mut elements = Vec::new();
        for (index, rect) in self.pane_rects() {
            let Some(window) = &self.workspace.panes[index] else {
                continue;
            };
            let body = self.app_body(rect);
            let geometry = window.geometry();
            if geometry.size.w <= 0 || geometry.size.h <= 0 {
                continue;
            }
            // Reuse client buffers during the drag and while awaiting the final
            // configure response. No client resize is sent for preview geometry.
            let surfaces: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = window.render_elements(
                renderer,
                (-geometry.loc.x, -geometry.loc.y).into(),
                1.0.into(),
                1.0,
            );
            for surface in surfaces {
                if let Some(cropped) = CropRenderElement::from_element(
                    surface,
                    1.0,
                    Rectangle::from_size((geometry.size.w, geometry.size.h).into()),
                ) {
                    let scaled = RescaleRenderElement::from_element(
                        cropped,
                        (0, 0).into(),
                        (
                            body.width as f64 / geometry.size.w as f64,
                            body.height as f64 / geometry.size.h as f64,
                        ),
                    );
                    let moved = RelocateRenderElement::from_element(
                        scaled,
                        (body.x, body.y),
                        Relocate::Relative,
                    );
                    elements.push(PaneElement::from(moved));
                }
            }
        }
        elements
    }
}
