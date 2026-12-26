use super::*;

fn place() -> Place {
    Place {
        side: CarrySide::Right,
        usable: Rectangle::from_size((2560, 1440).into()),
        screen: (2560, 1440).into(),
    }
}

struct Drawer {
    here: bool,
    strip: Strip,
    units: Vec<Unit>,
    cover: Cover,
    choosing: bool,
    config: Carry,
    pointer: Option<Point<f64, Physical>>,
    selected: Option<WindowId>,
    now: Duration,
}

impl Drawer {
    fn with(count: u64) -> Self {
        let mut drawer = Self {
            here: true,
            strip: Strip::default(),
            units: Vec::new(),
            cover: Cover::None,
            choosing: false,
            config: Carry::default(),
            pointer: None,
            selected: None,
            now: Duration::from_secs(1),
        };
        for id in 1..=count {
            drawer.pick_up(id);
        }
        drawer.settle();
        drawer
    }

    fn pick_up(&mut self, id: u64) {
        let id = WindowId::new(id);
        self.units.push(Unit {
            id,
            size: (1600, 900).into(),
            urgent: false,
        });
        self.strip.arrive(id, window());
        self.frame();
    }

    fn frame(&mut self) {
        self.strip.arrange(Arrangement {
            here: self.here,
            units: &self.units,
            place: place(),
            cover: self.cover,
            choosing: self.choosing,
            pointer: self.pointer,
            selected: self.selected,
            config: &self.config,
            animate: true,
            now: self.now,
        });
    }

    fn after(&mut self, ms: u64) {
        self.now += Duration::from_millis(ms);
        self.frame();
    }

    fn settle(&mut self) {
        self.frame();
        self.after(2000);
        self.after(2000);
    }

    fn rects(&self) -> Vec<Rectangle<i32, Physical>> {
        self.units
            .iter()
            .map(|unit| self.strip.rect(unit.id, self.now).unwrap())
            .collect()
    }

    fn on_screen(&self) -> bool {
        self.strip.thumbnails(self.now).iter().any(|thumbnail| {
            thumbnail
                .rect
                .overlaps(Rectangle::from_size(place().screen))
        })
    }

    fn middle_of(&self, index: usize) -> Point<f64, Physical> {
        let rect = self.rects()[index];
        (rect.loc + Point::from((rect.size.w / 2, rect.size.h / 2))).to_f64()
    }

    fn hit(&self, point: Point<f64, Physical>) -> Option<Hit> {
        self.strip.hit(point, &self.config, self.now)
    }
}

fn window() -> Rectangle<i32, Physical> {
    Rectangle::new((300, 200).into(), (1600, 900).into())
}

/// Nothing may move further between two frames a millisecond apart than its
/// speed allows.
fn assert_smooth(drawer: &mut Drawer, change: impl FnOnce(&mut Drawer)) {
    let before = drawer.rects();
    change(drawer);
    drawer.frame();
    assert_eq!(drawer.rects(), before, "a change starts from what is shown");
    for _ in 0..400 {
        let before = drawer.rects();
        drawer.after(1);
        for (before, after) in before.iter().zip(drawer.rects()) {
            assert!(
                (after.loc.x - before.loc.x).abs() < 80,
                "{before:?} {after:?}"
            );
        }
    }
}

#[test]
fn a_window_starts_where_it_was_and_ends_in_the_drawer() {
    let mut drawer = Drawer::with(0);
    assert!(!drawer.strip.visible(drawer.now));
    drawer.pick_up(1);
    assert_eq!(drawer.rects(), [window()]);
    assert!(drawer.strip.animating(drawer.now));
    assert_eq!(drawer.hit(drawer.middle_of(0)), None, "still on its way");
    drawer.settle();
    assert!(!drawer.strip.animating(drawer.now));
    assert!(drawer.strip.shown());
    let point = drawer.middle_of(0);
    assert_eq!(drawer.hit(point), Some(Hit::Thumbnail(WindowId::new(1))));
}

#[test]
fn hiding_and_showing_midway_never_jumps() {
    let mut drawer = Drawer::with(5);
    assert_smooth(&mut drawer, |drawer| drawer.strip.hide());
    assert!(!drawer.on_screen());
    drawer.strip.show();
    drawer.after(40);
    assert_smooth(&mut drawer, |drawer| drawer.strip.hide());
    assert!(!drawer.on_screen());
    assert!(drawer.strip.visible(drawer.now), "the handle stays");
}

