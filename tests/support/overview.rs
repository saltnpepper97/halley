//! The overview with a real client: a shell asks for the frame, the desktop shrinks
//! into it, clicks land on what is shown, and it is gone with the shell.
use super::fullscreen_multi_output::{Input, place};
use super::workspaces::bounds;
use super::*;
use halley_ipc::{
    ApiEvent, Connection, EventTopic, Margins, OverviewInfo, OverviewRequest, OverviewRoom,
    OverviewState as State, WindowState,
};

// Captured pixels are blue first.
const RED: [u8; 3] = [0, 0, 255];
const SURROUND: [u8; 3] = [48, 32, 16];
const LEFT: u32 = 272;

fn settle() {
    thread::sleep(Duration::from_millis(700));
}

fn asked(fixture: &Fixture, margins: Margins) -> Connection {
    let socket = fixture.path.join("halley/halley.sock");
    let mut shell = Connection::connect_to(&socket).unwrap();
    let request = Request::Overview(OverviewRequest::Frame(OverviewRoom {
        margins,
        outputs: Vec::new(),
    }));
    let answer = shell.request(&request, &[]).unwrap().response;
    assert!(matches!(answer, Response::Ack), "{answer:?}");
    shell
}

fn set(fixture: &mut Fixture, open: bool) {
    fixture.ack(Request::Overview(OverviewRequest::Set { open: Some(open) }));
    settle();
}

fn click(input: &Input, x: f64, y: f64) {
    input.motion(x, y);
    input.button(LEFT, true);
    input.button(LEFT, false);
    settle();
}

