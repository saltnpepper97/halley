//! Workspaces with real clients on two outputs: what is drawn, where windows
//! are, and what comes back.
use super::fullscreen_multi_output::{Input, place};
use super::*;
use halley_ipc::{WorkspaceInfo, WorkspaceRequest};

const SLIDE_MS: u64 = 1500;
// Captured pixels are blue first.
const RED: [u8; 3] = [0, 0, 255];
const GREEN: [u8; 3] = [0, 255, 0];

pub(super) fn switch(fixture: &mut Fixture, output: &str, number: u8) {
    fixture.ack(Request::Workspace(WorkspaceRequest::Switch {
        target: number.into(),
        output: Some(output.into()),
    }));
}

fn workspace(fixture: &mut Fixture, output: &str, number: u8) -> WorkspaceInfo {
    let Response::Workspaces(all) =
        fixture.request(Request::Workspace(WorkspaceRequest::List { output: None }))
    else {
        panic!("missing workspaces")
    };
    assert_eq!(all.len(), 20, "ten on each output: {all:?}");
    all.into_iter()
        .find(|workspace| workspace.output == output && workspace.number == number)
        .unwrap()
}

/// Left edge, top edge and width of a colour on the first output.
pub(super) fn bounds(fixture: &mut Fixture, rgb: [u8; 3]) -> Option<[usize; 3]> {
    let (pixels, width) = capture_frame_pixels_on(fixture, Some("winit"));
    let mut found: Option<[usize; 3]> = None;
    for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if [pixel[0], pixel[1], pixel[2]] != rgb {
            continue;
        }
        let (x, y) = (index % width, index / width);
        found = Some(match found {
            None => [x, y, x],
            Some([left, top, right]) => [left.min(x), top.min(y), right.max(x)],
        });
    }
    found.map(|[left, top, right]| [left, top, right + 1 - left])
}

fn settle() {
    thread::sleep(Duration::from_millis(SLIDE_MS + 300));
}

