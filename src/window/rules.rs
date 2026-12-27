use std::collections::{HashMap, HashSet};

use halley_config::{WindowRule, WindowSpawnPlacement, WindowTraits};
use smithay::desktop::Window;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::wayland::compositor::with_states;
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::shell::xdg::XdgToplevelSurfaceData;

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedWindowRule {
    pub open_on_output: Option<String>,
    pub open_on_workspace: Option<halley_config::WorkspaceTarget>,
    pub open_focused: Option<bool>,
    pub open_position: Option<(i32, i32)>,
    pub open_fullscreen: bool,
    pub open_maximized: bool,
    pub initial_size: (Option<u32>, Option<u32>),
    pub opacity: f32,
    pub shadow: Option<bool>,
    pub border: Option<bool>,
    pub corner_radius: Option<i32>,
    pub blur: Option<bool>,
    pub block_screencast: bool,
    pub block_screenshot: bool,
    pub game: Option<bool>,
    pub tile: Option<bool>,
    pub spawn_placement: WindowSpawnPlacement,
    pub matched: bool,
}

impl Default for ResolvedWindowRule {
    fn default() -> Self {
        Self {
            open_on_output: None,
            open_on_workspace: None,
            open_focused: None,
            open_position: None,
            open_fullscreen: false,
            open_maximized: false,
            initial_size: (None, None),
            opacity: 1.0,
            shadow: None,
            border: None,
            corner_radius: None,
            blur: None,
            block_screencast: false,
            block_screenshot: false,
            game: None,
            tile: None,
            spawn_placement: WindowSpawnPlacement::Default,
            matched: false,
        }
    }
}

impl ResolvedWindowRule {
    /// The width and height the user wants a window to open with.
    pub fn opening_size(&self) -> (Option<i32>, Option<i32>) {
        let length = |wanted: Option<u32>, least: i32| {
            wanted.map(|wanted| i32::try_from(wanted).unwrap_or(i32::MAX).max(least))
        };
        (
            length(self.initial_size.0, 96),
            length(self.initial_size.1, 72),
        )
    }