fn pixel(fixture: &mut Fixture, x: usize, y: usize) -> [u8; 3] {
    let (pixels, width) = capture_frame_pixels_on(fixture, Some("winit"));
    let at = (y * width + x) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; the overview with real clients"]
fn overview_shrinks_the_desktop_while_a_shell_asks_and_clicks_reach_it() {
    let mut fixture = Fixture::with_two_outputs(
        "overview:\n  background-colour \"#102030\"\n  radius 20\n  duration-ms 200\nend\n",
    );
    let input = Input::new(&fixture);
    let full = u32::MAX;
    let (_queue, _red) = native_window_named(&fixture, "red", "test.red", [full, 0, 0, full]);
    let red = fixture.window("red").id;
    place(&mut fixture, red, false);
    input.motion(5.0, 5.0);
    settle();
    let home = bounds(&mut fixture, RED).expect("drawn");

    // Without a shell it is zoom to fit, and nothing goes around it.
    set(&mut fixture, true);
    assert_ne!(pixel(&mut fixture, 3, 3), SURROUND);
    set(&mut fixture, false);
    assert_eq!(bounds(&mut fixture, RED), Some(home));

    let socket = fixture.path.join("halley/halley.sock");
    let mut events = Connection::connect_to(&socket).unwrap();
    let request = Request::Subscribe(halley_ipc::SubscribeRequest {
        api_version: halley_ipc::HALLEY_API_VERSION,
        topics: vec![EventTopic::Overview],
    });
    events.request(&request, &[]).unwrap();
    events
        .set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    let mut heard = || {
        let mut heard = Vec::<OverviewInfo>::new();
        while let Ok(envelope) = events.receive() {
            let Response::Event(ApiEvent::OverviewChanged { overview, .. }) = envelope.response
            else {
                panic!("another event");
            };
            heard.push(overview);
        }
        heard
    };
    let first = heard();
    assert_eq!(first.len(), 2, "one for each monitor");
    assert!(first.iter().all(|info| info.state == State::Closed));
    let states = |heard: &[OverviewInfo]| {
        assert!(heard.iter().all(|info| info.output == "winit"));
        heard.iter().map(|info| info.state).collect::<Vec<_>>()
    };

    // It shrinks into the frame it announced, with the colour around it.
    let margins = Margins {
        top: 60,
        right: 100,
        bottom: 60,
        left: 200,
    };
    let shell = asked(&fixture, margins);
    set(&mut fixture, true);
    let opened = heard();
    assert_eq!(states(&opened), [State::Opening, State::Open]);
    assert_eq!(opened[0].frame, opened[1].frame);
    assert_eq!(
        (opened[0].duration_ms, opened[0].curve.is_some()),
        (200, true)
    );
    let frame = opened[1].frame;
    assert!(frame.x >= 200 && frame.y >= 60, "{frame:?}");
    let shown = bounds(&mut fixture, RED).expect("in the frame");
    let screen = fixture.window("red").screen.unwrap();
    assert!(
        (shown[0] as i32 - screen.x).abs() <= 3,
        "{shown:?} {screen:?}"
    );
    assert!(
        (shown[2] as i32 - screen.width).abs() <= 6,
        "{shown:?} {screen:?}"
    );
    assert!(shown[0] as i32 >= frame.x && shown[1] as i32 >= frame.y);
    let (left, top) = (frame.x as usize, frame.y as usize);
    let (right, bottom) = (left + frame.width as usize, top + frame.height as usize);
    for (x, y) in [
        (3, 3),
        (left - 3, (top + bottom) / 2),
        (right + 3, (top + bottom) / 2),
        ((left + right) / 2, bottom + 3),
        // The corner is round.
        (left + 1, top + 1),
        (right - 2, bottom - 2),
    ] {
        assert_eq!(pixel(&mut fixture, x, y), SURROUND, "at {x}, {y}");
    }
    assert_ne!(pixel(&mut fixture, left + 3, (top + bottom) / 2), SURROUND);

    // It stays through a workspace switch, and the window is in the frame again after.
    for number in [2, 1] {
        super::workspaces::switch(&mut fixture, "winit", number);
        settle();
        assert_eq!(pixel(&mut fixture, 3, 3), SURROUND);
    }
    assert_eq!(bounds(&mut fixture, RED), Some(shown));
    assert!(heard().is_empty(), "nothing about it changed");

    // A click around it goes back to the view from before.
    click(&input, 10.0, 10.0);
    assert_eq!(states(&heard()), [State::Closing, State::Closed]);
    assert_eq!(bounds(&mut fixture, RED), Some(home));

    // A click on the window goes to it.
    set(&mut fixture, true);
    click(
        &input,
        shown[0] as f64 + shown[2] as f64 / 2.0,
        shown[1] as f64 + 10.0,
    );
    assert!(fixture.window("red").focused);
    assert_eq!(heard().last().unwrap().state, State::Closed);
    assert_ne!(pixel(&mut fixture, 3, 3), SURROUND);

    // A fullscreen window shrinks as well, and stays fullscreen.
    fixture.ack(Request::Window(WindowRequest::SetState {
        state: WindowState::Fullscreen,
        on: Some(true),
        selector: Some(WindowSelector::Id(red)),
        output: None,
    }));
    settle();
    set(&mut fixture, true);
    assert_eq!(pixel(&mut fixture, 3, 3), SURROUND);
    let covering = bounds(&mut fixture, RED).expect("in the frame");
    assert!(covering[0] as i32 >= frame.x - 1, "{covering:?} {frame:?}");
    heard();

    // Another shell takes over with its own room, and the first may leave.
    let wider = Margins {
        left: 300,
        ..margins
    };
    let other = asked(&fixture, wider);
    drop(shell);
    thread::sleep(Duration::from_millis(1500));
    let moved = heard();
    assert_eq!(moved.last().unwrap().state, State::Open);
    assert!(moved.last().unwrap().frame.x >= 300, "{moved:?}");

    // With the last shell gone it closes by itself.
    drop(other);
    thread::sleep(Duration::from_millis(1700));
    assert_eq!(heard().last().unwrap().state, State::Closed);
    assert_ne!(pixel(&mut fixture, 3, 3), SURROUND);
}
