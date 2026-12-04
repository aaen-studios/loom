//! The composer's attached row, wider than the composer: it scrolls a whole item at a
//! time, so no item is ever cut at an edge (docs/chat.md, "Files and images"). An edge with
//! more beyond it fades and has a round ‹ or ›, over room no item shows in. The view
//! measures the items; this says where the row may stop, which items show, and how far
//! the wheel has to go to step.

/// How far the wheel or trackpad goes, in pixels, for the row to step by an item: a
/// notch is three lines, sixty pixels.
pub const WHEEL_STEP: f32 = 40.0;

/// Less than a pixel apart counts as the same place.
const NEAR: f32 = 0.5;

/// Where the row may stop, as how far it's scrolled: at the start, then with each later
/// item `edge` in from the row's left, past the fade there, up to `max`, the end, where
/// the last item's right edge meets the row's. `lefts` are the items' left edges in
/// order.
pub fn stops(lefts: &[f32], max: f32, edge: f32) -> Vec<f32> {
    let first = lefts.first().copied().unwrap_or(0.0);
    let mut out: Vec<f32> = vec![0.0];
    for l in lefts.iter().skip(1) {
        let at = (l - first - edge).min(max).max(0.0);
        if out.last().is_none_or(|last| at - last > NEAR) {
            out.push(at);
        }
    }
    if max > NEAR && out.last().is_none_or(|last| max - last > NEAR) {
        out.push(max);
    }
    out
}

/// The stop the row settles on from `scrolled`: the nearest one at or before it, so a
/// row whose items changed under it isn't left with one cut.
pub fn snap(lefts: &[f32], max: f32, edge: f32, scrolled: f32) -> f32 {
    stops(lefts, max, edge)
        .into_iter()
        .rev()
        .find(|s| *s <= scrolled + NEAR)
        .unwrap_or(0.0)
}

/// The next stop from `scrolled`, one item on (`toward` > 0, ›) or back (< 0, ‹): where
/// it is already, at the end that way.
pub fn next(lefts: &[f32], max: f32, edge: f32, scrolled: f32, toward: i32) -> f32 {
    let all = stops(lefts, max, edge);
    let found = if toward > 0 {
        all.into_iter().find(|s| *s > scrolled + NEAR)
    } else {
        all.into_iter().rev().find(|s| *s < scrolled - NEAR)
    };
    found.unwrap_or(scrolled)
}

/// Which items show in a row `view` wide, scrolled by `scrolled` of `max`: those whole
/// in it and clear of the `edge` an edge with more beyond it keeps for its fade. The
/// others are left out, not cut. `items` are each item's left and right edges, from the
/// first's left.
pub fn whole(items: &[(f32, f32)], view: f32, max: f32, edge: f32, scrolled: f32) -> Vec<bool> {
    let lo = scrolled + if scrolled > NEAR { edge } else { 0.0 };
    let hi = scrolled + view - if max - scrolled > NEAR { edge } else { 0.0 };
    items
        .iter()
        .map(|(l, r)| *l >= lo - NEAR && *r <= hi + NEAR)
        .collect()
}

/// The wheel and trackpad on the row: their pixels gather until they've gone a step's
/// way, then the row steps by one whole item.
#[derive(Default, Debug)]
pub struct Wheel {
    gone: f32,
}

impl Wheel {
    /// Takes `by` pixels of scrolling, positive toward the row's end: gives +1 or -1 when
    /// that makes a step, else 0. Going the other way starts again from nothing.
    pub fn take(&mut self, by: f32) -> i32 {
        if by * self.gone < 0.0 {
            self.gone = 0.0;
        }
        self.gone += by;
        if self.gone >= WHEEL_STEP {
            self.gone = 0.0;
            1
        } else if self.gone <= -WHEEL_STEP {
            self.gone = 0.0;
            -1
        } else {
            0
        }
    }