    pub fn blocks_capture(&self, screenshot: bool) -> bool {
        if screenshot {
            self.block_screenshot
        } else {
            self.block_screencast
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowIdentity {
    pub app_id: Option<String>,
    pub title: Option<String>,
    pub is_transient: bool,
    pub is_fixed_size: bool,
}

#[derive(Debug)]
pub struct WindowRulesState {
    rules: Vec<WindowRule>,
    start_time: std::time::Instant,
    focused: Option<WlSurface>,
    casts: HashSet<WlSurface>,
    applied: HashMap<WlSurface, ResolvedWindowRule>,
    pub(crate) games: super::games::GameApplications,
}

impl Default for WindowRulesState {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl WindowRulesState {
    pub fn new(rules: Vec<WindowRule>) -> Self {
        Self {
            rules,
            start_time: std::time::Instant::now(),
            focused: None,
            casts: HashSet::new(),
            applied: HashMap::new(),
            games: super::games::GameApplications::load(),
        }
    }

    pub fn has_capture_blocks(&self, screenshot: bool) -> bool {
        if screenshot {
            return self
                .rules
                .iter()
                .any(|rule| rule.block_screenshot == Some(true));
        }
        self.has_screencast_blocks()
    }

    pub fn has_screencast_blocks(&self) -> bool {
        self.rules
            .iter()
            .any(|rule| rule.block_screencast == Some(true))
    }

    pub fn reload(&mut self, rules: Vec<WindowRule>) {
        self.rules = rules;
        self.games = super::games::GameApplications::load();
    }

    pub fn resolve_identity(&self, identity: &WindowIdentity) -> ResolvedWindowRule {
        self.resolve_with_context(identity, false, false)
    }

    fn resolve_with_context(
        &self,
        identity: &WindowIdentity,
        is_focused: bool,
        is_cast: bool,
    ) -> ResolvedWindowRule {
        let mut resolved = ResolvedWindowRule::default();
        let traits = WindowTraits {
            is_transient: identity.is_transient,
            is_fixed_size: identity.is_fixed_size,
            at_startup: self.start_time.elapsed() < std::time::Duration::from_secs(60),
            is_focused,
            is_screencast_target: is_cast,
        };
        for rule in &self.rules {
            if !rule.matches_with_context(
                identity.app_id.as_deref(),
                identity.title.as_deref(),
                traits,
            ) {
                continue;
            }
            resolved.matched = true;
            if let Some(v) = rule.open_fullscreen {
                resolved.open_fullscreen = v;
            }
            if let Some(v) = rule.open_maximized {
                resolved.open_maximized = v;
            }
            if let Some(v) = rule.open_position {
                resolved.open_position = Some(v);
            }
            if let Some(v) = rule.open_focused {
                resolved.open_focused = Some(v);
            }
            if let Some(v) = &rule.open_on_output {
                resolved.open_on_output = Some(v.clone());
            }
            if let Some(v) = &rule.open_on_workspace {
                resolved.open_on_workspace = Some(v.clone());
            }
            if rule.initial_size.0.is_some() {
                resolved.initial_size.0 = rule.initial_size.0;
            }
            if rule.initial_size.1.is_some() {
                resolved.initial_size.1 = rule.initial_size.1;
            }
            if let Some(v) = rule.border {
                resolved.border = Some(v);
            }
            if let Some(v) = rule.corner_radius {
                resolved.corner_radius = Some(v);
            }
            if let Some(v) = rule.shadow {
                resolved.shadow = Some(v);
            }
            if let Some(v) = rule.opacity {
                resolved.opacity = v.clamp(0.0, 1.0);
            }
            if let Some(v) = rule.blur {
                resolved.blur = Some(v);
            }
            if let Some(v) = rule.block_screenshot {
                resolved.block_screenshot = v;
            }
            if let Some(v) = rule.block_screencast {
                resolved.block_screencast = v;
            }
            if let Some(v) = rule.game {
                resolved.game = Some(v);
            }
            if let Some(v) = rule.tile {
                resolved.tile = Some(v);
            }
            if let Some(v) = rule.spawn_placement {
                resolved.spawn_placement = v;
            }
            if !rule.compose {
                break;
            }
        }
        resolved
    }

    pub fn set_focus(&mut self, surface: Option<WlSurface>) -> bool {
        if self.focused == surface {
            return false;
        }
        self.focused = surface;
        true
    }

    // Wayland object equality and hashing use stable object identity, not liveness.
    #[allow(clippy::mutable_key_type)]
    pub fn set_casts(&mut self, casts: HashSet<WlSurface>) -> bool {
        if self.casts == casts {
            return false;
        }
        self.casts = casts;
        true
    }

    pub fn track_window(&mut self, window: &Window) -> ResolvedWindowRule {
        let surface = window.wl_surface().map(|surface| surface.into_owned());
        let resolved = self.resolve_with_context(
            &identity(window),
            surface
                .as_ref()
                .is_some_and(|s| self.focused.as_ref() == Some(s)),
            surface.as_ref().is_some_and(|s| self.casts.contains(s)),
        );
        if let Some(surface) = window.wl_surface().map(|surface| surface.into_owned()) {
            self.applied.insert(surface, resolved.clone());
        }
        resolved
    }

    pub fn applied(&self, surface: &WlSurface) -> ResolvedWindowRule {
        self.applied.get(surface).cloned().unwrap_or_default()
    }

    pub fn opacity(&self, surface: &WlSurface) -> f32 {
        self.applied(surface).opacity
    }

    pub fn blur(&self, surface: &WlSurface) -> Option<bool> {
        self.applied(surface).blur
    }

    pub fn forget(&mut self, surface: &WlSurface) {
        self.applied.remove(surface);
    }
}

pub fn identity(window: &Window) -> WindowIdentity {
    let is_fixed_size = super::has_fixed_size(window);
    if let Some(toplevel) = window.toplevel() {
        let is_transient = toplevel.parent().is_some();
        return with_states(toplevel.wl_surface(), |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .and_then(|data| data.lock().ok())
                .map(|data| WindowIdentity {
                    app_id: nonempty(data.app_id.clone()),
                    title: nonempty(data.title.clone()),
                    is_transient,
                    is_fixed_size,
                })
                .unwrap_or_default()
        });
    }
    if let Some((title, class)) = crate::xwayland::metadata(window) {
        return WindowIdentity {
            app_id: nonempty(Some(class)),
            title: nonempty(Some(title)),
            is_transient: crate::xwayland::is_transient(window),
            is_fixed_size,
        };
    }
    WindowIdentity::default()
}

fn nonempty(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use halley_config::WindowRulePattern;

    #[test]
    fn first_matching_rule_wins_and_defaults_are_inert() {
        let state = WindowRulesState::new(vec![
            WindowRule {
                open_on_output: None,
                open_on_workspace: None,
                open_focused: None,
                open_position: None,
                open_fullscreen: None,
                open_maximized: None,
                tile: None,
                compose: false,
                match_all: false,
                matches_any: vec![],
                excludes: vec![],
                app_ids: vec![WindowRulePattern::Exact("app".to_string())],
                titles: Vec::new(),
                initial_size: (Some(800), Some(600)),
                shadow: None,
                border: None,
                corner_radius: None,
                opacity: Some(0.7),
                blur: Some(true),
                block_screenshot: None,
                block_screencast: Some(true),
                game: Some(true),
                spawn_placement: Some(WindowSpawnPlacement::Center),
            },
            WindowRule {
                open_on_output: None,
                open_on_workspace: None,
                open_focused: None,
                open_position: None,
                open_fullscreen: None,
                open_maximized: None,
                tile: None,
                compose: false,
                match_all: false,
                matches_any: vec![],
                excludes: vec![],
                app_ids: vec![WindowRulePattern::Exact("app".to_string())],
                titles: Vec::new(),
                initial_size: (None, None),
                shadow: None,
                border: None,
                corner_radius: None,
                opacity: Some(0.2),
                blur: Some(false),
                block_screenshot: None,
                block_screencast: Some(false),
                game: Some(false),
                spawn_placement: Some(WindowSpawnPlacement::Cursor),
            },
        ]);
        let resolved = state.resolve_identity(&WindowIdentity {
            app_id: Some("app".to_string()),
            title: None,
            ..Default::default()
        });
        assert_eq!(resolved.opacity, 0.7);
        assert!(resolved.block_screencast);
        assert_eq!(resolved.game, Some(true));
        assert_eq!(resolved.initial_size, (Some(800), Some(600)));
        assert_eq!(
            state.resolve_identity(&WindowIdentity::default()),
            ResolvedWindowRule::default()
        );
    }
    #[test]
    fn composed_rules_override_only_explicit_properties_and_exclude() {
        let config = rune_cfg::RuneConfig::from_str(
            r#"
rules:
  window-rule-mode "compose"
  window-rule:
    match-all true
    opacity 0.9
    blur true
    shadow true
    border true
    corner-radius 12
    block-screencast true
    block-screenshot true
  end
  window-rule:
    match:
      app-id "foot"
      title "Monitoring"
    end
    match:
      app-id "other"
    end
    exclude:
      title "Secret"
    end
    blur false
    shadow false
    border false
    corner-radius 0
    block-screencast false
    block-screenshot false
    open-maximized true
  end
end
"#,
        )
        .unwrap();
        let state = WindowRulesState::new(halley_config::parse_window_rules(&config).unwrap());
        let monitoring = state.resolve_identity(&WindowIdentity {
            app_id: Some("foot".into()),
            title: Some("Monitoring".into()),
            ..Default::default()
        });
        assert_eq!(monitoring.opacity, 0.9);
        assert_eq!(monitoring.blur, Some(false));
        assert_eq!(monitoring.shadow, Some(false));
        assert_eq!(monitoring.border, Some(false));
        assert_eq!(monitoring.corner_radius, Some(0));
        assert!(monitoring.open_maximized);
        assert!(!monitoring.block_screencast);
        assert!(!monitoring.block_screenshot);
        assert!(!monitoring.blocks_capture(true));
        let secret = state.resolve_identity(&WindowIdentity {
            app_id: Some("other".into()),
            title: Some("Secret".into()),
            ..Default::default()
        });
        assert_eq!(secret.blur, Some(true));
        assert_eq!(secret.shadow, Some(true));
        assert_eq!(secret.border, Some(true));
        assert_eq!(secret.corner_radius, Some(12));
        assert!(secret.block_screencast);
        assert!(secret.block_screenshot);
        assert!(secret.blocks_capture(true));
    }
    #[test]
    fn transient_matcher_distinguishes_dialogs_from_main_windows() {
        let config = rune_cfg::RuneConfig::from_str(
            r#"
rules:
  window-rule:
    match:
      app-id "app"
      is-transient true
    end
    opacity 0.5
  end
end
"#,
        )
        .unwrap();
        let state = WindowRulesState::new(halley_config::parse_window_rules(&config).unwrap());
        let mut identity = WindowIdentity {
            app_id: Some("app".into()),
            title: None,
            ..Default::default()
        };
        assert_eq!(state.resolve_identity(&identity).opacity, 1.0);
        identity.is_transient = true;
        assert_eq!(state.resolve_identity(&identity).opacity, 0.5);
    }
    #[test]
    fn fixed_size_matcher_tells_windows_with_the_same_names_apart() {
        let config = rune_cfg::RuneConfig::from_str(
            r#"
rules:
  window-rule:
    match:
      app-id "app"
      is-fixed-size true
    end
    border false
  end
end
"#,
        )
        .unwrap();
        let state = WindowRulesState::new(halley_config::parse_window_rules(&config).unwrap());
        let mut identity = WindowIdentity {
            app_id: Some("app".into()),
            ..Default::default()
        };
        assert_eq!(state.resolve_identity(&identity).border, None);
        identity.is_fixed_size = true;
        assert_eq!(state.resolve_identity(&identity).border, Some(false));
    }
    #[test]
    fn startup_match_uses_session_age_and_reload_does_not_reset_it() {
        let config = rune_cfg::RuneConfig::from_str(
            r#"
rules:
  window-rule:
    match:
      app-id "app"
      at-startup true
    end
    width 1000
  end
end
"#,
        )
        .unwrap();
        let rules = halley_config::parse_window_rules(&config).unwrap();
        let mut state = WindowRulesState::new(rules.clone());
        let identity = WindowIdentity {
            app_id: Some("app".into()),
            ..Default::default()
        };
        assert_eq!(state.resolve_identity(&identity).initial_size.0, Some(1000));
        state.start_time = std::time::Instant::now() - std::time::Duration::from_secs(61);
        state.reload(rules);
        assert_eq!(state.resolve_identity(&identity).initial_size.0, None);
    }
    #[test]
    fn screenshot_and_screencast_rules_are_independent() {
        let config = rune_cfg::RuneConfig::from_str(
            r#"
rules:
  window-rule-mode "compose"
  window-rule:
    app-id "private"
    block-screenshot true
    block-screencast false
  end
end
"#,
        )
        .unwrap();
        let state = WindowRulesState::new(halley_config::parse_window_rules(&config).unwrap());
        let protected = state.resolve_identity(&WindowIdentity {
            app_id: Some("private".into()),
            ..Default::default()
        });
        assert!(protected.blocks_capture(true));
        assert!(!protected.blocks_capture(false));
        assert!(state.has_capture_blocks(true));
        assert!(!state.has_capture_blocks(false));
        let other = state.resolve_identity(&WindowIdentity {
            app_id: Some("other".into()),
            ..Default::default()
        });
        assert!(!other.blocks_capture(true));
    }
    #[test]
    fn dynamic_conditions_resolve_on_focus_and_window_cast() {
        let config = rune_cfg::RuneConfig::from_str(
            r#"
rules:
  window-rule-mode "compose"
  window-rule:
    match-all true
    opacity 0.8
  end
  window-rule:
    match:
      is-focused true
    end
    opacity 1.0
  end
  window-rule:
    match:
      is-screencast-target true
    end
    shadow false
  end
end
"#,
        )
        .unwrap();
        let state = WindowRulesState::new(halley_config::parse_window_rules(&config).unwrap());
        let identity = WindowIdentity::default();
        assert_eq!(
            state.resolve_with_context(&identity, false, false).opacity,
            0.8
        );
        assert_eq!(
            state.resolve_with_context(&identity, true, false).opacity,
            1.0
        );
        assert_eq!(
            state.resolve_with_context(&identity, false, true).shadow,
            Some(false)
        );
        assert_eq!(
            state.resolve_with_context(&identity, false, false).shadow,
            None
        );
    }
}
