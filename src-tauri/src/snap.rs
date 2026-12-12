//! Where a note lands when it is let go near another note or the edge of the screen, and what
//! size it takes when it is let go after a resize (functional spec 13.2). Pure: no windows, no
//! screen. Sizes are in one unit for all arguments (physical
//! pixels on Windows), so the caller scales the threshold.

/// A rectangle: `right` and `bottom` are the first pixel outside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// One way of moving along an axis: how far, and the note it touches, if it touches one.
#[derive(Clone, Copy)]
struct Pull {
    by: i32,
    to: Option<Rect>,
}

/// The nearest pull, if any is within `threshold`. The first wins a tie.
fn nearest(pulls: impl IntoIterator<Item = Pull>, threshold: i32) -> Option<Pull> {
    let mut best: Option<Pull> = None;
    for pull in pulls {
        if pull.by.abs() <= threshold && best.is_none_or(|b| pull.by.abs() < b.by.abs()) {
            best = Some(pull);
        }
    }
    best
}

/// The first of two moves that is within `threshold`: the preferred edge, else the other.
fn first_within(first: i32, second: i32, threshold: i32) -> i32 {
    if first.abs() <= threshold {
        first
    } else if second.abs() <= threshold {
        second
    } else {
        0
    }
}

/// How far to move `moved` (as a `(dx, dy)`) so that it meets a neighbour. `others` are the
/// other notes on screen, `area` is the screen without the taskbar or menu bar.
///
/// - Near a side of a note (and level with it, within `threshold`): the sides touch, and the
///   tops line up if they are within `threshold`, otherwise the bottoms.
/// - Near the top or bottom of a note (and above or below it): they touch, and the left sides
///   line up if within `threshold`, otherwise the right sides.
/// - Near an edge of `area`: the note meets it.
///
/// Each direction takes the nearest match.
pub fn snap(moved: Rect, others: &[Rect], area: Rect, threshold: i32) -> (i32, i32) {
    let level_with =
        |o: &Rect| moved.top < o.bottom + threshold && moved.bottom > o.top - threshold;
    let above_or_below =
        |o: &Rect| moved.left < o.right + threshold && moved.right > o.left - threshold;

    let across = nearest(
        [
            Pull {
                by: area.left - moved.left,
                to: None,
            },
            Pull {
                by: area.right - moved.right,
                to: None,
            },
        ]
        .into_iter()
        .chain(others.iter().filter(|o| level_with(o)).flat_map(|o| {
            [
                Pull {
                    by: o.right - moved.left,
                    to: Some(*o),
                },
                Pull {
                    by: o.left - moved.right,
                    to: Some(*o),
                },
            ]
        })),
        threshold,
    );
    let down = nearest(
        [
            Pull {
                by: area.top - moved.top,
                to: None,
            },
            Pull {
                by: area.bottom - moved.bottom,
                to: None,
            },
        ]
        .into_iter()
        .chain(others.iter().filter(|o| above_or_below(o)).flat_map(|o| {
            [
                Pull {
                    by: o.bottom - moved.top,
                    to: Some(*o),
                },
                Pull {
                    by: o.top - moved.bottom,
                    to: Some(*o),
                },
            ]
        })),
        threshold,
    );

    // A note that was touched on one side also decides the other direction, when nothing
    // else does: tops, else bottoms, or left sides, else right sides.
    let dx = match (across, down) {
        (Some(x), _) => x.by,
        (None, Some(Pull { to: Some(o), .. })) => {
            first_within(o.left - moved.left, o.right - moved.right, threshold)
        }
        _ => 0,
    };
    let dy = match (down, across) {
        (Some(y), _) => y.by,
        (None, Some(Pull { to: Some(o), .. })) => {
            first_within(o.top - moved.top, o.bottom - moved.bottom, threshold)
        }
        _ => 0,
    };
    (dx, dy)
}

