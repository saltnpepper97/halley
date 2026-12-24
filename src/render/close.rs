use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::time::Duration;

use halley_config::Animations;
use smithay::backend::renderer::Color32F;
use smithay::backend::renderer::Renderer;
use smithay::backend::renderer::element::Id;
use smithay::backend::renderer::element::texture::TextureRenderElement;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::desktop::Window;
use smithay::output::Output;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Physical, Rectangle};
use smithay::wayland::seat::WaylandFocus;

use crate::animation::close::CloseTimeline;
use crate::presentation::camera::OutputCameras;

#[derive(Clone, Copy, Debug)]
pub struct CloseBorder {
    pub width: i32,
    pub color: Color32F,
}

#[derive(Clone, Copy, Debug)]
pub enum CloseAnchor {
    Windowed {
        world_geometry: Rectangle<i32, Logical>,
        captured_camera_rect: Rectangle<i32, Physical>,
    },
    OutputLocal,
}

#[derive(Clone, Debug)]
pub struct CloseSnapshotMetadata {
    pub output_name: String,
    pub initial_destination: Rectangle<i32, Physical>,
    pub anchor: CloseAnchor,
    pub stack_index: usize,
    pub start_alpha: f32,
    pub retract_origin: Option<smithay::utils::Point<f64, Physical>>,
    pub border: Option<CloseBorder>,
    pub content_radius: f32,
    pub shadow: Option<bool>,
}

struct CapturedWindow {
    id: Id,
    texture: super::window_texture::WindowTexture,
    metadata: CloseSnapshotMetadata,
    order: u64,
}

struct ActiveClose {
    captured: CapturedWindow,
    timeline: CloseTimeline,
    random_seed: f32,
}

pub struct ClosingWindowRender {
    pub texture: TextureRenderElement<GlesTexture>,
    pub shader: Option<super::window_shader::WindowShaderRenderElement>,
    /// The snapshot's own identity, namespaced for the border so both parts
    /// stay stable for the life of the animation.
    pub border_id: Id,
    pub source_texture: GlesTexture,
    pub destination: Rectangle<i32, Physical>,
    pub border: Option<CloseBorder>,
    pub content_radius: f32,
    pub shadow: Option<bool>,
    pub stack_index: usize,
    pub order: u64,
}

pub struct WindowCloseAnimations {
    config: Animations,
    pending: HashMap<WlSurface, CapturedWindow>,
    provisional: HashSet<WlSurface>,
    /// Client-owned close controls can begin the visual handoff before the
    /// client reaches an authoritative unmap boundary. Finished speculative
    /// entries stay transparent until teardown is confirmed or cancelled.
    speculative: Vec<WlSurface>,
    active: HashMap<WlSurface, ActiveClose>,
    next_order: u64,
}

impl WindowCloseAnimations {
    pub fn new(config: Animations) -> Self {
        Self {
            config,
            pending: HashMap::new(),
            provisional: HashSet::new(),
            speculative: Vec::new(),
            active: HashMap::new(),
            next_order: 0,
        }
    }

    pub fn capture(
        &mut self,
        window: &Window,
        texture: super::window_texture::WindowTexture,
        metadata: CloseSnapshotMetadata,
    ) -> Result<bool, Box<dyn Error>> {
        let Some(surface) = window.wl_surface().map(|surface| surface.into_owned()) else {
            return Ok(false);
        };
        if !close_enabled(&self.config) {
            self.provisional.remove(&surface);
            self.pending.remove(&surface);
            return Ok(false);
        }

        let captured = self.captured_window(texture, metadata);
        self.provisional.remove(&surface);
        self.pending.insert(surface, captured);
        Ok(true)
    }

    fn captured_window(
        &mut self,
        texture: super::window_texture::WindowTexture,
        metadata: CloseSnapshotMetadata,
    ) -> CapturedWindow {
        self.next_order = self.next_order.wrapping_add(1);
        CapturedWindow {
            id: Id::new(),
            texture,
            metadata,
            order: self.next_order,
        }
    }

    pub fn start(&mut self, surface: &WlSurface, now: Duration) -> bool {
        self.provisional.remove(surface);
        remove_surface(&mut self.speculative, surface);
        let Some(captured) = self.pending.remove(surface) else {
            return false;
        };
        if !close_enabled(&self.config) {
            return false;
        }

        let config = self.config.window_close.clone();
        self.active.insert(
            surface.clone(),
            ActiveClose {
                timeline: CloseTimeline::new(config, now, captured.metadata.start_alpha),
                captured,
                random_seed: crate::animation::animation_seed(),
            },
        );
        true
    }

    pub fn start_speculative(&mut self, surface: &WlSurface, now: Duration) -> bool {
        if !self.start(surface, now) {
            return false;
        }
        self.speculative.push(surface.clone());
        true
    }

    /// Allows a speculative animation to expire normally once the client has
    /// reached a real surface teardown boundary.
    pub fn confirm_unmapped(&mut self, surface: &WlSurface) -> bool {
        remove_surface(&mut self.speculative, surface)
    }

