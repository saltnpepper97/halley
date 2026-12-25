//! How windows look on their way in and out, with real clients.
use super::fullscreen_multi_output::place;
use super::*;

/// Opens and closes a window over two seconds each. Returns what showed at
/// first, at rest and shortly after it began to close.
fn watch(open: &str, close: &str) -> [[i32; 4]; 3] {
    let mut fixture = Fixture::with_two_outputs(&format!(
        "animations:\n  curves:\n    even [0.5, 0.5, 0.5, 0.5]\n  end\n  window-open:\n    type \"{open}\"\n    scale 0.5\n    distance 60\n    duration-ms 2000\n    curve \"even\"\n  end\n  window-close:\n    type \"{close}\"\n    scale 0.5\n    distance 60\n    duration-ms 2000\n    curve \"even\"\n  end\nend\n"
    ));
    let (queue, state) =
        native_window_named(&fixture, "red", "test.red", [u32::MAX, 0, 0, u32::MAX]);
    let first = wait_for("the window on its way in", || visible(&mut fixture));
    let id = fixture.window("red").id;
    thread::sleep(Duration::from_millis(2200));
    place(&mut fixture, id, false);
    thread::sleep(Duration::from_millis(400));
    let rest = visible(&mut fixture).expect("drawn");

    state.toplevel.as_ref().unwrap().destroy();
    queue.flush().unwrap();
    thread::sleep(Duration::from_millis(500));
    let closing = visible(&mut fixture);
    thread::sleep(Duration::from_millis(2200));
    assert_eq!(visible(&mut fixture), None, "nothing is left");
    [first, rest, closing.expect("still closing")]
}

/// Where anything reddish shows, since the window may be see-through. Captured
/// pixels are blue first.
fn visible(fixture: &mut Fixture) -> Option<[i32; 4]> {
    let (pixels, width) = capture_frame_pixels_on(fixture, Some("winit"));
    let mut found: Option<[i32; 4]> = None;
    for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if i32::from(pixel[2]) > i32::from(pixel[0]) + 60 {
            let (x, y) = ((index % width) as i32, (index / width) as i32);
            let [left, top, right, bottom] = found.unwrap_or([x, y, x, y]);
            found = Some([left.min(x), top.min(y), right.max(x), bottom.max(y)]);
        }
    }
    found.map(|[left, top, right, bottom]| [left, top, right + 1 - left, bottom + 1 - top])
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; watches a real window"]
fn windows_rise_and_sink() {
    let [first, rest, closing] = watch("rise", "sink");
    assert!(
        first[2] < rest[2] && first[3] < rest[3],
        "{first:?} {rest:?}"
    );
    let middle = |rect: [i32; 4]| rect[1] + rect[3] / 2;
    assert!(closing[2] < rest[2] && middle(closing) > middle(rest));
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; watches a real window"]
fn windows_unfold_and_fold() {
    let [first, rest, closing] = watch("unfold", "fold");
    for part in [first, closing] {
        // As wide as ever, but cut off above and below. Rounded corners take a
        // little off the sides while only a thin strip shows.
        assert!((part[2] - rest[2]).abs() <= 8, "{part:?} {rest:?}");
        assert!(part[3] < rest[3] - 4, "{part:?} {rest:?}");
    }
}
