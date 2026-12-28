use super::*;

fn id(id: u64) -> WindowId {
    WindowId::new(id)
}

fn room(w: i32, h: i32) -> Room {
    Room {
        area: Frame { x: 0, y: 0, w, h },
        gap: 10,
        least: HashMap::new(),
        smallest: (400, 300),
    }
}

const MOST: usize = 6;

fn grown(count: u64, room: &Room) -> Layout {
    (1..=count).fold(Layout::default(), |layout, new| {
        layout.with(id(new), None, room, MOST).expect("room for it")
    })
}

fn shown(layout: &Layout, room: &Room) -> Vec<(u64, i32, i32, i32, i32)> {
    layout
        .frames(room)
        .into_iter()
        .map(|(id, Frame { x, y, w, h })| (id.as_u64(), x, y, w, h))
        .collect()
}

#[test]
fn a_new_tile_halves_the_biggest_one_across_its_longer_side() {
    let room = room(1610, 1010);
    assert_eq!(shown(&grown(1, &room), &room), [(1, 0, 0, 1610, 1010)]);
    assert_eq!(
        shown(&grown(2, &room), &room),
        [(1, 0, 0, 800, 1010), (2, 810, 0, 800, 1010)]
    );
    // Of two alike, the newest is split.
    assert_eq!(
        shown(&grown(3, &room), &room),
        [
            (1, 0, 0, 800, 1010),
            (2, 810, 0, 800, 500),
            (3, 810, 510, 800, 500)
        ]
    );
    // Then the biggest: the first one.
    assert_eq!(shown(&grown(4, &room), &room)[0], (1, 0, 0, 800, 500));
    assert_eq!(shown(&grown(4, &room), &room)[1], (4, 0, 510, 800, 500));
}

#[test]
fn a_new_tile_halves_the_one_in_use() {
    let room = room(1610, 1010);
    let with = |layout: &Layout, new, used, room: &Room| {
        let next = layout.with(id(new), Some(id(used)), room, MOST);
        shown(&next.expect("room for it"), room)
    };
    let two = grown(2, &room);
    assert_eq!(
        with(&two, 3, 1, &room),
        [
            (1, 0, 0, 800, 500),
            (3, 0, 510, 800, 500),
            (2, 810, 0, 800, 1010)
        ]
    );
    assert_eq!(with(&two, 3, 2, &room), shown(&grown(3, &room), &room));
    // Not the biggest, but the one in use.
    let three = grown(3, &room);
    let small = Room {
        smallest: (300, 300),
        ..room.clone()
    };
    let tiles = with(&three, 4, 3, &small);
    assert_eq!(tiles[0], (1, 0, 0, 800, 1010));
    assert_eq!(tiles[2], (3, 810, 510, 395, 500));
    // It is too small to halve, so the biggest is.
    let tiles = with(&three, 4, 3, &room);
    assert_eq!(tiles[..2], [(1, 0, 0, 800, 500), (4, 0, 510, 800, 500)]);
}

#[test]
fn a_wide_screen_gets_equal_columns() {
    let room = room(3440, 1000);
    let widths = shown(&grown(3, &room), &room)
        .iter()
        .map(|tile| (tile.0, tile.3, tile.4))
        .collect::<Vec<_>>();
    assert_eq!(widths, [(1, 1140, 1000), (2, 1140, 1000), (3, 1140, 1000)]);
}

#[test]
fn only_so_many_fit() {
    let small = room(1610, 1010);
    // Four tiles of 800 by 500 cannot be halved again.
    let four = grown(4, &small);
    let small = Room {
        smallest: (480, 300),
        ..small
    };
    assert!(four.with(id(5), None, &small, MOST).is_none());
    let large = room(5000, 3000);
    assert!(grown(6, &large).with(id(7), None, &large, MOST).is_none());
    // A window is only ever one tile.
    assert!(four.with(id(1), None, &large, MOST).is_none());
}