#[test]
fn a_covered_monitor_hides_the_drawer_until_it_is_uncovered() {
    let mut drawer = Drawer::with(2);
    drawer.cover = Cover::Maximized;
    drawer.settle();
    assert!(!drawer.on_screen());
    drawer.strip.show();
    drawer.settle();
    assert!(drawer.on_screen(), "opened over it");
    drawer.cover = Cover::None;
    drawer.settle();
    assert!(drawer.on_screen());
    drawer.cover = Cover::Fullscreen;
    drawer.settle();
    assert!(!drawer.on_screen(), "a new cover hides it again");

    // Hidden by hand, it stays hidden.
    drawer.cover = Cover::None;
    drawer.frame();
    drawer.strip.hide();
    drawer.settle();
    drawer.cover = Cover::Maximized;
    drawer.settle();
    drawer.cover = Cover::None;
    drawer.settle();
    assert!(!drawer.on_screen());
}

#[test]
fn the_handle_shows_only_with_something_in_the_drawer() {
    let mut drawer = Drawer::with(1);
    let faint = drawer.config.handle_opacity;
    let bright = drawer.config.handle_active_opacity;
    let opacity = |drawer: &Drawer| drawer.strip.handle(drawer.now).map(|handle| handle.1);
    assert_eq!(opacity(&drawer), Some(faint));

    let edge = Point::from((2550.0, 720.0));
    assert_eq!(drawer.hit(edge), Some(Hit::Handle));
    drawer.pointer = Some(edge);
    drawer.settle();
    assert_eq!(opacity(&drawer), Some(bright));

    // Under a fullscreen window it needs the mouse at the edge.
    drawer.cover = Cover::Fullscreen;
    drawer.pointer = Some((2550.0, 30.0).into());
    drawer.settle();
    assert_eq!(opacity(&drawer), Some(bright));
    drawer.pointer = Some((1200.0, 720.0).into());
    drawer.units[0].urgent = true;
    drawer.settle();
    assert_eq!(opacity(&drawer), None);
    assert_eq!(drawer.hit(edge), None);
    assert!(!drawer.strip.visible(drawer.now));

    drawer.cover = Cover::None;
    drawer.units.clear();
    drawer.settle();
    assert_eq!(opacity(&drawer), None);
    assert!(!drawer.strip.visible(drawer.now));
}

#[test]
fn without_a_handle_only_attention_shows_it_for_a_while() {
    let mut drawer = Drawer::with(1);
    drawer.config.handle = false;
    drawer.strip.hide();
    drawer.settle();
    assert!(drawer.strip.handle(drawer.now).is_none());
    drawer.units[0].urgent = true;
    drawer.after(0);
    drawer.after(500);
    assert!(drawer.strip.handle(drawer.now).is_some());
    let ends = drawer.strip.attention_ends(&drawer.config).unwrap();
    drawer.now = ends;
    drawer.settle();
    assert!(drawer.strip.handle(drawer.now).is_none());
}

#[test]
fn the_thumbnail_under_the_mouse_grows_and_stays_under_it() {
    let mut drawer = Drawer::with(3);
    let before = drawer.rects()[1];
    drawer.pointer = Some(drawer.middle_of(1));
    assert_smooth(&mut drawer, |_| {});
    let after = drawer.rects()[1];
    assert!(after.size.w > before.size.w && after.contains_rect(before));
    assert!(drawer.strip.thumbnails(drawer.now)[0].active);
    drawer.pointer = None;
    drawer.settle();
    assert_eq!(drawer.rects()[1], before);
}

#[test]
fn taking_one_out_moves_the_others_together_smoothly() {
    let mut drawer = Drawer::with(4);
    let rect = drawer.rects()[1];
    assert_eq!(drawer.strip.take(WindowId::new(2), drawer.now), Some(rect));
    drawer.units.remove(1);
    assert_smooth(&mut drawer, |_| {});
    let xs = drawer
        .rects()
        .iter()
        .map(|rect| rect.loc.x)
        .collect::<Vec<_>>();
    assert!(xs.windows(2).all(|pair| pair[0] == pair[1]));
    assert!(drawer.strip.takes_back(drawer.middle_of(0), rect));
    assert!(!drawer.strip.takes_back((900.0, 700.0).into(), rect));
}

#[test]
fn a_window_sent_out_of_sight_fades_away() {
    let mut drawer = Drawer::with(2);
    let carry = drawer.config.motion;
    drawer.strip.dismiss(WindowId::new(1), carry, drawer.now);
    drawer.units.remove(0);
    drawer.after(100);
    let ghost = drawer.strip.thumbnails(drawer.now)[1];
    assert!(ghost.id == WindowId::new(1) && ghost.alpha < 1.0 && ghost.alpha > 0.0);
    drawer.settle();
    assert_eq!(drawer.strip.thumbnails(drawer.now).len(), 1);
}

