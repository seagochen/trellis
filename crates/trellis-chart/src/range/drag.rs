//! A range picker's arithmetic, apart from the screen: the axis it draws, which part a pointer
//! takes, and where a drag or a key leaves the range, always inside the axis. An axis may run
//! from `-f64::MAX` to `f64::MAX`, whose width overflows: widths are taken as shares of it
//! ([`part_of`]) or compared, never subtracted whole.

use crate::stats::part_of;

/// The least a range keeps between its ends, of the axis' span.
pub(super) const MIN_GAP: f64 = 1e-3;

/// A single value's axis around it, of the value: where half a unit is lost to `f64`'s
/// precision (past 2^53), `|value| × ε × 4096` is some thousands of representable numbers, so
/// the axis is never empty and the least gap ([`MIN_GAP`] of it) is still a step between
/// numbers.
const SINGLE_VALUE_MARGIN: f64 = f64::EPSILON * 4096.0;

/// Which part of the range a drag or a key holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grab {
    /// The lower end (the left edge).
    Low,
    /// The upper end (the right edge).
    High,
    /// Both ends at once, the width kept (the band between them).
    Both,
}

impl Grab {
    /// The cursor shown over this part, `dragging` it or not.
    pub fn cursor(self, dragging: bool) -> egui::CursorIcon {
        match (self, dragging) {
            (Grab::Both, false) => egui::CursorIcon::Grab,
            (Grab::Both, true) => egui::CursorIcon::Grabbing,
            _ => egui::CursorIcon::ResizeHorizontal,
        }
    }
}

/// A drag in progress: the range it started from, what it holds, how far the pointer has
/// moved (in the axis' widths, so it stays finite however far the pointer goes past an axis
/// as wide as the finite numbers) and the axis it started on (kept while dragging so the
/// scale does not move). The range is worked out from the start each frame, so a pointer
/// pushed past an end and brought back takes the range back only once it is over it again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Held {
    pub start: (f64, f64),
    pub grab: Grab,
    pub moved: f64,
    pub axis: (f64, f64),
}

impl Held {
    /// A drag of `grab` begun on `start`, over `axis`.
    pub fn new(start: (f64, f64), grab: Grab, axis: (f64, f64)) -> Held {
        Held { start, grab, moved: 0.0, axis }
    }

    /// The pointer moved on by `share` of the axis' width (a share that is not finite is no
    /// move).
    pub fn move_by(&mut self, share: f64) {
        if share.is_finite() {
            self.moved = (self.moved + share).clamp(-MOVED_MOST, MOVED_MOST);
        }
    }

    /// The range as dragged so far, inside the axis.
    pub fn range(&self) -> (f64, f64) {
        dragged(self.start, self.grab, part_of(self.axis, self.moved), self.axis)
    }
}

/// The farthest a drag counts the pointer past the axis, in its widths: past one width every
/// end is held at the axis' end already, so it only bounds the sum.
const MOVED_MOST: f64 = 1e6;

/// The part of the range a pointer at `x` takes, the edges drawn at `left` and `right`: an
/// edge within `grab` points of it (the nearer one when both are, as when the range is
/// narrow; at equal distance the side the pointer is on), the band between them, or, from
/// outside the range, the end on that side.
pub(super) fn grab_at(x: f32, (left, right): (f32, f32), grab: f32) -> Grab {
    let (to_left, to_right) = ((x - left).abs(), (x - right).abs());
    if to_left <= grab || to_right <= grab {
        match to_left.partial_cmp(&to_right) {
            Some(std::cmp::Ordering::Less) => Grab::Low,
            Some(std::cmp::Ordering::Greater) => Grab::High,
            _ if x <= left => Grab::Low,
            _ => Grab::High,
        }
    } else if x > left && x < right {
        Grab::Both
    } else if x < left {
        Grab::Low
    } else {
        Grab::High
    }
}

/// The range `start` with what `grab` holds moved by `moved`, kept inside `domain`: an end
/// stops at the domain's end and short of the other end; both ends move together and stop at
/// the domain's ends with the width kept (a range wider than the domain is the domain). A
/// start outside the domain comes back inside it at once.
pub(super) fn dragged(start: (f64, f64), grab: Grab, moved: f64, domain: (f64, f64)) -> (f64, f64) {
    let gap = part_of(domain, MIN_GAP);
    // `max`/`min`, not `clamp`: they cannot panic, whatever the numbers.
    let inside = |value: f64| value.max(domain.0).min(domain.1);
    let (low, high) = (inside(start.0), inside(start.1));
    match grab {
        // The domain's end last: where the gap rounds away, the range still ends inside.
        Grab::Low => {
            let high = high.max(domain.0 + gap);
            ((start.0 + moved).min(high - gap).max(domain.0), high)
        }
        Grab::High => {
            let low = low.min(domain.1 - gap);
            (low, (start.1 + moved).max(low + gap).min(domain.1))
        }
        Grab::Both => {
            // Compared, not subtracted: the domain's width may overflow, the range's too.
            let width = (start.1 - start.0).max(gap);
            if width >= domain.1 - domain.0 {
                return domain;
            }
            let low = (start.0 + moved).min(domain.1 - width).max(domain.0);
            (low, (low + width).min(domain.1))
        }
    }
}

