use super::*;

fn id(raw: u64) -> WindowId {
    WindowId::new(raw)
}

fn choosing(count: u64) -> Choosing {
    let windows = (1..=count).map(|raw| (id(raw), (0, 0).into())).collect();
    // The first window is at 1000, the second at 2000 and so on, 1000 wide.
    let view = View {
        windows: (1..=count)
            .map(|raw| (id(raw), raw as i32 * 1000))
            .chain([(id(100), -1000)])
            .map(|(id, x)| Window {
                id,
                rect: LocalRect::new((x, 0).into(), (1000, 1000).into()),
                light: true,
                main: true,
            })
            .collect(),
        ..View::default()
    };
    Choosing::new(
        "DP-1".into(),
        id(100),
        windows,
        "asd",
        &[],
        (1500.0, 0.0).into(),
        view,
    )
}

fn joins(partner: u64, side: Side) -> Step {
    Step::Join {
        partner: id(partner),
        side,
    }
}

#[test]
fn a_letter_and_an_arrow_join() {
    let mut state = choosing(2);
    assert_eq!(state.key(Key::Side(Side::Left)), Step::Stay);
    assert_eq!(state.key(Key::Letter('s')), Step::Stay);
    assert_eq!(state.partner, Some(id(2)));
    assert_eq!(state.key(Key::Side(Side::Left)), joins(2, Side::Left));
    assert_eq!(state.key(Key::Cancel), Step::Cancel);
}

#[test]
fn many_windows_take_two_letters_and_backspace_goes_back() {
    let mut state = choosing(5);
    state.key(Key::Letter('d'));
    assert_eq!(state.partner, None);
    assert!(!state.shows_hint(&state.candidates[0].clone()));
    state.key(Key::Letter('s'));
    assert_eq!(state.partner, Some(id(4)));
    state.key(Key::Back);
    assert_eq!((state.partner, state.settled), (None, false));
    state.key(Key::Letter('d'));
    state.key(Key::Back);
    assert_eq!(state.typed, "");
    state.key(Key::Letter('x'));
    assert_eq!(state.typed, "");
}

#[test]
fn a_still_pointer_leaves_the_keyboard_choice_alone() {
    let mut state = choosing(2);
    state.key(Key::Letter('a'));
    assert!(!state.point((1502.0, 1.0).into(), 28.0));
    assert_eq!(state.partner, Some(id(1)));
    // Over the desktop it has nothing to offer instead.
    state.point((500.0, 0.0).into(), 28.0);
    assert_eq!(state.partner, Some(id(1)));
    assert!(state.point((2500.0, 0.0).into(), 28.0));
    assert_eq!(state.key(Key::Side(Side::Up)), joins(2, Side::Up));
    // The anchor cannot be joined to itself.
    state.point((-500.0, 0.0).into(), 28.0);
    assert_eq!(state.partner, None);
}

#[test]
fn a_short_drag_picks_the_side_and_coming_back_does_not() {
    let mut state = choosing(2);
    let drag = |state: &mut Choosing, to: (f64, f64)| {
        state.press((2005.0, 500.0).into());
        state.point(to.into(), 28.0);
        state.release()
    };
    assert_eq!(drag(&mut state, (1970.0, 510.0)), joins(2, Side::Left));
    assert_eq!(drag(&mut state, (2015.0, 540.0)), joins(2, Side::Down));
    assert_eq!(drag(&mut state, (2015.0, 510.0)), Step::Stay);
    assert_eq!(state.partner, Some(id(2)));
    state.press((500.0, 0.0).into());
    assert_eq!(state.release(), Step::Stay);
}

#[test]
fn windows_that_close_are_forgotten() {
    let mut state = choosing(2);
    state.key(Key::Letter('a'));
    assert!(state.retain(|window| window != id(1)));
    assert_eq!(state.partner, None);
    assert!(!state.clone().retain(|window| window != id(100)));
    assert!(!state.retain(|window| window == id(100)));
}
