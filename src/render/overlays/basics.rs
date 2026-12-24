//! The one-time Halley basics card.
//!
//! A single compositor-owned overlay card: the Field mental model plus
//! the essential chords. It deliberately keeps the same card styling,
//! typography, and input conventions as the rest of `shell::overlay` instead of
//! introducing a separate UI system, and it dims nothing - it is meant to be
//! read once and dismissed, not to take the desktop away.

use std::error::Error;

use smithay::utils::{Buffer, Physical, Rectangle, Size};

use super::shell::OverlayVisuals;
use crate::input::keybinds::{ResolvedBind, drag_shortcut_label, shortcut_label};
use crate::render::draw::DrawContext;
use crate::render::scene::SceneElement;

const PADDING: i32 = 24;
const TITLE_BOTTOM: i32 = 8;
const MODEL_BOTTOM: i32 = 4;
const MODEL_TO_ROWS: i32 = 20;
const ROW_GAP: i32 = 10;
const ROWS_TO_FOOTER: i32 = 20;
const CHIP_PADDING_X: i32 = 8;
const CHIP_TEXT_GAP: i32 = 12;

pub(crate) const TITLE: &str = "Halley basics";
pub(crate) const MODEL: &str = "Windows live on the Field.";
pub(crate) const MODEL_SUBTEXT: &str = "Zoom out to see everything, zoom in to work.";
pub(crate) const FOOTER: &str =
    "Enter, Esc, or click to dismiss. Reopen it anytime with: halleyctl basics";

/// Shown in place of a chord when the user has no binding for that row.
pub(crate) const NO_SHORTCUT: &str = "No shortcut";
const LAUNCHER: &str = "Launch an app";
const TERMINAL: &str = "Open a terminal";

