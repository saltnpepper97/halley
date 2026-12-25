//! A window whose app asks for attention is drawn in its own colour until it is
//! focused, on a hidden workspace too. Out of sight, it has an icon in a corner.
use super::fullscreen_multi_output::{Input, place};
use super::workspaces::{bounds, switch};
use super::*;
use x11rb::protocol::xproto::{ClientMessageEvent, EventMask};

// Captured pixels are blue first.
const ATTENTION: [u8; 3] = [0x56, 0x34, 0x12];

#[test]
#[ignore = "requires Wayland, XWayland and HALLEY_TEST_WINIT_SERVER; attention with real clients"]
fn windows_that_ask_for_attention_show_it_until_focused() {
    let mut fixture = Fixture::with_two_outputs(
        "animations:\n  enabled false\nend\nattention:\n  enabled false\nend\ndecorations:\n  border:\n    colour-attention \"#123456\"\n  end\n  titlebars:\n    colour-attention \"#123456\"\n  end\nend\n",
    );
    let (x11, _) = RustConnection::connect(Some(&fixture.display)).unwrap();
    let window = x11_window(&x11, "calling");
    let calling = fixture.window("calling").id;
    place(&mut fixture, calling, false);
    let full = u32::MAX;
    let (_queue, _green) = native_window_named(&fixture, "green", "test.green", [0, full, 0, full]);
    let green = fixture.window("green").id;
    place(&mut fixture, green, false);
    request_native_focus(&mut fixture, green);
    let atom = |name: &[u8]| {
        let cookie = x11.intern_atom(false, name).unwrap();
        cookie.reply().unwrap().atom
    };
    let state = atom(b"_NET_WM_STATE");
    let attention = atom(b"_NET_WM_STATE_DEMANDS_ATTENTION");
    let ask = |wanted: u32| {
        x11.send_event(
            false,
            x11.setup().roots[0].root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            ClientMessageEvent::new(32, window, state, [wanted, attention, 0, 1, 0]),
        )
        .unwrap();
        x11.flush().unwrap();
    };
    let shows = |fixture: &mut Fixture, wanted: bool| {
        wait_for("the attention colour", || {
            (bounds(fixture, ATTENTION).is_some() == wanted).then_some(())
        });
    };

    // It is in sight and stays where it is, without taking focus.
    shows(&mut fixture, false);
    ask(1);
    shows(&mut fixture, true);
    assert!(fixture.window("green").focused);
    // Until the app takes it back, or the user looks.
    ask(0);
    shows(&mut fixture, false);
    ask(1);
    shows(&mut fixture, true);
    request_native_focus(&mut fixture, calling);
    shows(&mut fixture, false);
    // The focused window has nothing to ask for.
    ask(1);
    thread::sleep(Duration::from_millis(200));
    request_native_focus(&mut fixture, green);
    shows(&mut fixture, false);

    // Asked for while hidden, it still shows once its workspace does.
    switch(&mut fixture, "winit", 2);
    ask(0);
    ask(1);
    thread::sleep(Duration::from_millis(200));
    assert_eq!(bounds(&mut fixture, ATTENTION), None);
    switch(&mut fixture, "winit", 1);
    shows(&mut fixture, true);
    assert!(fixture.window("green").focused);
}

const LEFT: u32 = 272;
const RIGHT: u32 = 273;
const FULLSCREEN: u32 = 68; // F10

