//! Joining with real clients: two windows become one rectangle, stay one
//! through every change, and come apart where they are.
use super::fullscreen_multi_output::{Input, place};
use super::*;

// Captured pixels are blue first.
const RED: [u8; 3] = [0, 0, 255];
const GREEN: [u8; 3] = [0, 255, 0];

const JOIN: u32 = 119; // Pause
const SWAP: u32 = 104; // Page Up
const ROTATE: u32 = 109; // Page Down
const EQUALIZE: u32 = 111; // Delete
const WIDER: u32 = 66; // F8
const TALLER: u32 = 67; // F9
const MAXIMIZE: u32 = 62; // F4
const CARRY: u32 = 59; // F1
const DROP: u32 = 60; // F2
const FULLSCREEN: u32 = 68; // F10
const BRING: u32 = 87; // F11
const BRING_BACK: u32 = 110; // Insert
const ENTER: u32 = 28;
const ESCAPE: u32 = 1;
const MOD: u32 = 56; // Alt
const LEFT: u32 = 272;
const A: u32 = 30;
const RIGHT: u32 = 106;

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
        let fixture = Fixture::with_two_outputs("");
        let input = Input::new(&fixture);
        Self {
            fixture,
            input,
            clients: Vec::new(),
        }
    }

    fn open(&mut self, title: &str, rgba: [u32; 4]) -> u64 {
        let (queue, mut state) =
            native_window_named(&self.fixture, title, &format!("test.{title}"), rgba);
        state.resize_for_configures = true;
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

    /// Drag the window at `rect` with the modifier held.
    fn drag(&mut self, rect: Rect, by: (i32, i32)) {
        let (x, y) = (rect[0] + rect[2] / 2, rect[1] + rect[3] / 2);
        self.input.motion(x.into(), y.into());
        self.input.key(MOD, true);
        self.input.button(LEFT, true);
        self.input
            .motion((x + by.0 / 2).into(), (y + by.1 / 2).into());
        self.settle();
        self.input.motion((x + by.0).into(), (y + by.1).into());
        self.input.button(LEFT, false);
        self.input.key(MOD, false);
        self.settle();
    }

    fn rect(&mut self, rgb: [u8; 3]) -> Rect {
        let (pixels, width) = capture_frame_pixels_on(&mut self.fixture, Some("winit"));
        let mut found: Option<Rect> = None;
        for (index, pixel) in pixels.chunks_exact(4).enumerate() {
            if pixel[..3] == rgb {
                let (x, y) = ((index % width) as i32, (index / width) as i32);
                let [left, top, right, bottom] = found.unwrap_or([x, y, x, y]);
                found = Some([left.min(x), top.min(y), right.max(x), bottom.max(y)]);
            }
        }
        let [left, top, right, bottom] = found.expect("drawn");
        [left, top, right + 1 - left, bottom + 1 - top]
    }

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

fn above(top: Rect, bottom: Rect) -> i32 {
    assert_eq!(
        (top[0], top[2]),
        (bottom[0], bottom[2]),
        "{top:?} {bottom:?}"
    );
    bottom[1] - top[1] - top[3]
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; join with real clients"]
fn joined_windows_stay_one_through_every_change() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    desk.open("green", [0, full, 0, full]);
    let red = desk.open("red", [full, 0, 0, full]);
    request_native_focus(&mut desk.fixture, red);
    desk.settle();
    // It covers the green one, which could not be chosen then.
    let covering = desk.rect(RED);
    desk.drag(covering, (-130, -70));
    let before = desk.both();

    // Looking around changes nothing.
    desk.tap(JOIN);
    desk.tap(A);
    desk.tap(ESCAPE);
    assert_eq!(desk.both(), before);

    // The focused window stays. The other comes to its right.
    desk.tap(JOIN);
    desk.tap(A);
    desk.tap(RIGHT);
    let (left, right) = desk.both();
    assert_eq!(left, before.0);
    let gap = beside(left, right);
    assert!(gap >= 0);
    assert!(desk.fixture.window("red").focused);

    desk.tap(WIDER);
    let (wider, narrower) = desk.both();
    assert!(wider[2] > left[2] && narrower[2] < right[2]);
    assert_eq!(beside(wider, narrower), gap);
    assert_eq!(narrower[0] + narrower[2], right[0] + right[2]);

    desk.tap(SWAP);
    let (red_now, green_now) = desk.both();
    assert_eq!(beside(green_now, red_now), gap);
    assert_eq!((red_now[2], green_now[2]), (wider[2], narrower[2]));
    assert_eq!(green_now[0], left[0]);

    // Too low for one above the other, so it says so and stays.
    desk.tap(ROTATE);
    beside(desk.rect(GREEN), desk.rect(RED));
    for _ in 0..6 {
        desk.tap(TALLER);
    }
    let (red_now, green_now) = desk.both();
    assert!(red_now[3] > left[3]);
    assert_eq!(beside(green_now, red_now), gap);
    // The message is gone by now, and the turned pair fills the same place.
    desk.tap(ROTATE);
    let (red_now, green_now) = desk.both();
    assert_eq!(above(green_now, red_now), gap);
    desk.tap(ROTATE);
    desk.tap(EQUALIZE);
    let (red_now, green_now) = desk.both();
    assert_eq!(beside(green_now, red_now), gap);
    assert!((red_now[2] - green_now[2]).abs() <= 1);

    // Moving one moves both.
    desk.drag(red_now, (40, 30));
    let (red_moved, green_moved) = desk.both();
    assert_ne!(red_moved, red_now);
    assert_eq!(beside(green_moved, red_moved), gap);

    // The space between them drags the divider, with no key held.
    let (x, y) = (red_moved[0] - gap / 2, red_moved[1] + red_moved[3] / 2);
    desk.input.motion(x.into(), y.into());
    desk.settle();
    desk.input.button(LEFT, true);
    desk.input.motion((x - 20).into(), y.into());
    desk.settle();
    desk.input.button(LEFT, false);
    desk.settle();
    let (red_wide, green_slim) = desk.both();
    assert_eq!(beside(green_slim, red_wide), gap);
    assert_eq!(green_slim[..2], green_moved[..2]);
    assert!((green_moved[2] - green_slim[2] - 20).abs() <= 1);

    // Maximized as one, sharing the monitor. Joining is out of the question.
    desk.tap(MAXIMIZE);
    let (red_large, green_large) = desk.both();
    assert_eq!(beside(green_large, red_large), gap);
    assert!(red_large[3] > red_wide[3] && green_large[2] > green_slim[2]);
    desk.tap(WIDER);
    desk.tap(SWAP);
    desk.tap(ROTATE);
    let (red_turned, green_turned) = desk.both();
    assert_eq!(above(red_turned, green_turned), gap);
    assert_eq!(red_turned[2], red_large[0] + red_large[2] - green_large[0]);
    desk.tap(ROTATE);
    desk.tap(SWAP);
    let (red_large, green_large) = desk.both();
    assert_eq!(beside(green_large, red_large), gap);
    desk.tap(JOIN);
    assert_eq!(desk.both(), (red_large, green_large));
    desk.tap(MAXIMIZE);
    desk.settle();
    let (red_back, green_back) = desk.both();
    assert_eq!(beside(green_back, red_back), gap);
    assert_eq!(green_back[..2], green_slim[..2], "the same place");
    assert_eq!(
        red_back[0] + red_back[2],
        red_wide[0] + red_wide[2],
        "the same size as a whole"
    );

    // Carried and put down as one.
    desk.tap(CARRY);
    desk.settle();
    assert!(!desk.fixture.window("red").visible && !desk.fixture.window("green").visible);
    desk.tap(DROP);
    desk.settle();
    desk.settle();
    let (red_down, green_down) = desk.both();
    assert_eq!(beside(green_down, red_down), gap);
    assert_eq!((red_down[2], green_down[2]), (red_back[2], green_back[2]));

    // Apart again, they stay where they are and get their own sizes back.
    desk.tap(JOIN);
    desk.settle();
    let green_alone = desk.rect(GREEN);
    let red_alone = desk.rect(RED);
    assert_eq!(red_alone[..2], red_down[..2]);
    assert_eq!(red_alone[2..], before.0[2..]);
    assert_eq!(green_alone[..2], green_down[..2]);
}

/// The one left behind gets the monitor, and its own place back after that.
#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; join with real clients"]
fn closing_one_of_a_maximized_pair_leaves_the_other_whole() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    desk.open("green", [0, full, 0, full]);
    desk.open("red", [full, 0, 0, full]);
    let covering = desk.rect(RED);
    desk.drag(covering, (-130, -70));
    let own = desk.rect(RED);
    for key in [JOIN, A, RIGHT, MAXIMIZE] {
        desk.tap(key);
    }
    let (red, green) = desk.both();
    beside(red, green);
    drop(desk.clients.remove(0));
    desk.settle();
    desk.settle();
    let alone = desk.rect(RED);
    assert_eq!(alone[..2], red[..2]);
    assert_eq!(alone[2], green[0] + green[2] - red[0], "all of the monitor");
    desk.tap(MAXIMIZE);
    desk.settle();
    assert_eq!(desk.rect(RED), own);
}