/// Another note, as a resize sees it.
#[derive(Clone, Copy, Debug)]
pub struct Neighbour {
    pub rect: Rect,
    /// How big the resized note has to be to look the same size. It is the size of `rect`, except
    /// for a note on a screen with another scaling.
    pub width: i32,
    pub height: i32,
}

/// The distances and the smallest size a resize works with, in the unit of the rectangles.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// How close an edge or a size has to be.
    pub threshold: i32,
    /// How far away a note can be, across and down, and still count.
    pub near: i32,
    pub min_width: i32,
    pub min_height: i32,
}

/// One axis of a resize: `before` and `after` are the two edges along it. Only an edge that was
/// dragged moves, to the nearest place within `threshold` that gives the note one of `sizes` or
/// puts the edge on one of `edges`. Both edges having moved is not a resize of this kind.
fn dragged_edge(
    before: (i32, i32),
    after: (i32, i32),
    sizes: impl Iterator<Item = i32>,
    edges: impl Iterator<Item = i32>,
    threshold: i32,
    min: i32,
) -> (i32, i32) {
    let (low, high) = after;
    let low_dragged = before.0 != low;
    if low_dragged == (before.1 != high) {
        return after;
    }
    let now = if low_dragged { low } else { high };
    let by_size = sizes.map(|size| if low_dragged { high - size } else { low + size });
    let best = by_size
        .chain(edges)
        .filter(|&to| (to - now).abs() <= threshold)
        .filter(|&to| {
            if low_dragged {
                high - to >= min
            } else {
                to - low >= min
            }
        })
        .min_by_key(|&to| (to - now).abs());
    match best {
        Some(to) if low_dragged => (to, high),
        Some(to) => (low, to),
        None => after,
    }
}