    /// Forgets what had gathered, as when a trackpad's touch starts again.
    pub fn reset(&mut self) {
        self.gone = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Four items 100 wide with 10 between, in a row 250 wide: the content is 430, so the
    // end is 180 on. The fade keeps 30.
    const LEFTS: [f32; 4] = [0.0, 110.0, 220.0, 330.0];
    const ITEMS: [(f32, f32); 4] = [(0.0, 100.0), (110.0, 210.0), (220.0, 320.0), (330.0, 430.0)];
    const VIEW: f32 = 250.0;
    const MAX: f32 = 180.0;
    const EDGE: f32 = 30.0;

    #[test]
    fn the_row_stops_at_each_item_past_the_fade_and_the_end() {
        assert_eq!(stops(&LEFTS, MAX, EDGE), vec![0.0, 80.0, 180.0]);
        assert_eq!(stops(&LEFTS, MAX, 0.0), vec![0.0, 110.0, 180.0]);
        assert_eq!(
            stops(&[0.0, 50.0], 0.0, EDGE),
            vec![0.0],
            "a row that fits stays"
        );
    }

    #[test]
    fn a_button_steps_one_whole_item() {
        let lefts = [0.0, 60.0, 120.0, 180.0, 240.0];
        // Stops 0, 50, 110, 170, then the end at 200.
        assert_eq!(next(&lefts, 200.0, 10.0, 0.0, 1), 50.0);
        assert_eq!(next(&lefts, 200.0, 10.0, 50.0, 1), 110.0);
        assert_eq!(next(&lefts, 200.0, 10.0, 170.0, 1), 200.0, "then the end");
        assert_eq!(
            next(&lefts, 200.0, 10.0, 200.0, 1),
            200.0,
            "at the end it stays"
        );
        assert_eq!(next(&lefts, 200.0, 10.0, 200.0, -1), 170.0);
        assert_eq!(next(&lefts, 200.0, 10.0, 50.0, -1), 0.0);
        assert_eq!(
            next(&lefts, 200.0, 10.0, 0.0, -1),
            0.0,
            "at the start it stays"
        );
    }

    #[test]
    fn a_row_between_stops_settles_back() {
        assert_eq!(snap(&LEFTS, MAX, EDGE, 120.0), 80.0);
        assert_eq!(
            snap(&LEFTS, MAX, EDGE, 79.8),
            80.0,
            "under a pixel off is there"
        );
        assert_eq!(
            snap(&LEFTS, 40.0, EDGE, 120.0),
            40.0,
            "items went: the end came nearer"
        );
    }

    #[test]
    fn an_item_cut_or_under_a_fade_is_left_out() {
        // At the start: the second item ends at 210, clear of the fade from 220.
        assert_eq!(
            whole(&ITEMS, VIEW, MAX, EDGE, 0.0),
            vec![true, true, false, false]
        );
        // A step on, the fades keep 80..110 and 300..330: the third reaches 320.
        assert_eq!(
            whole(&ITEMS, VIEW, MAX, EDGE, 80.0),
            vec![false, true, false, false]
        );
        // At the end there's no fade on the right.
        assert_eq!(
            whole(&ITEMS, VIEW, MAX, EDGE, MAX),
            vec![false, false, true, true]
        );
        // A row that fits shows them all.
        assert_eq!(whole(&ITEMS, 500.0, 0.0, EDGE, 0.0), vec![true; 4]);
    }

    #[test]
    fn every_item_shows_at_some_stop() {
        let mut seen = [false; 4];
        for s in stops(&LEFTS, MAX, EDGE) {
            for (i, w) in whole(&ITEMS, VIEW, MAX, EDGE, s).into_iter().enumerate() {
                seen[i] |= w;
            }
        }
        assert_eq!(seen, [true; 4]);
    }

    #[test]
    fn a_wheel_notch_is_one_step() {
        let mut w = Wheel::default();
        // A notch played out in pixels over several frames (crate::smooth).
        let steps: i32 = [12.0, 10.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 3.0, 2.0]
            .iter()
            .map(|by| w.take(*by))
            .sum();
        assert_eq!(steps, 1);
        assert_eq!(w.take(-30.0), 0, "the other way starts again");
        assert_eq!(w.take(-15.0), -1);
        w.take(30.0);
        w.reset();
        assert_eq!(w.take(15.0), 0, "a new touch forgets the last");
    }
}