/// Fullscreen, other monitors and Bring leave the two together.
#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; join with real clients"]
fn a_pair_stays_together_wherever_it_goes() {
    let mut desk = Desk::new();
    let full = u32::MAX;
    desk.open("green", [0, full, 0, full]);
    desk.open("red", [full, 0, 0, full]);
    let covering = desk.rect(RED);
    desk.drag(covering, (-130, -70));
    for key in [JOIN, A, RIGHT] {
        desk.tap(key);
    }
    let pair = desk.both();
    let gap = beside(pair.0, pair.1);
    let [red_id, green_id] = ["red", "green"].map(|title| desk.fixture.window(title).id);
    assert_eq!(desk.fixture.window("red").joined_with, Some(green_id));
    assert_eq!(desk.fixture.window("green").joined_with, Some(red_id));

    desk.tap(FULLSCREEN);
    desk.settle();
    assert!(desk.rect(RED)[2] > pair.0[2] + pair.1[2] + gap);
    // It is not the moment for changes, which would not fit it later.
    desk.tap(SWAP);
    desk.tap(FULLSCREEN);
    desk.settle();
    assert_eq!(desk.both(), pair);

    for (direction, output) in [
        (halley_ipc::ControlDirection::Right, "winit-2"),
        (halley_ipc::ControlDirection::Left, "winit"),
    ] {
        desk.fixture.ack(Request::Control(
            halley_ipc::ControlRequest::WindowTransfer(direction),
        ));
        desk.settle();
        for title in ["red", "green"] {
            let info = desk.fixture.window(title);
            assert_eq!(info.output.as_deref(), Some(output), "{title}");
        }
    }
    let home = desk.both();
    assert_eq!(beside(home.0, home.1), gap);

    // Brought from another workspace, and sent back.
    super::workspaces::switch(&mut desk.fixture, "winit", 2);
    desk.settle();
    desk.tap(BRING);
    desk.tap(ENTER);
    desk.settle();
    let here = desk.both();
    assert_eq!(beside(here.0, here.1), gap);
    assert_eq!(desk.fixture.window("green").workspace, 2);
    desk.tap(BRING_BACK);
    super::workspaces::switch(&mut desk.fixture, "winit", 1);
    desk.settle();
    desk.settle();
    assert_eq!(desk.both(), home);

    // It is still a join, with everything that belongs to one.
    desk.tap(SWAP);
    let (red, green) = desk.both();
    assert_eq!(beside(green, red), gap);
}
