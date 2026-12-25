//! Pinned windows with real clients: they stay on the monitor whatever the view
//! and the workspaces do, stay on top, move, resize, hide and come back.
use super::fullscreen_multi_output::{Input, place};
use super::workspaces::{bounds, switch};
use super::*;

// Captured pixels are blue first.
const RED: [u8; 3] = [0, 0, 255];
const GREEN: [u8; 3] = [0, 255, 0];

const PIN: u32 = 63; // F5
const FULLSCREEN: u32 = 68; // F10
const WIDER: u32 = 66; // F8
const BROWSE: u32 = 87; // F11
const ZOOM_OUT: u32 = 102; // Home
const ZOOM_IN: u32 = 107; // End
const TILING: u32 = 119; // Pause
const ENTER: u32 = 28;
const H: u32 = 35;
const ALT: u32 = 56;
const LEFT: u32 = 272;

struct Client {
    queue: EventQueue<NativeState>,
    state: NativeState,
}

fn settle(clients: &mut [&mut Client]) {
    for _ in 0..30 {
        for client in clients.iter_mut() {
            client.queue.roundtrip(&mut client.state).unwrap();
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; pinned windows with real clients"]
fn pinned_windows_stay_on_their_monitor() {
    let mut fixture = Fixture::with_two_outputs("");
    let input = Input::new(&fixture);
    let full = u32::MAX;
    let open = |fixture: &mut Fixture, title: &str, rgba| {
        let (queue, state) = native_window_that_resizes(fixture, title, rgba);
        let id = fixture.window(title).id;
        place(fixture, id, false);
        (Client { queue, state }, id)
    };
    let (mut green, green_id) = open(&mut fixture, "green", [0, full, 0, full]);
    let (mut red, red_id) = open(&mut fixture, "red", [full, 0, 0, full]);
    request_native_focus(&mut fixture, red_id);
    let mut clients = [&mut green, &mut red];
    settle(&mut clients);
    let tap = |clients: &mut [&mut Client], key: u32| {
        input.key(key, true);
        input.key(key, false);
        settle(clients);
    };
    let hide = |clients: &mut [&mut Client]| {
        input.key(ALT, true);
        input.key(H, true);
        input.key(H, false);
        input.key(ALT, false);
        settle(clients);
    };
    let pan = |fixture: &mut Fixture, clients: &mut [&mut Client]| {
        for _ in 0..30 {
            fixture.ack(Request::Control(halley_ipc::ControlRequest::PanField(
                halley_ipc::ControlDirection::Right,
            )));
        }
        settle(clients);
        settle(clients);
    };

    // Pinning moves nothing. Then neither panning, zooming nor a workspace does.
    let at = bounds(&mut fixture, RED).expect("drawn");
    tap(&mut clients, PIN);
    assert!(fixture.window("red").pinned);
    assert_eq!(bounds(&mut fixture, RED), Some(at));
    pan(&mut fixture, &mut clients);
    assert_eq!(bounds(&mut fixture, RED), Some(at), "panned");
    assert_eq!(bounds(&mut fixture, GREEN), None, "the Field did move");
    tap(&mut clients, ZOOM_OUT);
    assert_eq!(bounds(&mut fixture, RED), Some(at), "zoomed");
    tap(&mut clients, ZOOM_IN);
    settle(&mut clients);
    switch(&mut fixture, "winit", 2);
    settle(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), Some(at), "another workspace");
    assert!(fixture.window("red").visible);

    // It is still a window: the mouse drags it by as much as it moves.
    let middle = (at[0] as f64 + at[2] as f64 / 2.0, at[1] as f64 + 40.0);
    input.motion(middle.0, middle.1);
    input.key(ALT, true);
    input.button(LEFT, true);
    input.motion(middle.0 - 30.0, middle.1 + 20.0);
    input.motion(middle.0 - 60.0, middle.1 + 40.0);
    input.button(LEFT, false);
    input.key(ALT, false);
    settle(&mut clients);
    let moved = bounds(&mut fixture, RED).expect("drawn");
    assert_eq!([moved[0] + 60, moved[1] - 40, moved[2]], at, "dragged");
    tap(&mut clients, WIDER);
    let wide = bounds(&mut fixture, RED).expect("drawn");
    assert!(wide[2] > moved[2], "{wide:?} from {moved:?}");

    // Hidden and shown again, by the key and by the sign in the corner.
    hide(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), None, "hidden");
    let (pixels, width) = capture_frame_pixels_on(&mut fixture, Some("winit"));
    let height = pixels.len() / 4 / width;
    let sign = (26.0, height as f64 - 26.0);
    hide(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), Some(wide), "shown");
    hide(&mut clients);
    input.motion(sign.0, sign.1);
    input.button(LEFT, true);
    input.button(LEFT, false);
    settle(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), Some(wide), "clicked");

    // Browse lists it while it is hidden, and going to it shows it.
    hide(&mut clients);
    tap(&mut clients, BROWSE);
    for key in [19, 18, 32] {
        tap(&mut clients, key); // "red"
    }
    assert!(bounds(&mut fixture, RED).is_some());
    tap(&mut clients, ENTER);
    settle(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), Some(wide));
    let info = fixture.window("red");
    assert!(info.focused && info.pinned);

    // It stays on top of tiles and of a fullscreen window, also when used.
    switch(&mut fixture, "winit", 1);
    request_native_focus(&mut fixture, green_id);
    settle(&mut clients);
    settle(&mut clients);
    tap(&mut clients, TILING);
    let tile = bounds(&mut fixture, GREEN).expect("a tile");
    assert!(tile[2] > 1000, "alone on the monitor: {tile:?}");
    assert_eq!(bounds(&mut fixture, RED), Some(wide), "over the tile");
    tap(&mut clients, FULLSCREEN);
    settle(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), None, "fullscreen hides pins");
    hide(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), Some(wide), "asked for");
    hide(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), None, "and hidden again");
    assert!(fixture.window("green").focused);
    // What was so before is so again.
    tap(&mut clients, FULLSCREEN);
    settle(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), Some(wide), "back");
    hide(&mut clients);
    tap(&mut clients, FULLSCREEN);
    hide(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), Some(wide), "asked for");
    tap(&mut clients, FULLSCREEN);
    settle(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), None, "still hidden");
    hide(&mut clients);
    tap(&mut clients, FULLSCREEN);
    settle(&mut clients);
    hide(&mut clients);
    request_native_focus(&mut fixture, red_id);
    settle(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), Some(wide));
    let covered = bounds(&mut fixture, GREEN).expect("still there");
    assert_eq!((covered[0], covered[1]), (0, 0), "still fullscreen");

    // Fullscreen and back returns it to its place on the monitor.
    tap(&mut clients, FULLSCREEN);
    settle(&mut clients);
    assert!(bounds(&mut fixture, RED).unwrap()[2] > wide[2] + 100);
    tap(&mut clients, FULLSCREEN);
    settle(&mut clients);
    assert_eq!(bounds(&mut fixture, RED), Some(wide), "back");
    assert!(fixture.window("red").pinned);

    // Let go of, it is in the Field again, where it was seen.
    request_native_focus(&mut fixture, green_id);
    settle(&mut clients);
    tap(&mut clients, FULLSCREEN);
    tap(&mut clients, TILING);
    switch(&mut fixture, "winit", 3);
    settle(&mut clients);
    request_native_focus(&mut fixture, red_id);
    pan(&mut fixture, &mut clients);
    tap(&mut clients, PIN);
    assert!(!fixture.window("red").pinned);
    assert_eq!(bounds(&mut fixture, RED), Some(wide), "unpinned in place");
    assert_eq!(fixture.window("red").workspace, 3);
    switch(&mut fixture, "winit", 1);
    settle(&mut clients);
    assert_eq!(
        bounds(&mut fixture, RED),
        None,
        "it stayed on its workspace"
    );
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; pinned windows with real clients"]
fn a_pin_leaves_fullscreen_smoothly_and_fades_when_hidden() {
    let mut fixture = Fixture::with_two_outputs(
        "animations:\n  fullscreen:\n    motion \"easing\"\n    curve \"linear\"\n    duration-ms 900\n  end\n  pins:\n    curve \"linear\"\n    duration-ms 900\n  end\nend\n",
    );
    let input = Input::new(&fixture);
    let full = u32::MAX;
    let (queue, state) = native_window_that_resizes(&fixture, "red", [full, 0, 0, full]);
    let mut red = Client { queue, state };
    let red_id = fixture.window("red").id;
    place(&mut fixture, red_id, false);
    request_native_focus(&mut fixture, red_id);
    let mut clients = [&mut red];
    settle(&mut clients);
    let tap = |key: u32| {
        input.key(key, true);
        input.key(key, false);
    };
    tap(PIN);
    settle(&mut clients);
    for _ in 0..20 {
        fixture.ack(Request::Control(halley_ipc::ControlRequest::PanField(
            halley_ipc::ControlDirection::Right,
        )));
    }
    settle(&mut clients);
    let own = bounds(&mut fixture, RED).expect("drawn");
    tap(FULLSCREEN);
    settle(&mut clients);
    settle(&mut clients);
    assert!(bounds(&mut fixture, RED).unwrap()[2] > own[2] + 100);

    // Seen, in focus and only ever getting smaller, all the way back.
    tap(FULLSCREEN);
    let start = std::time::Instant::now();
    let (mut before, mut pictures) = (usize::MAX - 2, 0);
    while start.elapsed() < Duration::from_millis(1500) {
        clients[0].queue.roundtrip(&mut clients[0].state).unwrap();
        let at = start.elapsed();
        let rect = bounds(&mut fixture, RED).unwrap_or_else(|| panic!("gone after {at:?}"));
        assert!(rect[2] <= before + 2, "{before} to {rect:?} after {at:?}");
        assert!(fixture.window("red").focused, "after {at:?}");
        before = rect[2];
        pictures += 1;
    }
    assert!(pictures > 10, "only {pictures} pictures");
    assert_eq!(bounds(&mut fixture, RED), Some(own));

    // Hidden, it is seen fading, and so is it when it comes back.
    let faint = |fixture: &mut Fixture| {
        let (pixels, width) = capture_frame_pixels_on(fixture, Some("winit"));
        let row = (own[1] + own[2] / 4) * width;
        let middle = 4 * (row + own[0] + own[2] / 2);
        pixels[middle + 2]
    };
    let background = 40;
    for shown in [false, true] {
        input.key(ALT, true);
        tap(H);
        input.key(ALT, false);
        thread::sleep(Duration::from_millis(400));
        let halfway = faint(&mut fixture);
        assert!((background..230).contains(&halfway), "{shown}: {halfway}");
        settle(&mut clients);
        settle(&mut clients);
        let end = faint(&mut fixture);
        assert!(if shown { end == 255 } else { end < background }, "{end}");
    }
    assert_eq!(bounds(&mut fixture, RED), Some(own));
}
