use super::field::Reach;
use super::layout::{
    Room, at_the_edge, beside, centred, clear_of, mosaic, neighbour, share_in_view,
};
use super::*;

const NOW: Duration = Duration::from_secs(10);
const SWELLED: Duration = Duration::from_millis(500);
const LATER: Duration = Duration::from_secs(20);

fn over(duration_ms: u32) -> AnimationMotion {
    AnimationMotion::easing(duration_ms, halley_config::AnimationCurve::EaseOutCubic)
}

fn room() -> Room {
    Room {
        rect: Rectangle::new((100, 50).into(), (1700, 900).into()),
        area: Rectangle::from_size((2560, 1440).into()),
        gap: 20,
        label: 24,
        max_height: 400,
    }
}

fn candidate(id: u64, title: &str) -> Candidate {
    Candidate {
        id: WindowId::new(id),
        members: vec![WindowId::new(id)],
        title: title.into(),
        app: Some(format!("org.example.App{id}")),
        place: None,
        pinned: false,
        carried: false,
        size: (1200, 800).into(),
        from: Rectangle::new((-1200, 100).into(), (1200, 800).into()),
    }
}

fn opened(titles: &[&str]) -> BrowseState {
    let mut state = BrowseState::default();
    let windows = titles
        .iter()
        .zip(1..)
        .map(|(title, id)| candidate(id, title))
        .collect();
    state.open("one".into(), windows, over(200), NOW);
    state.arrange(room(), &[], over(200), SWELLED, NOW);
    state
}

fn ids(state: &BrowseState, now: Duration) -> Vec<u64> {
    let mut ids = state
        .pictures("one", now)
        .iter()
        .map(|picture| picture.window.id.as_u64())
        .collect::<Vec<_>>();
    ids.sort_unstable();
    ids
}

#[test]
fn a_mosaic_of_any_number_fits_without_overlapping() {
    for count in 1..40 {
        let sizes = (0..count)
            .map(|index| match index % 4 {
                0 => (1920, 1080),
                1 => (800, 1400),
                2 => (300, 200),
                _ => (5000, 400),
            })
            .map(Size::from)
            .collect::<Vec<_>>();
        let rects = mosaic(&sizes, room());
        assert_eq!(rects.len(), count);
        for (index, rect) in rects.iter().enumerate() {
            assert!(room().rect.contains_rect(*rect), "{count}: {rect:?}");
            assert!(rect.size.h <= 400 && rect.size.h <= sizes[index].h);
            assert!(rects[..index].iter().all(|other| !other.overlaps(*rect)));
        }
    }
}

#[test]
fn arrows_go_through_rows() {
    let rects = mosaic(&[Size::from((1200, 800)); 6], room());
    assert_eq!(rects[0].loc.y, rects[2].loc.y, "two rows of three");
    assert_eq!(neighbour(&rects, 0, Direction::Right), Some(1));
    assert_eq!(neighbour(&rects, 1, Direction::Down), Some(4));
    assert_eq!(neighbour(&rects, 5, Direction::Up), Some(2));
    assert_eq!(neighbour(&rects, 0, Direction::Up), None);
    assert_eq!(neighbour(&rects, 5, Direction::Right), None);
}

#[test]
fn far_away_windows_come_in_from_their_own_side() {
    let screen = Size::from((1920, 1080));
    let at =
        |x: i32, y: i32| at_the_edge(Rectangle::new((x, y).into(), (400, 300).into()), screen).loc;
    assert_eq!(at(-90_000, 200), Point::from((-400, 200)));
    assert_eq!(at(7_000, 9_000), Point::from((1920, 1080)));
    assert_eq!(at(100, 100), Point::from((100, 100)), "already in view");
}