/// The range `start` widened by `by` at each end (narrowed when negative) about its middle,
/// kept inside `domain` and no narrower than the least gap: an end that meets the domain's
/// end stops there while the other still moves.
pub(super) fn widened(start: (f64, f64), by: f64, domain: (f64, f64)) -> (f64, f64) {
    let gap = part_of(domain, MIN_GAP);
    let inside = |value: f64| value.max(domain.0).min(domain.1);
    let (low, high) = (inside(start.0), inside(start.1));
    let (low, high) = ((low - by).max(domain.0), (high + by).min(domain.1));
    if high - low >= gap {
        return (low, high);
    }
    // Halves first: the sum of two ends near `f64::MAX` overflows.
    let middle = low / 2.0 + high / 2.0;
    let low = (middle - gap / 2.0).max(domain.0).min(domain.1 - gap);
    (low, low + gap)
}

/// `range` with an end that is not finite taken inside `axis`: one not a number at the axis'
/// end on its side, an infinite one at the end it points past; finite ends as they are.
pub(super) fn finite_within((low, high): (f64, f64), axis: (f64, f64)) -> (f64, f64) {
    let end = |value: f64, side: f64| match value {
        value if value.is_finite() => value,
        value if value.is_nan() => side,
        value => value.max(axis.0).min(axis.1),
    };
    (end(low, axis.0), end(high, axis.1))
}