    /// Restores a client that did not actually close after activating its
    /// client-owned close control.
    pub fn cancel_speculative(&mut self, surface: &WlSurface) -> bool {
        if !remove_surface(&mut self.speculative, surface) {
            return false;
        }
        self.active.remove(surface).is_some()
    }

    pub fn has_pending(&self, surface: &WlSurface) -> bool {
        self.pending.contains_key(surface)
    }

    /// Drop the closing windows of an output whose workspace is leaving.
    pub(crate) fn remove_output(&mut self, output: &str) {
        let gone = self
            .active
            .iter()
            .filter(|(_, active)| active.captured.metadata.output_name == output)
            .map(|(surface, _)| surface.clone())
            .collect::<Vec<_>>();
        for surface in gone {
            self.cancel(&surface);
        }
    }

    pub fn is_active(&self, surface: &WlSurface) -> bool {
        self.active.contains_key(surface)
    }

    pub fn mark_provisional(&mut self, surface: WlSurface) {
        if self.pending.contains_key(&surface) {
            self.provisional.insert(surface);
        }
    }

    pub fn discard_provisional(&mut self, surface: &WlSurface) -> bool {
        if !self.provisional.remove(surface) {
            return false;
        }
        self.pending.remove(surface).is_some()
    }

    pub fn cancel(&mut self, surface: &WlSurface) {
        self.provisional.remove(surface);
        remove_surface(&mut self.speculative, surface);
        self.pending.remove(surface);
        self.active.remove(surface);
    }

    pub(crate) fn reassociate_surface(&mut self, previous: &WlSurface, surface: &WlSurface) {
        if previous == surface {
            return;
        }
        crate::animation::reassociate_entry(&mut self.pending, previous, surface);
        crate::animation::reassociate_entry(&mut self.active, previous, surface);
        if self.provisional.remove(previous) {
            self.provisional.insert(surface.clone());
        }
        if remove_surface(&mut self.speculative, previous) {
            self.speculative.push(surface.clone());
        }
    }

    pub fn reload(&mut self, config: Animations) {
        self.config = config;
        if !close_enabled(&self.config) {
            self.pending.clear();
            self.provisional.clear();
            self.speculative.clear();
        }
    }

    pub fn is_animating_on_output(&self, output: &Output, now: Duration) -> bool {
        self.active.values().any(|active| {
            active.captured.metadata.output_name == output.name()
                && !active.timeline.is_finished_at(now)
        })
    }

    pub fn renders_for_output(
        &self,
        renderer: &GlesRenderer,
        shaders: &super::window_shader::WindowAnimationShaders,
        output: &Output,
        output_geometry: Rectangle<i32, Logical>,
        cameras: &OutputCameras,
        now: Duration,
    ) -> Vec<ClosingWindowRender> {
        let context = renderer.context_id();
        let pending = self.pending.values().filter_map(|captured| {
            let metadata = &captured.metadata;
            if metadata.output_name != output.name() || captured.texture.context != context {
                return None;
            }
            let destination = destination_for(metadata, output, output_geometry, cameras)?;
            closing_render(captured, destination, metadata.start_alpha, None)
        });
        let active = self
            .active
            .values()
            .filter(|active| {
                active.captured.metadata.output_name == output.name()
                    && active.captured.texture.context == context
                    && !active.timeline.is_finished_at(now)
            })
            .filter_map(|active| {
                let metadata = &active.captured.metadata;
                let start = destination_for(metadata, output, output_geometry, cameras)?;
                let visual = active.timeline.visual_at(now);
                let shader_geo = visual.shader_geo(start, metadata.retract_origin);
                if active.timeline.shader_pixels()
                    && shaders.close_available()
                    && shader_geo.size.w > 0
                    && shader_geo.size.h > 0
                    && let Some(shader) = shaders.close_element(
                        renderer,
                        &active.captured.texture,
                        active.captured.id.clone(),
                        shader_geo,
                        visual.shader_progress as f32,
                        visual.shader_progress.clamp(0.0, 1.0) as f32,
                        active.random_seed,
                        metadata.start_alpha,
                    )
                {
                    return Some(ClosingWindowRender {
                        texture: active.captured.texture.render_element(
                            active.captured.id.clone(),
                            shader_geo,
                            metadata.start_alpha,
                        ),
                        shader: Some(shader),
                        border_id: active
                            .captured
                            .id
                            .namespaced(crate::render::window_decoration::slot::BORDER),
                        source_texture: active.captured.texture.texture.clone(),
                        destination: shader_geo,
                        border: None,
                        content_radius: 0.0,
                        shadow: metadata.shadow,
                        stack_index: metadata.stack_index,
                        order: active.captured.order,
                    });
                }
                let destination = visual.destination(start, metadata.retract_origin);
                if destination.size.w <= 0 || destination.size.h <= 0 || visual.alpha <= 0.0 {
                    return None;
                }
                closing_render(&active.captured, destination, visual.alpha, None)
            });
        pending.chain(active).collect()
    }

    pub fn cleanup(&mut self, now: Duration) {
        let speculative = &self.speculative;
        self.active.retain(|surface, active| {
            speculative.iter().any(|candidate| candidate == surface)
                || !active.timeline.is_finished_at(now)
        });
    }
}