#[test]
fn a_brought_window_lands_beside_the_one_in_use() {
    let view = Rectangle::new((0, 0).into(), (1920, 1080).into());
    let rect = |x, y, w, h| Rectangle::<i32, Logical>::new((x, y).into(), (w, h).into());
    let left = rect(100, 100, 800, 600);
    let size = Size::from((700, 500));
    let first = beside(size, view, Some(left), &[], &[], 10).unwrap();
    assert_eq!(first, Point::from((910, 100)));
    // The next one keeps off both.
    let second = beside(
        (300, 300).into(),
        view,
        Some(left),
        &[Rectangle::new(first, size)],
        &[],
        10,
    )
    .unwrap();
    let second = rect(second.x, second.y, 300, 300);
    assert!(view.contains_rect(second));
    assert!(!second.overlaps(left) && !second.overlaps(Rectangle::new(first, size)));
    // Between two sides it takes the one that covers less.
    let middle = rect(700, 100, 500, 600);
    let busy = rect(1250, 0, 600, 1000);
    let spot = beside((500, 500).into(), view, Some(middle), &[], &[busy], 10).unwrap();
    assert_eq!(spot, Point::from((190, 100)));
    // No room at all.
    assert_eq!(
        beside(size, view, Some(rect(0, 0, 1900, 1060)), &[], &[], 10),
        None
    );
}

#[test]
fn a_covered_window_is_out_of_sight() {
    let screen = Size::from((1000, 1000));
    let rect = |x, y, w, h| Rectangle::<i32, Physical>::new((x, y).into(), (w, h).into());
    let window = rect(100, 100, 400, 400);
    assert_eq!(share_in_view(window, screen, &[]), 1.0);
    assert_eq!(share_in_view(window, screen, &[rect(0, 0, 900, 900)]), 0.0);
    assert_eq!(
        share_in_view(window, screen, &[rect(100, 100, 200, 400)]),
        0.5
    );
    assert_eq!(share_in_view(rect(-200, 0, 400, 400), screen, &[]), 0.5);
}

#[test]
fn the_most_recent_window_is_selected_and_typing_narrows_them() {
    let mut state = opened(&["Notes", "Spotify Premium", "Terminal"]);
    assert_eq!(state.chosen(), [WindowId::new(1)]);
    state.edit(Edit::Insert("SPO".into()));
    state.arrange(room(), &[], over(200), SWELLED, NOW);
    assert_eq!(state.chosen(), [WindowId::new(2)]);
    assert_eq!(ids(&state, LATER), [2]);
    // Words can run together or not.
    state.edit(Edit::Insert("tify pre".into()));
    assert_eq!(state.chosen(), [WindowId::new(2)]);
    state.edit(Edit::Delete(Reach::Start));
    state.edit(Edit::Insert("spotifyprem".into()));
    assert_eq!(state.chosen(), [WindowId::new(2)]);
    state.edit(Edit::Delete(Reach::Start));
    state.edit(Edit::Insert("app3".into()));
    assert_eq!(state.chosen(), [WindowId::new(3)], "the app's name");
    state.edit(Edit::Insert("zzz".into()));
    state.arrange(room(), &[], over(200), SWELLED, NOW);
    assert!(state.chosen().is_empty());
    assert_eq!(state.shade("one", LATER).unwrap().1.found, 0);
    state.edit(Edit::Delete(Reach::Back));
    state.edit(Edit::Delete(Reach::Start));
    state.arrange(room(), &[], over(200), SWELLED, LATER);
    assert_eq!(state.chosen(), [WindowId::new(1)]);
}

#[test]
fn marked_windows_come_together_in_the_order_they_were_marked() {
    let mut state = opened(&["a", "b", "c"]);
    state.select(WindowId::new(3));
    state.mark();
    state.edit(Edit::Insert("a".into()));
    state.mark();
    assert_eq!(state.chosen(), [WindowId::new(3), WindowId::new(1)]);
    state.mark();
    assert_eq!(state.chosen(), [WindowId::new(3)], "not the one let go");

    // The selected one comes along, as with a click.
    state.select(WindowId::new(2));
    assert_eq!(state.chosen(), [WindowId::new(3), WindowId::new(2)]);
    state.select(WindowId::new(1));
    assert_eq!(state.chosen(), [WindowId::new(3), WindowId::new(1)]);
    state.select(WindowId::new(3));
    state.mark();
    assert_eq!(state.chosen(), [WindowId::new(3)], "with no marks left");
}

