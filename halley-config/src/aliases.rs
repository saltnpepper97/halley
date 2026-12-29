//! Every older config key spelling Halley still reads, in one place.
//!
//! Lookups name only a setting's current key; [`spellings`] expands it into
//! every spelling that sets the same value. Old spellings keep working, but
//! new ones are never added here: documentation and generated configs use the
//! current key only.
//!
//! `snake_case` needs no entry: rune-cfg already matches `bg_colour` against
//! `bg-colour` in every key segment.

/// Sections that were renamed. Every key under the old prefix reads the
/// setting under the new one, e.g. `gesso.mode` sets `wallpaper.mode`.
pub(crate) const SECTION_RENAMES: &[(&str, &str)] = &[
    ("background.", "wallpaper."),
    ("gesso.", "wallpaper."),
    ("overlay.", "overlays."),
    ("zoom.", "field.zoom."),
];

/// Individual keys that were renamed, as `(old, current)`. An old key inside a
/// renamed section is written with its old section, e.g. `overlay.radius`.
pub(crate) const KEY_RENAMES: &[(&str, &str)] = &[
    ("decorations.border-radius", "decorations.border.radius"),
    ("field.gap-px", "field.gap"),
    ("field.pins.badge-corner", "field.pins.corner"),
    ("field.pins.pin-colour", "field.pins.colour"),
    ("field.pins.bg-colour", "field.pins.background-colour"),
];

/// Every key that sets the same value as `key`, starting with `key` itself.
///
/// The American `color` spelling of any `colour` key is accepted everywhere,
/// as documented. Old keys and old sections from the tables above follow.
pub(crate) fn spellings(key: &str) -> Vec<String> {
    let mut keys = vec![key.to_string()];
    keys.extend(
        KEY_RENAMES
            .iter()
            .filter(|(_, current)| *current == key)
            .map(|(old, _)| old.to_string()),
    );
    for (old_prefix, new_prefix) in SECTION_RENAMES {
        let renamed = keys
            .iter()
            .filter_map(|key| key.strip_prefix(new_prefix))
            .map(|rest| format!("{old_prefix}{rest}"))
            .collect::<Vec<_>>();
        keys.extend(renamed);
    }
    let mut spelled = Vec::with_capacity(keys.len() * 2);
    for key in keys {
        let american = key
            .contains("colour")
            .then(|| key.replace("colour", "color"));
        spelled.push(key);
        spelled.extend(american);
    }
    let mut seen = std::collections::HashSet::new();
    spelled.retain(|key| seen.insert(key.clone()));
    spelled
}

/// Sections and settings Halley no longer has. A config that still sets one
/// loads as if it were not there.
const RETIRED: &[&str] = &[
    "animations.arrange",
    "animations.cluster",
    "animations.node",
    "apogee",
    "bearings",
    "browse.forget-distance",
    "browse.unmatched-opacity",
    "clusters",
    "debug.show-decay-zone",
    "debug.show-focus-ring",
    "decay-zone",
    "decay.inside-delay-seconds",
    "decay.outside-delay-seconds",
    "decay.pinned",
    "effects.shadows.node",
    "field.close-restore-nodes",
    "focus-ring",
    "node",
    "physics",
    "placement",
    "stacking",
    "tile",
    "trail",
    "zoom.filter",
    "zoom.max",
    "zoom.sharpen",
    "zoom.smooth",
];

