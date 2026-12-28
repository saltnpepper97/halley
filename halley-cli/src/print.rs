use std::collections::BTreeMap;
use std::fmt::Write;
use std::process::ExitCode;

use crate::api::{
    ModeInfo, OutputInfo, Snapshot, Subscription, WindowInfo, WindowProtocolFamily, WindowRole,
    WorkspaceInfo,
};
use serde::Serialize;

use crate::cmd::WindowOutput;

pub fn window_list(windows: Vec<WindowInfo>, output: WindowOutput) -> ExitCode {
    let WindowOutput::List { json } = output else {
        return invalid_output("window list");
    };
    if json {
        return print_json(&group_windows(&windows), "window list");
    }
    print!("{}", format_window_list(&windows));
    ExitCode::SUCCESS
}

pub fn window_info(window: WindowInfo, output: WindowOutput) -> ExitCode {
    let WindowOutput::Info { json } = output else {
        return invalid_output("window info");
    };
    if json {
        return print_json(&window, "window info");
    }
    print!("{}", format_window_info(&window));
    ExitCode::SUCCESS
}

pub fn workspaces(workspaces: Vec<WorkspaceInfo>, json: bool) -> ExitCode {
    if json {
        return print_json(&workspaces, "workspace list");
    }
    print!("{}", format_workspaces(&workspaces));
    ExitCode::SUCCESS
}

/// The state now and then every change, one JSON object a line.
pub fn events(mut subscription: Subscription) -> crate::api::Result<ExitCode> {
    #[derive(Serialize)]
    #[serde(tag = "event", rename_all = "kebab-case")]
    enum First {
        Snapshot(Snapshot),
    }
    let mut out = std::io::stdout().lock();
    if !print_line(&mut out, &First::Snapshot(subscription.initial)) {
        return Ok(ExitCode::SUCCESS);
    }
    loop {
        let event = subscription.events.next_event()?;
        if !print_line(&mut out, &event) {
            return Ok(ExitCode::SUCCESS);
        }
    }
}

/// Returns whether anyone still reads.
fn print_line(out: &mut impl std::io::Write, value: &impl Serialize) -> bool {
    serde_json::to_string(value).is_ok_and(|json| writeln!(out, "{json}").is_ok())
        && out.flush().is_ok()
}