#[test]
fn closing_a_tile_gives_its_room_to_its_neighbours() {
    let room = room(1610, 1010);
    let four = grown(4, &room);
    assert_eq!(four.without(id(4)), grown(3, &room));
    assert_eq!(
        shown(&four.without(id(2)).without(id(3)), &room),
        [(1, 0, 0, 1610, 500), (4, 0, 510, 1610, 500)]
    );
    assert!(grown(1, &room).without(id(1)).is_empty());
}

#[test]
fn a_split_that_moves_up_joins_the_one_above_it() {
    let room = room(1610, 1010);
    // 1 | (2 / (3 | 4)): without 2 there are three columns, not a split in a
    // split.
    let layout = grown(3, &room).beside(id(3), id(4), Side::Right);
    let without = layout.without(id(2));
    assert_eq!(
        without.root,
        Some(Node::split(
            Axis::Horizontal,
            vec![
                Part::new(1.0, Node::Tile(id(1))),
                Part::new(0.5, Node::Tile(id(3))),
                Part::new(0.5, Node::Tile(id(4))),
            ]
        ))
    );
}

#[test]
fn sizes_set_by_hand_survive_a_new_tile() {
    let room = room(3040, 1000);
    let layout = grown(2, &room).gap_moved(id(1), Side::Right, 500, &room);
    let before = layout.frame(id(2), &room).unwrap().w;
    let next = layout.with(id(3), None, &room, MOST).unwrap();
    // All it gives up is its part of the new gap.
    assert!((next.frame(id(2), &room).unwrap().w - before).abs() <= room.gap);
    assert!(next.frame(id(1), &room).unwrap().w < 1010);
}

#[test]
fn windows_keep_their_order_when_they_become_tiles() {
    let room = room(1610, 1010);
    let layout = Layout::around(
        vec![
            (id(1), (900, 700)),
            (id(2), (1000, 200)),
            (id(3), (100, 400)),
        ],
        &room,
    );
    assert_eq!(layout.tiles(), [id(3), id(2), id(1)]);
    assert_eq!(
        shown(&layout, &room),
        [
            (3, 0, 0, 800, 1010),
            (2, 810, 0, 800, 500),
            (1, 810, 510, 800, 500)
        ]
    );
    let alone = Layout::around(vec![(id(9), (0, 0))], &room);
    assert_eq!(shown(&alone, &room), [(9, 0, 0, 1610, 1010)]);
    assert!(Layout::around(Vec::new(), &room).is_empty());
}

/// The tiles as they look, whatever order they are kept in.
fn picture(layout: &Layout, room: &Room) -> Vec<(u64, i32, i32, i32, i32)> {
    let mut shown = shown(layout, room);
    shown.sort_unstable();
    shown
}

fn moved(layout: &Layout, tile: u64, side: Side, room: &Room) -> Layout {
    layout.moved(id(tile), side, room).expect("it can move")
}

#[test]
fn a_flip_stacks_a_pair_or_puts_it_side_by_side() {
    let room = room(1610, 1010);
    let start = grown(3, &room);
    let columns = start.flipped(id(2), &room);
    assert_eq!(
        shown(&columns, &room),
        [
            (1, 0, 0, 800, 1010),
            (2, 810, 0, 395, 1010),
            (3, 1215, 0, 395, 1010)
        ]
    );
    // Again, and all is as it was, from either of the two.
    for tile in [2, 3] {
        let back = columns.flipped(id(tile), &room);
        assert_eq!(shown(&back, &room), shown(&start, &room));
    }
    // A tile beside several goes above them, and they go side by side.
    let above = start.flipped(id(1), &room);
    assert_eq!(
        shown(&above, &room),
        [
            (1, 0, 0, 1610, 500),
            (2, 0, 510, 800, 500),
            (3, 810, 510, 800, 500)
        ]
    );
    assert_eq!(above.flipped(id(1), &room), start);
    let alone = grown(1, &room);
    assert_eq!(alone.flipped(id(1), &room), alone);
}

