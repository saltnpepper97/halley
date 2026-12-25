//! Tiling, Browse, Carry and window states as scripts ask for them. That they
//! work is tested with the keys; here it is that a command reaches the window it
//! names, can be repeated, and says so when nothing happened.
use super::*;
use halley_ipc::{
    BrowseRequest, CarryRequest, ControlDirection, ControlRequest, TilingRequest, WindowState,
    ZoomChange,
};

fn settle() {
    thread::sleep(Duration::from_millis(500));
}

fn named(title: &str) -> WindowSelector {
    WindowSelector::Title(title.into())
}

fn done(fixture: &mut Fixture, request: Request) {
    let asked = format!("{request:?}");
    match fixture.request(request) {
        Response::Ack => settle(),
        other => panic!("{asked}: {other:?}"),
    }
}

fn refused(fixture: &mut Fixture, request: Request) {
    let asked = format!("{request:?}");
    let answer = fixture.request(request);
    assert!(
        matches!(answer, Response::ApiError(_)),
        "{asked}: {answer:?}"
    );
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; commands with real clients"]
fn commands_reach_the_window_they_name() {
    let mut fixture =
        Fixture::with_two_outputs("tiling:\n  min-width 150\n  min-height 100\nend\n");
    let full = u32::MAX;
    let (_red_queue, _red) = native_window_named(&fixture, "red", "test.red", [full, 0, 0, full]);
    let (_green_queue, _green) =
        native_window_named(&fixture, "green", "test.green", [0, full, 0, full]);
    fixture.window("red");
    fixture.window("green");
    settle();

    let tiling = |on| Request::Tiling(TilingRequest::Set { on, output: None });
    let tile = |tiled| {
        Request::Tiling(TilingRequest::Tile {
            tiled,
            selector: Some(named("red")),
            output: None,
        })
    };
    refused(&mut fixture, tile(true));
    for _ in 0..2 {
        done(&mut fixture, tiling(Some(true)));
        assert!(fixture.window("green").tiled);
    }
    done(&mut fixture, tile(true));
    assert!(fixture.window("red").tiled);
    done(&mut fixture, tile(false));
    assert!(!fixture.window("red").tiled, "it floats");
    assert!(fixture.window("green").tiled, "the other one stays");
    done(&mut fixture, tiling(None));
    assert!(!fixture.window("green").tiled);
    let rotate = Request::Tiling(TilingRequest::Rotate { output: None });
    refused(&mut fixture, rotate);

    // Bringing one here leaves the view and the other window alone.
    let send_back = |selector| Request::Browse(BrowseRequest::SendBack { selector });
    fixture.ack(Request::Workspace(halley_ipc::WorkspaceRequest::Switch {
        target: 2.into(),
        output: None,
    }));
    settle();
    let home = fixture.window("red");
    done(
        &mut fixture,
        Request::Browse(BrowseRequest::Bring {
            selector: named("red"),
            output: None,
        }),
    );
    let here = fixture.window("red");
    assert_eq!((here.workspace, here.focused), (2, true));
    assert_eq!(fixture.window("green").workspace, 1);
    refused(&mut fixture, send_back(Some(named("green"))));
    done(&mut fixture, send_back(None));
    let back = fixture.window("red");
    assert_eq!(
        (back.workspace, back.pos_x, back.pos_y),
        (1, home.pos_x, home.pos_y)
    );
    refused(&mut fixture, send_back(None));

    let pick_up = || {
        Request::Carry(CarryRequest::PickUp {
            selector: Some(named("red")),
        })
    };
    let put_down = |selector| Request::Carry(CarryRequest::PutDown { selector });
    refused(&mut fixture, pick_up()); // Out of sight.
    refused(&mut fixture, put_down(None));
    fixture.ack(Request::Workspace(halley_ipc::WorkspaceRequest::Switch {
        target: 1.into(),
        output: None,
    }));
    settle();
    done(&mut fixture, pick_up());
    assert!(!fixture.window("red").visible);
    refused(&mut fixture, put_down(Some(named("green"))));
    done(&mut fixture, put_down(Some(named("red"))));
    wait_for("the drawer to let go", || {
        fixture.window("red").visible.then_some(())
    });
    settle();

    let set = |state, on| {
        Request::Window(WindowRequest::SetState {
            state,
            on,
            selector: Some(named("red")),
            output: None,
        })
    };
    for _ in 0..2 {
        done(&mut fixture, set(WindowState::Pinned, Some(true)));
        assert!(fixture.window("red").pinned);
    }
    let pins = |shown| {
        Request::Control(ControlRequest::Pins {
            shown,
            output: None,
        })
    };
    // Captured pixels are blue first.
    const RED: [u8; 3] = [0, 0, 255];
    done(&mut fixture, pins(Some(false)));
    assert_eq!(super::workspaces::bounds(&mut fixture, RED), None);
    done(&mut fixture, pins(None));
    assert!(super::workspaces::bounds(&mut fixture, RED).is_some());
    done(&mut fixture, set(WindowState::Pinned, None));
    assert!(!fixture.window("red").pinned);

    // Before zooming, because a covering window holds the view.
    let zoom = |change| {
        Request::Control(ControlRequest::Zoom {
            change,
            output: None,
        })
    };
    done(&mut fixture, zoom(ZoomChange::Out));
    done(&mut fixture, zoom(ZoomChange::Reset));
    done(&mut fixture, set(WindowState::Fullscreen, Some(true)));
    refused(&mut fixture, zoom(ZoomChange::Out));
    refused(
        &mut fixture,
        Request::Control(ControlRequest::WindowFocus(ControlDirection::Left)),
    );
}

#[test]
#[ignore = "requires Wayland and HALLEY_TEST_WINIT_SERVER; events with real clients"]
fn events_say_what_is_on_screen() {
    use halley_ipc::{ApiEvent, EventTopic, ScreenInfo, ScreenRect};

    let mut fixture = Fixture::with_two_outputs("");
    let full = u32::MAX;
    let (_red_queue, _red) = native_window_named(&fixture, "red", "test.red", [full, 0, 0, full]);
    let red = fixture.window("red").id;
    super::fullscreen_multi_output::place(&mut fixture, red, false);
    settle();

    let socket = fixture.path.join("halley/halley.sock");
    let mut events = halley_ipc::Connection::connect_to(&socket).unwrap();
    let request = Request::Subscribe(halley_ipc::SubscribeRequest {
        api_version: halley_ipc::HALLEY_API_VERSION,
        topics: vec![EventTopic::Screen],
    });
    let Response::Subscribed(first) = events.request(&request, &[]).unwrap().response else {
        panic!("not subscribed");
    };
    assert_eq!(first.screens.len(), 2, "one for each monitor");
    let of = |screens: &[ScreenInfo]| {
        let mut screens = screens.iter();
        screens.find(|it| it.output == "winit").unwrap().clone()
    };
    let before = of(&first.screens);
    assert_eq!(before.view.zoom, 1.0);
    assert_eq!(before.windows.len(), 1);
    assert_eq!(before.windows[0].id, red);
    let rect_of = |screen: &ScreenInfo| -> Option<ScreenRect> {
        Some(screen.windows.iter().find(|it| it.id == red)?.rect)
    };

    // Everything until nothing moves any more.
    events
        .set_read_timeout(Some(Duration::from_millis(700)))
        .unwrap();
    let mut changes = || {
        let mut steps = Vec::new();
        while let Ok(envelope) = events.receive() {
            let Response::Event(ApiEvent::ScreenChanged { screen, .. }) = envelope.response else {
                panic!("another event");
            };
            assert_eq!(screen.output, "winit", "the other monitor did not change");
            steps.push(screen);
        }
        steps
    };
    assert!(changes().is_empty(), "nothing moves");

    // The window and the view agree on every step of a zoom and a pan.
    let info = fixture.window("red");
    for request in [
        ControlRequest::Zoom {
            change: ZoomChange::Out,
            output: Some("winit".into()),
        },
        ControlRequest::PanField(ControlDirection::Right),
    ] {
        fixture.ack(Request::Control(request));
        let steps = changes();
        assert!(steps.len() > 2, "{steps:?}");
        for step in &steps {
            let rect = rect_of(step).unwrap();
            let middle = (
                rect.x as f32 + rect.width as f32 / 2.0,
                rect.y as f32 + rect.height as f32 / 2.0,
            );
            let view = step.view;
            let expected = (
                (info.pos_x - view.x) * view.zoom,
                (info.pos_y - view.y) * view.zoom,
            );
            // The titlebar puts the middle of the whole a little higher.
            assert!(
                (middle.0 - expected.0).abs() <= 2.0 && (middle.1 - expected.1).abs() <= 30.0,
                "{middle:?} is not {expected:?}"
            );
        }
        let last = rect_of(steps.last().unwrap());
        assert_eq!(fixture.window("red").screen, last, "it ends at rest");
        let shown = super::workspaces::bounds(&mut fixture, [0, 0, 255]).unwrap();
        let rect = last.unwrap();
        assert!(
            shown[0] as i32 >= rect.x && (shown[0] + shown[2]) as i32 <= rect.x + rect.width,
            "{shown:?} is not in {rect:?}"
        );
    }

    // Out of sight it is on no screen.
    super::workspaces::switch(&mut fixture, "winit", 2);
    let last = changes().pop().unwrap();
    assert_eq!((last.workspace, last.windows.len()), (2, 0));
    assert_eq!(fixture.window("red").screen, None);
}