#[test]
fn the_keys_say_what_they_would_do() {
    let mut state = BrowseState::default();
    let mut windows = vec![candidate(1, "a"), candidate(2, "b"), candidate(3, "c")];
    windows[1].pinned = true;
    windows[2].carried = true;
    state.open("one".into(), windows, over(200), NOW);
    let mut choice = |next| {
        state.arrange(room(), &[], over(200), SWELLED, NOW);
        let choice = state.shade("one", NOW).unwrap().1.choice;
        state.mark();
        state.select(WindowId::new(next));
        (choice.marked, choice.brings, choice.goes, choice.here)
    };
    assert_eq!(choice(2), (0, 1, true, Some(false)));
    assert_eq!(choice(3), (1, 1, false, Some(false)), "one is marked");
    // The pinned one stays, and nobody goes to two places.
    assert_eq!(choice(1), (2, 2, false, Some(false)));
    assert_eq!(choice(2), (3, 2, false, Some(true)));

    // One in the drawer is already here.
    let mut state = BrowseState::default();
    let mut window = candidate(1, "a");
    window.carried = true;
    state.open("one".into(), vec![window], over(200), NOW);
    state.arrange(room(), &[], over(200), SWELLED, NOW);
    assert!(!state.shade("one", NOW).unwrap().1.choice.goes);
}

#[test]
fn pictures_start_where_the_window_is_and_go_back_there() {
    let mut state = opened(&["a", "b"]);
    let from = candidate(1, "a").from;
    assert_eq!(state.rect(WindowId::new(1), NOW), Some(from));
    let slot = state.rect(WindowId::new(1), LATER).unwrap();
    assert!(room().rect.contains_rect(slot));

    // Opened again on the way out, they turn round where they are.
    state.close(&[], over(200), LATER);
    assert!(!state.is_open());
    let halfway = LATER + Duration::from_millis(60);
    let shown = state.pictures("one", halfway)[0].rect;
    let id = state.pictures("one", halfway)[0].window.id;
    let windows = vec![candidate(1, "a"), candidate(2, "b")];
    state.open("one".into(), windows, over(200), halfway);
    assert_eq!(state.rect(id, halfway), Some(shown));

    state.close(&[], over(200), LATER + LATER);
    assert!(state.visible("one"));
    assert!(state.tick("one", LATER * 3), "one more frame without it");
    assert!(!state.visible("one"));
    assert!(!state.tick("one", LATER * 3));
}

#[test]
fn a_chosen_picture_follows_its_window_down() {
    let mut state = opened(&["a", "b"]);
    let id = WindowId::new(2);
    let slot = state.rect(id, LATER).unwrap();
    let place = Rectangle::new((40, 40).into(), (1200, 800).into());
    state.close(&[id], over(200), LATER);
    state.land(id, place, over(200), LATER);
    let front = |state: &BrowseState, now| {
        let pictures = state.pictures("one", now);
        (pictures[0].window.id, pictures[0].rect)
    };
    assert_eq!(front(&state, LATER), (id, slot));
    let (shown, rect) = front(&state, LATER + Duration::from_millis(199));
    assert_eq!(shown, id);
    assert!((rect.loc.x - place.loc.x).abs() < 3, "{rect:?}");
}

#[test]
fn a_window_that_closes_leaves_the_mosaic() {
    let mut state = opened(&["a", "b"]);
    state.update(|window| window.id != WindowId::new(1));
    assert_eq!(state.chosen(), [WindowId::new(2)]);
    state.update(|_| false);
    assert!(state.chosen().is_empty());
}