/// The axis drawn and the values a range is kept inside: the data's least to greatest, one
/// value given a unit around it ([`SINGLE_VALUE_MARGIN`] of it when that is more), kept inside
/// the finite numbers. Not widened to take in a range past the data: that would shrink the
/// histogram and make the range drift further at every drag.
pub(super) fn axis_of(data: (f64, f64)) -> (f64, f64) {
    if data.1 > data.0 {
        return data;
    }
    let margin = 0.5_f64.max(data.0.abs() * SINGLE_VALUE_MARGIN);
    // `max`/`min`: near `f64::MAX` one side overflows; the other side holds.
    ((data.0 - margin).max(f64::MIN), (data.0 + margin).min(f64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 12-bit unsigned samples.
    const TWELVE_BIT: (f64, f64) = (0.0, 4095.0);
    const GRAB: f32 = 8.0;

    #[test]
    fn the_axis_is_the_values_alone() {
        assert_eq!(axis_of((0.0, 100.0)), (0.0, 100.0));
        assert_eq!(axis_of((7.0, 7.0)), (6.5, 7.5), "one value still has an axis");
        assert_eq!(axis_of((1e6, 1e6)), (1e6 - 0.5, 1e6 + 0.5), "half a unit while a unit is exact");
    }

    /// A single value past `f64`'s whole numbers, up to the largest `f64`, still has a finite
    /// axis around it, and a drag on it still leaves a range whose ends differ.
    #[test]
    fn a_single_huge_value_still_has_an_axis_and_a_range() {
        for value in [2f64.powi(53), -2f64.powi(53), 2f64.powi(60), 1e300, f64::MAX, f64::MIN] {
            let axis = axis_of((value, value));
            assert!(axis.1 > axis.0 && axis.0.is_finite() && axis.1.is_finite(), "{value}: {axis:?}");
            assert!(axis.0 <= value && value <= axis.1, "{value}: {axis:?}");
            for grab in [Grab::Low, Grab::High, Grab::Both] {
                let (low, high) = dragged((value, value), grab, 0.0, axis);
                assert!(high > low && low.is_finite() && high.is_finite(), "{value} {grab:?}: {low}..{high}");
            }
            let (low, high) = widened((value, value), 0.0, axis);
            assert!(high > low, "{value}: widened {low}..{high}");
        }
    }

    /// Every end not finite is taken inside the axis, on its own side when not a number, at the
    /// end it points past when infinite; finite ends stay, even outside the axis.
    #[test]
    fn ends_not_finite_are_taken_inside_the_axis() {
        let (nan, inf) = (f64::NAN, f64::INFINITY);
        for (given, wanted) in [
            ((nan, 851_541.0), (0.0, 851_541.0)),
            ((5.0, nan), (5.0, 4095.0)),
            ((nan, nan), TWELVE_BIT),
            ((-inf, inf), TWELVE_BIT),
            ((inf, -inf), (4095.0, 0.0)),
            ((-10.0, 5000.0), (-10.0, 5000.0)),
        ] {
            assert_eq!(finite_within(given, TWELVE_BIT), wanted, "{given:?}");
        }
    }

    #[test]
    fn an_edge_is_taken_near_it_the_band_between_and_the_near_end_outside() {
        let edges = (100.0, 200.0);
        assert_eq!(grab_at(100.0, edges, GRAB), Grab::Low);
        assert_eq!(grab_at(100.0 + GRAB, edges, GRAB), Grab::Low, "the grab zone is GRAB wide on each side");
        assert_eq!(grab_at(100.0 - GRAB, edges, GRAB), Grab::Low);
        assert_eq!(grab_at(205.0, edges, GRAB), Grab::High);
        assert_eq!(grab_at(195.0, edges, GRAB), Grab::High);
        assert_eq!(grab_at(150.0, edges, GRAB), Grab::Both);
        assert_eq!(grab_at(100.0 + GRAB + 1.0, edges, GRAB), Grab::Both);
        assert_eq!(grab_at(20.0, edges, GRAB), Grab::Low, "left of the range moves its low end");
        assert_eq!(grab_at(300.0, edges, GRAB), Grab::High);
        assert_eq!(grab_at(101.0, (100.0, 104.0), GRAB), Grab::Low);
        assert_eq!(grab_at(103.0, (100.0, 104.0), GRAB), Grab::High);
        assert_eq!(grab_at(100.0, (100.0, 100.0), GRAB), Grab::Low);
        assert_eq!(grab_at(100.5, (100.0, 100.0), GRAB), Grab::High);
    }

    #[test]
    fn hovering_shows_which_part_a_drag_takes() {
        use egui::CursorIcon;
        assert_eq!(Grab::Low.cursor(false), CursorIcon::ResizeHorizontal);
        assert_eq!(Grab::High.cursor(true), CursorIcon::ResizeHorizontal);
        assert_eq!(Grab::Both.cursor(false), CursorIcon::Grab);
        assert_eq!(Grab::Both.cursor(true), CursorIcon::Grabbing);
    }

    #[test]
    fn an_edge_stops_at_the_end_of_the_values() {
        let start = (500.0, 3000.0);
        assert_eq!(dragged(start, Grab::Low, -300.0, TWELVE_BIT), (200.0, 3000.0));
        assert_eq!(dragged(start, Grab::Low, -5000.0, TWELVE_BIT), (0.0, 3000.0), "never below 0");
        assert_eq!(dragged(start, Grab::High, 5000.0, TWELVE_BIT), (500.0, 4095.0), "never above the maximum");
        let gap = 4095.0 * MIN_GAP;
        assert_eq!(dragged(start, Grab::Low, 9000.0, TWELVE_BIT), (3000.0 - gap, 3000.0), "nor past the other end");
        assert_eq!(dragged(start, Grab::High, -9000.0, TWELVE_BIT), (500.0, 500.0 + gap));
        let mut held = Held::new(start, Grab::Low, TWELVE_BIT);
        held.move_by(-5000.0 / 4095.0);
        assert_eq!(held.range(), (0.0, 3000.0));
        held.move_by(4800.0 / 4095.0);
        assert!((held.range().0 - 300.0).abs() < 1e-9, "pushed past the end and brought back: {:?}", held.range());
    }

    /// A drag pushed far past an axis as wide as the finite numbers, then back, keeps a finite
    /// state and a finite range, and comes back with the pointer.
    #[test]
    fn a_drag_far_past_the_widest_axis_stays_finite() {
        let whole = (-f64::MAX, f64::MAX);
        for grab in [Grab::Low, Grab::High, Grab::Both] {
            let mut held = Held::new((-1e300, 1e300), grab, whole);
            for share in [-0.01, -5.0, -1e9, 3.0, f64::INFINITY, f64::NAN, 1e9, 2e9] {
                held.move_by(share);
                let (low, high) = held.range();
                assert!(held.moved.is_finite(), "{grab:?} {share}: moved {}", held.moved);
                assert!(low.is_finite() && high.is_finite() && low <= high, "{grab:?} {share}: {low}..{high}");
            }
            let mut back = Held::new((-1e300, 1e300), grab, whole);
            back.move_by(-0.01);
            back.move_by(-5.0);
            back.move_by(5.0);
            let (low, high) = back.range();
            assert!(low.is_finite() && high.is_finite() && low > -f64::MAX, "{grab:?} brought back: {low}..{high}");
        }
    }

    #[test]
    fn a_moved_range_stops_at_either_end_with_its_width() {
        let start = (1000.0, 4074.0);
        let width = start.1 - start.0;
        for moved in [-1801.0, -1000.0, -999.0, 0.0, 21.0, 22.0, 9000.0] {
            let (low, high) = dragged(start, Grab::Both, moved, TWELVE_BIT);
            assert!(low >= 0.0 && high <= 4095.0, "{moved}: {low}..{high}");
            assert!((high - low - width).abs() < 1e-9, "{moved}: the width is kept");
        }
        assert_eq!(dragged(start, Grab::Both, -1801.0, TWELVE_BIT), (0.0, width));
        assert_eq!(dragged(start, Grab::Both, 9000.0, TWELVE_BIT), (4095.0 - width, 4095.0));
        assert_eq!(dragged(start, Grab::Both, -200.0, TWELVE_BIT), (800.0, 3874.0), "inside, it just moves");
    }

    #[test]
    fn a_range_already_past_the_values_comes_back_inside() {
        let start = (-801.0, 2273.0);
        assert_eq!(dragged(start, Grab::Both, 0.0, TWELVE_BIT), (0.0, 3074.0), "the width kept");
        assert_eq!(dragged(start, Grab::Low, 1.0, TWELVE_BIT), (0.0, 2273.0));
        assert_eq!(dragged(start, Grab::High, 10.0, TWELVE_BIT), (0.0, 2283.0));
        assert_eq!(dragged((-10.0, 9000.0), Grab::Both, 50.0, TWELVE_BIT), TWELVE_BIT, "wider than the values");
        assert_eq!(dragged((5000.0, 6000.0), Grab::Low, 0.0, TWELVE_BIT).1, 4095.0);
    }

    #[test]
    fn widening_stays_inside_and_keeps_a_gap() {
        assert_eq!(widened((1000.0, 2000.0), 100.0, TWELVE_BIT), (900.0, 2100.0));
        assert_eq!(widened((1000.0, 2000.0), -100.0, TWELVE_BIT), (1100.0, 1900.0));
        assert_eq!(widened((50.0, 2000.0), 100.0, TWELVE_BIT), (0.0, 2100.0), "one end stops, the other moves");
        assert_eq!(widened((0.0, 4095.0), 100.0, TWELVE_BIT), TWELVE_BIT);
        let (low, high) = widened((1000.0, 1010.0), -100.0, TWELVE_BIT);
        assert!((high - low - 4095.0 * MIN_GAP).abs() < 1e-9 && (low + high - 2010.0).abs() < 1e-9, "{low}..{high}");
        assert_eq!(widened((-500.0, 9000.0), 0.0, TWELVE_BIT), TWELVE_BIT, "brought inside");
    }

    /// A domain as wide as the finite numbers, whose width overflows `f64`: every grab, move
    /// and widening leaves a finite range inside it, its ends apart.
    #[test]
    fn a_domain_wider_than_the_largest_f64_keeps_finite_ranges() {
        let domains =
            [(-f64::MAX, f64::MAX), (-f64::MAX, f64::MAX / 2.0), (f64::MIN_POSITIVE, f64::MAX), (-5e-324, 5e-324)];
        let starts = [(-f64::MAX, f64::MAX), (0.0, 1.0), (f64::NAN, f64::INFINITY), (f64::MAX, -f64::MAX)];
        let moves = [0.0, 1.0, -f64::MAX, f64::MAX, f64::INFINITY, f64::NAN];
        for domain in domains {
            for start in starts {
                for moved in moves {
                    for grab in [Grab::Low, Grab::High, Grab::Both] {
                        let (low, high) = dragged(start, grab, moved, domain);
                        assert!(
                            low.is_finite() && high.is_finite(),
                            "{domain:?} {start:?} {grab:?} {moved}: {low}..{high}"
                        );
                        assert!(
                            domain.0 <= low && low <= high && high <= domain.1,
                            "{domain:?} {start:?} {grab:?} {moved}: {low}..{high}"
                        );
                    }
                    let (low, high) = widened(start, moved, domain);
                    assert!(low.is_finite() && high.is_finite(), "{domain:?} {start:?} widened {moved}: {low}..{high}");
                    assert!(domain.0 <= low && low <= high && high <= domain.1, "{domain:?} {start:?} widened {moved}");
                }
            }
        }
        let whole = (-f64::MAX, f64::MAX);
        let (low, high) = dragged((0.0, 1e306), Grab::Both, f64::MAX, whole);
        assert!(((high - low) / 1e306 - 1.0).abs() < 1e-9 && high <= f64::MAX, "{low}..{high}: the width kept");
        assert_eq!(dragged((-1e306, 1e306), Grab::Both, 0.0, whole), (-1e306, 1e306), "inside, it stays");
    }
}