pub fn outputs(outputs: Vec<OutputInfo>, json: bool) -> ExitCode {
    if json {
        return print_json(&outputs, "output list");
    }
    if outputs.is_empty() {
        println!("(no outputs)");
        return ExitCode::SUCCESS;
    }
    for (index, output) in outputs.iter().enumerate() {
        match format_output(output) {
            Ok(formatted) => {
                if index > 0 {
                    println!();
                }
                print!("{formatted}");
            }
            Err(error) => {
                eprintln!("halleyctl: invalid output response: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

pub fn version() -> ExitCode {
    println!("halleyctl {}", env!("CARGO_PKG_VERSION"));
    ExitCode::SUCCESS
}

#[derive(Serialize)]
struct WindowGroup<'a> {
    output: &'a str,
    windows: Vec<&'a WindowInfo>,
}

fn group_windows(windows: &[WindowInfo]) -> Vec<WindowGroup<'_>> {
    let mut groups: BTreeMap<&str, Vec<&WindowInfo>> = BTreeMap::new();
    for window in windows {
        groups
            .entry(window.output.as_deref().unwrap_or("(unknown)"))
            .or_default()
            .push(window);
    }
    groups
        .into_iter()
        .map(|(output, windows)| WindowGroup { output, windows })
        .collect()
}

fn print_json(value: &impl Serialize, label: &str) -> ExitCode {
    match serde_json::to_string_pretty(value) {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("halleyctl: failed to encode {label}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn invalid_output(label: &str) -> ExitCode {
    eprintln!("halleyctl: internal output mismatch for {label}");
    ExitCode::FAILURE
}

fn format_window_list(windows: &[WindowInfo]) -> String {
    if windows.is_empty() {
        return "No windows.\n".to_string();
    }
    let mut formatted = String::new();
    for group in group_windows(windows) {
        writeln!(formatted, "{}", group.output).unwrap();
        writeln!(formatted, "  windows: {}", group.windows.len()).unwrap();
        writeln!(formatted, "  entries:").unwrap();
        for window in group.windows {
            let marker = if window.focused {
                "*"
            } else if window.latest {
                "+"
            } else {
                "-"
            };
            writeln!(formatted, "    {marker} {}  {}", window.id, window.title).unwrap();
            format_window_fields(&mut formatted, window, 6);
        }
    }
    formatted
}

fn format_workspaces(workspaces: &[WorkspaceInfo]) -> String {
    let mut formatted = String::new();
    let mut output = None;
    for workspace in workspaces {
        if output != Some(&workspace.output) {
            output = Some(&workspace.output);
            writeln!(formatted, "{}", workspace.output).unwrap();
        }
        let marker = if workspace.showing {
            "*"
        } else if workspace.urgent {
            "!"
        } else {
            "-"
        };
        let windows = match workspace.windows {
            1 => "1 window".to_string(),
            count => format!("{count} windows"),
        };
        let name = workspace
            .name
            .as_ref()
            .map(|name| format!(" {name}"))
            .unwrap_or_default();
        writeln!(
            formatted,
            "  {marker} {}{name}  {windows}",
            workspace.number
        )
        .unwrap();
    }
    formatted
}

fn format_window_info(window: &WindowInfo) -> String {
    let mut formatted = String::new();
    writeln!(formatted, "{}  {}", window.id, window.title).unwrap();
    format_window_fields(&mut formatted, window, 2);
    formatted
}

fn format_window_fields(formatted: &mut String, window: &WindowInfo, indent: usize) {
    let pad = " ".repeat(indent);
    if let Some(output) = &window.output {
        writeln!(formatted, "{pad}output: {output}").unwrap();
    }
    writeln!(formatted, "{pad}workspace: {}", window.workspace).unwrap();
    if let Some(app_id) = &window.app_id {
        writeln!(formatted, "{pad}app: {app_id}").unwrap();
    }
    writeln!(formatted, "{pad}role: {}", window_role(window.role)).unwrap();
    writeln!(
        formatted,
        "{pad}protocol: {}",
        window_protocol(window.protocol_family)
    )
    .unwrap();
    writeln!(formatted, "{pad}modal: {}", window.modal).unwrap();
    format_relation(formatted, "parent-window", window.parent, indent);
    format_relation(formatted, "transient-for", window.transient_for, indent);
    if window.tiled {
        writeln!(formatted, "{pad}tiled: true").unwrap();
    }
    if window.child_popup_count > 0 {
        writeln!(formatted, "{pad}child-popups: {}", window.child_popup_count).unwrap();
    }
    writeln!(formatted, "{pad}focused: {}", window.focused).unwrap();
    writeln!(formatted, "{pad}latest: {}", window.latest).unwrap();
    writeln!(formatted, "{pad}pos: {:.0}, {:.0}", window.x, window.y).unwrap();
    writeln!(
        formatted,
        "{pad}size: {:.0} x {:.0}",
        window.width, window.height
    )
    .unwrap();
    if let Some(rect) = window.screen {
        let crate::api::ScreenRect {
            x,
            y,
            width,
            height,
        } = rect;
        writeln!(formatted, "{pad}on screen: {x}, {y}  {width} x {height}").unwrap();
    }
}

fn format_relation(
    formatted: &mut String,
    label: &str,
    relation: Option<crate::api::WindowId>,
    indent: usize,
) {
    let pad = " ".repeat(indent);
    match relation {
        Some(id) => writeln!(formatted, "{pad}{label}: {id}").unwrap(),
        None => writeln!(formatted, "{pad}{label}: (none)").unwrap(),
    }
}

fn window_role(role: WindowRole) -> &'static str {
    match role {
        WindowRole::NormalToplevel => "normal",
        WindowRole::Dialog => "dialog",
        WindowRole::Popup => "popup",
        WindowRole::Unknown => "unknown",
    }
}

fn window_protocol(protocol: WindowProtocolFamily) -> &'static str {
    match protocol {
        WindowProtocolFamily::XdgToplevel => "xdg-toplevel",
        WindowProtocolFamily::XdgPopup => "xdg-popup",
        WindowProtocolFamily::Xwayland => "xwayland",
        WindowProtocolFamily::Unknown => "unknown",
    }
}

fn format_output(output: &OutputInfo) -> Result<String, String> {
    let mut formatted = String::new();
    let focused = if output.focused { " (focused)" } else { "" };
    writeln!(formatted, "{}{focused}", output.name).unwrap();
    if let Some(current_index) = output.current_mode {
        let current = output.modes.get(current_index).ok_or_else(|| {
            format!(
                "{} refers to missing current mode index {current_index}",
                output.name
            )
        })?;
        writeln!(
            formatted,
            "  Current mode: {}x{} @ {:.3} Hz{}",
            current.width,
            current.height,
            refresh_hz(current),
            mode_qualifier(current.preferred, false),
        )
        .unwrap();
        writeln!(
            formatted,
            "  Position: {}, {}",
            output.offset_x, output.offset_y
        )
        .unwrap();
        writeln!(
            formatted,
            "  Scale: {} ({}%)",
            output.scale,
            output.scale * 100.0
        )
        .unwrap();
        let vrr_state = if !output.vrr_supported {
            "unsupported"
        } else if output.vrr_active {
            "active"
        } else {
            "inactive"
        };
        writeln!(formatted, "  VRR: {} ({vrr_state})", output.vrr).unwrap();
    } else {
        writeln!(formatted, "  Disabled").unwrap();
    }
    if output.modes.is_empty() {
        writeln!(formatted, "  Available modes: (none)").unwrap();
        return Ok(formatted);
    }
    writeln!(formatted, "  Available modes:").unwrap();
    for (index, mode) in output.modes.iter().enumerate() {
        writeln!(
            formatted,
            "    {}x{}@{:.3}{}",
            mode.width,
            mode.height,
            refresh_hz(mode),
            mode_qualifier(mode.preferred, Some(index) == output.current_mode),
        )
        .unwrap();
    }
    Ok(formatted)
}

fn refresh_hz(mode: &ModeInfo) -> f64 {
    mode.refresh_millihz as f64 / 1000.0
}

fn mode_qualifier(preferred: bool, current: bool) -> &'static str {
    match (current, preferred) {
        (true, true) => " (current, preferred)",
        (true, false) => " (current)",
        (false, true) => " (preferred)",
        (false, false) => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{WindowId, WindowKind};

    fn sample_window(id: u64, focused: bool, latest: bool) -> WindowInfo {
        WindowInfo {
            id: WindowId::new(id),
            title: "Firefox".into(),
            app_id: Some("firefox".into()),
            output: Some("DP-1".into()),
            workspace: 1,
            kind: WindowKind::Surface,
            visible: true,
            focused,
            latest,
            last_focus: None,
            pinned: false,
            role: WindowRole::NormalToplevel,
            protocol_family: WindowProtocolFamily::XdgToplevel,
            modal: false,
            parent: None,
            transient_for: Some(WindowId::new(4)),
            child_popup_count: 1,
            tiled: false,
            x: 12.0,
            y: 34.0,
            width: 1280.0,
            height: 720.0,
            screen: None,
        }
    }

    #[test]
    fn workspaces_are_listed_under_their_monitor() {
        let workspace = |output: &str, number, showing, windows, urgent| WorkspaceInfo {
            output: output.into(),
            number,
            name: (number == 2).then(|| "web".to_string()),
            showing,
            windows,
            urgent,
        };
        assert_eq!(
            format_workspaces(&[
                workspace("DP-1", 1, true, 2, false),
                workspace("DP-1", 2, false, 1, true),
                workspace("DP-2", 1, true, 0, false),
            ]),
            "DP-1\n  * 1  2 windows\n  ! 2 web  1 window\nDP-2\n  * 1  0 windows\n"
        );
    }

    #[test]
    fn rich_window_list_groups_outputs_and_marks_focus() {
        let formatted = format_window_list(&[sample_window(7, true, false)]);
        assert!(formatted.starts_with("DP-1\n  windows: 1\n  entries:\n    * 7  Firefox\n"));
        assert!(formatted.contains("      transient-for: 4\n"));
    }

    #[test]
    fn rich_window_info_includes_protocol_relations_and_geometry() {
        let formatted = format_window_info(&sample_window(9, false, true));
        assert!(formatted.starts_with("9  Firefox\n"));
        assert!(formatted.contains("  protocol: xdg-toplevel\n"));
        assert!(formatted.contains("  pos: 12, 34\n"));
        assert!(formatted.contains("  size: 1280 x 720\n"));
    }

    #[test]
    fn rejects_invalid_current_output_mode() {
        let output = OutputInfo {
            name: "DP-1".into(),
            modes: Vec::new(),
            current_mode: Some(1),
            offset_x: 0,
            offset_y: 0,
            scale: 1.0,
            vrr: "off".into(),
            vrr_supported: false,
            vrr_active: false,
            focused: false,
        };
        assert_eq!(
            format_output(&output),
            Err("DP-1 refers to missing current mode index 1".into())
        );
    }
}