fn remove_surface(surfaces: &mut Vec<WlSurface>, surface: &WlSurface) -> bool {
    let previous_len = surfaces.len();
    surfaces.retain(|candidate| candidate != surface);
    surfaces.len() != previous_len
}

fn closing_render(
    captured: &CapturedWindow,
    destination: Rectangle<i32, Physical>,
    alpha: f32,
    shader: Option<super::window_shader::WindowShaderRenderElement>,
) -> Option<ClosingWindowRender> {
    if destination.size.w <= 0 || destination.size.h <= 0 || alpha <= 0.0 {
        return None;
    }
    let metadata = &captured.metadata;
    let start = metadata.initial_destination;
    let border = metadata.border.map(|mut border| {
        let scale = (f64::from(destination.size.w) / f64::from(start.size.w.max(1)))
            .min(f64::from(destination.size.h) / f64::from(start.size.h.max(1)));
        border.width = (f64::from(border.width) * scale).round().max(1.0) as i32;
        border.color = border.color * alpha;
        border
    });
    let scale = (destination.size.w as f32 / start.size.w.max(1) as f32)
        .min(destination.size.h as f32 / start.size.h.max(1) as f32);
    Some(ClosingWindowRender {
        texture: captured
            .texture
            .render_element(captured.id.clone(), destination, alpha),
        shader,
        border_id: captured
            .id
            .namespaced(crate::render::window_decoration::slot::BORDER),
        source_texture: captured.texture.texture.clone(),
        destination,
        border,
        content_radius: metadata.content_radius * scale.max(0.0),
        shadow: metadata.shadow,
        stack_index: metadata.stack_index,
        order: captured.order,
    })
}

fn close_enabled(config: &Animations) -> bool {
    config.enabled && config.window_close.enabled && !config.window_close.motion.is_immediate()
}

fn destination_for(
    metadata: &CloseSnapshotMetadata,
    output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    cameras: &OutputCameras,
) -> Option<Rectangle<i32, Physical>> {
    match metadata.anchor {
        CloseAnchor::OutputLocal => Some(metadata.initial_destination),
        CloseAnchor::Windowed {
            world_geometry,
            captured_camera_rect,
        } => {
            let view = cameras.view(&output.name())?;
            let camera_center =
                crate::presentation::camera::global_center(view.center, output_geometry);
            let current_camera_rect = super::camera_rect(
                world_geometry.to_physical(1),
                camera_center,
                output_geometry.size.to_physical(1),
                view.scale,
            );
            Some(resolve_windowed_destination(
                metadata.initial_destination,
                captured_camera_rect,
                current_camera_rect,
            ))
        }
    }
}

fn resolve_windowed_destination(
    initial: Rectangle<i32, Physical>,
    captured_camera_rect: Rectangle<i32, Physical>,
    current_camera_rect: Rectangle<i32, Physical>,
) -> Rectangle<i32, Physical> {
    crate::animation::map_rect(initial, captured_camera_rect, current_camera_rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay::output::{PhysicalProperties, Subpixel};

    #[test]
    fn close_policy_respects_master_local_and_zero_duration_killswitches() {
        let mut animations = Animations::default();
        assert!(close_enabled(&animations));

        animations.enabled = false;
        assert!(!close_enabled(&animations));
        animations.enabled = true;
        animations.window_close.enabled = false;
        assert!(!close_enabled(&animations));
        animations.window_close.enabled = true;
        animations.window_close.motion = halley_config::AnimationMotion::IMMEDIATE;
        assert!(!close_enabled(&animations));
    }

    #[test]
    fn windowed_ghost_tracks_camera_translation_and_scale() {
        let initial = Rectangle::new((250, 150).into(), (400, 300).into());
        let captured = Rectangle::new((100, 50).into(), (800, 600).into());
        let current = Rectangle::new((0, 0).into(), (400, 300).into());

        assert_eq!(
            resolve_windowed_destination(initial, captured, current),
            Rectangle::new((75, 50).into(), (200, 150).into())
        );
    }

    #[test]
    fn output_local_ghost_keeps_its_captured_tile_when_the_camera_is_unavailable() {
        let output = Output::new(
            "DP-1".into(),
            PhysicalProperties {
                size: (600, 340).into(),
                subpixel: Subpixel::Unknown,
                make: "Halley".into(),
                model: "Test".into(),
                serial_number: "1".into(),
            },
        );
        let initial = Rectangle::new((420, 80).into(), (640, 720).into());
        let metadata = CloseSnapshotMetadata {
            output_name: output.name(),
            initial_destination: initial,
            anchor: CloseAnchor::OutputLocal,
            stack_index: 0,
            start_alpha: 1.0,
            retract_origin: None,
            border: None,
            content_radius: 0.0,
            shadow: None,
        };

        assert_eq!(
            destination_for(
                &metadata,
                &output,
                Rectangle::new((0, 0).into(), (1_920, 1_080).into()),
                &OutputCameras::default(),
            ),
            Some(initial)
        );
    }
}