#[test]
#[ignore = "requires Wayland, XWayland and HALLEY_TEST_WINIT_SERVER; workspaces with real clients"]
fn workspaces_hide_restore_and_receive_windows_on_one_output() {
    let mut fixture = Fixture::with_two_outputs(&format!(
        "animations:\n  window-open:\n    enabled false\n  end\n  workspace:\n    duration-ms {SLIDE_MS}\n    curve \"linear\"\n  end\nend\n"
    ));
    let input = Input::new(&fixture);
    let full = u32::MAX;
    let (mut red_queue, mut red) =
        native_window_named(&fixture, "red", "test.red", [full, 0, 0, full]);
    let red_id = fixture.window("red").id;
    place(&mut fixture, red_id, false);
    request_native_focus(&mut fixture, red_id);
    let home = wait_for("red window drawn", || bounds(&mut fixture, RED));
    assert!(home[2] > 200, "{home:?}");

    // Going to a higher number pushes the old workspace out to the left.
    switch(&mut fixture, "winit", 2);
    thread::sleep(Duration::from_millis(200));
    let sliding = bounds(&mut fixture, RED).expect("the old workspace slides out");
    assert!(sliding[0] < home[0], "{sliding:?} from {home:?}");
    assert_eq!(sliding[1], home[1], "it only moves sideways");
    settle();
    assert_eq!(bounds(&mut fixture, RED), None, "hidden after the slide");

    let info = fixture.window("red");
    assert_eq!(
        (info.workspace, info.visible, info.focused),
        (1, false, false)
    );
    assert!(workspace(&mut fixture, "winit", 2).showing);
    assert_eq!(workspace(&mut fixture, "winit", 1).windows, 1);
    assert!(
        workspace(&mut fixture, "winit-2", 1).showing,
        "the other output stays"
    );

    // A new window opens here, and can be sent away without following it.
    let (green_queue, mut green) =
        native_window_named(&fixture, "green", "test.green", [0, full, 0, full]);
    let info = fixture.window("green");
    assert_eq!((info.workspace, info.visible), (2, true));
    wait_for("green window drawn", || bounds(&mut fixture, GREEN));
    fixture.ack(Request::Workspace(WorkspaceRequest::Move {
        target: 1.into(),
        selector: Some(WindowSelector::Id(info.id)),
        output: None,
    }));
    assert!(workspace(&mut fixture, "winit", 2).showing);
    assert_eq!(workspace(&mut fixture, "winit", 1).windows, 2);
    wait_for("green window gone", || {
        bounds(&mut fixture, GREEN).is_none().then_some(())
    });

    // An X11 window survives being hidden too.
    let (x11, _) = RustConnection::connect(Some(&fixture.display)).unwrap();
    x11_window(&x11, "x11");
    let x11_id = fixture.window("x11").id;
    place(&mut fixture, x11_id, false);

    // Coming back finds everything where it was.
    switch(&mut fixture, "winit", 1);
    settle();
    request_native_focus(&mut fixture, red_id);
    assert_eq!(bounds(&mut fixture, RED), Some(home));
    let info = fixture.window("x11");
    assert_eq!((info.workspace, info.visible), (2, false));

    // Fullscreen outlives a round trip.
    red.resize_for_configures = true;
    input.key(68, true); // F10
    input.key(68, false);
    let fullscreen = |input: &Input| {
        input.state()["windows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|window| window["id"] == red_id)
            .unwrap()["fullscreen"]
            == true
    };
    wait_for("red fullscreen", || {
        red_queue.roundtrip(&mut red).unwrap();
        (fullscreen(&input) && bounds(&mut fixture, RED)?[2] > 1000).then_some(())
    });
    switch(&mut fixture, "winit", 2);
    settle();
    assert_eq!(bounds(&mut fixture, RED), None);
    assert!(fullscreen(&input), "still fullscreen while hidden");
    switch(&mut fixture, "winit", 1);
    settle();
    red_queue.roundtrip(&mut red).unwrap();
    assert!(bounds(&mut fixture, RED).unwrap()[2] > 1000);
    input.key(68, true);
    input.key(68, false);
    wait_for("red windowed again", || {
        red_queue.roundtrip(&mut red).unwrap();
        (!fullscreen(&input) && bounds(&mut fixture, RED) == Some(home)).then_some(())
    });

    // Choosing a hidden window goes to it.
    fixture.ack(Request::Window(WindowRequest::Focus {
        selector: Some(WindowSelector::Id(x11_id)),
        output: None,
    }));
    assert!(workspace(&mut fixture, "winit", 2).showing);
    assert!(fixture.window("x11").focused);

    // A window can close while hidden.
    green.toplevel.take().unwrap().destroy();
    green_queue.flush().unwrap();
    drop((green, green_queue));
    wait_for("hidden window closed", || {
        (workspace(&mut fixture, "winit", 1).windows == 1).then_some(())
    });
    assert!(matches!(
        fixture.request(Request::Workspace(WorkspaceRequest::Switch {
            target: 11.into(),
            output: None,
        })),
        Response::ApiError(_)
    ));
}

#[test]
#[ignore = "requires Wayland, XWayland and HALLEY_TEST_WINIT_SERVER; named workspaces on uneven monitors"]
fn workspaces_have_names_and_each_monitor_its_own() {
    let mut fixture = Fixture::with_two_outputs(
        "animations:\n  enabled false\nend\nworkspaces:\n  count 5\n  names [\"web\", \"\", \"chat\"]\nend\nview:\n  output:\n    name \"winit-2\"\n    workspaces 2\n    workspace-names [\"games\"]\n  end\nend\n",
    );
    let list = |fixture: &mut Fixture, output: &str| {
        let Response::Workspaces(all) =
            fixture.request(Request::Workspace(WorkspaceRequest::List {
                output: Some(output.into()),
            }))
        else {
            panic!("missing workspaces")
        };
        all.into_iter()
            .map(|workspace| {
                workspace
                    .name
                    .unwrap_or_else(|| workspace.number.to_string())
            })
            .collect::<Vec<_>>()
    };
    let showing = |fixture: &mut Fixture, output: &str| {
        let Response::Workspaces(all) =
            fixture.request(Request::Workspace(WorkspaceRequest::List {
                output: Some(output.into()),
            }))
        else {
            panic!("missing workspaces")
        };
        all.iter()
            .find(|workspace| workspace.showing)
            .unwrap()
            .number
    };
    let go = |fixture: &mut Fixture, output: &str, name: &str| {
        fixture.request(Request::Workspace(WorkspaceRequest::Switch {
            target: halley_ipc::WorkspaceTarget::Name(name.into()),
            output: Some(output.into()),
        }))
    };
    assert_eq!(list(&mut fixture, "winit"), ["web", "2", "chat", "4", "5"]);
    assert_eq!(list(&mut fixture, "winit-2"), ["games", "2"]);

    assert!(matches!(go(&mut fixture, "winit", "Chat"), Response::Ack));
    assert_eq!(showing(&mut fixture, "winit"), 3);
    assert!(matches!(
        go(&mut fixture, "winit-2", "chat"),
        Response::ApiError(_)
    ));
    assert_eq!(showing(&mut fixture, "winit-2"), 1);

    // A window past the new last workspace moves to it on a reload, and new
    // names show at once.
    let (_queue, _client) =
        native_window_named(&fixture, "red", "test.red", [u32::MAX, 0, 0, u32::MAX]);
    let id = fixture.window("red").id;
    fixture.send_to_workspace(id, 5);
    assert_eq!(fixture.window("red").workspace, 5);
    let path = fixture.path.join("halley.rune");
    let config = std::fs::read_to_string(&path).unwrap();
    let config = config
        .replace("count 5", "count 4")
        .replace("[\"web\", \"\", \"chat\"]", "[\"mail\"]");
    std::fs::write(&path, config).unwrap();
    fixture.ack(Request::ConfigReload);
    wait_for("the new layout", || {
        (list(&mut fixture, "winit") == ["mail", "2", "3", "4"]).then_some(())
    });
    assert_eq!(fixture.window("red").workspace, 4);
    assert_eq!(showing(&mut fixture, "winit"), 3);
    assert_eq!(list(&mut fixture, "winit-2"), ["games", "2"]);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; two monitors with real clients"]
fn others_learn_the_monitor_in_use_and_the_order_of_windows() {
    let mut fixture = Fixture::with_two_outputs("");
    let in_use = |fixture: &mut Fixture| {
        let Response::Outputs(response) = fixture.request(Request::Outputs) else {
            panic!("missing outputs")
        };
        let mut focused = response
            .outputs
            .into_iter()
            .filter(|output| output.focused)
            .map(|output| output.name)
            .collect::<Vec<_>>();
        assert_eq!(focused.len(), 1, "always one: {focused:?}");
        focused.remove(0)
    };
    let mut other = in_use(&mut fixture);
    for _ in 0..2 {
        other = if other == "winit" { "winit-2" } else { "winit" }.to_string();
        let target = halley_ipc::MonitorFocusTarget::Output(other.clone());
        fixture.ack(Request::Control(halley_ipc::ControlRequest::MonitorFocus(
            target,
        )));
        assert_eq!(in_use(&mut fixture), other);
    }

    let full = u32::MAX;
    let (_red_queue, _red) = native_window_named(&fixture, "red", "test.red", [full, 0, 0, full]);
    let red = fixture.window("red").id;
    request_native_focus(&mut fixture, red);
    settle();
    let (_green_queue, _green) =
        native_window_named(&fixture, "green", "test.green", [0, full, 0, full]);
    let green = fixture.window("green").id;
    for (used, before) in [(green, "red"), (red, "green")] {
        request_native_focus(&mut fixture, used);
        settle();
        let used = fixture
            .windows()
            .into_iter()
            .find(|window| window.id == used)
            .unwrap();
        assert!(used.last_focus.is_some());
        assert!(used.last_focus > fixture.window(before).last_focus);
    }
}
