//! The starter's Mod+drag bindings, on every monitor.
use super::fullscreen_multi_output::Input;
use super::*;

/// Nested sessions use Alt as the mod key, leaving Super to the host desktop.
const MOD: u32 = 56;
const LEFT: u32 = 272;
const RIGHT: u32 = 273;

fn rect(input: &Input, id: u64) -> [i64; 4] {
    let state = input.state();
    let window = state["windows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|window| window["id"] == id)
        .unwrap();
    std::array::from_fn(|index| window["client_geometry"][index].as_i64().unwrap())
}

#[test]
#[ignore = "requires Wayland, XWayland and HALLEY_TEST_WINIT_SERVER"]
fn mod_drag_moves_and_resizes_the_focused_window_on_each_monitor() {
    let mut fixture = Fixture::with_output_layout("0,0,1280,0");
    let input = Input::new(&fixture);
    for (index, origin) in [0.0, 1280.0].into_iter().enumerate() {
        // New windows open on the monitor the pointer selected.
        input.motion(origin + 20.0, 20.0);
        input.button(LEFT, true);
        input.button(LEFT, false);
        let title = format!("Mouse binds {index}");
        let (mut queue, mut client) = native_window_named(
            &fixture,
            &title,
            "halley.test.mouse-binds",
            [u32::MAX, 0, 0, u32::MAX],
        );
        client.resize_for_configures = true;
        let id = fixture.window(&title).id;
        let before = rect(&input, id);
        let grip = (
            (before[0] + before[2] * 3 / 4) as f64,
            (before[1] + before[3] * 3 / 4) as f64,
        );

        input.motion(grip.0, grip.1);
        input.key(MOD, true);
        let pressed = input.button(LEFT, true);
        assert_eq!(pressed["moving"], true, "monitor {index}: {pressed}");
        assert_eq!(pressed["focused"], id);
        input.motion(grip.0 + 60.0, grip.1 + 40.0);
        input.button(LEFT, false);
        let moved = rect(&input, id);
        assert_eq!(
            moved,
            [before[0] + 60, before[1] + 40, before[2], before[3]],
            "monitor {index}"
        );

        let pressed = input.button(RIGHT, true);
        assert_eq!(pressed["resizing"], true, "monitor {index}: {pressed}");
        input.motion(grip.0 + 120.0, grip.1 + 90.0);
        input.button(RIGHT, false);
        input.key(MOD, false);
        wait_for("Mod+right-drag resizes the client", || {
            queue.roundtrip(&mut client).unwrap();
            let current = rect(&input, id);
            (current[2] > moved[2] && current[3] > moved[3]).then_some(())
        });
    }
}
