//! Carry with real clients: what is drawn while windows travel, where they
//! come down, and that going back puts them exactly where they were.
use super::fullscreen_multi_output::{Input, place};
use super::workspaces::{bounds, switch};
use super::*;

// Captured pixels are blue first.
const RED: [u8; 3] = [0, 0, 255];
const GREEN: [u8; 3] = [0, 255, 0];

const CARRY: u32 = 59; // F1
const DROP: u32 = 60; // F2
const DRAWER: u32 = 61; // F3
const SCATTER: u32 = 64; // F6
const MAXIMIZE: u32 = 62; // F4
const FULLSCREEN: u32 = 68; // F10
const ENTER: u32 = 28;
const BACKSPACE: u32 = 14;
const LEFT: u32 = 272;
const RIGHT: u32 = 273;

fn tap(input: &Input, key: u32) {
    input.key(key, true);
    input.key(key, false);
    settle();
}

fn settle() {
    thread::sleep(Duration::from_millis(450));
}

fn click(input: &Input, at: [usize; 3], button: u32) {
    input.motion((at[0] + at[2] / 2) as f64, at[1] as f64 + 10.0);
    input.button(button, true);
    input.button(button, false);
    settle();
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; carry with real clients"]
fn carried_windows_travel_come_down_and_go_back_where_they_were() {
    let mut fixture =
        Fixture::with_two_outputs("carry:\n  thumbnail-width 160\n  linger-ms 300\nend\n");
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
    request_native_focus(&mut fixture, id);
    settle();
    let home = bounds(&mut fixture, RED).expect("drawn");

    // Picked up: a small live picture at the right edge, and focus moves on.
    tap(&input, CARRY);
    let thumbnail = bounds(&mut fixture, RED).expect("in the drawer");
    assert!(
        thumbnail[2] < home[2] * 3 / 4,
        "{thumbnail:?} from {home:?}"
    );
    assert!(thumbnail[0] > home[0], "{thumbnail:?} from {home:?}");
    let info = fixture.window("red");
    assert_eq!((info.visible, info.focused), (false, false));
    assert!(fixture.window("green").focused);

    // It comes along to another workspace, and a click puts it down there.
    switch(&mut fixture, "winit", 2);
    settle();
    assert_eq!(bounds(&mut fixture, RED), Some(thumbnail));
    assert_eq!(bounds(&mut fixture, GREEN), None);
    click(&input, thumbnail, LEFT);
    let info = fixture.window("red");
    assert_eq!(
        (info.workspace, info.visible, info.focused),
        (2, true, true)
    );
    let dropped = bounds(&mut fixture, RED).expect("put down");
    assert_eq!(dropped[2], home[2], "its own size again");

    // Sent back to a hidden workspace, it waits there.
    tap(&input, CARRY);
    switch(&mut fixture, "winit", 1);
    settle();
    click(&input, thumbnail, RIGHT);
    assert_eq!(bounds(&mut fixture, RED), None);
    assert_eq!(fixture.window("red").workspace, 2);
    switch(&mut fixture, "winit", 2);
    settle();
    assert_eq!(bounds(&mut fixture, RED), Some(dropped));

    // The keyboard alone: back to its place, then down in the middle.
    request_native_focus(&mut fixture, id);
    tap(&input, CARRY);
    tap(&input, DRAWER);
    tap(&input, BACKSPACE);
    assert_eq!(bounds(&mut fixture, RED), Some(dropped));
    request_native_focus(&mut fixture, id);
    tap(&input, CARRY);
    tap(&input, DRAWER);
    tap(&input, ENTER);
    assert!(fixture.window("red").focused);
    tap(&input, CARRY);
    tap(&input, DROP);
    assert!(fixture.window("red").focused);

    // From a hidden drawer too, which opens first.
    tap(&input, CARRY);
    tap(&input, DRAWER);
    tap(&input, DRAWER);
    assert_eq!(bounds(&mut fixture, RED), None, "hidden");
    input.key(DROP, true);
    input.key(DROP, false);
    assert!(!fixture.window("red").visible, "the drawer opens first");
    settle();
    settle();
    assert!(fixture.window("red").focused);

    // Pulled out by hand, it stays where it is let go.
    tap(&input, CARRY);
    let held = (thumbnail[0] as f64 + 10.0, thumbnail[1] as f64 + 10.0);
    input.motion(held.0, held.1);
    input.button(LEFT, true);
    input.motion(held.0 - 40.0, held.1);
    input.motion(300.0, 200.0);
    input.button(LEFT, false);
    settle();
    assert!(fixture.window("red").visible);
    let pulled = bounds(&mut fixture, RED).expect("under the mouse");
    assert!(
        (pulled[0]..pulled[0] + pulled[2]).contains(&300),
        "{pulled:?}"
    );

    // Let go over the drawer, it never left.
    tap(&input, CARRY);
    input.motion(held.0, held.1);
    input.button(LEFT, true);
    input.motion(held.0 - 40.0, held.1);
    input.motion(held.0, held.1);
    input.button(LEFT, false);
    settle();
    assert!(!fixture.window("red").visible);
    // The one under the mouse is slightly larger.
    input.motion(300.0, 200.0);
    settle();
    assert_eq!(bounds(&mut fixture, RED), Some(thumbnail));

    // Everything at once, last one on top and in use.
    switch(&mut fixture, "winit", 1);
    settle();
    request_native_focus(&mut fixture, green_id);
    tap(&input, CARRY);
    tap(&input, DRAWER);
    tap(&input, DRAWER);
    tap(&input, DROP);
    settle();
    assert!(fixture.window("green").focused);
    settle();
    assert_eq!(bounds(&mut fixture, RED), None, "the drawer hides again");

    // Pressed again while it opens, it hurries: one window for each press.
    tap(&input, CARRY);
    for _ in 0..2 {
        input.key(DROP, true);
        input.key(DROP, false);
    }
    thread::sleep(Duration::from_millis(250));
    assert!(fixture.window("red").visible && fixture.window("green").visible);
    settle();
    request_native_focus(&mut fixture, id);
    tap(&input, CARRY);
    request_native_focus(&mut fixture, green_id);
    tap(&input, CARRY);
    tap(&input, DRAWER);
    tap(&input, DRAWER);
    tap(&input, SCATTER);
    settle();
    let (red_info, green_info) = (fixture.window("red"), fixture.window("green"));
    assert!(red_info.visible && green_info.visible && green_info.focused);
    assert_eq!((red_info.workspace, green_info.workspace), (1, 1));
    assert!(bounds(&mut fixture, RED).is_some());

    // A fullscreen window goes back to fullscreen.
    request_native_focus(&mut fixture, id);
    tap(&input, FULLSCREEN);
    wait_for("fullscreen", || {
        queue.roundtrip(&mut red).unwrap();
        (bounds(&mut fixture, RED)?[2] > 1000).then_some(())
    });
    tap(&input, CARRY);
    queue.roundtrip(&mut red).unwrap();
    settle();
    assert!(bounds(&mut fixture, RED).unwrap()[2] < 1000);
    tap(&input, DRAWER);
    tap(&input, BACKSPACE);
    wait_for("fullscreen again", || {
        queue.roundtrip(&mut red).unwrap();
        (bounds(&mut fixture, RED)?[2] > 1000).then_some(())
    });
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; carry with real clients"]
fn carried_windows_come_down_on_what_covers_the_monitor() {
    let mut fixture = Fixture::with_two_outputs("");
    let input = Input::new(&fixture);
    let full = u32::MAX;
    let (_green_queue, _green) =
        native_window_named(&fixture, "green", "test.green", [0, full, 0, full]);
    let green = fixture.window("green").id;
    place(&mut fixture, green, false);
    let (mut queue, mut red) = native_window_named(&fixture, "red", "test.red", [full, 0, 0, full]);
    red.resize_for_configures = true;
    let id = fixture.window("red").id;
    place(&mut fixture, id, false);

    for cover in [MAXIMIZE, FULLSCREEN] {
        request_native_focus(&mut fixture, green);
        tap(&input, CARRY);
        request_native_focus(&mut fixture, id);
        settle();
        let own = bounds(&mut fixture, RED).expect("drawn");
        tap(&input, cover);
        let covers = |fixture: &mut Fixture| bounds(fixture, RED).is_some_and(|it| it[2] > 1000);
        wait_for("it to cover the monitor", || {
            queue.roundtrip(&mut red).unwrap();
            covers(&mut fixture).then_some(())
        });
        settle();

        tap(&input, DROP);
        queue.roundtrip(&mut red).unwrap();
        settle();
        queue.roundtrip(&mut red).unwrap();
        let landed = bounds(&mut fixture, GREEN).expect("on top");
        assert!(fixture.window("green").focused);
        assert!(covers(&mut fixture), "it stays as it was");

        // Once it is a window again, both are there.
        request_native_focus(&mut fixture, id);
        tap(&input, cover);
        wait_for("it to be a window again", || {
            queue.roundtrip(&mut red).unwrap();
            (!covers(&mut fixture)).then_some(())
        });
        settle();
        request_native_focus(&mut fixture, green);
        settle();
        assert_eq!(bounds(&mut fixture, GREEN), Some(landed));
        request_native_focus(&mut fixture, id);
        settle();
        assert_eq!(bounds(&mut fixture, RED), Some(own));
    }
}

fn bounds_on(fixture: &mut Fixture, output: &str, color: [u8; 3]) -> Option<[usize; 4]> {
    let (pixels, width) = capture_frame_pixels_on(fixture, Some(output));
    let mut found: Option<[usize; 4]> = None;
    for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if pixel[..3] == color {
            let (x, y) = (index % width, index / width);
            let [left, top, right, bottom] = found.unwrap_or([x, y, x, y]);
            found = Some([left.min(x), top.min(y), right.max(x), bottom.max(y)]);
        }
    }
    found
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; the drawer follows to another monitor"]
fn one_drawer_goes_along_to_the_monitor_in_use() {
    let mut fixture = Fixture::with_two_outputs(
        "carry:\n  thumbnail-width 160\nend\nview:\n  output:\n    name \"winit-2\"\n    carry-side \"bottom\"\n  end\nend\n",
    );
    let input = Input::new(&fixture);
    let full = u32::MAX;
    let (_red_queue, _red) = native_window_named(&fixture, "red", "test.red", [full, 0, 0, full]);
    let red = fixture.window("red").id;
    place(&mut fixture, red, false);
    let (_green_queue, _green) =
        native_window_named(&fixture, "green", "test.green", [0, full, 0, full]);
    let green = fixture.window("green").id;
    place(&mut fixture, green, true);
    request_native_focus(&mut fixture, red);
    settle();

    tap(&input, CARRY);
    assert!(bounds_on(&mut fixture, "winit", RED).is_some_and(|it| it[0] > 1000));
    assert_eq!(bounds_on(&mut fixture, "winit-2", RED), None);

    // Using the other monitor takes it there, to the side it has there.
    request_native_focus(&mut fixture, green);
    settle();
    assert_eq!(bounds_on(&mut fixture, "winit", RED), None);
    let there = bounds_on(&mut fixture, "winit-2", RED).expect("it came along");
    assert!(there[1] > 600, "{there:?}");

    // Put down there, and picked up there, it is the same drawer.
    tap(&input, DROP);
    let info = fixture.window("red");
    assert_eq!(info.output.as_deref(), Some("winit-2"));
    assert!(info.focused);
    tap(&input, CARRY);
    request_native_focus(&mut fixture, green);
    tap(&input, CARRY);
    tap(&input, SCATTER);
    let (red, green) = (fixture.window("red"), fixture.window("green"));
    assert!(red.visible && green.visible);

    // Hidden on one monitor, it is hidden on the next.
    tap(&input, CARRY);
    tap(&input, DRAWER);
    tap(&input, DRAWER);
    assert_eq!(bounds_on(&mut fixture, "winit-2", GREEN), None);
}