#[test]
fn what_lines_up_trades_places() {
    let room = room(1610, 1010);
    let layout = grown(3, &room);
    // Two above each other.
    let up = moved(&layout, 3, Side::Up, &room);
    assert_eq!(up, layout.swapped(id(2), id(3)));
    assert_eq!(up, moved(&layout, 2, Side::Down, &room));
    // A tile as high as two together.
    let right = moved(&layout, 1, Side::Right, &room);
    assert_eq!(
        shown(&right, &room),
        [
            (2, 0, 0, 800, 500),
            (3, 0, 510, 800, 500),
            (1, 810, 0, 800, 1010)
        ]
    );
    assert_eq!(moved(&right, 1, Side::Left, &room), layout);
}

#[test]
fn some_of_a_column_line_up_too() {
    let room = room(1610, 1010);
    // 1 is as high as 3 and 4 together, with 5 below them and 2 below 1.
    let column = |parts: Vec<(f64, u64)>| {
        let parts = parts
            .into_iter()
            .map(|(share, tile)| Part::new(share, Node::Tile(id(tile))))
            .collect();
        Node::split(Axis::Vertical, parts)
    };
    let layout = Layout {
        root: Some(Node::halves(
            Axis::Horizontal,
            column(vec![(670.0, 1), (330.0, 2)]),
            column(vec![(330.0, 3), (330.0, 4), (330.0, 5)]),
        )),
        order: (1..=5).map(id).collect(),
    };
    let next = moved(&layout, 1, Side::Right, &room);
    assert_eq!(next.tiles(), [3, 4, 2, 1, 5].map(id));
    assert_eq!(next.frame(id(1), &room).unwrap().h, 670);
    assert_eq!(next.frame(id(3), &room).unwrap().h, 330);
    let back = moved(&next, 1, Side::Left, &room);
    assert_eq!(picture(&back, &room), picture(&layout, &room));
}

#[test]
fn what_does_not_line_up_shares_its_room() {
    let room = room(1610, 1010);
    let layout = grown(3, &room);
    // Below or above, as it was.
    let below = moved(&layout, 3, Side::Left, &room);
    assert_eq!(
        shown(&below, &room),
        [
            (1, 0, 0, 800, 500),
            (3, 0, 510, 800, 500),
            (2, 810, 0, 800, 1010)
        ]
    );
    let above = moved(&layout, 2, Side::Left, &room);
    assert_eq!(above.tiles(), [2, 1, 3].map(id));
    // And back.
    assert_eq!(moved(&below, 3, Side::Right, &room), layout);
    // Only the tile it joins gives up room.
    let wide = Room {
        area: Frame {
            x: 0,
            y: 0,
            w: 1610,
            h: 2010,
        },
        ..room
    };
    let two_by_one = moved(&layout, 3, Side::Left, &wide);
    let four = two_by_one.beside(id(2), id(4), Side::Down);
    let three_left = moved(&four, 4, Side::Left, &wide);
    assert_eq!(three_left, four.swapped(id(3), id(4)));
    let taller = four.gap_moved(id(2), Side::Down, 300, &wide);
    let joined = moved(&taller, 2, Side::Left, &wide);
    assert_eq!(joined.tiles(), [1, 2, 3, 4].map(id));
    let height = |layout: &Layout, tile| layout.frame(id(tile), &wide).unwrap().h;
    assert_eq!(height(&joined, 3), height(&taller, 3));
    assert_eq!((height(&joined, 1), height(&joined, 2)), (495, 495));
}

