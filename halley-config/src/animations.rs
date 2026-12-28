use crate::motion::{
    AnimationCurve, AnimationMotion, EasingMotion, MotionStyle, SpringMotion, check_own_curves,
};
use crate::reader::Reader;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowOpenAnimationType {
    #[default]
    Rise,
    CenterOut,
    Fade,
    Unfold,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindowOpenAnimation {
    pub enabled: bool,
    pub animation_type: WindowOpenAnimationType,
    /// The size `rise` starts at, as a share of the window's.
    pub scale: f64,
    /// How far below its place `rise` starts, in screen pixels.
    pub distance: u32,
    pub motion: AnimationMotion,
    /// Optional fragment-shader path. Relative paths resolve from the
    /// directory that contains `halley.rune`. Empty or omitted means the
    /// configured `type` draws the pixels.
    pub custom_shader: Option<String>,
}

impl Default for WindowOpenAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            animation_type: WindowOpenAnimationType::default(),
            scale: 0.96,
            distance: 14,
            motion: AnimationMotion::easing(240, AnimationCurve::SETTLE),
            custom_shader: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowCloseAnimationType {
    #[default]
    Sink,
    Shrink,
    Fade,
    Fold,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindowCloseAnimation {
    pub enabled: bool,
    pub animation_type: WindowCloseAnimationType,
    /// The size `sink` ends at, as a share of the window's.
    pub scale: f64,
    /// How far `sink` goes down, in screen pixels.
    pub distance: u32,
    pub motion: AnimationMotion,
    /// Optional fragment-shader path. Relative paths resolve from the
    /// directory that contains `halley.rune`. Empty or omitted means the
    /// configured `type` draws the pixels.
    pub custom_shader: Option<String>,
}

impl Default for WindowCloseAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            animation_type: WindowCloseAnimationType::default(),
            scale: 0.96,
            distance: 14,
            motion: AnimationMotion::easing(140, AnimationCurve::EaseOutCubic),
            custom_shader: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FullscreenAnimation {
    pub enabled: bool,
    pub motion: AnimationMotion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmoothResizeAnimation {
    pub enabled: bool,
    pub duration_ms: u32,
}

impl Default for SmoothResizeAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            duration_ms: 90,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaximizeAnimation {
    pub enabled: bool,
    pub motion: AnimationMotion,
}

impl Default for MaximizeAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            motion: AnimationMotion::Spring(SpringMotion::default()),
        }
    }
}

/// Ordinary programmatic Field movement; pointer dragging stays direct.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowMoveAnimation {
    pub enabled: bool,
    pub motion: AnimationMotion,
}

/// A window getting a new size from the keyboard. Pointer resizing has
/// [`SmoothResizeAnimation`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowResizeAnimation {
    pub enabled: bool,
    pub motion: AnimationMotion,
}

impl Default for WindowResizeAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            motion: AnimationMotion::Easing(EasingMotion {
                duration_ms: 200,
                curve: AnimationCurve::EaseOutCubic,
            }),
        }
    }
}

impl Default for WindowMoveAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            motion: AnimationMotion::Easing(EasingMotion {
                duration_ms: 250,
                curve: AnimationCurve::EaseOutCubic,
            }),
        }
    }
}

/// The slide between two workspaces on one monitor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkspaceAnimation {
    pub enabled: bool,
    pub motion: AnimationMotion,
}

impl Default for WorkspaceAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            motion: AnimationMotion::Easing(EasingMotion {
                duration_ms: 220,
                curve: AnimationCurve::EaseOutCubic,
            }),
        }
    }
}

/// Halley's own cards and dialogs appearing and going away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayAnimation {
    pub enabled: bool,
    pub motion: AnimationMotion,
}

impl Default for OverlayAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            motion: AnimationMotion::easing(180, AnimationCurve::EaseInOutCubic),
        }
    }
}

