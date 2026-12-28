use halley_config::{Animations, Font};

use super::background::BackgroundRenderer;
use super::close::WindowCloseAnimations;
use super::content_fade::ContentFades;
use super::effects::backdrop_blur::BackdropBlurRenderer;
use super::effects::shadow::ShadowRenderer;
use super::fullscreen_texture::FullscreenTextureTransitions;
use super::overlays::fps::DebugFpsOverlay;
use super::overlays::preview::OverlayPreviewCache;
use super::panel::PanelAnimations;
use super::pin::PinRenderer;
use super::text::UiTextRenderer;
use super::titlebar::TitlebarRenderer;
use super::ui::UiRenderer;
use super::window_decoration::WindowDecorationRenderer;
use super::window_shader::WindowAnimationShaders;
use super::workspace_slide::WorkspaceSlides;

/// Renderer-owned caches and GPU resources shared by every output.
///
/// Keeping these behind one session field makes their lifetime and reload
/// boundary explicit. Compositor policy remains in `Session`; this aggregate
/// contains only presentation resources that must survive across frames.
pub struct RenderState {
    pub(crate) window_close_animations: WindowCloseAnimations,
    pub(crate) panel_animations: PanelAnimations,
    pub(crate) background_renderer: BackgroundRenderer,
    pub(crate) fullscreen_textures: FullscreenTextureTransitions,
    pub(crate) content_fades: ContentFades,
    pub(crate) overlay_previews: OverlayPreviewCache,
    pub(crate) debug_fps_overlay: DebugFpsOverlay,
    pub(crate) ui_renderer: UiRenderer,
    pub(crate) pin_renderer: PinRenderer,
    pub(crate) window_decoration_renderer: WindowDecorationRenderer,
    pub(crate) backdrop_blur_renderer: BackdropBlurRenderer,
    pub(crate) shadow_renderer: ShadowRenderer,
    pub(crate) ui_text: UiTextRenderer,
    pub(crate) titlebar_renderer: TitlebarRenderer,
    pub(crate) window_shaders: WindowAnimationShaders,
    pub(crate) workspace_slides: WorkspaceSlides,
}

/// Per-frame mutable view over [`RenderState`].
///
/// Splitting the aggregate once at the request boundary lets the scene builder
/// borrow independent caches without exposing many session-level fields.
pub struct RenderResources<'a> {
    pub window_close_animations: &'a mut WindowCloseAnimations,
    pub(crate) panel_animations: &'a PanelAnimations,
    pub background_renderer: &'a mut BackgroundRenderer,
    pub fullscreen_textures: &'a mut FullscreenTextureTransitions,
    pub content_fades: &'a mut ContentFades,
    pub overlay_previews: &'a mut OverlayPreviewCache,
    pub debug_fps_overlay: &'a mut DebugFpsOverlay,
    pub ui_renderer: &'a mut UiRenderer,
    pub pin_renderer: &'a mut PinRenderer,
    pub window_decoration_renderer: &'a mut WindowDecorationRenderer,
    pub backdrop_blur_renderer: &'a mut BackdropBlurRenderer,
    pub shadow_renderer: &'a mut ShadowRenderer,
    pub ui_text: &'a mut UiTextRenderer,
    pub titlebar_renderer: &'a mut TitlebarRenderer,
    pub window_shaders: &'a mut WindowAnimationShaders,
    pub(crate) workspace_slides: &'a mut WorkspaceSlides,
}

impl<'a> From<&'a mut RenderState> for RenderResources<'a> {
    fn from(state: &'a mut RenderState) -> Self {
        Self {
            window_close_animations: &mut state.window_close_animations,
            panel_animations: &state.panel_animations,
            background_renderer: &mut state.background_renderer,
            fullscreen_textures: &mut state.fullscreen_textures,
            content_fades: &mut state.content_fades,
            overlay_previews: &mut state.overlay_previews,
            debug_fps_overlay: &mut state.debug_fps_overlay,
            ui_renderer: &mut state.ui_renderer,
            pin_renderer: &mut state.pin_renderer,
            window_decoration_renderer: &mut state.window_decoration_renderer,
            backdrop_blur_renderer: &mut state.backdrop_blur_renderer,
            shadow_renderer: &mut state.shadow_renderer,
            ui_text: &mut state.ui_text,
            titlebar_renderer: &mut state.titlebar_renderer,
            window_shaders: &mut state.window_shaders,
            workspace_slides: &mut state.workspace_slides,
        }
    }
}

impl RenderState {
    pub fn new(animations: Animations, font: &Font) -> Self {
        Self {
            window_close_animations: WindowCloseAnimations::new(animations.clone()),
            panel_animations: PanelAnimations::new(&animations),
            background_renderer: BackgroundRenderer::default(),
            fullscreen_textures: FullscreenTextureTransitions::default(),
            content_fades: ContentFades::default(),
            overlay_previews: OverlayPreviewCache::default(),
            debug_fps_overlay: DebugFpsOverlay::default(),
            ui_renderer: UiRenderer::default(),
            pin_renderer: PinRenderer::default(),
            window_decoration_renderer: WindowDecorationRenderer::default(),
            backdrop_blur_renderer: BackdropBlurRenderer::default(),
            shadow_renderer: ShadowRenderer::default(),
            ui_text: UiTextRenderer::new(font),
            titlebar_renderer: TitlebarRenderer::default(),
            window_shaders: {
                let mut shaders = WindowAnimationShaders::default();
                shaders.reload(&animations);
                shaders
            },
            workspace_slides: WorkspaceSlides::default(),
        }
    }
}