/// Whether `path` is a section or setting Halley no longer has.
pub(crate) fn is_retired(path: &str) -> bool {
    RETIRED.contains(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Each setting with the spellings Halley accepted before the table
    /// existed. The table must keep every one of them.
    const ACCEPTED_BEFORE: &[&[&str]] = &[
        &["wallpaper.mode", "background.mode", "gesso.mode"],
        &["wallpaper.fit", "background.fit", "gesso.fit"],
        &[
            "wallpaper.intensity",
            "background.intensity",
            "gesso.intensity",
        ],
        &["wallpaper.path", "background.path", "gesso.path"],
        &["wallpaper.shader", "background.shader", "gesso.shader"],
        &[
            "wallpaper.animated",
            "background.animated",
            "gesso.animated",
        ],
        &[
            "wallpaper.colour",
            "wallpaper.color",
            "background.colour",
            "background.color",
            "gesso.colour",
            "gesso.color",
        ],
        &[
            "wallpaper.accent-colour",
            "wallpaper.accent_colour",
            "wallpaper.accent-color",
            "wallpaper.accent_color",
            "background.accent-colour",
            "background.accent_colour",
            "background.accent-color",
            "background.accent_color",
            "gesso.accent-colour",
            "gesso.accent_colour",
            "gesso.accent-color",
            "gesso.accent_color",
        ],
        &[
            "decorations.border.colour-focused",
            "decorations.border.color-focused",
        ],
        &[
            "decorations.border.colour-unfocused",
            "decorations.border.color-unfocused",
        ],
        &[
            "decorations.titlebars.colour-focused",
            "decorations.titlebars.color-focused",
        ],
        &[
            "decorations.titlebars.colour-unfocused",
            "decorations.titlebars.color-unfocused",
        ],
        &[
            "decorations.titlebars.foreground-colour-focused",
            "decorations.titlebars.foreground-color-focused",
        ],
        &[
            "decorations.titlebars.foreground-colour-unfocused",
            "decorations.titlebars.foreground-color-unfocused",
        ],
        &[
            "decorations.titlebars.button-hover-colour",
            "decorations.titlebars.button-hover-color",
        ],
        &[
            "decorations.titlebars.button-pressed-colour",
            "decorations.titlebars.button-pressed-color",
        ],
        &[
            "decorations.titlebars.button-hover-colour-focused",
            "decorations.titlebars.button-hover-color-focused",
        ],
        &[
            "decorations.titlebars.button-hover-colour-unfocused",
            "decorations.titlebars.button-hover-color-unfocused",
        ],
        &[
            "decorations.titlebars.button-pressed-colour-focused",
            "decorations.titlebars.button-pressed-color-focused",
        ],
        &[
            "decorations.titlebars.button-pressed-colour-unfocused",
            "decorations.titlebars.button-pressed-color-unfocused",
        ],
        &[
            "decorations.screencast-indicator.colour",
            "decorations.screencast-indicator.color",
        ],
        &[
            "field.pins.corner",
            "field.pins.badge-corner",
            "field.pins.badge_corner",
        ],
        &[
            "field.pins.colour",
            "field.pins.color",
            "field.pins.pin-colour",
            "field.pins.pin_color",
            "field.pins.pin-color",
        ],
        &[
            "field.pins.background-colour",
            "field.pins.background_colour",
            "field.pins.background-color",
            "field.pins.background_color",
            "field.pins.bg-colour",
            "field.pins.bg_colour",
            "field.pins.bg-color",
            "field.pins.bg_color",
        ],
        &[
            "overlays.background-colour",
            "overlays.background-color",
            "overlay.background-colour",
            "overlay.background-color",
        ],
        &[
            "overlays.text-colour",
            "overlays.text-color",
            "overlay.text-colour",
            "overlay.text-color",
        ],
        &[
            "overlays.error-colour",
            "overlays.error-color",
            "overlay.error-colour",
            "overlay.error-color",
        ],
        &[
            "overlays.border-colour",
            "overlays.border-color",
            "overlay.border-colour",
            "overlay.border-color",
        ],
        &["overlays.radius", "overlay.radius"],
        &[
            "overlays.notifications.position",
            "overlay.notifications.position",
        ],
        &["overlays.zoom-indicator.position"],
        &["overlays.zoom-indicator.hold-duration-ms"],
        &["overlays.zoom-indicator.fade-duration-ms"],
        &[
            "overlays.zoom-indicator.text-colour",
            "overlays.zoom-indicator.text-color",
        ],
        &[
            "overlays.zoom-indicator.background-colour",
            "overlays.zoom-indicator.background-color",
        ],
        &[
            "overlays.zoom-indicator.border-colour",
            "overlays.zoom-indicator.border-color",
        ],
        &[
            "overlays.notifications.success-duration-ms",
            "overlay.notifications.success-duration-ms",
        ],
        &[
            "overlays.notifications.error-duration-ms",
            "overlay.notifications.error-duration-ms",
        ],
        &["overlays.borders", "overlay.borders"],
        &["overlays.border-size", "overlay.border-size"],
        &[
            "overlays.notifications.offset-x",
            "overlay.notifications.offset-x",
        ],
        &[
            "overlays.notifications.offset-y",
            "overlay.notifications.offset-y",
        ],
        &["overlays.zoom-indicator.enabled"],
        &["overlays.zoom-indicator.background"],
        &["overlays.zoom-indicator.text-size"],
        &["overlays.zoom-indicator.opacity"],
        &["overlays.zoom-indicator.borders"],
        &["overlays.zoom-indicator.radius"],
    ];

    /// No spelling is lost. The only new ones are old section names applied
    /// to keys added after the rename, so `overlay.` now reaches every
    /// `overlays.` key instead of only the older ones.
    #[test]
    fn the_table_keeps_every_spelling_accepted_before() {
        for accepted in ACCEPTED_BEFORE {
            // rune-cfg matches `_` and `-` alike, so compare them that way.
            let expected = accepted
                .iter()
                .map(|key| key.replace('_', "-"))
                .collect::<BTreeSet<_>>();
            let derived = spellings(accepted[0]).into_iter().collect::<BTreeSet<_>>();
            let lost = expected.difference(&derived).collect::<Vec<_>>();
            assert!(lost.is_empty(), "{} lost {lost:?}", accepted[0]);
            for added in derived.difference(&expected) {
                assert!(
                    SECTION_RENAMES
                        .iter()
                        .any(|(old_prefix, _)| added.starts_with(old_prefix)),
                    "{} gained {added}, which is not under an old section",
                    accepted[0]
                );
            }
        }
    }

    /// A config written only with old spellings still sets every value.
    #[test]
    fn old_spellings_still_configure_halley() {
        let config = rune_cfg::RuneConfig::from_str(
            r##"
keybinds:
  mod "super"
end
gesso:
  intensity 0.25
  color "#102030"
end
overlay:
  radius 7
end
field:
  pins:
    badge_corner "top-left"
    pin_color "#00ff00"
    bg_colour "#ff0000"
  end
end
"##,
        )
        .unwrap();
        let runtime = crate::parse_runtime_config(&config).unwrap();
        assert_eq!(runtime.background.intensity, 0.25);
        assert_eq!(
            runtime.background.color,
            crate::BackgroundColor {
                r: 0x10 as f32 / 255.0,
                g: 0x20 as f32 / 255.0,
                b: 0x30 as f32 / 255.0,
            }
        );
        assert_eq!(runtime.overlays.radius_px, 7);
        assert_eq!(runtime.field.pins.corner, crate::PinBadgeCorner::TopLeft);
        let fixed = |r: f32, g: f32, b: f32| crate::OverlayColorMode::Fixed { r, g, b, a: 1.0 };
        assert_eq!(runtime.field.pins.color, fixed(0.0, 1.0, 0.0));
        assert_eq!(runtime.field.pins.background_color, fixed(1.0, 0.0, 0.0));
    }

    /// Settings of removed features are ignored, whatever they hold.
    #[test]
    fn configs_with_retired_sections_keep_loading() {
        let config = rune_cfg::RuneConfig::from_str(
            r##"
keybinds:
  mod "super"
end
autostart:
  cluster:
    name "Work"
    members ["foot"]
    layout "tiling"
  end
end
clusters:
  default-layout "tiling"
  tiling:
    gaps-inner 13
  end
end
tile:
  max-stack 2
end
trail:
  history-length 32
  wrap true
end
stacking:
  max-visible 3
end
node:
  node-shape "square"
  border-color "#010203"
  click-collapsed-pan "always"
end
physics:
  enabled true
  damping 0.4
end
decay:
  enabled true
  pinned true
  outside-delay-seconds 45
  inside-delay-seconds 90
end
effects:
  shadows:
    node:
      enabled false
    end
  end
end
field:
  close-restore-nodes true
end
browse:
  forget-distance 0.5
  unmatched-opacity 0.5
end
animations:
  node:
    enabled false
  end
  arrange:
    enabled false
  end
  cluster:
    enabled false
  end
end
rules:
  window-rule:
    app-id "mpv"
    cluster-participation "float"
  end
end
"##,
        )
        .unwrap();
        let runtime = crate::parse_runtime_config(&config).unwrap();
        assert_eq!(runtime.window_rules.len(), 1);
        assert_eq!(runtime.animations, crate::Animations::default());
        assert_eq!(runtime.field, crate::Field::default());
        assert_eq!(runtime.browse, crate::Browse::default());
        assert_eq!(runtime.effects, crate::Effects::default());
    }

    #[test]
    fn the_current_key_is_always_tried_first() {
        for accepted in ACCEPTED_BEFORE {
            assert_eq!(spellings(accepted[0])[0], accepted[0]);
        }
    }

    #[test]
    fn every_old_key_points_at_a_current_key_that_is_not_itself_old() {
        for (old, current) in KEY_RENAMES {
            assert_ne!(old, current);
            assert!(
                KEY_RENAMES.iter().all(|(other, _)| other != current),
                "{current} is itself renamed"
            );
            assert!(
                SECTION_RENAMES
                    .iter()
                    .all(|(old_prefix, _)| !current.starts_with(old_prefix)),
                "{current} uses an old section"
            );
        }
    }
}