#[test]
fn a_full_drawer_shakes_and_comes_to_rest() {
    let mut drawer = Drawer::with(2);
    let rest = drawer.strip.thumbnails(drawer.now)[0].rect;
    drawer.strip.shake(drawer.now);
    drawer.after(0);
    assert_eq!(drawer.strip.thumbnails(drawer.now)[0].rect, rest);
    let mut furthest = 0;
    for _ in 0..34 {
        drawer.after(10);
        let x = drawer.strip.thumbnails(drawer.now)[0].rect.loc.x;
        furthest = furthest.max((x - rest.loc.x).abs());
    }
    assert!((4..=9).contains(&furthest), "{furthest}");
    drawer.after(1);
    assert_eq!(drawer.strip.thumbnails(drawer.now)[0].rect, rest);
    assert!(!drawer.strip.animating(drawer.now));
}

#[test]
fn arrow_keys_move_within_and_between_columns() {
    let mut drawer = Drawer::with(12);
    let id = WindowId::new;
    let columns = drawer
        .rects()
        .iter()
        .map(|rect| rect.loc.x)
        .collect::<Vec<_>>();
    assert_ne!(columns[0], columns[11], "two columns");
    let strip = &drawer.strip;
    assert_eq!(strip.neighbour(id(1), Direction::Down), Some(id(2)));
    assert_eq!(strip.neighbour(id(2), Direction::Up), Some(id(1)));
    assert_eq!(strip.neighbour(id(1), Direction::Up), None);
    // The first column is the one at the edge, here on the right.
    assert_eq!(strip.neighbour(id(2), Direction::Left), Some(id(8)));
    assert_eq!(strip.neighbour(id(8), Direction::Right), Some(id(2)));
    assert_eq!(strip.neighbour(id(6), Direction::Down), None);
    assert_eq!(strip.beside(id(12)), Some(id(11)));
    assert_eq!(strip.beside(id(3)), Some(id(4)));
    drawer.selected = Some(id(3));
    drawer.settle();
    assert_eq!(drawer.strip.thumbnails(drawer.now)[0].id, id(3));
}

#[test]
fn a_drawer_that_opened_by_itself_hides_again_after_a_while() {
    let mut drawer = Drawer::with(3);
    drawer.strip.hide();
    drawer.after(20);
    assert!(drawer.strip.sliding_out(drawer.now));
    drawer.settle();
    assert!(!drawer.strip.sliding_out(drawer.now));
    drawer.strip.show();
    let until = drawer.now + Duration::from_millis(1500);
    drawer.strip.linger(until);
    drawer.after(1499);
    assert!(!drawer.strip.lingered(drawer.now));
    drawer.after(1);
    assert!(drawer.strip.lingered(drawer.now));
    // Opened by the user meanwhile, it stays.
    drawer.strip.show();
    assert!(!drawer.strip.lingering());

    // Something covering the monitor ends it too.
    drawer.strip.linger(until);
    drawer.cover = Cover::Maximized;
    drawer.settle();
    drawer.cover = Cover::None;
    drawer.settle();
    assert!(!drawer.strip.shown() && !drawer.strip.lingering());
}

#[test]
fn the_drawer_leaves_one_monitor_for_another_and_stays_as_open_as_it_was() {
    let mut drawer = Drawer::with(3);
    assert_smooth(&mut drawer, |drawer| drawer.here = false);
    assert!(!drawer.on_screen() && !drawer.strip.shown());
    assert!(
        drawer.strip.handle(drawer.now).is_some(),
        "the handle stays"
    );
    drawer.here = true;
    drawer.settle();
    assert!(drawer.on_screen());

    let mut state = CarryState::default();
    let now = Duration::ZERO;
    assert!(state.follow("one") && !state.follow("one") && state.follow("two"));
    assert!(state.is_on("two") && !state.is_on("one"));
    state.strip_mut("one");
    state.set_shown("two", false);
    assert!(!state.strip("one").unwrap().open);
    assert!(!state.strip_mut("three").open, "a new monitor too");
    state.set_shown("one", true);
    assert!(state.strips.values().all(|strip| strip.open));

    // Opened by itself for a moment, it does not stay open elsewhere.
    state.set_shown("one", false);
    state.strip_mut("two").show();
    state.strip_mut("two").linger(now);
    assert_eq!(state.lingered(now), ["two"]);
    state.strip_mut("two").hide();
    assert!(!state.strip("one").unwrap().open);
}

#[test]
fn opening_or_hiding_it_over_a_covered_monitor_goes_for_the_others_too() {
    for cover in [Cover::Maximized, Cover::Fullscreen] {
        let mut state = CarryState::default();
        state.strip_mut("covered").cover = cover;
        state.strip_mut("free");
        let shows = |state: &CarryState, output| state.strip(output).unwrap().wants_shown();
        // What covers a monitor only hides it there.
        assert!(!shows(&state, "covered") && shows(&state, "free"));

        state.set_shown("covered", true);
        assert!(shows(&state, "covered") && shows(&state, "free"));
        state.set_shown("covered", false);
        assert!(!shows(&state, "covered") && !shows(&state, "free"));
        state.set_shown("covered", true);
        assert!(shows(&state, "covered") && shows(&state, "free"));

        // Hidden on the free one, it is not still open over the other.
        state.set_shown("free", false);
        assert!(!shows(&state, "covered") && !shows(&state, "free"));
        // Opened there, it does not go over what covers the other.
        state.set_shown("free", true);
        assert!(!shows(&state, "covered") && shows(&state, "free"));
    }
}