#[test]
fn the_field_swells_while_typing_and_says_when_nothing_is_found() {
    let mut state = opened(&["Mail", "Music"]);
    let line = |state: &BrowseState, now| {
        let line = state.shade("one", now).unwrap().1;
        (line.found, line.total, line.swell, line.nothing)
    };
    assert_eq!(line(&state, LATER), (2, 2, 0.0, 0.0));

    state.edit(Edit::Insert("mx".into()));
    let at = |ms| LATER + Duration::from_millis(ms);
    state.arrange(room(), &[], over(200), SWELLED, LATER);
    assert_eq!(line(&state, at(200)), (0, 2, 1.0, 1.0));
    assert_eq!(state.shade("one", at(200)).unwrap().1.missed, "mx");
    state.arrange(room(), &[], over(200), SWELLED, at(400));
    assert!(state.tick("one", at(400)), "it still has to shrink");

    state.edit(Edit::Delete(Reach::Back));
    state.arrange(room(), &[], over(200), SWELLED, at(450));
    state.arrange(room(), &[], over(200), SWELLED, at(949));
    assert_eq!(line(&state, at(949)), (2, 2, 1.0, 0.0));
    state.arrange(room(), &[], over(200), SWELLED, at(950));
    assert_eq!(line(&state, at(1150)).2, 0.0);
    assert!(!state.tick("one", at(1150)));
}

#[test]
fn carried_windows_are_chosen_in_the_drawer() {
    let mut state = BrowseState::default();
    let carried = |id, title| Candidate {
        carried: true,
        ..candidate(id, title)
    };
    let windows = vec![
        candidate(1, "mail"),
        candidate(2, "map"),
        carried(3, "music"),
        carried(4, "notes"),
    ];
    let slot = |id: u64| {
        let y = 300 * (id as i32 - 3);
        Rectangle::new((2300, 200 + y).into(), (240, 160).into())
    };
    let drawer = [3, 4].map(|id| InDrawer {
        id: WindowId::new(id),
        slot: slot(id),
        rect: slot(id),
    });
    state.open("one".into(), windows, over(200), NOW);
    state.arrange(room(), &drawer, over(200), SWELLED, NOW);
    let selected = |state: &BrowseState| state.selected().unwrap().as_u64();
    assert_eq!(ids(&state, LATER), [1, 2], "the drawer draws the others");
    assert_eq!(selected(&state), 1);

    // The arrows go on into the drawer, along it and back.
    for (direction, to) in [
        (Direction::Right, 2),
        (Direction::Right, 4),
        (Direction::Right, 4),
        (Direction::Up, 3),
        (Direction::Down, 4),
        (Direction::Left, 2),
        (Direction::Left, 1),
    ] {
        state.go(direction);
        assert_eq!(selected(&state), to, "{direction:?}");
    }
    let at = state.hit(Point::from((2400.0, 550.0)));
    assert_eq!(at, Some(WindowId::new(4)));

    // Searching finds them there and fades the rest.
    state.edit(Edit::Insert("mus".into()));
    state.arrange(room(), &drawer, over(200), SWELLED, NOW);
    assert_eq!(state.chosen(), [WindowId::new(3)]);
    let look = |state: &BrowseState, id| state.in_drawer(WindowId::new(id), LATER);
    assert_eq!(look(&state, 3).unwrap().matches, 1.0);
    assert_eq!(look(&state, 4).unwrap().matches, 0.0);
    state.mark();
    assert!(look(&state, 3).unwrap().marked);

    // Left alone, they are as before.
    state.close(&[], over(200), LATER);
    let done = LATER + Duration::from_secs(1);
    let look = state.in_drawer(WindowId::new(4), done).unwrap();
    assert_eq!((look.matches, look.marked), (1.0, false));
    assert!(ids(&state, done).is_empty());
    state.tick("one", done);
    assert!(state.in_drawer(WindowId::new(4), done).is_none());
}

#[test]
fn the_search_and_the_keys_stay_in_the_middle_beside_the_drawer() {
    use halley_config::CarrySide;
    let area = Rectangle::new((0, 30).into(), (1920, 1050).into());
    let middle = |rect: Rectangle<i32, Physical>| rect.loc.x + rect.size.w / 2;
    for (side, taken) in [
        (
            CarrySide::Left,
            Rectangle::new((10, 200).into(), (240, 600).into()),
        ),
        (
            CarrySide::Right,
            Rectangle::new((1670, 200).into(), (240, 600).into()),
        ),
        (
            CarrySide::Top,
            Rectangle::new((600, 40).into(), (700, 160).into()),
        ),
        (
            CarrySide::Bottom,
            Rectangle::new((600, 900).into(), (700, 160).into()),
        ),
    ] {
        let around = centred(area, clear_of(area, taken, side));
        assert_eq!(middle(around), middle(area), "{side:?}");
        assert!(!around.overlaps(taken), "{side:?}");
    }
    assert_eq!(centred(area, area), area);
}

