//! Decay with real clients: what is drawn while typing, and that using the
//! mouse puts every window back exactly as it was.
use super::fullscreen_multi_output::{Input, place};
use super::workspaces::bounds;
use super::*;

// Captured pixels are blue first.
const RED: [u8; 3] = [0, 0, 255];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [255, 0, 0];

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; decay with real clients"]
fn typing_decays_unused_windows_and_the_mouse_brings_them_back() {
    let mut fixture = Fixture::with_two_outputs(
        "animations:\n  window-open:\n    enabled false\n  end\n  window-move:\n    enabled false\n  end\nend\ndecay:\n  delay-seconds 1\n  min-keys 3\n  duration-ms 200\nend\n",
    );
    let input = Input::new(&fixture);
    let full = u32::MAX;
    // Least to most recently used, side by side.
    let mut clients = Vec::new();
    for (title, rgba, x) in [
        ("red", [full, 0, 0, full], -400),
        ("green", [0, full, 0, full], -100),
        ("blue", [0, 0, full, full], 200),
    ] {
        clients.push(native_window_named(
            &fixture,
            title,
            &format!("halley.test.{title}"),
            rgba,
        ));
        let id = fixture.window(title).id;
        place(&mut fixture, id, false);
        request_native_focus(&mut fixture, id);
        let centre = input.state()["windows"][0]["view"].clone();
        fixture.ack(Request::Window(WindowRequest::MoveTo {
            x: centre[0].as_f64().unwrap() as i32 + x,
            y: centre[1].as_f64().unwrap() as i32,
            selector: Some(WindowSelector::Id(id)),
            output: None,
        }));
    }
    input.motion(5.0, 5.0);
    thread::sleep(Duration::from_millis(300));
    let home = [RED, GREEN, BLUE].map(|colour| bounds(&mut fixture, colour).expect("drawn"));
    let windows = fixture.windows();

    let type_key = || {
        input.key(30, true);
        input.key(30, false);
    };
    type_key();
    type_key();
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(
        bounds(&mut fixture, RED),
        Some(home[0]),
        "two keys are not enough"
    );

    type_key();
    wait_for("the unused window to become a card", || {
        bounds(&mut fixture, RED).is_none().then_some(())
    });
    thread::sleep(Duration::from_millis(300));
    assert_eq!(
        bounds(&mut fixture, GREEN),
        Some(home[1]),
        "the previous one stays"
    );
    let grown = bounds(&mut fixture, BLUE).unwrap();
    assert!(grown[2] > home[2][2] && grown[0] < home[2][0], "{grown:?}");
    assert_eq!(
        format!("{:?}", fixture.windows()),
        format!("{windows:?}"),
        "nothing really moved"
    );

    // Typing on leaves it alone, and a nudge is not using the mouse.
    type_key();
    input.motion(6.0, 5.0);
    thread::sleep(Duration::from_millis(400));
    assert_eq!(bounds(&mut fixture, RED), None);

    input.motion(20.0, 20.0);
    thread::sleep(Duration::from_millis(500));
    let back = [RED, GREEN, BLUE].map(|colour| bounds(&mut fixture, colour).expect("drawn"));
    assert_eq!(back, home);
}