/// One card row: the chord the session actually listens for, and what it does.
pub(crate) type BasicsRow = (String, &'static str);

/// The essentials, in the order the card teaches them, each labelled with
/// the chord the user really has bound in the Field. A rebinding renames the
/// row; a missing binding says so instead of naming a key that does nothing.
pub(crate) fn rows(binds: &[ResolvedBind]) -> Vec<BasicsRow> {
    let context = crate::input::BindingContext::field();
    let key =
        |action: halley_config::Action| shortcut_label(binds, context, |bound| *bound == action);
    let launcher = match shortcut_label(binds, context, is_launcher) {
        Some(chord) => (chord, LAUNCHER),
        None => match key(halley_config::Action::OpenTerminal) {
            Some(chord) => (chord, TERMINAL),
            None => (NO_SHORTCUT.into(), LAUNCHER),
        },
    };
    let or_none = |chord: Option<String>| chord.unwrap_or_else(|| NO_SHORTCUT.into());
    vec![
        launcher,
        (
            or_none(drag_shortcut_label(binds, context, |action| {
                *action == halley_config::Action::PointerMoveWindow
            })),
            "Move a window",
        ),
        (
            or_none(key(halley_config::Action::CloseFocusedWindow)),
            "Close a window",
        ),
        (
            or_none(key(halley_config::Action::ZoomFit)),
            "Zoom out to see everything",
        ),
        (
            or_none(key(halley_config::Action::Bring)),
            "Bring windows here from out of sight",
        ),
        (
            or_none(key(halley_config::Action::Join)),
            "Join two windows side by side",
        ),
        (
            or_none(key(halley_config::Action::CarryPickUp)),
            "Carry a window with you",
        ),
    ]
}

/// Common launchers, to tell which binding opens one.
const LAUNCHERS: [&str; 11] = [
    "fuzzel",
    "rofi",
    "wofi",
    "tofi",
    "tofi-drun",
    "tofi-run",
    "walker",
    "anyrun",
    "bemenu",
    "bemenu-run",
    "wmenu-run",
];

/// A binding that opens a launcher, with or without arguments or a path.
fn is_launcher(action: &halley_config::Action) -> bool {
    let halley_config::Action::Spawn(command) = action else {
        return false;
    };
    let program = command.split_whitespace().next().unwrap_or_default();
    let name = program.rsplit('/').next().unwrap_or(program);
    LAUNCHERS.contains(&name)
}

struct Row {
    chord: String,
    description: &'static str,
    chord_size: Size<i32, Buffer>,
    description_size: Size<i32, Buffer>,
}

pub fn elements(
    ctx: &mut DrawContext<'_>,
    screen: Rectangle<i32, Physical>,
    snapshot: crate::shell::overlay::BasicsCardSnapshot,
    visuals: OverlayVisuals,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    let mix = snapshot.mix;
    let title_size = ctx.text_size(TITLE, visuals.text.bytes())?;
    let model_size = ctx.text_size(MODEL, visuals.text.bytes())?;
    let subtext_size = ctx.text_size(MODEL_SUBTEXT, visuals.subtext.bytes())?;
    let footer_size = ctx.text_size(FOOTER, visuals.subtext.bytes())?;

    let mut rows = Vec::with_capacity(snapshot.rows.len());
    for (chord, description) in snapshot.rows {
        let chord_size = ctx.text_size(&chord, visuals.text.bytes())?;
        let description_size = ctx.text_size(description, visuals.subtext.bytes())?;
        rows.push(Row {
            chord,
            description,
            chord_size,
            description_size,
        });
    }

    let row_height = rows
        .iter()
        .map(|row| (row.chord_size.h + 8).max(row.description_size.h))
        .max()
        .unwrap_or(0);
    let row_count = rows.len() as i32;
    let rows_height = row_height * row_count + ROW_GAP * (row_count - 1).max(0);

    let header_width = title_size
        .w
        .max(model_size.w)
        .max(subtext_size.w)
        .max(footer_size.w);
    let rows_width = rows.iter().map(row_width).max().unwrap_or(0);
    let card_width = header_width
        .max(rows_width)
        .saturating_add(2 * PADDING)
        .max(320)
        .min((screen.size.w - 36).max(1));
    let card_height = 2 * PADDING
        + title_size.h
        + TITLE_BOTTOM
        + model_size.h
        + MODEL_BOTTOM
        + subtext_size.h
        + MODEL_TO_ROWS
        + rows_height
        + ROWS_TO_FOOTER
        + footer_size.h;

    let card = Rectangle::new(
        (
            screen.loc.x + (screen.size.w - card_width) / 2,
            screen.loc.y + (screen.size.h - card_height) / 2,
        )
            .into(),
        (card_width, card_height).into(),
    );

    let left = card.loc.x + PADDING;
    let mut y = card.loc.y + PADDING;
    ctx.push_text(elements, (left, y).into(), TITLE, visuals.text.bytes(), mix)?;
    y += title_size.h + TITLE_BOTTOM;
    ctx.push_text(elements, (left, y).into(), MODEL, visuals.text.bytes(), mix)?;
    y += model_size.h + MODEL_BOTTOM;
    ctx.push_text(
        elements,
        (left, y).into(),
        MODEL_SUBTEXT,
        visuals.subtext.bytes(),
        mix,
    )?;
    y += subtext_size.h + MODEL_TO_ROWS;

    for row in &rows {
        let chip_height = row.chord_size.h + 8;
        let chip = Rectangle::new(
            (left, y + (row_height - chip_height) / 2).into(),
            (row_width(row), chip_height).into(),
        );
        ctx.push_text(
            elements,
            (chip.loc.x + CHIP_PADDING_X, chip.loc.y + 4).into(),
            &row.chord,
            visuals.text.bytes(),
            mix,
        )?;
        elements.push(SceneElement::UiCard(ctx.card(
            chip,
            visuals.label_chrome(),
            visuals.key_fill,
            0.96 * mix,
        )?));
        ctx.push_text(
            elements,
            (
                chip.loc.x + chip.size.w + CHIP_TEXT_GAP,
                y + (row_height - row.description_size.h) / 2,
            )
                .into(),
            row.description,
            visuals.subtext.bytes(),
            mix,
        )?;
        y += row_height + ROW_GAP;
    }

    y += ROWS_TO_FOOTER - ROW_GAP;
    ctx.push_text(
        elements,
        (left, y).into(),
        FOOTER,
        visuals.subtext.bytes(),
        mix,
    )?;

    elements.push(SceneElement::UiCard(ctx.card(
        card,
        visuals,
        visuals.fill,
        0.97 * mix,
    )?));
    Ok(())
}

/// A row's chord chip is wide enough for the chord text plus padding on both
/// sides.
fn row_width(row: &Row) -> i32 {
    row.chord_size.w + 2 * CHIP_PADDING_X
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::keybinds::{BackendKind, resolve_binds};
    use halley_config::{Action, Keybinds};

    fn rows_for(keybinds: &Keybinds, backend: BackendKind) -> Vec<BasicsRow> {
        rows(&resolve_binds(keybinds, backend))
    }

    /// The defaults read as before, and a nested `--winit` session shows the
    /// Alt chords it actually listens for.
    #[test]
    fn default_rows_use_the_session_modifier() {
        let keybinds = Keybinds::default();
        let chords = |backend| {
            rows_for(&keybinds, backend)
                .into_iter()
                .map(|(chord, _)| chord)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            chords(BackendKind::Tty),
            [
                "Super+D",
                "Super+Left-drag",
                "Super+Q",
                "Super+O",
                "Super+B",
                "Super+J",
                "Super+C"
            ]
        );
        assert_eq!(
            chords(BackendKind::Winit),
            [
                "Alt+D",
                "Alt+Left-drag",
                "Alt+Q",
                "Alt+O",
                "Alt+B",
                "Alt+J",
                "Alt+C"
            ]
        );
    }

    #[test]
    fn a_rebound_action_renames_its_row() {
        let mut keybinds = Keybinds::default();
        for bind in &mut keybinds.binds {
            if bind.action == Action::CloseFocusedWindow {
                bind.key = "c".into();
            }
        }
        let rows = rows_for(&keybinds, BackendKind::Tty);
        assert_eq!(rows[2], ("Super+C".into(), "Close a window"));
    }

    #[test]
    fn unbound_rows_say_so() {
        let mut keybinds = Keybinds::default();
        keybinds.binds.retain(|bind| bind.action != Action::ZoomFit);
        let rows = rows_for(&keybinds, BackendKind::Tty);
        assert_eq!(rows[3], (NO_SHORTCUT.into(), "Zoom out to see everything"));
    }

    #[test]
    fn without_a_launcher_the_first_row_names_the_terminal() {
        let mut keybinds = Keybinds::default();
        keybinds.binds.retain(|bind| !is_launcher(&bind.action));
        let rows = rows_for(&keybinds, BackendKind::Tty);
        assert_eq!(rows[0], ("Super+T".into(), TERMINAL));
        keybinds
            .binds
            .retain(|bind| bind.action != Action::OpenTerminal);
        let rows = rows_for(&keybinds, BackendKind::Tty);
        assert_eq!(rows[0], (NO_SHORTCUT.into(), LAUNCHER));
    }

    #[test]
    fn launchers_are_known_by_their_program() {
        let spawn = |command: &str| is_launcher(&Action::Spawn(command.into()));
        assert!(spawn("fuzzel"));
        assert!(spawn("/usr/bin/rofi -show drun"));
        assert!(!spawn("fuzzel-wrapper"));
        assert!(!spawn("firefox"));
        assert!(!is_launcher(&Action::OpenTerminal));
    }
}