#[test]
fn the_keys_go_to_the_search_or_to_the_windows() {
    let mut state = opened(&["mail", "music", "maps", "main", "misc", "more", "moon"]);
    let selected = |state: &BrowseState| state.selected().unwrap().as_u64();
    let search = |state: &mut BrowseState| {
        state.arrange(room(), &[], over(200), SWELLED, NOW);
        let line = state.shade("one", NOW).unwrap().1;
        (line.query.to_string(), line.search.caret())
    };
    // It opens on the windows, and up from the top row leads to the search.
    assert!(!state.in_bar());
    state.go(Direction::Right);
    assert_eq!(selected(&state), 2);
    state.go(Direction::Up);
    assert!(state.in_bar() && selected(&state) == 2);
    state.go(Direction::Down);
    assert!(!state.in_bar() && selected(&state) == 2);
    // With nothing typed, there is nothing to move through.
    state.go(Direction::Up);
    state.go(Direction::Left);
    assert!(!state.in_bar() && selected(&state) == 1);

    // Typing leads there too, where the arrows and Space edit.
    state.edit(Edit::Insert("ma".into()));
    state.go(Direction::Left);
    assert_eq!(search(&mut state), ("ma".into(), 1));
    assert_eq!(selected(&state), 1);
    state.go(Direction::Right);
    state.space();
    assert_eq!(search(&mut state), ("ma ".into(), 3));
    assert!(state.chosen().len() == 1);

    // Down leads out, and there Space marks.
    state.go(Direction::Down);
    state.go(Direction::Right);
    assert_eq!(selected(&state), 3);
    state.space();
    assert!(!state.in_bar());
    assert_eq!(search(&mut state).0, "ma ", "the search stays");
    state.go(Direction::Left);
    assert_eq!(state.chosen().len(), 2);

    // Typing on starts a new one, also after marking from the search.
    state.edit(Edit::Insert("mu".into()));
    assert_eq!(search(&mut state).0, "mu");
    state.mark();
    assert!(state.in_bar());
    assert_eq!(search(&mut state).0, "mu");
    state.edit(Edit::Insert("x".into()));
    assert_eq!(search(&mut state).0, "x");
    state.edit(Edit::SelectAll);
    state.edit(Edit::Delete(Reach::Back));

    // Without text or windows there is one place to be.
    state.edit(Edit::Insert("m".into()));
    state.edit(Edit::Delete(Reach::Back));
    assert!(!state.in_bar());
    state.edit(Edit::Insert("zzz".into()));
    state.go(Direction::Down);
    assert!(state.in_bar());
}

#[test]
fn the_mouse_places_the_caret_and_selects() {
    let mut state = opened(&["mail", "music"]);
    let on = |x: f64| Point::from((x, 20.0));
    assert!(!state.press_bar(on(120.0)), "not drawn yet");
    state.edit(Edit::Insert("mus".into()));
    state.arrange(room(), &[], over(200), SWELLED, NOW);
    *state.shade("one", NOW).unwrap().1.bar.borrow_mut() = Bar {
        rect: Rectangle::new((100, 0).into(), (400, 40).into()),
        letters: vec![(0, 150.0), (1, 160.0), (2, 170.0), (3, 180.0)],
    };
    state.go(Direction::Down);
    assert!(!state.press_bar(on(600.0)));
    assert!(state.press_bar(on(163.0)) && state.in_bar());
    assert!(state.drag_bar(on(900.0)), "also beyond the field");
    state.release_bar();
    assert!(!state.drag_bar(on(100.0)));
    state.arrange(room(), &[], over(200), SWELLED, NOW);
    assert_eq!(state.shade("one", NOW).unwrap().1.search.selection(), 1..3);
}
