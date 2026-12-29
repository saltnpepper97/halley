//! Tiling with real clients: windows share the monitor, take each other's
//! places, and are back where they were when it is turned off.
use super::fullscreen_multi_output::{Input, place};
use super::*;

// Captured pixels are blue first.
const RED: [u8; 3] = [0, 0, 255];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [255, 0, 0];

const TILING: u32 = 119; // Pause
const TOGGLE: u32 = 104; // Page Up
const ROTATE: u32 = 109; // Page Down
const EVEN: u32 = 111; // Delete
const WIDER: u32 = 66; // F8
const FULLSCREEN: u32 = 68; // F10
const MAXIMIZE: u32 = 62; // F4
const CARRY: u32 = 59; // F1
const DROP: u32 = 60; // F2
const BRING: u32 = 87; // F11
const BACK: u32 = 110; // Insert
const ENTER: u32 = 28;
const ZOOM_OUT: u32 = 102; // Home
const SHIFT: u32 = 42;
const X: u32 = 45;
const MOVE_RIGHT: u32 = 106;
const MOD: u32 = 56; // Alt
const LEFT: u32 = 272;

struct Client {
    queue: EventQueue<NativeState>,
    state: NativeState,
}

struct Desk {
    fixture: Fixture,
    input: Input,
    clients: Vec<Client>,
}

/// Left, top, width and height of what is drawn in one colour.
type Rect = [i32; 4];

impl Desk {
    fn new() -> Self {
        Self::with("tiling:\n  min-width 150\n  min-height 100\n  max-tiles 3\nend\n")
    }

    fn with(config: &str) -> Self {
        let fixture = Fixture::with_two_outputs(config);
        let input = Input::new(&fixture);
        Self {
            fixture,
            input,
            clients: Vec::new(),
        }
    }

    fn open(&mut self, title: &str, rgba: [u32; 4]) -> u64 {
        let (queue, state) = native_window_that_resizes(&self.fixture, title, rgba);
        self.clients.push(Client { queue, state });
        let id = self.fixture.window(title).id;
        place(&mut self.fixture, id, false);
        self.settle();
        id
    }