/// Pinned windows going away when they are hidden, and coming back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinsAnimation {
    pub enabled: bool,
    pub motion: AnimationMotion,
    /// How far they slide towards the nearest edge while they fade.
    pub distance: i32,
}

impl Default for PinsAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            motion: AnimationMotion::easing(180, AnimationCurve::EaseOutCubic),
            distance: 60,
        }
    }
}

/// Launchers and other panels that take the keyboard, opening and closing. Bars
/// stay still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelAnimation {
    pub enabled: bool,
    /// The size they start and end at, as a share of their own.
    pub scale: f64,
    pub open: AnimationMotion,
    pub close: AnimationMotion,
}

impl Default for PanelAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            scale: 0.97,
            open: AnimationMotion::easing(140, AnimationCurve::EaseOutCubic),
            close: AnimationMotion::easing(110, AnimationCurve::EaseOutCubic),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AltTabAnimation {
    pub enabled: bool,
    pub open: AnimationMotion,
    pub step: AnimationMotion,
    pub close: AnimationMotion,
}

impl Default for AltTabAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            open: AnimationMotion::easing(140, AnimationCurve::EaseOutCubic),
            step: AnimationMotion::easing(130, AnimationCurve::EaseInOutCubic),
            close: AnimationMotion::easing(120, AnimationCurve::EaseInOutCubic),
        }
    }
}