/// A split inside another that goes the same way looks like one and must not
/// act like two.
#[test]
fn what_looks_the_same_acts_the_same() {
    fn tidy(node: &Node) -> bool {
        let Node::Split { axis, parts } = node else {
            return true;
        };
        parts.len() > 1
            && parts.iter().all(|part| {
                let same_way = matches!(&part.node, Node::Split { axis: own, .. } if own == axis);
                !same_way && tidy(&part.node)
            })
    }
    let room = room(3000, 2000);
    let mut layout = grown(6, &room);
    let mut dice = 7_u64;
    for _ in 0..2000 {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let roll = dice >> 33;
        let tile = id(roll % 6 + 1);
        let side = Side::ALL[(roll / 6 % 4) as usize];
        let next = match roll / 24 % 4 {
            0 => Some(layout.flipped(tile, &room)),
            1 => layout.neighbour(tile, side, &room).map(|at| {
                let without = layout.without(tile);
                without.beside(at, tile, side)
            }),
            _ => layout.moved(tile, side, &room),
        };
        let Some(next) = next else {
            continue;
        };
        assert!(tidy(next.root.as_ref().unwrap()), "{next:?}");
        let mut tiles = next.tiles();
        tiles.sort_unstable_by_key(|id| id.as_u64());
        assert_eq!(tiles, [1, 2, 3, 4, 5, 6].map(id));
        layout = if next.fits(&room) {
            next
        } else {
            grown(6, &room)
        };
    }
}

#[test]
fn a_gap_moves_until_an_app_says_no() {
    let mut room = room(1610, 1010);
    room.least.insert(id(3), (600, 100));
    let layout = grown(3, &room);
    let moved = layout.gap_moved(id(1), Side::Right, 100, &room);
    assert_eq!(moved.frame(id(1), &room).unwrap().w, 900);
    assert_eq!(moved.frame(id(2), &room).unwrap().w, 700);
    // The other tile's side of the same gap.
    assert_eq!(layout.gap_moved(id(2), Side::Left, 100, &room), moved);
    let far = layout.gap_moved(id(1), Side::Right, 5000, &room);
    assert_eq!(far.frame(id(3), &room).unwrap().w, 600);
    // There is nothing to the left of the first one.
    assert_eq!(layout.gap_moved(id(1), Side::Left, 100, &room), layout);
    assert!(layout.has_gap(id(1), Side::Right) && !layout.has_gap(id(1), Side::Left));
    assert!(layout.has_gap(id(3), Side::Left) && layout.has_gap(id(3), Side::Up));
    assert_eq!(moved.equalized(), layout);
}

#[test]
fn an_app_that_needs_more_room_gets_it() {
    let mut room = room(1610, 1010);
    room.least.insert(id(1), (1000, 100));
    let layout = grown(2, &room);
    assert_eq!(layout.frame(id(1), &room).unwrap().w, 1000);
    assert_eq!(layout.frame(id(2), &room).unwrap().w, 600);
    room.least.insert(id(2), (900, 100));
    assert!(!layout.gives(Need::Roomy, &room));
    // Side by side is impossible, so one goes above the other.
    let stacked = Layout::default()
        .with(id(1), None, &room, MOST)
        .and_then(|layout| layout.with(id(2), None, &room, MOST))
        .unwrap();
    assert_eq!(stacked.frame(id(2), &room).unwrap().w, 1610);
}

#[test]
fn an_app_that_asks_for_too_much_gets_a_smaller_tile() {
    let mut room = room(1610, 1010);
    room.least.insert(id(5), (1010, 600));
    let four = grown(4, &room);
    // No split leaves it that much, so it takes an ordinary one.
    room.smallest = (390, 300);
    let five = four.with(id(5), Some(id(4)), &room, MOST).unwrap();
    assert_eq!(five.frame(id(5), &room).unwrap().w, 395);
    assert!(five.fits(&room) && !five.gives(Need::Roomy, &room));
    // The smallest useful size stays firm.
    room.smallest = (480, 300);
    assert!(four.with(id(5), None, &room, MOST).is_none());
}

#[test]
fn a_gap_moves_beside_an_app_that_asks_for_too_much() {
    let mut room = room(1610, 1010);
    let layout = grown(2, &room);
    room.least.insert(id(1), (1200, 100));
    room.least.insert(id(2), (900, 100));
    let width = |layout: &Layout, tile| layout.frame(id(tile), &room).unwrap().w;
    let moved = layout.gap_moved(id(1), Side::Right, 100, &room);
    assert_eq!((width(&moved, 1), width(&moved, 2)), (900, 700));
    let far = layout.gap_moved(id(1), Side::Right, 5000, &room);
    assert_eq!(width(&far, 2), 400);
}

