//! Browse with real clients: what the mosaic shows, where windows come down, and
//! that they go back exactly where they were.
use super::fullscreen_multi_output::{Input, place};
use super::workspaces::{bounds, switch};
use super::*;

// Captured pixels are blue first.
const RED: [u8; 3] = [0, 0, 255];
const GREEN: [u8; 3] = [0, 255, 0];

const BROWSE: u32 = 87; // F11
const BACK: u32 = 110; // Insert
const CARRY: u32 = 59; // F1
const DROP: u32 = 60; // F2
const FULLSCREEN: u32 = 68; // F10
const MAXIMIZE: u32 = 62; // F4
const ENTER: u32 = 28;
const ESCAPE: u32 = 1;
const TAB: u32 = 15;
const SHIFT: u32 = 42;
const R: u32 = 19;
const Z: u32 = 44;
const ZOOM_OUT: u32 = 102; // Home
const ZOOM_IN: u32 = 107; // End
const LEFT: u32 = 272;

fn settle() {
    thread::sleep(Duration::from_millis(450));
}

fn tap(input: &Input, key: u32) {
    input.key(key, true);
    input.key(key, false);
    settle();
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; browse with real clients"]
fn windows_out_of_sight_come_here_and_go_back_where_they_were() {
    let mut fixture = Fixture::with_two_outputs("");
    let input = Input::new(&fixture);
    let full = u32::MAX;
    let (_green_queue, _green) =
        native_window_named(&fixture, "green", "test.green", [0, full, 0, full]);
    let green_id = fixture.window("green").id;
    place(&mut fixture, green_id, false);
    let (mut queue, mut red) = native_window_named(&fixture, "red", "test.red", [full, 0, 0, full]);
    red.resize_for_configures = true;
    let id = fixture.window("red").id;
    place(&mut fixture, id, false);
    request_native_focus(&mut fixture, green_id);
    settle();
    let green_home = bounds(&mut fixture, GREEN).expect("drawn");
    request_native_focus(&mut fixture, id);
    settle();
    let red_home = bounds(&mut fixture, RED).expect("drawn");

    // On an empty workspace both are out of sight. The mosaic shows them, and
    // choosing nothing leaves everything alone.
    switch(&mut fixture, "winit", 2);
    settle();
    tap(&input, BROWSE);
    assert!(bounds(&mut fixture, RED).is_some() && bounds(&mut fixture, GREEN).is_some());
    tap(&input, ESCAPE);
    assert_eq!(bounds(&mut fixture, RED), None);
    assert_eq!(fixture.window("red").workspace, 1);

    // The one used last is already selected. The user stays where they are.
    tap(&input, BROWSE);
    tap(&input, ENTER);
    let info = fixture.window("red");
    assert_eq!(
        (info.workspace, info.visible, info.focused),
        (2, true, true)
    );
    let landed = bounds(&mut fixture, RED).expect("here");
    assert_eq!(landed[2], red_home[2], "its own size");
    assert_eq!(bounds(&mut fixture, GREEN), None, "still over there");

    // It is in view, so only the other one is offered. It lands beside.
    tap(&input, BROWSE);
    tap(&input, ENTER);
    let beside = bounds(&mut fixture, GREEN).expect("beside");
    assert!(fixture.window("green").focused);
    assert_eq!(bounds(&mut fixture, RED), Some(landed), "nothing moved");
    assert!(
        beside[0] >= landed[0] + landed[2] || beside[0] + beside[2] <= landed[0],
        "{beside:?} beside {landed:?}"
    );

    // Back goes the focused one, then the other.
    tap(&input, BACK);
    assert_eq!(fixture.window("green").workspace, 1);
    assert_eq!(bounds(&mut fixture, GREEN), None);
    tap(&input, BACK);
    assert_eq!(fixture.window("red").workspace, 1);
    tap(&input, BACK);
    switch(&mut fixture, "winit", 1);
    settle();
    assert_eq!(bounds(&mut fixture, RED), Some(red_home));
    request_native_focus(&mut fixture, green_id);
    settle();
    assert_eq!(bounds(&mut fixture, GREEN), Some(green_home));
    request_native_focus(&mut fixture, id);

    // Typing finds one, and nothing typed reaches an app or brings the wrong
    // window. Marking brings several together.
    switch(&mut fixture, "winit", 2);
    settle();
    tap(&input, BROWSE);
    tap(&input, Z);
    tap(&input, ENTER);
    assert!(!fixture.window("red").visible && !fixture.window("green").visible);
    tap(&input, ESCAPE);
    tap(&input, BROWSE);
    tap(&input, TAB);
    tap(&input, 106); // Right
    tap(&input, TAB);
    tap(&input, ENTER);
    assert!(fixture.window("red").visible && fixture.window("green").visible);

    // Carried and put down again, one has a new home. The other goes back.
    request_native_focus(&mut fixture, id);
    tap(&input, CARRY);
    tap(&input, DROP);
    settle();
    settle();
    assert!(fixture.window("red").focused);
    tap(&input, BACK);
    assert_eq!(fixture.window("red").workspace, 2);
    assert_eq!(fixture.window("green").workspace, 2, "not the one in use");
    request_native_focus(&mut fixture, green_id);
    tap(&input, BACK);
    assert_eq!(fixture.window("green").workspace, 1);

    // Going there instead, and bringing with the mouse.
    tap(&input, BROWSE);
    input.key(SHIFT, true);
    tap(&input, ENTER);
    input.key(SHIFT, false);
    settle();
    assert!(fixture.window("green").focused);
    assert_eq!(fixture.window("green").workspace, 1);
    tap(&input, BROWSE);
    tap(&input, R);
    let picture = bounds(&mut fixture, RED).expect("the only one left");
    input.motion(
        (picture[0] + picture[2] / 2) as f64,
        picture[1] as f64 + 10.0,
    );
    input.button(LEFT, true);
    input.button(LEFT, false);
    settle();
    let info = fixture.window("red");
    assert_eq!((info.workspace, info.focused), (1, true));

    // Panned away from at any zoom, even the focused window is out of sight.
    let pan = |fixture: &mut Fixture, times: u32| {
        for _ in 0..times {
            fixture.ack(Request::Control(halley_ipc::ControlRequest::PanField(
                halley_ipc::ControlDirection::Right,
            )));
        }
        settle();
        settle();
    };
    for zoomed_out in [false, true] {
        request_native_focus(&mut fixture, id);
        settle();
        if zoomed_out {
            tap(&input, ZOOM_OUT);
            tap(&input, ZOOM_OUT);
        }
        pan(&mut fixture, 30);
        assert_eq!(bounds(&mut fixture, RED), None, "zoomed out: {zoomed_out}");
        assert!(fixture.window("red").focused);
        tap(&input, BROWSE);
        assert!(bounds(&mut fixture, RED).is_some());
        tap(&input, ENTER);
        assert!(bounds(&mut fixture, RED).is_some(), "it came here");
        assert!(fixture.window("red").focused);
    }
    tap(&input, ZOOM_IN);
    tap(&input, ZOOM_IN);
    settle();

    // A fullscreen window comes as a window and goes back to fullscreen.
    tap(&input, FULLSCREEN);
    wait_for("fullscreen", || {
        queue.roundtrip(&mut red).unwrap();
        (bounds(&mut fixture, RED)?[2] > 1000).then_some(())
    });
    switch(&mut fixture, "winit", 3);
    settle();
    tap(&input, BROWSE);
    tap(&input, ENTER);
    queue.roundtrip(&mut red).unwrap();
    settle();
    assert_eq!(fixture.window("red").workspace, 3);
    assert!(bounds(&mut fixture, RED).unwrap()[2] < 1000);
    tap(&input, BACK);
    queue.roundtrip(&mut red).unwrap();
    switch(&mut fixture, "winit", 1);
    wait_for("fullscreen again", || {
        queue.roundtrip(&mut red).unwrap();
        (bounds(&mut fixture, RED)?[2] > 1000).then_some(())
    });

    // One under a fullscreen window comes out on top of it, and goes back under.
    tap(&input, BROWSE);
    tap(&input, ENTER);
    queue.roundtrip(&mut red).unwrap();
    assert!(fixture.window("green").focused);
    assert!(bounds(&mut fixture, GREEN).is_some(), "on top");
    assert!(
        bounds(&mut fixture, RED).unwrap()[2] > 1000,
        "still fullscreen"
    );
    tap(&input, BACK);
    queue.roundtrip(&mut red).unwrap();
    assert_eq!(bounds(&mut fixture, GREEN), None, "under it again");
    assert!(fixture.window("red").focused);
    assert!(
        bounds(&mut fixture, RED).unwrap()[2] > 1000,
        "still fullscreen"
    );

    // The same on top of a maximized window.
    for (key, large) in [(FULLSCREEN, false), (MAXIMIZE, true)] {
        tap(&input, key);
        wait_for("its new size", || {
            queue.roundtrip(&mut red).unwrap();
            ((bounds(&mut fixture, RED)?[2] > 1000) == large).then_some(())
        });
        settle();
    }
    tap(&input, BROWSE);
    tap(&input, ENTER);
    queue.roundtrip(&mut red).unwrap();
    settle();
    assert!(fixture.window("green").focused);
    assert!(bounds(&mut fixture, GREEN).is_some(), "on top");
    assert!(
        bounds(&mut fixture, RED).unwrap()[2] > 1000,
        "still maximized"
    );
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; browse with carried windows"]
fn carried_windows_are_chosen_among_the_others() {
    let mut fixture = Fixture::with_two_outputs("");
    let input = Input::new(&fixture);
    let full = u32::MAX;
    let (_red_queue, _red) = native_window_named(&fixture, "red", "test.red", [full, 0, 0, full]);
    let (_green_queue, _green) =
        native_window_named(&fixture, "green", "test.green", [0, full, 0, full]);
    for title in ["red", "green"] {
        let id = fixture.window(title).id;
        place(&mut fixture, id, false);
        request_native_focus(&mut fixture, id);
        tap(&input, CARRY);
    }
    const DRAWER: u32 = 61; // F3
    // Selecting with the keyboard first, and then hidden.
    if bounds(&mut fixture, RED).is_some() {
        tap(&input, DRAWER);
        tap(&input, DRAWER);
    }
    settle();
    assert_eq!(bounds(&mut fixture, RED), None, "the drawer is hidden");

    // They are pictures like any other, and leaving changes nothing.
    tap(&input, BROWSE);
    settle();
    let red = bounds(&mut fixture, RED).expect("in the mosaic");
    let green = bounds(&mut fixture, GREEN).expect("in the mosaic");
    let (_, width) = capture_frame_pixels_on(&mut fixture, Some("winit"));
    let left = red[0].min(green[0]);
    let right = (red[0] + red[2]).max(green[0] + green[2]);
    assert!(
        (left + right).abs_diff(width) < 40,
        "in the middle: {red:?} {green:?}"
    );
    tap(&input, ESCAPE);
    settle();
    assert_eq!(bounds(&mut fixture, RED), None, "hidden again");
    assert!(!fixture.window("red").visible && !fixture.window("green").visible);

    // Found by name, only that one comes out.
    tap(&input, BROWSE);
    tap(&input, R);
    tap(&input, 18); // "re"
    tap(&input, 32); // "red"
    tap(&input, ENTER);
    settle();
    assert!(fixture.window("red").visible && fixture.window("red").focused);
    assert!(!fixture.window("green").visible, "still carried");
    assert_eq!(bounds(&mut fixture, GREEN), None);

    // A click brings one too.
    tap(&input, BROWSE);
    settle();
    let green = bounds(&mut fixture, GREEN).expect("in the mosaic");
    input.motion((green[0] + green[2] / 2) as f64, green[1] as f64 + 8.0);
    input.button(LEFT, true);
    input.button(LEFT, false);
    settle();
    settle();
    assert!(fixture.window("green").visible && fixture.window("green").focused);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; browse with real clients"]
fn the_search_is_edited_with_the_arrows_and_the_mouse() {
    const E: u32 = 18;
    const X: u32 = 45;
    const LEFT_ARROW: u32 = 105;
    const DOWN: u32 = 108;
    const SPACE: u32 = 57;
    const BACKSPACE: u32 = 14;
    const D: u32 = 32;
    let mut fixture = Fixture::with_two_outputs("");
    let input = Input::new(&fixture);
    let full = u32::MAX;
    let (_green_queue, _green) =
        native_window_named(&fixture, "green", "test.green", [0, full, 0, full]);
    let id = fixture.window("green").id;
    place(&mut fixture, id, false);
    let (_red_queue, _red) = native_window_named(&fixture, "red", "test.red", [full, 0, 0, full]);
    let id = fixture.window("red").id;
    place(&mut fixture, id, false);
    switch(&mut fixture, "winit", 2);
    settle();

    // "rxed" without the x is red.
    tap(&input, BROWSE);
    for key in [R, X, E, D, LEFT_ARROW, LEFT_ARROW, BACKSPACE] {
        tap(&input, key);
    }
    tap(&input, ENTER);
    settle();
    assert_eq!(fixture.window("red").workspace, 2);
    assert_eq!(fixture.window("green").workspace, 1);
    tap(&input, BACK);

    // A search that is selected with the mouse is typed over.
    tap(&input, BROWSE);
    for key in [X, X, X] {
        tap(&input, key);
    }
    let (_, width) = capture_frame_pixels_on(&mut fixture, Some("winit"));
    let bar = (width as f64 / 2.0, 50.0);
    input.motion(bar.0 + 100.0, bar.1);
    input.button(LEFT, true);
    input.motion(8.0, bar.1);
    input.button(LEFT, false);
    settle();
    tap(&input, E);
    // Down goes to the windows, where Space marks: both come.
    tap(&input, DOWN);
    tap(&input, SPACE);
    tap(&input, 106); // Right
    tap(&input, ENTER);
    settle();
    assert_eq!(fixture.window("red").workspace, 2);
    assert_eq!(fixture.window("green").workspace, 2);
}
