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
