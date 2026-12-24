use std::error::Error;

use smithay::backend::renderer::Color32F;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::utils::{Buffer, Logical, Physical, Rectangle};

use halley_config::{OverlayBorders, OverlayColorMode};

use crate::render::draw::DrawContext;
use crate::render::scene::SceneElement;
use crate::render::ui::{LabelRenderElement, OverlayCardStyle, UiRenderer};

/// Space between the two lines of a notification.
const NOTIFICATION_LINE_GAP: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayRgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl OverlayRgb {
    fn premultiplied_tuple(self) -> (f32, f32, f32, f32) {
        (self.r * self.a, self.g * self.a, self.b * self.a, self.a)
    }

    pub fn bytes(self) -> [u8; 3] {
        [
            (self.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }

    pub fn mix(self, other: Self, amount: f32) -> Self {
        let t = amount.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    fn luminance(self) -> f32 {
        self.r * 0.2126 + self.g * 0.7152 + self.b * 0.0722
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OverlayVisuals {
    pub fill: OverlayRgb,
    pub text: OverlayRgb,
    pub error: OverlayRgb,
    pub subtext: OverlayRgb,
    pub key_fill: OverlayRgb,
    pub border: OverlayRgb,
    /// For cards whose border means something: they wait for an answer, report an
    /// error or are selected. See [`informing`](Self::informing) for the others.
    pub border_px: f32,
    everywhere: bool,
    pub radius: f32,
    pub backdrop: OverlayRgb,
}

impl OverlayVisuals {
    /// What covers the desktop behind a modal, at `mix` of its full strength.
    pub fn backdrop(&self, mix: f32) -> Color32F {
        let OverlayRgb { r, g, b, a } = self.backdrop;
        Color32F::new(r, g, b, a * mix)
    }

    /// For a card that only tells the user something.
    pub(crate) fn informing(self) -> Self {
        if self.everywhere {
            self
        } else {
            self.label_chrome()
        }
    }

    pub(crate) fn outlined(mut self, color: OverlayRgb, width: i32, radius: i32) -> Self {
        self.border = color;
        self.border_px = width.max(0) as f32;
        self.radius = radius.max(0) as f32;
        self
    }

    /// For a card that says something is wrong.
    fn reporting_error(mut self) -> Self {
        self.border = self.error;
        self
    }

    pub(crate) fn label_chrome(mut self) -> Self {
        self.border_px = 0.0;
        self
    }
}

pub fn resolve_visuals(config: &halley_config::Overlays) -> OverlayVisuals {
    let palette = &config.palette;
    let fill = resolve_fill(palette, config.background_color);
    let text = resolve_text(palette, config.text_color, fill);
    let error = resolve_plain(config.error_color, palette.error);
    let border = resolve_plain(config.border_color, palette.accent);
    OverlayVisuals {
        fill,
        text,
        error,
        subtext: text.mix(fill, 0.20),
        key_fill: fill.mix(text, 0.10),
        border,
        border_px: match config.borders {
            OverlayBorders::Never => 0.0,
            OverlayBorders::Meaningful | OverlayBorders::Everywhere => {
                config.border_size_px.max(0) as f32
            }
        },
        everywhere: config.borders == OverlayBorders::Everywhere,
        radius: config.radius_px.max(0) as f32,
        backdrop: OverlayRgb {
            a: config.backdrop.opacity,
            ..config.backdrop.color.into()
        },
    }
}

impl From<[f32; 3]> for OverlayRgb {
    fn from([r, g, b]: [f32; 3]) -> Self {
        Self { r, g, b, a: 1.0 }
    }
}

pub fn resolve_fill(palette: &halley_config::Palette, mode: OverlayColorMode) -> OverlayRgb {
    match mode {
        OverlayColorMode::Auto | OverlayColorMode::System | OverlayColorMode::Light => {
            palette.light_background.into()
        }
        OverlayColorMode::Dark => palette.dark_background.into(),
        OverlayColorMode::Fixed { r, g, b, a } => OverlayRgb { r, g, b, a },
    }
}

/// Text on `fill`. The automatic modes pick whichever text reads on it.
pub fn resolve_text(
    palette: &halley_config::Palette,
    mode: OverlayColorMode,
    fill: OverlayRgb,
) -> OverlayRgb {
    match mode {
        OverlayColorMode::Auto | OverlayColorMode::System => {
            if fill.luminance() < 0.45 {
                palette.dark_text.into()
            } else {
                palette.light_text.into()
            }
        }
        OverlayColorMode::Light => palette.light_text.into(),
        OverlayColorMode::Dark => palette.dark_text.into(),
        OverlayColorMode::Fixed { r, g, b, a } => OverlayRgb { r, g, b, a },
    }
}

/// A colour that is the same on light and dark.
fn resolve_plain(mode: OverlayColorMode, auto: [f32; 3]) -> OverlayRgb {
    match mode {
        OverlayColorMode::Fixed { r, g, b, a } => OverlayRgb { r, g, b, a },
        _ => auto.into(),
    }
}

pub fn card_element(
    renderer: &mut GlesRenderer,
    ui_renderer: &mut UiRenderer,
    destination: Rectangle<i32, Physical>,
    visuals: OverlayVisuals,
    fill: OverlayRgb,
    alpha: f32,
) -> Result<LabelRenderElement, Box<dyn Error>> {
    ui_renderer.overlay_card_element(
        renderer,
        destination,
        OverlayCardStyle {
            content_radius: visuals.radius,
            // Smithay composites GLES elements as premultiplied RGBA. The
            // configured colours are straight alpha, so premultiply their RGB
            // channels before the card shader applies its geometric mask.
            fill: fill.premultiplied_tuple(),
            border: visuals.border.premultiplied_tuple(),
            border_px: visuals.border_px,
            alpha,
        },
    )
}

/// Internal caption bands and badges were borderless in old Halley. They use
/// the shared overlay palette and shape, but never inherit the container
/// border setting.
pub fn label_card_element(
    renderer: &mut GlesRenderer,
    ui_renderer: &mut UiRenderer,
    destination: Rectangle<i32, Physical>,
    visuals: OverlayVisuals,
    fill: OverlayRgb,
    alpha: f32,
) -> Result<LabelRenderElement, Box<dyn Error>> {
    card_element(
        renderer,
        ui_renderer,
        destination,
        visuals.label_chrome(),
        fill,
        alpha,
    )
}

pub fn elements(
    ctx: &mut DrawContext<'_>,
    output_geometry: Rectangle<i32, Logical>,
    snapshot: crate::shell::overlay::OverlaySnapshot,
    config: &halley_config::Overlays,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let visuals = resolve_visuals(config);
    let screen = Rectangle::<i32, Physical>::from_size(output_geometry.size.to_physical(1));
    let mut elements = Vec::new();
    if let Some(basics) = snapshot.basics {
        super::basics::elements(ctx, screen, basics, visuals, &mut elements)?;
    }
    if let Some(mix) = snapshot.exit_mix {
        confirmation_elements(
            ctx,
            screen,
            mix,
            "Are you sure you want to leave?",
            None,
            "leave",
            visuals,
            &mut elements,
        )?;
    }
    if let Some(notification) = snapshot.notification {
        notification_elements(
            ctx,
            screen,
            notification,
            config.notifications,
            visuals,
            &mut elements,
        )?;
    }
    if config.zoom_indicator.enabled
        && let Some(zoom_indicator) = snapshot.zoom_indicator
    {
        let zoom_visuals = resolve_zoom_indicator_visuals(config, visuals.informing());
        zoom_indicator_elements(
            ctx,
            screen,
            zoom_indicator,
            config.zoom_indicator,
            zoom_visuals,
            &mut elements,
        )?;
    }
    Ok(elements)
}

#[allow(clippy::too_many_arguments)]
fn confirmation_elements(
    ctx: &mut DrawContext<'_>,
    screen: Rectangle<i32, Physical>,
    mix: f32,
    title: &str,
    message: Option<&str>,
    confirm_label: &str,
    visuals: OverlayVisuals,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    shortcut_card_elements(
        ctx,
        screen,
        mix,
        title,
        message,
        &[("Enter", confirm_label), ("Esc", "cancel")],
        true,
        visuals,
        elements,
    )
}

#[allow(clippy::too_many_arguments)]
fn shortcut_card_elements(
    ctx: &mut DrawContext<'_>,
    screen: Rectangle<i32, Physical>,
    mix: f32,
    title: &str,
    message: Option<&str>,
    actions: &[(&str, &str)],
    dim: bool,
    visuals: OverlayVisuals,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    let title_size = ctx
        .text
        .measure(ctx.renderer, title, visuals.text.bytes())?
        .unwrap_or((0, 0).into());
    let message_size = message
        .map(|message| {
            ctx.text
                .measure(ctx.renderer, message, visuals.subtext.bytes())
        })
        .transpose()?
        .flatten()
        .unwrap_or((0, 0).into());
    let mut action_width = 0;
    let mut action_height = 0;
    let mut action_sizes = Vec::new();
    for &(key, label) in actions {
        let key_size = ctx
            .text
            .measure(ctx.renderer, key, visuals.text.bytes())?
            .unwrap_or((0, 0).into());
        let label_size = ctx
            .text
            .measure(ctx.renderer, label, visuals.subtext.bytes())?
            .unwrap_or((0, 0).into());
        let chip_width = key_size.w + 16;
        action_width += chip_width + 8 + label_size.w + 22;
        action_height = action_height.max(key_size.h.max(label_size.h) + 8);
        action_sizes.push((key, label, key_size, label_size, chip_width));
    }
    action_width = action_width.saturating_sub(22);
    let card_width = (title_size.w.max(message_size.w).max(action_width) + 48)
        .max(280)
        .min((screen.size.w - 36).max(1));
    let message_block_height = message.map_or(0, |_| message_size.h + 12);
    let card_height = title_size.h + message_block_height + action_height + 54;
    let card = Rectangle::new(
        (
            screen.loc.x + (screen.size.w - card_width) / 2,
            screen.loc.y + (screen.size.h - card_height) / 2,
        )
            .into(),
        (card_width, card_height).into(),
    );
    let title_x = card.loc.x + 24;
    let title_y = card.loc.y + 18;
    if let Some(text) = ctx.text.element(
        ctx.renderer,
        (title_x, title_y).into(),
        title,
        visuals.text.bytes(),
        mix,
    )? {
        elements.push(SceneElement::UiText(text.element));
    }
    if let Some(message) = message
        && let Some(text) = ctx.text.element(
            ctx.renderer,
            (title_x, title_y + title_size.h + 12).into(),
            message,
            visuals.subtext.bytes(),
            mix,
        )?
    {
        elements.push(SceneElement::UiText(text.element));
    }
    let mut x = card.loc.x + 24;
    let action_y = card.loc.y + card.size.h - action_height - 16;
    for (key, label, key_size, label_size, chip_width) in action_sizes {
        let chip = Rectangle::new((x, action_y).into(), (chip_width, action_height).into());
        if let Some(text) = ctx.text.element(
            ctx.renderer,
            (chip.loc.x + 8, chip.loc.y + (chip.size.h - key_size.h) / 2).into(),
            key,
            visuals.text.bytes(),
            mix,
        )? {
            elements.push(SceneElement::UiText(text.element));
        }
        elements.push(SceneElement::UiCard(ctx.card(
            chip,
            OverlayVisuals {
                border_px: 0.0,
                ..visuals
            },
            visuals.key_fill,
            0.96 * mix,
        )?));
        x += chip_width + 8;
        if let Some(text) = ctx.text.element(
            ctx.renderer,
            (x, action_y + (action_height - label_size.h) / 2).into(),
            label,
            visuals.subtext.bytes(),
            mix,
        )? {
            elements.push(SceneElement::UiText(text.element));
        }
        x += label_size.w + 22;
    }
    elements.push(SceneElement::UiCard(ctx.card(
        card,
        visuals,
        visuals.fill,
        0.97 * mix,
    )?));
    if dim {
        let color = visuals.backdrop(mix);
        elements.push(SceneElement::Border(crate::render::solid_color_element(
            ctx.ui
                .active_slot_id(crate::render::ui::UiSlot::ShellBackdrop),
            screen,
            color,
        )));
    }
    Ok(())
}

fn notification_elements(
    ctx: &mut DrawContext<'_>,
    screen: Rectangle<i32, Physical>,
    notification: crate::shell::overlay::NotificationSnapshot,
    config: halley_config::Notifications,
    visuals: OverlayVisuals,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    if notification.screenshot.is_some() {
        let visuals = visuals.informing();
        return super::screenshot::elements(ctx, screen, notification, config, visuals, elements);
    }
    let max_text_width = ((screen.size.w as f32 * 0.70).round() as i32 - 32).max(80);
    let (visuals, color) = match notification.kind {
        crate::shell::overlay::NotificationKind::Success => (visuals.informing(), visuals.text),
        crate::shell::overlay::NotificationKind::Error => {
            (visuals.reporting_error(), visuals.error)
        }
    };
    // The headline, then what explains it in ordinary text.
    let mut lines = Vec::new();
    let mut size = smithay::utils::Size::<i32, Buffer>::default();
    for (text, color) in [
        (Some(&notification.message), color),
        (notification.detail.as_ref(), visuals.text),
    ] {
        let Some(text) = text else {
            continue;
        };
        let (text, text_size) = fit_middle(ctx, text, color.bytes(), max_text_width)?;
        let top = match lines.is_empty() {
            true => 0,
            false => size.h + NOTIFICATION_LINE_GAP,
        };
        size = (size.w.max(text_size.w), top + text_size.h).into();
        lines.push((text, color, top));
    }
    let layout = ctx.text.padded_label_layout(size)?;
    let card_size: smithay::utils::Size<i32, Logical> = (
        layout.card.width.round() as i32,
        layout.card.height.round() as i32,
    )
        .into();
    let monitor = Rectangle::<i32, Logical>::from_size(screen.size.to_logical(1));
    let card = if notification.centered {
        Rectangle::new(
            (
                (monitor.size.w - card_size.w) / 2,
                (monitor.size.h - card_size.h) / 2,
            )
                .into(),
            card_size,
        )
    } else {
        crate::shell::screenshot::notification_rect(monitor, card_size, config, notification.mix)
    }
    .to_physical(1);
    for (text, color, top) in lines {
        ctx.push_text(
            elements,
            (
                card.loc.x + layout.label.origin.x.round() as i32,
                card.loc.y + layout.label.origin.y.round() as i32 + top,
            )
                .into(),
            &text,
            color.bytes(),
            notification.mix,
        )?;
    }
    elements.push(SceneElement::UiCard(ctx.card(
        card,
        visuals,
        visuals.fill,
        0.97 * notification.mix,
    )?));
    Ok(())
}

fn zoom_indicator_elements(
    ctx: &mut DrawContext<'_>,
    screen: Rectangle<i32, Physical>,
    indicator: crate::shell::overlay::ZoomIndicatorSnapshot,
    config: halley_config::ZoomIndicator,
    visuals: OverlayVisuals,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    let label = zoom_indicator_label(indicator.scale);
    let measured = match config.text_size {
        Some(size_px) => {
            ctx.text
                .measure_at_size(ctx.renderer, &label, visuals.text.bytes(), size_px)?
        }
        None => ctx
            .text
            .measure(ctx.renderer, &label, visuals.text.bytes())?,
    };
    let Some(text_size) = measured else {
        return Ok(());
    };
    let card = zoom_indicator_card_rect(screen, text_size, config.position);
    let origin = (
        card.loc.x + 16,
        card.loc.y + (card.size.h - text_size.h) / 2,
    )
        .into();
    let alpha = indicator.mix * config.opacity;
    let text = match config.text_size {
        Some(size_px) => ctx.text.element_at_size(
            ctx.renderer,
            origin,
            &label,
            visuals.text.bytes(),
            visuals.text.a * alpha,
            size_px,
        )?,
        None => ctx.text.element(
            ctx.renderer,
            origin,
            &label,
            visuals.text.bytes(),
            visuals.text.a * alpha,
        )?,
    };
    if let Some(text) = text {
        elements.push(SceneElement::UiText(text.element));
    }
    if config.background {
        elements.push(SceneElement::UiCard(ctx.card(
            card,
            visuals,
            visuals.fill,
            0.97 * alpha,
        )?));
    }
    Ok(())
}

fn resolve_zoom_indicator_visuals(
    overlays: &halley_config::Overlays,
    mut visuals: OverlayVisuals,
) -> OverlayVisuals {
    let config = overlays.zoom_indicator;
    let palette = &overlays.palette;
    if let Some(mode) = config.background_color {
        visuals.fill = resolve_fill(palette, mode);
    }
    if let Some(mode) = config.text_color {
        visuals.text = resolve_text(palette, mode, visuals.fill);
    }
    if let Some(mode) = config.border_color {
        visuals.border = resolve_plain(mode, palette.accent);
    }
    if let Some(borders) = config.borders {
        visuals.border_px = if borders {
            overlays.border_size_px.max(0) as f32
        } else {
            0.0
        };
    }
    if let Some(radius_px) = config.radius_px {
        visuals.radius = radius_px.max(0) as f32;
    }
    visuals
}

fn zoom_indicator_label(scale: f32) -> String {
    format!("{:.2}x", scale.clamp(0.0, 1.0))
}

fn zoom_indicator_card_rect(
    screen: Rectangle<i32, Physical>,
    text_size: smithay::utils::Size<i32, Buffer>,
    position: halley_config::NotificationPosition,
) -> Rectangle<i32, Physical> {
    let card_size: smithay::utils::Size<i32, Physical> =
        (text_size.w + 32, text_size.h + 16).into();
    let margin = 24;
    let x = match position {
        halley_config::NotificationPosition::TopLeft
        | halley_config::NotificationPosition::BottomLeft => margin,
        halley_config::NotificationPosition::TopCenter
        | halley_config::NotificationPosition::BottomCenter => (screen.size.w - card_size.w) / 2,
        halley_config::NotificationPosition::TopRight
        | halley_config::NotificationPosition::BottomRight => screen.size.w - card_size.w - margin,
    };
    let y = match position {
        halley_config::NotificationPosition::TopLeft
        | halley_config::NotificationPosition::TopCenter
        | halley_config::NotificationPosition::TopRight => margin,
        halley_config::NotificationPosition::BottomLeft
        | halley_config::NotificationPosition::BottomCenter
        | halley_config::NotificationPosition::BottomRight => screen.size.h - card_size.h - margin,
    };
    Rectangle::new((x, y).into(), card_size)
}

pub(super) fn fit_middle(
    ctx: &mut DrawContext<'_>,
    value: &str,
    color: [u8; 3],
    max_width: i32,
) -> Result<(String, smithay::utils::Size<i32, Buffer>), Box<dyn Error>> {
    let measured = ctx
        .text
        .measure(ctx.renderer, value, color)?
        .unwrap_or((0, 0).into());
    if measured.w <= max_width {
        return Ok((value.to_string(), measured));
    }
    let chars = value.chars().collect::<Vec<_>>();
    for keep in (1..chars.len()).rev() {
        let left = keep.div_ceil(2);
        let right = keep / 2;
        let candidate = format!(
            "{}…{}",
            chars[..left].iter().collect::<String>(),
            chars[chars.len() - right..].iter().collect::<String>()
        );
        let measured = ctx
            .text
            .measure(ctx.renderer, &candidate, color)?
            .unwrap_or((0, 0).into());
        if measured.w <= max_width {
            return Ok((candidate, measured));
        }
    }
    Ok(("…".to_string(), (max_width.min(8), measured.h).into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_background_makes_auto_text_light() {
        let config = halley_config::Overlays {
            background_color: halley_config::OverlayColorMode::Dark,
            ..halley_config::Overlays::default()
        };
        assert_eq!(
            resolve_visuals(&config).text,
            config.palette.dark_text.into()
        );
    }

    #[test]
    fn automatic_colours_come_from_the_palette() {
        let mut config = halley_config::Overlays::default();
        config.palette.accent = [0.1, 0.2, 0.3];
        config.palette.light_background = [0.0, 0.0, 0.0];
        config.palette.dark_text = [0.5, 0.6, 0.7];

        let visuals = resolve_visuals(&config);
        assert_eq!(visuals.border, [0.1, 0.2, 0.3].into());
        assert_eq!(visuals.fill, [0.0, 0.0, 0.0].into());
        assert_eq!(
            visuals.text,
            [0.5, 0.6, 0.7].into(),
            "text follows how dark the background really is"
        );
    }

    #[test]
    fn a_border_means_something_unless_the_user_wants_them_everywhere() {
        let widths = |borders| {
            let visuals = resolve_visuals(&halley_config::Overlays {
                borders,
                border_size_px: 4,
                ..Default::default()
            });
            (visuals.border_px, visuals.informing().border_px)
        };
        assert_eq!(widths(OverlayBorders::Meaningful), (4.0, 0.0));
        assert_eq!(widths(OverlayBorders::Everywhere), (4.0, 4.0));
        assert_eq!(widths(OverlayBorders::Never), (0.0, 0.0));
        let visuals = resolve_visuals(&Default::default());
        assert_eq!(visuals.reporting_error().border, visuals.error);
    }

    #[test]
    fn translucent_overlay_colours_are_premultiplied_for_smithay() {
        let white_at_half_alpha = OverlayRgb {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 128.0 / 255.0,
        };

        assert_eq!(
            white_at_half_alpha.premultiplied_tuple(),
            (128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0,)
        );
    }

    #[test]
    fn zoom_indicator_visual_overrides_are_independent() {
        let shared = resolve_visuals(&halley_config::Overlays::default());
        let zoom_indicator = halley_config::ZoomIndicator {
            background_color: Some(halley_config::OverlayColorMode::Dark),
            text_color: Some(halley_config::OverlayColorMode::Auto),
            borders: Some(false),
            radius_px: Some(20),
            ..halley_config::ZoomIndicator::default()
        };

        let config = halley_config::Overlays {
            zoom_indicator,
            ..Default::default()
        };
        let visuals = resolve_zoom_indicator_visuals(&config, shared);
        assert_eq!(visuals.fill, config.palette.dark_background.into());
        assert_eq!(visuals.text, config.palette.dark_text.into());
        assert_eq!(visuals.border_px, 0.0);
        assert_eq!(visuals.radius, 20.0);
    }

    #[test]
    fn zoom_indicator_border_override_uses_overlay_border_size() {
        let config = halley_config::Overlays {
            borders: OverlayBorders::Never,
            border_size_px: 7,
            zoom_indicator: halley_config::ZoomIndicator {
                borders: Some(true),
                ..Default::default()
            },
            ..Default::default()
        };
        let shared = resolve_visuals(&config);

        assert_eq!(
            resolve_zoom_indicator_visuals(&config, shared).border_px,
            7.0
        );
    }

    #[test]
    fn zoom_indicator_card_uses_each_configured_anchor() {
        let screen = Rectangle::from_size((1_000, 800).into());
        let text_size = (48, 18).into();
        let expected = [
            (halley_config::NotificationPosition::TopLeft, (24, 24)),
            (halley_config::NotificationPosition::TopCenter, (460, 24)),
            (halley_config::NotificationPosition::TopRight, (896, 24)),
            (halley_config::NotificationPosition::BottomLeft, (24, 742)),
            (
                halley_config::NotificationPosition::BottomCenter,
                (460, 742),
            ),
            (halley_config::NotificationPosition::BottomRight, (896, 742)),
        ];
        for (position, location) in expected {
            let card = zoom_indicator_card_rect(screen, text_size, position);
            assert_eq!(card.loc, location.into());
            assert_eq!(card.size, (80, 34).into());
        }
    }
}
