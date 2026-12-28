//! Launchers fade in and out, and bars stay still.
use super::*;

const LONG: u64 = 1600;

/// Connect an app with one red panel in the corner of the monitor.
fn panel(
    fixture: &Fixture,
    keyboard: layer_surface::KeyboardInteractivity,
    zone: i32,
) -> (
    wayland_client::EventQueue<NativeState>,
    NativeState,
    layer_surface::ZwlrLayerSurfaceV1,
) {
    let (mut queue, mut state) = native_connection(fixture);
    let handle = queue.handle();
    let registry = state.registry.as_ref().unwrap().clone();
    let compositor: wl_compositor::WlCompositor =
        registry.bind(state.globals["wl_compositor"], 6, &handle, ());
    let pixels: pixel::WpSinglePixelBufferManagerV1 = registry.bind(
        state.globals["wp_single_pixel_buffer_manager_v1"],
        1,
        &handle,
        (),
    );
    let viewporter: wp_viewporter::WpViewporter =
        registry.bind(state.globals["wp_viewporter"], 1, &handle, ());
    let shell: layer_shell::ZwlrLayerShellV1 =
        registry.bind(state.globals["zwlr_layer_shell_v1"], 4, &handle, ());
    let surface = compositor.create_surface(&handle, ());
    let viewport = viewporter.get_viewport(&surface, &handle, ());
    viewport.set_destination(200, 200);
    let layer = shell.get_layer_surface(
        &surface,
        None,
        layer_shell::Layer::Overlay,
        "halley-panel-test".into(),
        &handle,
        (),
    );
    layer.set_size(200, 200);
    layer.set_anchor(layer_surface::Anchor::Top | layer_surface::Anchor::Left);
    layer.set_keyboard_interactivity(keyboard);
    layer.set_exclusive_zone(zone);
    state.buffer = Some(pixels.create_u32_rgba_buffer(u32::MAX, 0, 0, u32::MAX, &handle, ()));
    state.surface = Some(surface.clone());
    surface.commit();
    queue.roundtrip(&mut state).unwrap();
    queue.roundtrip(&mut state).unwrap();
    (queue, state, layer)
}

/// How wide the red is, and how strong in its middle.
fn red(fixture: &mut Fixture) -> (usize, u8) {
    let (pixels, width) = capture_frame_pixels(fixture);
    let row = &pixels.as_chunks::<4>().0[100 * width..100 * width + 220];
    let reddish = |pixel: &[u8; 4]| pixel[2] > pixel[1].saturating_add(40);
    (
        row.iter().filter(|pixel| reddish(pixel)).count(),
        row[100][2].saturating_sub(row[100][1]),
    )
}

#[test]
#[ignore = "requires a Wayland desktop and XWayland; starts an isolated nested compositor"]
fn a_launcher_fades_in_and_out_and_a_bar_stays_still() {
    let mut fixture = Fixture::with_config(&format!(
        "animations:\n  panel:\n    scale 0.5\n    open-duration-ms {LONG}\n    close-duration-ms {LONG}\n    curve \"linear\"\n  end\nend\n"
    ));
    let part = Duration::from_millis(LONG / 2);
    let halfway = |fixture: &mut Fixture, what: &str| {
        let (width, strength) = red(fixture);
        assert!((110..195).contains(&width), "{what}: {width} wide");
        assert!((60..235).contains(&strength), "{what}: {strength} strong");
    };

    for destroyed in [false, true] {
        let (mut queue, mut state, layer) =
            panel(&fixture, layer_surface::KeyboardInteractivity::Exclusive, 0);
        thread::sleep(part);
        halfway(&mut fixture, "opening");
        thread::sleep(part + Duration::from_millis(300));
        assert_eq!(red(&mut fixture), (200, 255));

        if destroyed {
            layer.destroy();
            state.surface.as_ref().unwrap().destroy();
        } else {
            let surface = state.surface.as_ref().unwrap();
            surface.attach(None, 0, 0);
            surface.commit();
            state.hold_layer_buffer = true;
        }
        queue.roundtrip(&mut state).unwrap();
        thread::sleep(part);
        halfway(&mut fixture, "closing");
        thread::sleep(part + Duration::from_millis(300));
        assert_eq!(red(&mut fixture).0, 0);
    }

    let (mut queue, mut state, layer) =
        panel(&fixture, layer_surface::KeyboardInteractivity::None, 200);
    assert_eq!(red(&mut fixture), (200, 255), "a bar is there at once");
    layer.destroy();
    queue.roundtrip(&mut state).unwrap();
    assert_eq!(red(&mut fixture).0, 0, "and gone at once");
}