#[test]
fn a_window_comes_out_of_the_monitor_it_can_be_seen_on() {
    let mut state = CarryState::default();
    let id = WindowId::new(1);
    let now = Duration::from_secs(1);
    let units = [Unit {
        id,
        size: (1600, 900).into(),
        urgent: false,
    }];
    let config = Carry::default();
    let arrange = |state: &mut CarryState| {
        for output in ["one", "two"] {
            state.strip_mut(output).arrange(Arrangement {
                here: output == "two",
                units: &units,
                place: place(),
                cover: Cover::None,
                choosing: false,
                pointer: None,
                selected: None,
                config: &config,
                animate: false,
                now,
            });
        }
    };
    arrange(&mut state);
    assert_eq!(state.take(id, "one", now).unwrap().0, "two");
    assert!(state.take(id, "two", now).is_none(), "gone everywhere");
    arrange(&mut state);
    state.strip_mut("two").shown = false;
    assert_eq!(state.take(id, "one", now).unwrap().0, "one");
}

#[test]
fn choosing_shows_a_hidden_drawer_and_leaves_it_as_it_was() {
    for (cover, open) in [
        (Cover::None, false),
        (Cover::None, true),
        (Cover::Fullscreen, true),
    ] {
        let mut drawer = Drawer::with(2);
        if !open {
            drawer.strip.hide();
        }
        drawer.cover = cover;
        drawer.settle();
        let before = drawer.strip.shown();
        assert_eq!(before, open && cover == Cover::None);
        drawer.choosing = true;
        assert_smooth(&mut drawer, |_| {});
        assert!(drawer.strip.shown());
        drawer.choosing = false;
        drawer.settle();
        assert_eq!(drawer.strip.shown(), before);
    }
}

fn on_close_button(drawer: &Drawer, index: usize) -> Point<f64, Physical> {
    let rect = drawer.rects()[index];
    Point::from((rect.loc.x + rect.size.w - 12, rect.loc.y + 12)).to_f64()
}

#[test]
fn only_the_thumbnail_in_use_has_a_close_button() {
    let mut drawer = Drawer::with(3);
    let id = WindowId::new;
    let buttons = |drawer: &Drawer| {
        let thumbnails = drawer.strip.thumbnails(drawer.now);
        let with = thumbnails
            .iter()
            .filter(|thumbnail| thumbnail.close.is_some());
        with.map(|thumbnail| thumbnail.id).collect::<Vec<_>>()
    };
    assert_eq!(buttons(&drawer), []);

    drawer.pointer = Some(drawer.middle_of(1));
    drawer.settle();
    assert_eq!(buttons(&drawer), [id(2)]);
    assert_eq!(drawer.hit(drawer.middle_of(1)), Some(Hit::Thumbnail(id(2))));
    let corner = on_close_button(&drawer, 1);
    assert_eq!(drawer.hit(corner), Some(Hit::Close(id(2))));
    assert!(
        !drawer.strip.thumbnails(drawer.now)[0]
            .close
            .unwrap()
            .hovered
    );
    drawer.pointer = Some(corner);
    drawer.settle();
    assert!(
        drawer.strip.thumbnails(drawer.now)[0]
            .close
            .unwrap()
            .hovered
    );

    // The keyboard decides over a mouse that rests somewhere else.
    drawer.selected = Some(id(3));
    drawer.settle();
    assert_eq!(buttons(&drawer), [id(3)]);
    assert_eq!(
        drawer.hit(on_close_button(&drawer, 1)),
        Some(Hit::Thumbnail(id(2)))
    );
}

#[test]
fn no_close_button_while_choosing_or_when_off_or_too_small() {
    let mut drawer = Drawer::with(2);
    drawer.selected = Some(WindowId::new(1));
    drawer.settle();
    let corner = on_close_button(&drawer, 0);
    let closes = |drawer: &Drawer| matches!(drawer.hit(corner), Some(Hit::Close(_)));
    assert!(closes(&drawer));

    drawer.choosing = true;
    drawer.settle();
    assert!(!closes(&drawer));
    drawer.choosing = false;
    drawer.config.close_button = false;
    drawer.settle();
    assert!(!closes(&drawer));
    drawer.config.close_button = true;
    drawer.config.close_button_size = 64;
    drawer.settle();
    assert!(!closes(&drawer), "it would take up most of the thumbnail");
}