    /// Wait for animations while the apps answer.
    fn settle(&mut self) {
        for _ in 0..25 {
            for client in &mut self.clients {
                client.queue.roundtrip(&mut client.state).unwrap();
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn tap(&mut self, key: u32) {
        self.input.key(key, true);
        self.input.key(key, false);
        self.settle();
    }

    #[track_caller]
    fn rect(&mut self, rgb: [u8; 3]) -> Rect {
        let (pixels, width) = capture_frame_pixels_on(&mut self.fixture, Some("winit"));
        let mut found: Option<Rect> = None;
        for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
            if pixel[..3] == rgb {
                let (x, y) = ((index % width) as i32, (index / width) as i32);
                let [left, top, right, bottom] = found.unwrap_or([x, y, x, y]);
                found = Some([left.min(x), top.min(y), right.max(x), bottom.max(y)]);
            }
        }
        let Some([left, top, right, bottom]) = found else {
            panic!("{rgb:?} is not drawn");
        };
        [left, top, right + 1 - left, bottom + 1 - top]
    }

    /// Hold a window with the modifier, or a gap without, and pull it.
    fn pull(&mut self, from: (i32, i32), to: (i32, i32), modifier: bool) {
        self.input.motion(from.0.into(), from.1.into());
        if modifier {
            self.input.key(MOD, true);
        }
        self.input.button(LEFT, true);
        let middle = ((from.0 + to.0) / 2, (from.1 + to.1) / 2);
        self.input.motion(middle.0.into(), middle.1.into());
        self.settle();
        self.input.motion(to.0.into(), to.1.into());
        self.settle();
        self.input.button(LEFT, false);
        if modifier {
            self.input.key(MOD, false);
        }
        self.settle();
    }

    fn chord(&mut self, key: u32) {
        self.input.key(MOD, true);
        self.tap(key);
        self.input.key(MOD, false);
    }

    /// How much covers the green window at the bottom left, where the sign for
    /// hidden pins goes.
    fn in_the_corner(&mut self) -> usize {
        let (pixels, width) = capture_frame_pixels_on(&mut self.fixture, Some("winit"));
        let rows = pixels.chunks_exact(4 * width).rev().take(80);
        rows.flat_map(|row| row.as_chunks::<4>().0.iter().take(120))
            .filter(|pixel| pixel[..3] != GREEN)
            .count()
    }

    /// Get the last window back that went behind the tiles.
    fn fetch(&mut self) {
        self.input.key(MOD, true);
        self.input.key(SHIFT, true);
        self.tap(X);
        self.input.key(SHIFT, false);
        self.input.key(MOD, false);
    }

    fn drawn(&mut self, rgb: [u8; 3]) -> bool {
        let (pixels, _) = capture_frame_pixels_on(&mut self.fixture, Some("winit"));
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[..3] == rgb)
    }

    fn focus(&mut self, id: u64) {
        request_native_focus(&mut self.fixture, id);
        self.settle();
    }

    #[track_caller]
    fn both(&mut self) -> (Rect, Rect) {
        (self.rect(RED), self.rect(GREEN))
    }
}

/// The space between two windows that line up side by side.
fn beside(left: Rect, right: Rect) -> i32 {
    assert_eq!(
        (left[1], left[3]),
        (right[1], right[3]),
        "{left:?} {right:?}"
    );
    right[0] - left[0] - left[2]
}

fn center(rect: Rect) -> (i32, i32) {
    (rect[0] + rect[2] / 2, rect[1] + rect[3] / 2)
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn windows_share_the_monitor_and_get_their_own_places_back() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    desk.open("green", [0, full, 0, full]);
    let red = desk.open("red", [full, 0, 0, full]);
    desk.focus(red);
    // Next to each other, whichever way they opened.
    let at = center(desk.rect(RED));
    desk.pull(at, (300, 300), true);
    let at = center(desk.rect(GREEN));
    desk.pull(at, (800, 340), true);
    desk.focus(red);
    let own = desk.both();

    // Red is further left, so it stays on the left.
    desk.tap(TILING);
    let (left, right) = desk.both();
    let gap = beside(left, right);
    assert!(
        gap >= 0 && (left[2] - right[2]).abs() <= 1,
        "{left:?} {right:?}"
    );
    assert!(left[2] > own.0[2]);
    assert!(desk.fixture.window("red").tiled && desk.fixture.window("green").tiled);

    // The key moves the gap that way, whichever side of it is focused.
    desk.tap(WIDER);
    let (wider, narrower) = desk.both();
    assert!(wider[2] > left[2] && narrower[2] < right[2]);
    assert_eq!(beside(wider, narrower), gap);
    let green = desk.fixture.window("green").id;
    desk.focus(green);
    desk.tap(WIDER);
    assert!(desk.rect(RED)[2] > wider[2]);
    desk.focus(red);

    // Tiles set off before the apps have answered.
    let before = desk.both();
    desk.input.key(EVEN, true);
    desk.input.key(EVEN, false);
    thread::sleep(Duration::from_millis(60));
    let after = desk.both();
    assert!(after.0[2] < before.0[2] && after.1[0] < before.1[0]);
    desk.settle();
    assert_eq!(desk.both(), (left, right));

    // The view stays on them.
    desk.tap(ZOOM_OUT);
    assert_eq!(desk.both(), (left, right));

    // So does the mouse, with the gap.
    let grip = (left[0] + left[2] + gap / 2, left[1] + left[3] / 2);
    desk.pull(grip, (grip.0 - 80, grip.1), false);
    let (narrower, wider) = desk.both();
    assert!((left[2] - narrower[2] - 80).abs() <= 2, "{narrower:?}");
    assert_eq!(beside(narrower, wider), gap);
    desk.tap(EVEN);

    // Trading places, by key and by dragging one onto the middle of the other.
    desk.chord(MOVE_RIGHT);
    assert_eq!(desk.both(), (right, left));
    desk.pull(center(right), center(left), true);
    assert_eq!(desk.both(), (left, right));

    desk.tap(ROTATE);
    let (red_now, green_now) = desk.both();
    assert_eq!(red_now[2], green_now[2]);
    assert!(red_now[2] > left[2] && red_now[3] < left[3]);
    desk.tap(ROTATE);
    desk.tap(ROTATE);
    desk.tap(ROTATE);
    assert_eq!(desk.both(), (left, right));

    // Fullscreen covers everything and returns to its tile.
    desk.tap(FULLSCREEN);
    desk.settle();
    assert!(!desk.drawn(GREEN));
    desk.tap(FULLSCREEN);
    desk.settle();
    assert_eq!(desk.both(), (left, right));

    // One floats above the other, which fills the space. It can be dropped
    // behind and got back.
    desk.tap(TOGGLE);
    assert!(!desk.fixture.window("red").tiled);
    let alone = desk.rect(GREEN);
    assert_eq!(alone[2], left[2] + gap + right[2]);
    assert_eq!(desk.rect(RED)[2], own.0[2]);
    desk.chord(X);
    assert!(!desk.drawn(RED));
    assert!(desk.fixture.window("green").focused);
    desk.fetch();
    assert!(desk.drawn(RED) && desk.fixture.window("red").focused);
    assert!(!desk.fixture.window("red").tiled);
    desk.tap(TOGGLE);
    assert!(desk.fixture.window("red").tiled);

    desk.tap(TILING);
    desk.settle();
    assert_eq!(desk.both(), own);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn a_dropped_window_comes_back_the_way_it_was() {
    let mut desk = Desk::with(
        "tiling:\n  min-width 150\n  min-height 100\n  max-tiles 3\n  behind-sign false\nend\n",
    );
    let full = u32::MAX;
    desk.open("green", [0, full, 0, full]);
    let red = desk.open("red", [full, 0, 0, full]);
    desk.focus(red);
    // Next to each other, so that both become tiles.
    let at = center(desk.rect(RED));
    desk.pull(at, (300, 300), true);
    let at = center(desk.rect(GREEN));
    desk.pull(at, (800, 340), true);
    desk.focus(red);
    let own = desk.rect(RED);
    desk.tap(TILING);
    let tiles = desk.both();

    // A tile leaves its space to the others and gets it back.
    desk.input.key(MOD, true);
    desk.input.key(X, true);
    desk.input.key(X, false);
    desk.input.key(MOD, false);
    thread::sleep(Duration::from_millis(40));
    let (pixels, _) = capture_frame_pixels_on(&mut desk.fixture, Some("winit"));
    let fading = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[2] > 40 && pixel[2] < 250 && pixel[0] < 20);
    assert!(fading, "it fades instead of vanishing");
    desk.settle();
    assert!(!desk.drawn(RED));
    assert!(desk.rect(GREEN)[2] > tiles.1[2]);
    desk.fetch();
    assert!(desk.fixture.window("red").tiled);
    assert_eq!(desk.both(), tiles);

    // One that floated floats again, by the key and through Browse.
    desk.tap(TOGGLE);
    let floating = desk.rect(RED);
    assert_eq!(floating[2..], own[2..]);
    let before = desk.in_the_corner();
    desk.input.key(MOD, true);
    desk.input.key(X, true);
    desk.input.key(X, false);
    desk.input.key(MOD, false);
    thread::sleep(Duration::from_millis(60));
    assert_eq!(desk.in_the_corner(), before, "it is no hidden pin");
    desk.settle();
    desk.fetch();
    assert!(!desk.fixture.window("red").tiled);
    assert_eq!(desk.rect(RED), floating);
    desk.chord(X);
    assert!(!desk.drawn(RED));
    desk.tap(BRING);
    desk.tap(ENTER);
    desk.settle();
    assert!(desk.drawn(RED) && !desk.fixture.window("red").tiled);
    assert_eq!(desk.rect(RED)[2..], own[2..]);

    // Dropped as a tile and left there, it is itself again without tiling.
    desk.tap(TOGGLE);
    desk.chord(X);
    desk.tap(TILING);
    desk.settle();
    assert_eq!(desk.rect(RED), own);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn new_and_brought_windows_take_tiles_while_there_is_room() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    let green = desk.open("green", [0, full, 0, full]);
    let own = desk.rect(GREEN);
    super::workspaces::switch(&mut desk.fixture, "winit", 2);
    desk.settle();
    desk.tap(TILING);
    desk.open("red", [full, 0, 0, full]);
    let alone = desk.rect(RED);
    assert!(desk.fixture.window("red").tiled);

    // Brought here it takes a tile, and sent back it is what it was.
    desk.tap(BRING);
    desk.tap(ENTER);
    desk.settle();
    let (left, right) = desk.both();
    let gap = beside(left, right);
    assert_eq!(left[2] + gap + right[2], alone[2]);
    desk.tap(BACK);
    desk.settle();
    assert_eq!(desk.rect(RED), alone);
    super::workspaces::switch(&mut desk.fixture, "winit", 1);
    desk.settle();
    assert_eq!(desk.rect(GREEN), own);

    // Carried over there.
    desk.focus(green);
    desk.tap(CARRY);
    super::workspaces::switch(&mut desk.fixture, "winit", 2);
    desk.settle();
    desk.tap(DROP);
    desk.settle();
    let (left, right) = desk.both();
    assert_eq!(beside(left, right), gap);

    // The third splits a tile. The fourth is one too many, floats on top, and
    // moves nothing.
    desk.open("blue", [0, 0, full, full]);
    assert!(desk.fixture.window("blue").tiled);
    let before = (desk.rect(RED), desk.rect(BLUE));
    let (queue, state) =
        native_window_that_resizes(&desk.fixture, "white", [full, full, full, full]);
    desk.clients.push(Client { queue, state });
    desk.settle();
    assert!(!desk.fixture.window("white").tiled);
    for title in ["red", "green", "blue"] {
        assert!(desk.fixture.window(title).tiled, "{title}");
    }
    desk.tap(TOGGLE);
    assert!(!desk.fixture.window("white").tiled, "there is no room");
    desk.chord(X);
    assert_eq!((desk.rect(RED), desk.rect(BLUE)), before);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn windows_partly_out_of_view_are_tiled_and_others_come_when_chosen() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    let green = desk.open("green", [0, full, 0, full]);
    let own = desk.rect(GREEN);
    let at = (own[0] + own[2] - 10, own[1] + own[3] / 2);
    let pan = |desk: &mut Desk, times: u32| {
        for _ in 0..times {
            desk.fixture
                .ack(Request::Control(halley_ipc::ControlRequest::PanField(
                    halley_ipc::ControlDirection::Right,
                )));
        }
        desk.settle();
        desk.settle();
    };
    // Mostly past the left edge of the monitor.
    desk.pull(at, (40, at.1), true);
    desk.open("red", [full, 0, 0, full]);
    let strip = desk.rect(GREEN)[2];
    assert!(strip < own[2] / 3, "{strip} shows");
    desk.tap(TILING);
    let (red, green_tile) = desk.both();
    beside(green_tile, red);
    desk.tap(TILING);
    desk.settle();
    assert_eq!(desk.rect(GREEN)[2], strip);

    pan(&mut desk, 8);
    desk.open("blue", [0, 0, full, full]);
    assert!(!desk.drawn(GREEN));
    desk.tap(TILING);
    assert!(!desk.fixture.window("green").tiled);
    let alone = desk.rect(BLUE);
    desk.focus(green);
    desk.settle();
    assert!(desk.fixture.window("green").tiled && desk.drawn(GREEN));
    assert!(desk.rect(BLUE)[2] < alone[2]);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; resizing with a real client"]
fn a_floating_window_glides_to_the_size_and_place_the_keys_give_it() {
    let mut desk = Desk::new();
    let red = desk.open("red", [u32::MAX, 0, 0, u32::MAX]);
    desk.focus(red);
    let own = desk.rect(RED);
    desk.tap(WIDER);
    let step = desk.rect(RED)[2] - own[2];
    assert!(step > 0);

    // Both presses count, although the app has answered neither.
    let before = desk.rect(RED);
    for _ in 0..2 {
        desk.input.key(WIDER, true);
        desk.input.key(WIDER, false);
    }
    let mut seen = Vec::new();
    for _ in 0..4 {
        seen.push(desk.rect(RED)[2]);
        for client in &mut desk.clients {
            client.queue.roundtrip(&mut client.state).unwrap();
        }
    }
    let end = before[2] + 2 * step;
    assert!(
        seen.iter()
            .any(|width| (before[2] + 1..end).contains(width)),
        "{seen:?} on the way from {} to {end}",
        before[2]
    );
    assert!(seen.is_sorted(), "no jumping back: {seen:?}");
    desk.settle();
    let after = desk.rect(RED);
    assert_eq!(after[2..], [end, before[3]]);
    assert_eq!(after[..2], before[..2], "it stays where it is");

    desk.fixture.ack(Request::Window(WindowRequest::Move {
        direction: halley_ipc::WindowMoveDirection::Left,
        selector: Some(WindowSelector::Id(red)),
        output: None,
    }));
    let seen = (0..4).map(|_| desk.rect(RED)[0]).collect::<Vec<_>>();
    desk.settle();
    let end = desk.rect(RED)[0];
    assert!(end < after[0]);
    assert!(
        seen.iter().any(|left| (end + 1..after[0]).contains(left)),
        "{seen:?} on the way from {} to {end}",
        after[0]
    );
}

/// Blender asks for a titlebar before anything else, and draws at a size of its
/// own until it is up and running.
#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn an_app_that_opens_too_big_stays_in_its_tile() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    desk.open("red", [full, 0, 0, full]);
    desk.tap(TILING);
    let alone = desk.rect(RED);

    let opening = Opening {
        startup_maximize: false,
        resizes: false,
        size: (1000, 900),
        asks_for_titlebar: true,
    };
    let color = [0, full, 0, full];
    let (queue, state) =
        native_window_opening(&desk.fixture, "green", "test.green", color, opening);
    desk.clients.push(Client { queue, state });
    desk.fixture.window("green");
    desk.settle();
    let green = desk.rect(GREEN);
    assert_eq!(green[0] + green[2], alone[0] + alone[2], "{green:?}");
    assert_eq!(green[1] + green[3], alone[1] + alone[3], "{green:?}");

    // It was told the right size from the start, with room for the titlebar.
    let app = desk.clients.last_mut().unwrap();
    let told = app.state.configured_size;
    // The border takes the edge pixels.
    let close = |told: i32, drawn: i32| (0..=4).contains(&(told - drawn));
    assert!(
        close(told.0, green[2]) && close(told.1, green[3]),
        "{told:?} {green:?}"
    );
    assert_eq!(app.state.first_configured_size, Some(told));

    let viewport = app.state.viewport.as_ref().unwrap();
    viewport.set_destination(told.0, told.1);
    app.state.surface.as_ref().unwrap().commit();
    desk.settle();
    assert_eq!(desk.rect(GREEN), green);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling a window that is still opening"]
fn a_window_still_opening_glides_into_its_tile() {
    const OPENING: f64 = 1500.0;
    const GLIDE: f64 = 900.0;
    let animations = format!(
        "animations:\n  window-open:\n    type \"center-out\"\n    motion \"easing\"\n    curve \"linear\"\n    duration-ms {OPENING}\n  end\nend\ntiling:\n  motion \"easing\"\n  curve \"linear\"\n  duration-ms {GLIDE}\nend\n"
    );
    let fixture = Fixture::with_two_outputs(&animations);
    let input = Input::new(&fixture);
    let mut desk = Desk {
        fixture,
        input,
        clients: Vec::new(),
    };
    let (queue, state) =
        native_window_that_resizes(&desk.fixture, "red", [u32::MAX, 0, 0, u32::MAX]);
    desk.clients.push(Client { queue, state });
    desk.fixture.window("red");
    thread::sleep(Duration::from_millis(300));
    let mut before = (std::time::Instant::now(), desk.rect(RED));
    desk.input.key(TILING, true);
    desk.input.key(TILING, false);
    let start = before.0;
    let mut steps = 0;
    while start.elapsed() < Duration::from_millis(1800) {
        for client in &mut desk.clients {
            client.queue.roundtrip(&mut client.state).unwrap();
        }
        let asked = std::time::Instant::now();
        let rect = desk.rect(RED);
        let done = std::time::Instant::now();
        // No edge goes faster than across the monitor in one glide.
        let most = (done - before.0).as_secs_f64() * 1000.0 / GLIDE * 1280.0 + 24.0;
        for (now, then) in rect.iter().zip(before.1) {
            let step = f64::from((now - then).abs());
            assert!(
                step <= most,
                "{:?} to {rect:?} after {:?}",
                before.1,
                asked - start
            );
        }
        before = (asked, rect);
        steps += 1;
    }
    assert!(steps > 10, "only {steps} pictures");
    assert!(before.1[2] > 1100, "it is the only tile: {:?}", before.1);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn a_maximized_window_goes_straight_to_its_tile() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    let red = desk.open("red", [full, 0, 0, full]);
    // Zoomed out, so that the view changes as well.
    desk.tap(ZOOM_OUT);
    let own = desk.rect(RED);
    desk.tap(MAXIMIZE);
    desk.settle();
    let maximized = desk.rect(RED);
    assert!(maximized[2] > own[2]);

    // What is drawn from one moment to the next as tiling is turned on.
    let tile = |desk: &mut Desk| {
        desk.input.key(TILING, true);
        desk.input.key(TILING, false);
        let mut steps = Vec::new();
        for _ in 0..80 {
            for client in &mut desk.clients {
                client.queue.roundtrip(&mut client.state).unwrap();
            }
            let state = desk.input.state();
            let mut windows = state["windows"].as_array().unwrap().iter();
            let window = windows.find(|it| it["id"] == red).unwrap();
            steps.push(serde_json::from_value::<Rect>(window["drawn"].clone()).unwrap());
            thread::sleep(Duration::from_millis(8));
        }
        desk.settle();
        steps
    };
    let steps = tile(&mut desk);
    assert!(desk.fixture.window("red").tiled);
    assert_eq!(desk.rect(RED), maximized);
    assert!(steps.iter().all(|it| *it == steps[0]), "{steps:?}");
    desk.tap(TILING);
    desk.settle();
    assert_eq!(desk.rect(RED), own);

    // With another one in view it shrinks to its tile and no further.
    desk.tap(MAXIMIZE);
    desk.settle();
    desk.open("green", [0, full, 0, full]);
    let steps = tile(&mut desk);
    assert!(desk.fixture.window("red").tiled && desk.fixture.window("green").tiled);
    let last = *steps.last().unwrap();
    assert!(last[2] < maximized[2] || last[3] < maximized[3]);
    assert!(
        steps.iter().all(|it| it[2] >= last[2] && it[3] >= last[3]),
        "{steps:?}"
    );
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn tiling_ends_with_the_last_window() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    // Turned on where there is nothing yet, it waits for the first window.
    desk.tap(TILING);
    desk.open("red", [full, 0, 0, full]);
    assert!(desk.fixture.window("red").tiled);

    // A carried window may come back, and one that floats is still a window.
    desk.tap(CARRY);
    desk.settle();
    desk.tap(DROP);
    desk.settle();
    assert!(desk.fixture.window("red").tiled);
    desk.tap(TOGGLE);
    desk.open("green", [0, full, 0, full]);
    assert!(desk.fixture.window("green").tiled);

    desk.clients.clear();
    desk.settle();
    desk.open("blue", [0, 0, full, full]);
    assert!(!desk.fixture.window("blue").tiled);

    // Also when the last one goes to another workspace.
    desk.tap(TILING);
    assert!(desk.fixture.window("blue").tiled);
    desk.tap(CARRY);
    super::workspaces::switch(&mut desk.fixture, "winit", 2);
    desk.settle();
    desk.tap(DROP);
    desk.settle();
    super::workspaces::switch(&mut desk.fixture, "winit", 1);
    desk.settle();
    desk.open("white", [full, full, full, full]);
    assert!(!desk.fixture.window("white").tiled);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn a_new_window_splits_the_tile_in_use() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    let red = desk.open("red", [full, 0, 0, full]);
    desk.tap(TILING);
    let green = desk.open("green", [0, full, 0, full]);
    let (left, right) = desk.both();
    beside(left, right);
    for (used, title, rgba, split, other) in [
        (red, "blue", [0, 0, full, full], RED, GREEN),
        (green, "white", [full, full, full, full], GREEN, RED),
    ] {
        desk.focus(used);
        let before = (desk.rect(split), desk.rect(other));
        let new = desk.open(title, rgba);
        assert!(desk.fixture.window(title).tiled);
        assert!(desk.rect(split)[3] < before.0[3], "{title}: the one in use");
        assert_eq!(desk.rect(other), before.1, "{title}: the other one stays");
        desk.focus(new);
        desk.clients.pop();
        desk.settle();
        desk.settle();
        assert_eq!(desk.rect(split), before.0, "{title} closed");
    }
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn the_zoom_from_before_comes_back() {
    let mut desk = Desk::new();
    desk.open("red", [u32::MAX, 0, 0, u32::MAX]);
    let full_size = desk.rect(RED);
    desk.tap(ZOOM_OUT);
    let zoomed_out = desk.rect(RED);
    assert!(zoomed_out[2] < full_size[2]);

    desk.tap(TILING);
    let tile = desk.rect(RED);
    assert!(tile[2] > full_size[2]);
    desk.tap(TILING);
    desk.settle();
    assert_eq!(desk.rect(RED), zoomed_out);

    // Also when a fullscreen window covers it at the time.
    desk.tap(TILING);
    assert_eq!(desk.rect(RED), tile);
    desk.tap(FULLSCREEN);
    desk.settle();
    desk.tap(TILING);
    desk.tap(FULLSCREEN);
    desk.settle();
    assert_eq!(desk.rect(RED), zoomed_out);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn tiles_step_back_for_a_window_that_covers_the_monitor() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    let green = desk.open("green", [0, full, 0, full]);
    let red = desk.open("red", [full, 0, 0, full]);
    let at = center(desk.rect(RED));
    desk.pull(at, (300, 300), true);
    let at = center(desk.rect(GREEN));
    desk.pull(at, (800, 340), true);
    desk.focus(red);
    desk.tap(TILING);
    let tiles = desk.both();
    let of_green = |desk: &Desk| {
        let state = desk.input.state();
        let mut windows = state["windows"].as_array().unwrap().iter();
        windows.find(|it| it["id"] == green).unwrap().clone()
    };
    let told = of_green(&desk)["rect"].clone();
    let shown = |desk: &Desk| -> Rect {
        let window = of_green(desk);
        assert_eq!(window["rect"], told, "apps are not told");
        serde_json::from_value(window["drawn"].clone()).unwrap()
    };
    let tile = shown(&desk);

    for key in [MAXIMIZE, FULLSCREEN] {
        desk.input.key(key, true);
        desk.input.key(key, false);
        let mut steps = Vec::new();
        for _ in 0..80 {
            for client in &mut desk.clients {
                client.queue.roundtrip(&mut client.state).unwrap();
            }
            steps.push(shown(&desk));
            thread::sleep(Duration::from_millis(8));
        }
        let gone = *steps.last().unwrap();
        let mut under_way = steps.iter().filter(|it| it[2] > gone[2] && it[2] < tile[2]);
        let going = *under_way.next().expect("it shrinks step by step");
        assert!(
            gone[2] < going[2] && going[2] < tile[2],
            "{going:?} {gone:?}"
        );
        // On the spot, not pushed aside.
        for rect in [going, gone] {
            let (now, before) = (center(rect), center(tile));
            assert!((now.0 - before.0).abs() <= 1 && (now.1 - before.1).abs() <= 1);
        }
        assert!(!desk.drawn(GREEN));
        desk.tap(key);
        desk.settle();
        assert_eq!(desk.both(), tiles);
        assert_eq!(shown(&desk), tile);
    }
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn a_new_window_floats_on_top_of_one_that_covers_the_monitor() {
    for key in [MAXIMIZE, FULLSCREEN] {
        let mut desk = Desk::new();
        let full = u32::MAX;
        desk.open("green", [0, full, 0, full]);
        desk.tap(TILING);
        let tile = desk.rect(GREEN);
        desk.tap(key);
        desk.settle();

        desk.open("red", [full, 0, 0, full]);
        desk.settle();
        assert!(desk.drawn(RED) && desk.drawn(GREEN));
        let red = desk.fixture.window("red");
        assert!(red.focused && !red.tiled);

        // It keeps floating, and the other returns to its tile.
        let green = desk.fixture.window("green").id;
        desk.focus(green);
        desk.tap(key);
        desk.settle();
        assert!(!desk.fixture.window("red").tiled);
        assert!(desk.fixture.window("green").tiled);
        // The user can still give it a tile.
        desk.focus(red.id);
        desk.tap(TOGGLE);
        assert!(desk.fixture.window("red").tiled);
        assert!(desk.rect(GREEN)[2] < tile[2] || desk.rect(GREEN)[3] < tile[3]);
    }
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn old_contents_fade_into_the_new_size() {
    let mut desk = Desk::with(
        "tiling:\n  min-width 150\n  min-height 100\n  duration-ms 1200\n  curve \"linear\"\nend\n",
    );
    desk.open("red", [u32::MAX, 0, 0, u32::MAX]);
    // Blue as soon as it draws at another size.
    let client = &mut desk.clients[0];
    let handle = client.queue.handle();
    let state = &mut client.state;
    let pixels: pixel::WpSinglePixelBufferManagerV1 = state.registry.as_ref().unwrap().bind(
        state.globals["wp_single_pixel_buffer_manager_v1"],
        1,
        &handle,
        (),
    );
    state.buffer = Some(pixels.create_u32_rgba_buffer(0, 0, u32::MAX, u32::MAX, &handle, ()));

    desk.input.key(TILING, true);
    desk.input.key(TILING, false);
    let mut seen = Vec::new();
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1800) {
        for client in &mut desk.clients {
            client.queue.roundtrip(&mut client.state).unwrap();
        }
        let (pixels, width) = capture_frame_pixels_on(&mut desk.fixture, Some("winit"));
        let height = pixels.len() / 4 / width;
        let middle = (height / 2 * width + width / 2) * 4;
        seen.push((pixels[middle], pixels[middle + 2]));
    }
    let mixed = |(blue, red): &&(u8, u8)| (30..225).contains(blue) && (30..225).contains(red);
    assert!(seen.iter().filter(mixed).count() >= 3, "{seen:?}");
    assert!(
        seen.is_sorted_by_key(|(_, red)| std::cmp::Reverse(*red)),
        "{seen:?}"
    );
    assert_eq!(seen.last(), Some(&(255, 0)));
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn a_sign_counts_the_windows_behind_the_tiles_and_gets_them_back() {
    let mut desk = Desk::with(
        "tiling:\n  min-width 150\n  min-height 100\n  max-tiles 3\nend\nattention:\n  duration-ms 0\n  hover-delay-ms 300\nend\n",
    );
    let sign = |desk: &Desk| {
        let state = desk.input.state();
        let signs = state["behind"].as_array().unwrap().clone();
        assert!(signs.len() <= 1, "only where the tiles are");
        signs.first().map(|sign| {
            let rect: [f64; 4] = std::array::from_fn(|at| sign["rect"][at].as_f64().unwrap());
            let title = sign["title"].as_str().unwrap().to_string();
            (sign["count"].as_u64().unwrap(), title, rect)
        })
    };
    let full = u32::MAX;
    let red = desk.open("red", [full, 0, 0, full]);
    desk.focus(red);
    desk.tap(TILING);
    let green = desk.open("green", [0, full, 0, full]);
    assert!(sign(&desk).is_none());
    desk.focus(green);
    desk.chord(X);
    let (count, title, rect) = sign(&desk).expect("green is behind");
    assert_eq!((count, title.as_str()), (1, "green"));
    // Red fills the space, and the sign is on top of it.
    let (pixels, width) = capture_frame_pixels_on(&mut desk.fixture, Some("winit"));
    let middle = (rect[1] + rect[3] / 2.0) as usize * width + (rect[0] + 4.0) as usize;
    assert_ne!(pixels.as_chunks::<4>().0[middle][..3], RED, "it is drawn");
    desk.focus(red);
    desk.chord(X);
    let (count, title, closed) = sign(&desk).expect("both are");
    assert_eq!((count, title.as_str()), (2, "red"));

    // Resting on it opens it.
    let middle = (closed[0] + closed[3] / 2.0, closed[1] + closed[3] / 2.0);
    desk.input.motion(middle.0, middle.1);
    desk.settle();
    let (_, _, open) = sign(&desk).unwrap();
    assert!(open[2] > closed[2] && open[0] == closed[0], "{open:?}");

    // A click gets one back at a time, and the sign goes with the last.
    for (id, left) in [(red, 1), (green, 0)] {
        desk.input.button(LEFT, true);
        desk.input.button(LEFT, false);
        desk.settle();
        assert_eq!(sign(&desk).map_or(0, |(count, ..)| count), left);
        assert!(desk.drawn(if id == red { RED } else { GREEN }));
    }
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn a_brought_window_finds_its_way_back_from_any_tile() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    desk.open("green", [0, full, 0, full]);
    let own = desk.rect(GREEN);
    super::workspaces::switch(&mut desk.fixture, "winit", 2);
    desk.settle();
    desk.tap(TILING);
    let red = desk.open("red", [full, 0, 0, full]);
    let blue = desk.open("blue", [0, 0, full, full]);
    let before = (desk.rect(RED), desk.rect(BLUE));

    for (name, used) in [("red", red), ("blue", blue)] {
        desk.focus(used);
        desk.tap(BRING);
        desk.tap(ENTER);
        desk.settle();
        assert!(desk.fixture.window("green").tiled, "beside {name}");
        desk.tap(BACK);
        desk.settle();
        assert_eq!((desk.rect(RED), desk.rect(BLUE)), before, "beside {name}");
    }
    super::workspaces::switch(&mut desk.fixture, "winit", 1);
    desk.settle();
    assert_eq!(desk.rect(GREEN), own);
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn a_tile_sent_back_to_another_monitor_lands_on_top_there() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    let green = desk.open("green", [0, full, 0, full]);
    let red = desk.open("red", [full, 0, 0, full]);
    for id in [green, red] {
        place(&mut desk.fixture, id, true);
        desk.settle();
        // One right over the other.
        desk.fixture.ack(Request::Window(WindowRequest::MoveTo {
            x: 300,
            y: 200,
            selector: Some(WindowSelector::Id(id)),
            output: None,
        }));
    }
    desk.focus(red);
    let shown = |desk: &mut Desk, rgb: [u8; 3]| {
        let (pixels, _) = capture_frame_pixels_on(&mut desk.fixture, Some("winit-2"));
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|it| it[..3] == rgb)
            .count()
    };
    let on_top = |desk: &mut Desk| shown(desk, RED) > 0 && shown(desk, GREEN) == 0;
    assert!(on_top(&mut desk));

    desk.input.motion(100.0, 100.0);
    let blue = desk.open("blue", [0, 0, full, full]);
    desk.focus(blue);
    desk.tap(TILING);
    desk.tap(BRING);
    desk.tap(ENTER);
    desk.settle();
    assert!(desk.fixture.window("red").tiled);
    assert_eq!(shown(&mut desk, RED), 0);

    desk.tap(BACK);
    desk.settle();
    assert_eq!(
        desk.fixture.window("red").output.as_deref(),
        Some("winit-2")
    );
    assert!(on_top(&mut desk));
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; tiling with real clients"]
fn a_window_that_opened_as_a_tile_gets_a_size_of_its_own() {
    let mut desk = Desk::new();
    desk.tap(TILING);
    desk.open("red", [u32::MAX, 0, 0, u32::MAX]);
    let tile = desk.rect(RED);

    // Let go of by the tiles, it is smaller and in the same place.
    desk.tap(TOGGLE);
    assert!(!desk.fixture.window("red").tiled);
    let own = desk.rect(RED);
    assert!(own[2] < tile[2] * 3 / 4, "{own:?} from {tile:?}");
    assert!(own[3] < tile[3] * 3 / 4, "{own:?} from {tile:?}");
    let (at, before) = (center(own), center(tile));
    assert!((at.0 - before.0).abs() <= 2 && (at.1 - before.1).abs() <= 2);
    desk.tap(TOGGLE);
    assert_eq!(desk.rect(RED), tile);

    // Pulled out of the drawer where there are no tiles, it has that size
    // before it is let go.
    desk.tap(CARRY);
    super::workspaces::switch(&mut desk.fixture, "winit", 2);
    desk.settle();
    let thumbnail = desk.rect(RED);
    let held = (thumbnail[0] + 10, thumbnail[1] + 10);
    desk.input.motion(held.0.into(), held.1.into());
    desk.input.button(LEFT, true);
    desk.input.motion((held.0 - 40).into(), held.1.into());
    desk.input.motion(300.0, 200.0);
    desk.settle();
    let pulled = desk.rect(RED);
    assert_eq!(pulled[2..], own[2..]);
    desk.input.button(LEFT, false);
    desk.settle();
    assert_eq!(desk.rect(RED), pulled);
}