#[test]
#[ignore = "requires Wayland, XWayland and HALLEY_TEST_WINIT_SERVER; attention with real clients"]
fn windows_out_of_sight_that_ask_for_attention_get_an_icon() {
    let mut fixture = Fixture::with_two_outputs(
        "attention:\n  duration-ms 0\n  hover-delay-ms 300\nend\ndecorations:\n  border:\n    colour-attention \"#123456\"\n  end\nend\n",
    );
    let input = Input::new(&fixture);
    let (x11, _) = RustConnection::connect(Some(&fixture.display)).unwrap();
    let full = u32::MAX;
    let open = |fixture: &mut Fixture, title: &str| {
        let window = x11_window(&x11, title);
        let id = fixture.window(title).id;
        place(fixture, id, false);
        (window, id)
    };
    let (first, first_id) = open(&mut fixture, "first");
    let (second, second_id) = open(&mut fixture, "second");
    let atom = |name: &[u8]| {
        let cookie = x11.intern_atom(false, name).unwrap();
        cookie.reply().unwrap().atom
    };
    let state = atom(b"_NET_WM_STATE");
    let attention = atom(b"_NET_WM_STATE_DEMANDS_ATTENTION");
    let ask = |window: u32, wanted: u32| {
        x11.send_event(
            false,
            x11.setup().roots[0].root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            ClientMessageEvent::new(32, window, state, [wanted, attention, 0, 1, 0]),
        )
        .unwrap();
        x11.flush().unwrap();
    };
    let icons = |wanted: &[u64]| {
        wait_for(&format!("icons for {wanted:?}"), || {
            let state = input.state();
            let signs = state["attention"].as_array().unwrap().clone();
            let ids = signs.iter().map(|sign| sign["id"].as_u64().unwrap());
            (ids.collect::<Vec<_>>() == wanted).then_some(signs)
        })
    };
    let rect = |sign: &serde_json::Value| -> [f64; 4] {
        std::array::from_fn(|at| sign["rect"][at].as_f64().unwrap())
    };
    let aim = |sign: &serde_json::Value| {
        let [x, y, _, h] = rect(sign);
        input.motion(x + h / 2.0, y + h / 2.0);
    };
    let click = |button: u32| {
        input.button(button, true);
        input.button(button, false);
    };

    for (id, x) in [(first_id, 100), (second_id, 500)] {
        fixture.ack(Request::Window(WindowRequest::MoveTo {
            x,
            y: 100,
            selector: Some(WindowSelector::Id(id)),
            output: None,
        }));
    }

    // In sight, the border is enough.
    request_native_focus(&mut fixture, second_id);
    ask(first, 1);
    thread::sleep(Duration::from_millis(300));
    icons(&[]);
    ask(first, 0);

    // Elsewhere, they line up in the corner by who asked first.
    switch(&mut fixture, "winit", 2);
    let (_queue, _green) = native_window_named(&fixture, "green", "test.green", [0, full, 0, full]);
    let green = fixture.window("green").id;
    ask(second, 1);
    icons(&[second_id]);
    ask(first, 1);
    let signs = icons(&[second_id, first_id]);
    let (one, two) = (rect(&signs[0]), rect(&signs[1]));
    assert_eq!(one[2], one[3], "just an icon");
    assert_eq!(two[0], one[0] + one[2] + 8.0);
    assert!(bounds(&mut fixture, ATTENTION).is_some(), "it is drawn");
    assert!(fixture.window("green").focused, "nobody is taken anywhere");

    // Resting on one opens it, and the next one makes room.
    aim(&signs[0]);
    thread::sleep(Duration::from_millis(100));
    assert_eq!(rect(&icons(&[second_id, first_id])[0]), one);
    let opened = wait_for("the icon to open", || {
        let signs = icons(&[second_id, first_id]);
        (rect(&signs[0])[2] > one[2]).then_some(signs)
    });
    assert_eq!(rect(&opened[0])[0], one[0], "the icon stays put");
    assert!(rect(&opened[1])[0] > two[0]);
    assert_eq!(opened[0]["title"], "second");
    input.motion(600.0, 300.0);
    wait_for("the icon to close", || {
        (rect(&icons(&[second_id, first_id])[0]) == one).then_some(())
    });

    // Fullscreen has none, and gives them back.
    request_native_focus(&mut fixture, green);
    input.key(FULLSCREEN, true);
    input.key(FULLSCREEN, false);
    icons(&[]);
    input.key(FULLSCREEN, true);
    input.key(FULLSCREEN, false);
    let signs = icons(&[second_id, first_id]);

    // Waved away, it stays away until the app asks again.
    aim(&signs[0]);
    click(RIGHT);
    icons(&[first_id]);
    assert!(fixture.window("green").focused);
    thread::sleep(Duration::from_millis(200));
    icons(&[first_id]);
    ask(second, 1);
    let signs = icons(&[first_id, second_id]);

    // A click goes there. What is in sight then needs no icon.
    aim(&signs[1]);
    click(LEFT);
    wait_for("the window that asked", || {
        fixture.window("second").focused.then_some(())
    });
    icons(&[]);
}
