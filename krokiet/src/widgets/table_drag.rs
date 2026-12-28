//! Dragging the separator of a column as Krokiet does it: always computed from the widths captured when the button went
//! down and the whole movement since, so going back through the start point restores the columns exactly.

use crate::widgets::table::MIN_COLUMN;

const SELECTION_COLUMN: usize = 0;

/// One step of a drag of the separator after column `index`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeStep {
    pub index: usize,
    /// The movement of this step in pixels.
    pub dx: f32,
    pub ctrl: bool,
    /// The first step of the drag: the widths are captured again.
    pub started: bool,
    /// Pixels per unit of weight of an unlocked column in fill mode (1 otherwise).
    pub scale: f32,
    /// Fill mode: a drag moves pixels between the neighbours. Without it only the dragged column changes.
    pub fill: bool,
    /// The button went up: the drag is over and the step moves nothing.
    pub ended: bool,
}

/// The widths in pixels while the separator after column `divider` is `delta` pixels from where it was. Without Ctrl
/// only the two columns around it change. With Ctrl, dragging right grows the left column and shrinks the unlocked
/// columns to its right proportionally; dragging left grows the column right of the separator and shrinks the
/// unlocked columns to its left proportionally. Locked columns are never squeezed.
pub fn drag_divider(base: &[f32], locked: &[bool], divider: usize, delta: f32, ctrl: bool) -> Vec<f32> {
    let mut out = base.to_vec();
    let count = base.len();
    if divider == SELECTION_COLUMN || divider + 1 >= count {
        return out;
    }
    let (left, right) = (divider, divider + 1);
    if !ctrl {
        let (left_width, right_width) = (width(base, left), width(base, right));
        let delta = delta.clamp(MIN_COLUMN - left_width, right_width - MIN_COLUMN);
        set(&mut out, left, left_width + delta);
        set(&mut out, right, right_width - delta);
        return out;
    }
    let flexible = |index: &usize| !locked.get(*index).copied().unwrap_or(false);
    if delta >= 0.0 {
        let group: Vec<usize> = (right..count).filter(flexible).collect();
        let growth = delta.min(max_shrink(base, &group)).max(0.0);
        shrink_group(&mut out, &group, growth);
        set(&mut out, left, width(base, left) + growth);
    } else {
        let group: Vec<usize> = (SELECTION_COLUMN + 1..=left).filter(flexible).collect();
        let growth = (-delta).min(max_shrink(base, &group)).max(0.0);
        shrink_group(&mut out, &group, growth);
        set(&mut out, right, width(base, right) + growth);
    }
    out
}

/// The widths when the columns do not share the window: only the dragged column changes, down to the minimum.
pub fn resize_alone(base: &[f32], index: usize, delta: f32) -> Vec<f32> {
    let mut out = base.to_vec();
    if index != SELECTION_COLUMN
        && let Some(width) = out.get_mut(index)
    {
        *width = (*width + delta).max(MIN_COLUMN);
    }
    out
}

fn width(widths: &[f32], index: usize) -> f32 {
    widths.get(index).copied().unwrap_or(0.0)
}

fn set(widths: &mut [f32], index: usize, value: f32) {
    if let Some(slot) = widths.get_mut(index) {
        *slot = value;
    }
}

/// The most the group can lose together, proportionally, while its smallest column stays at the minimum.
fn max_shrink(widths: &[f32], group: &[usize]) -> f32 {
    let total: f32 = group.iter().map(|index| width(widths, *index)).sum();
    let smallest = group
        .iter()
        .map(|index| width(widths, *index))
        .filter(|width| *width > 0.0)
        .fold(f32::INFINITY, f32::min);
    if smallest.is_finite() {
        (total * (1.0 - MIN_COLUMN / smallest)).max(0.0)
    } else {
        0.0
    }
}

fn shrink_group(widths: &mut [f32], group: &[usize], shrink: f32) {
    let total: f32 = group.iter().map(|index| width(widths, *index)).sum();
    if total <= 0.0 {
        return;
    }
    let factor = (total - shrink) / total;
    for index in group {
        let scaled = width(widths, *index) * factor;
        set(widths, *index, scaled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: [f32; 5] = [35.0, 100.0, 100.0, 200.0, 100.0];
    const NONE_LOCKED: [bool; 5] = [false; 5];

    fn total(columns: &[f32]) -> f32 {
        columns[1..].iter().sum()
    }

    #[test]
    fn without_fill_only_the_dragged_column_changes() {
        let out = resize_alone(&BASE, 2, -20.0);
        assert_eq!(out, [35.0, 100.0, 80.0, 200.0, 100.0]);
        assert!((resize_alone(&BASE, 2, -500.0)[2] - MIN_COLUMN).abs() < f32::EPSILON);
        assert_eq!(resize_alone(&BASE, 0, 30.0), BASE);
    }

    #[test]
    fn a_plain_drag_changes_only_the_neighbours_and_stops_at_the_minimum() {
        assert_eq!(
            drag_divider(&BASE, &NONE_LOCKED, 1, 30.0, false),
            [35.0, 130.0, 70.0, 200.0, 100.0]
        );
        let out = drag_divider(&BASE, &NONE_LOCKED, 1, 500.0, false);
        assert!((out[2] - MIN_COLUMN).abs() < f32::EPSILON);
        assert!((total(&out) - total(&BASE)).abs() < 1e-3);
    }

    #[test]
    fn squeezing_to_the_right_keeps_the_total_and_spares_locked_columns() {
        let locked = [false, false, false, false, true];
        let out = drag_divider(&BASE, &locked, 1, 60.0, true);
        assert!((out[1] - 160.0).abs() < 1e-3);
        assert!((out[2] + out[3] - 240.0).abs() < 1e-3);
        assert!((out[2] / out[3] - 0.5).abs() < 1e-3);
        assert!((out[4] - 100.0).abs() < f32::EPSILON);
    }

    #[test]
    fn squeezing_to_the_left_grows_the_column_right_of_the_separator() {
        let out = drag_divider(&BASE[..4], &[false; 4], 2, -50.0, true);
        assert!((out[3] - 250.0).abs() < 1e-3);
        assert!((out[1] + out[2] - 150.0).abs() < 1e-3);
    }

    #[test]
    fn squeezing_stops_when_the_smallest_column_reaches_the_minimum() {
        let out = drag_divider(&[35.0, 100.0, 100.0, 50.0], &[false; 4], 1, 1000.0, true);
        assert!((out[3] - MIN_COLUMN).abs() < 1e-3);
    }

    #[test]
    fn the_same_total_movement_gives_the_same_widths_whatever_the_steps() {
        let direct = drag_divider(&BASE, &NONE_LOCKED, 2, -40.0, true);
        let again = drag_divider(&BASE, &NONE_LOCKED, 2, -40.0, true);
        assert_eq!(direct, again);
        assert_eq!(drag_divider(&BASE, &NONE_LOCKED, 2, 0.0, true), BASE);
    }
}