#[test]
fn frames_always_fill_the_area() {
    for width in 1500..1530 {
        let room = room(width, 1000);
        for layout in [grown(3, &room), grown(3, &room).flipped(id(2), &room)] {
            let frames = layout.frames(&room);
            let right = frames.iter().map(|(_, frame)| frame.x + frame.w).max();
            assert_eq!(right, Some(width));
        }
    }
}

#[test]
fn a_neighbour_shares_the_most_of_an_edge() {
    let room = room(1610, 1010);
    let layout = grown(3, &room);
    let next = |id, side| layout.neighbour(id, side, &room);
    assert_eq!(next(id(2), Side::Left), Some(id(1)));
    assert_eq!(next(id(2), Side::Down), Some(id(3)));
    // Of two beside it, the first, unless the other is bigger.
    assert_eq!(next(id(1), Side::Right), Some(id(2)));
    let lower = layout.gap_moved(id(2), Side::Down, -100, &room);
    assert_eq!(lower.neighbour(id(1), Side::Right, &room), Some(id(3)));
    assert_eq!(next(id(1), Side::Left), None);
    assert_eq!(layout.swapped(id(1), id(3)).tiles(), [id(3), id(2), id(1)]);

    // With nothing there, a tile takes the whole side.
    assert_eq!(layout.moved(id(1), Side::Left, &room), None);
    assert_eq!(
        layout.moved(id(2), Side::Right, &room),
        layout.along_side(id(2), Side::Right, &room)
    );
    assert_eq!(layout.along_side(id(1), Side::Left, &room), None);
    let right = layout.along_side(id(2), Side::Right, &room).unwrap();
    assert_eq!(right.tiles(), [id(1), id(3), id(2)]);
    assert_eq!(right.frame(id(2), &room).unwrap().h, 1010);
    let top = layout.along_side(id(3), Side::Up, &room).unwrap();
    assert_eq!(
        top.frame(id(3), &room),
        Some(Frame {
            x: 0,
            y: 0,
            w: 1610,
            h: 500
        })
    );
    assert_eq!(top.len(), 3);
}

#[test]
fn where_a_window_is_let_go_decides() {
    let room = room(1610, 1010);
    let screen = Frame {
        x: -20,
        y: -20,
        w: 1650,
        h: 1050,
    };
    let layout = grown(3, &room);
    let drop = |id, x, y| layout.dropped(id, (x, y), screen, 24.0, &room);
    // In the middle of another they trade places, near its edge it is split.
    assert_eq!(
        drop(id(2), 400.0, 500.0),
        Some(layout.swapped(id(1), id(2)))
    );
    let below = drop(id(2), 400.0, 900.0).unwrap();
    assert_eq!(below.tiles(), [id(1), id(2), id(3)]);
    assert_eq!(below.frame(id(3), &room).unwrap().h, 1010);
    // The edge of the screen takes the whole side.
    let left = drop(id(3), -18.0, 500.0).unwrap();
    assert_eq!(left.tiles(), [id(3), id(1), id(2)]);
    assert_eq!(left.frame(id(3), &room).unwrap().h, 1010);
    // Its own place, a gap and elsewhere mean nothing.
    assert_eq!(drop(id(2), 1200.0, 200.0), None);
    assert_eq!(drop(id(2), 805.0, 500.0), None);
    assert_eq!(drop(id(2), 5000.0, 500.0), None);
    // A new window never replaces one.
    let new = drop(id(9), 400.0, 600.0).unwrap();
    assert_eq!(new.len(), 4);
    let first = Layout::default().dropped(id(9), (400.0, 600.0), screen, 24.0, &room);
    assert_eq!(first.unwrap().tiles(), [id(9)]);
}