/// Where the edges of a note go when it is let go after being resized from `before` to `after`.
/// Each dragged edge moves, if within `threshold`, so that the note gets the width or height of a
/// note nearby, or so that the edge lines up with one of its edges or of `area`. The others stay.
pub fn snap_size(
    before: Rect,
    after: Rect,
    others: &[Neighbour],
    area: Rect,
    limits: Limits,
) -> Rect {
    let near: Vec<&Neighbour> = others
        .iter()
        .filter(|o| {
            let across = (o.rect.left - after.right).max(after.left - o.rect.right);
            let down = (o.rect.top - after.bottom).max(after.top - o.rect.bottom);
            across <= limits.near && down <= limits.near
        })
        .collect();
    let (left, right) = dragged_edge(
        (before.left, before.right),
        (after.left, after.right),
        near.iter().map(|o| o.width),
        near.iter()
            .flat_map(|o| [o.rect.left, o.rect.right])
            .chain([area.left, area.right]),
        limits.threshold,
        limits.min_width,
    );
    let (top, bottom) = dragged_edge(
        (before.top, before.bottom),
        (after.top, after.bottom),
        near.iter().map(|o| o.height),
        near.iter()
            .flat_map(|o| [o.rect.top, o.rect.bottom])
            .chain([area.top, area.bottom]),
        limits.threshold,
        limits.min_height,
    );
    Rect::new(left, top, right, bottom)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1920, 1040);
    const T: i32 = 12;
    /// A note of 320 x 360 at a place.
    const fn note(left: i32, top: i32) -> Rect {
        Rect::new(left, top, left + 320, top + 360)
    }
    fn snapped(moved: Rect, others: &[Rect]) -> Rect {
        let (dx, dy) = snap(moved, others, AREA, T);
        Rect::new(
            moved.left + dx,
            moved.top + dy,
            moved.right + dx,
            moved.bottom + dy,
        )
    }

    #[test]
    fn a_side_that_is_close_touches_and_the_tops_line_up() {
        let other = note(400, 300);
        // 8 px to the right of it, 5 px lower.
        let moved = note(728, 305);
        assert_eq!(snapped(moved, &[other]), note(720, 300));
        // On its left side.
        let moved = note(72, 297);
        assert_eq!(snapped(moved, &[other]), note(80, 300));
    }

    #[test]
    fn the_bottoms_line_up_when_the_tops_are_too_far_apart() {
        let other = note(400, 300);
        // 40 px lower: tops are 40 apart, bottoms 40 apart: no alignment.
        let moved = note(728, 340);
        assert_eq!(snapped(moved, &[other]), note(720, 340));
        // A shorter note whose bottom is 5 px from the other's bottom.
        let short = Rect::new(728, 400, 1048, 655);
        assert_eq!(snapped(short, &[other]), Rect::new(720, 405, 1040, 660));
    }

    #[test]
    fn a_note_above_or_below_touches_and_the_left_sides_line_up() {
        let other = note(400, 300);
        // Just under it, 6 px to the right.
        let moved = note(406, 668);
        assert_eq!(snapped(moved, &[other]), note(400, 660));
        // Just over it: its bottom edge is 4 px above the other's top, its left side 5 px left.
        let moved = Rect::new(395, -64, 715, 296);
        let (dx, dy) = snap(moved, &[other], Rect::new(-1000, -1000, 3000, 3000), T);
        assert_eq!((dx, dy), (5, 4));
    }

    #[test]
    fn right_sides_line_up_when_the_left_ones_are_far() {
        let other = note(400, 300);
        let narrow = Rect::new(500, 668, 700, 900);
        assert_eq!(snapped(narrow, &[other]), Rect::new(500, 660, 700, 892));
        // 15 px from the left side, 5 px from the right one: the right sides line up.
        let wide = Rect::new(385, 668, 725, 900);
        assert_eq!(snapped(wide, &[other]), Rect::new(380, 660, 720, 892));
        let almost = Rect::new(380, 668, 715, 900);
        assert_eq!(snapped(almost, &[other]), Rect::new(385, 660, 720, 892));
    }

    #[test]
    fn it_meets_the_edge_of_the_screen() {
        let moved = note(7, 9);
        assert_eq!(snapped(moved, &[]), note(0, 0));
        let moved = note(1920 - 320 - 11, 1040 - 360 - 3);
        assert_eq!(snapped(moved, &[]), note(1600, 680));
    }

    #[test]
    fn nothing_moves_beyond_the_threshold() {
        let other = note(400, 300);
        assert_eq!(snap(note(733, 300), &[other], AREA, T), (0, 0));
        // 13 px under its bottom edge (460), far from the screen's edges.
        let upper = note(400, 100);
        assert_eq!(snap(note(400, 473), &[upper], AREA, T), (0, 0));
        assert_eq!(snap(note(100, 100), &[], AREA, T), (0, 0));
        // Exactly the threshold still snaps.
        assert_eq!(snap(note(732, 300), &[other], AREA, T), (-12, 0));
    }

    #[test]
    fn a_note_far_above_does_not_pull_sideways() {
        let other = note(400, 300);
        // Close to its right side in x, but 200 px higher than its top edge: not level.
        let moved = Rect::new(728, 0, 1048, 100);
        assert_eq!(snap(moved, &[other], AREA, T), (0, 0));
    }

    #[test]
    fn the_nearest_of_two_notes_wins() {
        let a = note(100, 100);
        let b = note(460, 100);
        // Between them: 3 px from a's right side (420), 5 px from b's left (460).
        let moved = Rect::new(423, 100, 455, 460);
        assert_eq!(snap(moved, &[a, b], AREA, T), (-3, 0));
    }

    #[test]
    fn a_corner_touches_two_notes_side_and_stack() {
        let right = note(400, 300);
        let below = note(100, 660);
        // Near the right note's left side and the lower note's top.
        let moved = Rect::new(75, 295, 395, 655);
        assert_eq!(snap(moved, &[right, below], AREA, T), (5, 5));
    }

    #[test]
    fn the_screen_edge_beats_a_farther_note() {
        let other = note(30, 300);
        // 4 px from the screen's left edge, 8 px from the note's right edge.
        let moved = note(4, 300);
        assert_eq!(snap(moved, &[other], AREA, T), (-4, 0));
    }

    const LIMITS: Limits = Limits {
        threshold: T,
        near: 48,
        min_width: 240,
        min_height: 200,
    };
    fn neighbour(rect: Rect) -> Neighbour {
        Neighbour {
            rect,
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
        }
    }
    fn sized(before: Rect, after: Rect, others: &[Rect]) -> Rect {
        let others: Vec<Neighbour> = others.iter().copied().map(neighbour).collect();
        snap_size(before, after, &others, AREA, LIMITS)
    }
    /// 400 wide and 300 high, with room around it.
    const BIG: Rect = Rect::new(500, 600, 900, 900);

    #[test]
    fn a_width_close_to_that_of_a_note_nearby_matches_it() {
        // Just above the big note, the right side dragged to 394 wide.
        let before = Rect::new(520, 230, 840, 590);
        let after = Rect::new(520, 230, 914, 590);
        assert_eq!(sized(before, after, &[BIG]), Rect::new(520, 230, 920, 590));
    }

    #[test]
    fn a_height_close_to_that_of_a_note_nearby_matches_it() {
        // Beside the big note, the bottom dragged to 307 high.
        let before = Rect::new(910, 560, 1230, 920);
        let after = Rect::new(910, 560, 1230, 867);
        assert_eq!(sized(before, after, &[BIG]), Rect::new(910, 560, 1230, 860));
    }

    #[test]
    fn the_side_that_was_not_dragged_stays() {
        // The left side dragged, to 405 wide: the right side does not move.
        let before = Rect::new(600, 230, 940, 590);
        let after = Rect::new(535, 230, 940, 590);
        assert_eq!(sized(before, after, &[BIG]), Rect::new(540, 230, 940, 590));
        // The top dragged, on a note beside the big one.
        let before = Rect::new(910, 560, 1230, 920);
        let after = Rect::new(910, 628, 1230, 920);
        assert_eq!(sized(before, after, &[BIG]), Rect::new(910, 620, 1230, 920));
    }

    #[test]
    fn a_dragged_edge_lines_up_with_an_edge_nearby() {
        // 372 wide, which matches nothing, but the right side is 8 from the big note's.
        let before = Rect::new(520, 230, 850, 590);
        let after = Rect::new(520, 230, 892, 590);
        assert_eq!(sized(before, after, &[BIG]), Rect::new(520, 230, 900, 590));
    }

    #[test]
    fn a_note_far_away_does_not_count() {
        // The same 394 wide, but 110 above the big note.
        let before = Rect::new(520, 130, 840, 490);
        let after = Rect::new(520, 130, 914, 490);
        assert_eq!(sized(before, after, &[BIG]), after);
    }

    #[test]
    fn a_dragged_edge_meets_the_screen_edge() {
        let before = Rect::new(1500, 100, 1840, 460);
        let after = Rect::new(1500, 100, 1911, 460);
        assert_eq!(sized(before, after, &[]), Rect::new(1500, 100, 1920, 460));
    }

    #[test]
    fn a_corner_snaps_both_ways() {
        // Beside the big note, dragged by the lower right corner to 395 by 306.
        let before = Rect::new(910, 600, 1230, 960);
        let after = Rect::new(910, 600, 1305, 906);
        assert_eq!(sized(before, after, &[BIG]), Rect::new(910, 600, 1310, 900));
    }

    #[test]
    fn a_move_or_a_change_of_both_sides_is_left_alone() {
        let before = Rect::new(520, 200, 914, 560);
        let after = Rect::new(521, 230, 915, 590);
        assert_eq!(sized(before, after, &[BIG]), after);
        assert_eq!(sized(after, after, &[BIG]), after);
    }

    #[test]
    fn a_note_is_not_made_smaller_than_the_smallest() {
        // A neighbour's edge 5 inside the smallest width.
        let other = Rect::new(755, 600, 1155, 900);
        let before = Rect::new(520, 230, 840, 590);
        let after = Rect::new(520, 230, 762, 590);
        assert_eq!(sized(before, after, &[other]), after);
    }
}
