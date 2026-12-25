//! A window whose app asks for attention is drawn in its own colour until it is
//! focused, on a hidden workspace too.
use super::fullscreen_multi_output::place;
use super::workspaces::{bounds, switch};
use super::*;
use x11rb::protocol::xproto::{ClientMessageEvent, EventMask};

// Captured pixels are blue first.
const ATTENTION: [u8; 3] = [0x56, 0x34, 0x12];

#[test]
#[ignore = "requires Wayland, XWayland and HALLEY_TEST_WINIT_SERVER; attention with real clients"]
fn windows_that_ask_for_attention_show_it_until_focused() {
    let mut fixture = Fixture::with_two_outputs(
        "animations:\n  enabled false\nend\ndecorations:\n  border:\n    colour-attention \"#123456\"\n  end\n  titlebars:\n    colour-attention \"#123456\"\n  end\nend\n",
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
