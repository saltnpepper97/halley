use std::collections::{HashMap, HashSet};
use std::error::Error;

use halley_core::field::WindowId;
use smithay::backend::renderer::Texture;
use smithay::backend::renderer::element::Id;
use smithay::backend::renderer::element::texture::TextureRenderElement;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::desktop::Window;
use smithay::utils::{Physical, Rectangle};

use crate::render::window_texture::WindowTexture;

struct Entry {
    id: Id,
    texture: WindowTexture,
    maximized: bool,
}

/// GPU-local overview previews for the focus cycle.
///
/// Captures render directly into GLES textures, so DMA-BUF-backed client
/// buffers remain on the GPU. Commits only mark an entry dirty; the texture is
/// refreshed when an overlay actually presents it.
#[derive(Default)]
pub struct OverlayPreviewCache {
    entries: HashMap<WindowId, Entry>,
    dirty: HashSet<WindowId>,
}

pub struct OverlayPreviewRequest<'a> {
    pub id: WindowId,
    pub window: &'a Window,
    pub destination: Rectangle<i32, Physical>,
    pub alpha: f32,
    pub live: bool,
    pub decorations: &'a halley_config::Decorations,
    pub font: &'a halley_config::Font,
    pub chrome_visible: bool,
    pub maximized: bool,
}

pub struct OverlayPreviewRenderers<'a> {
    pub titlebar: &'a mut crate::render::titlebar::TitlebarRenderer,
    pub decoration: &'a mut crate::render::window_decoration::WindowDecorationRenderer,
    pub ui: &'a mut crate::render::ui::UiRenderer,
    pub text: &'a mut crate::render::text::UiTextRenderer,
}

fn needs_refresh(has_entry: bool, maximized_changed: bool, live_dirty: bool) -> bool {
    !has_entry || maximized_changed || live_dirty
}

impl OverlayPreviewCache {
    /// Preserve a compositor-owned last-good frame for a window that is about
    /// to leave the mapped scene. Its client surface
    /// may be empty by the time a preview is next drawn, which would show as a
    /// blank Alt-Tab tile.
    pub fn store_last_good(&mut self, id: WindowId, texture: WindowTexture, maximized: bool) {
        // The texture contents are new, so the render-element identity must
        // be new as well. Reusing the old Id makes output damage tracking treat
        // the replacement as unchanged and only repaint later hover rectangles.
        self.entries.insert(
            id,
            Entry {
                id: Id::new(),
                texture,
                maximized,
            },
        );
        self.dirty.remove(&id);
    }

    /// Returns the captured texture dimensions without exposing renderer cache
    /// internals to overlay layout code.
    pub fn source_dimensions(&self, id: WindowId) -> Option<(i32, i32)> {
        self.entries.get(&id).map(|entry| {
            let size = entry.texture.texture.size();
            (size.w, size.h)
        })
    }

    pub fn mark_dirty(&mut self, id: WindowId) {
        self.dirty.insert(id);
    }

    pub fn mark_all_dirty(&mut self) {
        self.dirty.extend(self.entries.keys().copied());
    }

    pub fn remove(&mut self, id: WindowId) {
        self.entries.remove(&id);
        self.dirty.remove(&id);
    }

    pub fn retain(&mut self, ids: impl IntoIterator<Item = WindowId>) {
        let ids = ids.into_iter().collect::<HashSet<_>>();
        self.entries.retain(|id, _| ids.contains(id));
        self.dirty.retain(|id| ids.contains(id));
    }

    pub fn element_with_texture(
        &mut self,
        renderer: &mut GlesRenderer,
        request: OverlayPreviewRequest<'_>,
        renderers: OverlayPreviewRenderers<'_>,
    ) -> Result<(TextureRenderElement<GlesTexture>, GlesTexture), Box<dyn Error>> {
        let OverlayPreviewRequest {
            id,
            window,
            destination,
            alpha,
            live,
            decorations,
            font,
            chrome_visible,
            maximized,
        } = request;
        let existing = self.entries.get(&id);
        let refresh = needs_refresh(
            existing.is_some(),
            existing.is_some_and(|entry| entry.maximized != maximized),
            live && self.dirty.contains(&id),
        );
        if refresh {
            let previous = self.entries.remove(&id);
            let reusable = previous.as_ref().map(|entry| entry.texture.texture.clone());
            match crate::render::window_texture::capture_decorated(
                renderer,
                window,
                reusable,
                decorations,
                font,
                false,
                chrome_visible,
                maximized,
                true,
                renderers.titlebar,
                renderers.decoration,
                renderers.ui,
                renderers.text,
            ) {
                Ok(texture) => {
                    self.dirty.remove(&id);
                    self.entries.insert(
                        id,
                        Entry {
                            // A refreshed texture is new damage even when its
                            // allocation was reused in place.
                            id: Id::new(),
                            texture,
                            maximized,
                        },
                    );
                }
                Err(err) => {
                    if let Some(previous) = previous {
                        self.entries.insert(id, previous);
                    }
                    self.dirty.insert(id);
                    return Err(err);
                }
            }
        }
        let entry = self
            .entries
            .get(&id)
            .ok_or("overview preview capture did not produce a texture")?;
        Ok((
            entry
                .texture
                .render_element(entry.id.clone(), destination, alpha),
            entry.texture.texture.clone(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::needs_refresh;

    #[test]
    fn mapped_previews_refresh_only_for_real_changes() {
        assert!(!needs_refresh(true, false, false));
        assert!(needs_refresh(true, true, false));
        assert!(needs_refresh(true, false, true));
        assert!(needs_refresh(false, false, false));
    }
}