impl Default for FullscreenAnimation {
    fn default() -> Self {
        Self {
            enabled: true,
            motion: AnimationMotion::Spring(SpringMotion::default()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Animations {
    pub enabled: bool,
    pub window_open: WindowOpenAnimation,
    pub window_close: WindowCloseAnimation,
    pub window_move: WindowMoveAnimation,
    pub window_resize: WindowResizeAnimation,
    pub fullscreen: FullscreenAnimation,
    pub maximize: MaximizeAnimation,
    pub smooth_resize: SmoothResizeAnimation,
    pub workspace: WorkspaceAnimation,
    pub overlay: OverlayAnimation,
    pub pins: PinsAnimation,
    pub panel: PanelAnimation,
    pub alt_tab: AltTabAnimation,
}

impl Default for Animations {
    fn default() -> Self {
        Self {
            enabled: true,
            window_open: WindowOpenAnimation::default(),
            window_close: WindowCloseAnimation::default(),
            window_move: WindowMoveAnimation::default(),
            window_resize: WindowResizeAnimation::default(),
            fullscreen: FullscreenAnimation::default(),
            maximize: MaximizeAnimation::default(),
            smooth_resize: SmoothResizeAnimation::default(),
            workspace: WorkspaceAnimation::default(),
            overlay: OverlayAnimation::default(),
            pins: PinsAnimation::default(),
            panel: PanelAnimation::default(),
            alt_tab: AltTabAnimation::default(),
        }
    }
}

pub(crate) fn parse_animations(config: &Reader) -> Animations {
    let defaults = Animations::default();
    check_own_curves(config);
    let open_shader = optional_shader_path(config, "animations.window-open.custom-shader");
    let mut open_motion = defaults.window_open.motion;
    if open_shader.is_some() {
        // Shaders shape their own motion and expect time to pass evenly.
        open_motion = AnimationMotion::easing(300, AnimationCurve::Linear);
    }
    let alt_tab = MotionStyle::read(config, "animations.alt-tab");
    let panel = MotionStyle::read(config, "animations.panel");
    Animations {
        enabled: config.get("animations.enabled", defaults.enabled),
        window_open: WindowOpenAnimation {
            enabled: config.get(
                "animations.window-open.enabled",
                defaults.window_open.enabled,
            ),
            animation_type: config.choice(
                "animations.window-open.type",
                defaults.window_open.animation_type,
                &[
                    ("rise", WindowOpenAnimationType::Rise),
                    ("unfold", WindowOpenAnimationType::Unfold),
                    ("center-out", WindowOpenAnimationType::CenterOut),
                    ("fade", WindowOpenAnimationType::Fade),
                    // Up to 0.10 it flew in from the launcher.
                    ("launch", WindowOpenAnimationType::Rise),
                ],
            ),
            motion: AnimationMotion::parse(config, "animations.window-open", open_motion),
            scale: config.ranged(
                "animations.window-open.scale",
                defaults.window_open.scale,
                0.0..=1.0,
            ),
            distance: config.ranged(
                "animations.window-open.distance",
                defaults.window_open.distance,
                0..=2000,
            ),
            custom_shader: open_shader,
        },
        window_close: WindowCloseAnimation {
            enabled: config.get(
                "animations.window-close.enabled",
                defaults.window_close.enabled,
            ),
            animation_type: config.choice(
                "animations.window-close.type",
                defaults.window_close.animation_type,
                &[
                    ("sink", WindowCloseAnimationType::Sink),
                    ("fold", WindowCloseAnimationType::Fold),
                    ("shrink", WindowCloseAnimationType::Shrink),
                    ("fade", WindowCloseAnimationType::Fade),
                    ("retract", WindowCloseAnimationType::Sink),
                ],
            ),
            motion: AnimationMotion::parse(
                config,
                "animations.window-close",
                defaults.window_close.motion,
            ),
            scale: config.ranged(
                "animations.window-close.scale",
                defaults.window_close.scale,
                0.0..=1.0,
            ),
            distance: config.ranged(
                "animations.window-close.distance",
                defaults.window_close.distance,
                0..=2000,
            ),
            custom_shader: optional_shader_path(config, "animations.window-close.custom-shader"),
        },
        fullscreen: FullscreenAnimation {
            enabled: config.get("animations.fullscreen.enabled", defaults.fullscreen.enabled),
            motion: AnimationMotion::parse(
                config,
                "animations.fullscreen",
                defaults.fullscreen.motion,
            ),
        },
        maximize: MaximizeAnimation {
            enabled: config.get("animations.maximize.enabled", defaults.maximize.enabled),
            motion: AnimationMotion::parse(config, "animations.maximize", defaults.maximize.motion),
        },
        window_move: WindowMoveAnimation {
            enabled: config.get(
                "animations.window-move.enabled",
                defaults.window_move.enabled,
            ),
            motion: AnimationMotion::parse(
                config,
                "animations.window-move",
                defaults.window_move.motion,
            ),
        },
        window_resize: WindowResizeAnimation {
            enabled: config.get(
                "animations.window-resize.enabled",
                defaults.window_resize.enabled,
            ),
            motion: AnimationMotion::parse(
                config,
                "animations.window-resize",
                defaults.window_resize.motion,
            ),
        },
        smooth_resize: SmoothResizeAnimation {
            enabled: config.get(
                "animations.smooth-resize.enabled",
                defaults.smooth_resize.enabled,
            ),
            duration_ms: config.ranged(
                "animations.smooth-resize.duration-ms",
                defaults.smooth_resize.duration_ms,
                1..=2_000,
            ),
        },
        workspace: WorkspaceAnimation {
            enabled: config.get("animations.workspace.enabled", defaults.workspace.enabled),
            motion: AnimationMotion::parse(
                config,
                "animations.workspace",
                defaults.workspace.motion,
            ),
        },
        overlay: OverlayAnimation {
            enabled: config.get("animations.overlay.enabled", defaults.overlay.enabled),
            motion: MotionStyle::read(config, "animations.overlay").motion(
                config,
                "duration-ms",
                0..=2000,
                defaults.overlay.motion,
            ),
        },
        pins: PinsAnimation {
            enabled: config.get("animations.pins.enabled", defaults.pins.enabled),
            motion: AnimationMotion::parse(config, "animations.pins", defaults.pins.motion),
            distance: config.ranged("animations.pins.distance", defaults.pins.distance, 0..=2000),
        },
        panel: PanelAnimation {
            enabled: config.get("animations.panel.enabled", defaults.panel.enabled),
            scale: config.ranged("animations.panel.scale", defaults.panel.scale, 0.0..=1.0),
            open: panel.motion(config, "open-duration-ms", 0..=2000, defaults.panel.open),
            close: panel.motion(config, "close-duration-ms", 0..=2000, defaults.panel.close),
        },
        alt_tab: AltTabAnimation {
            enabled: config.get("animations.alt-tab.enabled", defaults.alt_tab.enabled),
            open: alt_tab.motion(config, "open-duration-ms", 0..=2000, defaults.alt_tab.open),
            step: alt_tab.motion(config, "step-duration-ms", 0..=2000, defaults.alt_tab.step),
            close: alt_tab.motion(
                config,
                "close-duration-ms",
                0..=2000,
                defaults.alt_tab.close,
            ),
        },
    }
}

fn optional_shader_path(config: &Reader, path: &str) -> Option<String> {
    config
        .optional::<String>(path)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn reader(config: &RuneConfig) -> Reader {
        Reader::new(config).unwrap()
    }

    #[test]
    fn the_retired_launch_and_retract_still_load() {
        let config = RuneConfig::from_str(
            "animations:\n  window-open:\n    type \"launch\"\n  end\n  window-close:\n    type \"retract\"\n  end\nend\n",
        )
        .unwrap();
        let animations = parse_animations(&reader(&config));
        assert_eq!(
            animations.window_open.animation_type,
            WindowOpenAnimationType::Rise
        );
        assert_eq!(
            animations.window_close.animation_type,
            WindowCloseAnimationType::Sink
        );
    }

    #[test]
    fn keyboard_resizing_has_its_own_motion() {
        let config = RuneConfig::from_str(
            "animations:\n  window-resize:\n    duration-ms 90\n    curve \"linear\"\n  end\nend\n",
        )
        .unwrap();
        let animations = parse_animations(&reader(&config));
        assert_eq!(
            animations.window_resize,
            WindowResizeAnimation {
                enabled: true,
                motion: AnimationMotion::Easing(EasingMotion {
                    duration_ms: 90,
                    curve: AnimationCurve::Linear,
                }),
            }
        );
        assert_eq!(animations.window_move, WindowMoveAnimation::default());
    }

    #[test]
    fn window_movement_supports_easing_spring_and_zero_duration() {
        for duration in [0, 900] {
            let config = RuneConfig::from_str(&format!("animations:\n  window-move:\n    enabled false\n    duration-ms {duration}\n    curve \"linear\"\n  end\nend\n")).unwrap();
            assert_eq!(
                parse_animations(&reader(&config)).window_move,
                WindowMoveAnimation {
                    enabled: false,
                    motion: AnimationMotion::Easing(EasingMotion {
                        duration_ms: duration,
                        curve: AnimationCurve::Linear
                    })
                }
            );
        }
        let config = RuneConfig::from_str("animations:\n  window-move:\n    motion \"spring\"\n    damping-ratio 0.8\n    stiffness 950.0\n  end\nend\n").unwrap();
        assert_eq!(
            parse_animations(&reader(&config)).window_move.motion,
            AnimationMotion::Spring(SpringMotion {
                damping_ratio: 0.8,
                stiffness: 950.0
            })
        );
    }

    #[test]
    fn workspace_slide_has_a_speed_and_an_off_switch() {
        let config = RuneConfig::from_str(
            "animations:\n  workspace:\n    enabled false\n    duration-ms 400\n  end\nend\n",
        )
        .unwrap();
        assert_eq!(
            parse_animations(&reader(&config)).workspace,
            WorkspaceAnimation {
                enabled: false,
                motion: AnimationMotion::Easing(EasingMotion {
                    duration_ms: 400,
                    curve: AnimationCurve::EaseOutCubic,
                }),
            }
        );
    }
}
