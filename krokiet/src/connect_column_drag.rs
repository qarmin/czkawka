use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::{Callabler, ColumnLayout, MainWindow};

const SELECTION_COLUMN: usize = 0;

/// Computes pixel widths while a header divider is dragged, always from the widths captured at the press (`base`)
/// and the total mouse movement (`delta`), so toggling Ctrl or moving back through the start point restores columns exactly.
///
/// Without Ctrl only the two columns around the divider change. With Ctrl, dragging right grows the left column and
/// shrinks all unlocked columns to its right proportionally; dragging left grows the column right of the divider and
/// shrinks all unlocked columns to its left proportionally. Locked columns are never squeezed, only dragged directly.
pub fn drag_divider(
    base: &[f32],
    locked: &[bool],
    count: usize,
    divider: usize,
    delta: f32,
    ctrl: bool,
    min: f32,
) -> Vec<f32> {
    let mut out = base.to_vec();
    let count = count.min(base.len());
    if divider == SELECTION_COLUMN || divider + 1 >= count {
        return out;
    }
    let (left, right) = (divider, divider + 1);

    if !ctrl {
        let delta = delta.clamp(min - base[left], base[right] - min);
        out[left] = base[left] + delta;
        out[right] = base[right] - delta;
        return out;
    }

    let is_flexible = |idx: &usize| !locked.get(*idx).copied().unwrap_or(false);
    if delta >= 0.0 {
        let group = (right..count).filter(is_flexible).collect::<Vec<_>>();
        let growth = delta.min(max_shrink(base, &group, min)).max(0.0);
        shrink_group(&mut out, &group, growth);
        out[left] = base[left] + growth;
    } else {
        let group = (SELECTION_COLUMN + 1..=left).filter(is_flexible).collect::<Vec<_>>();
        let growth = (-delta).min(max_shrink(base, &group, min)).max(0.0);
        shrink_group(&mut out, &group, growth);
        out[right] = base[right] + growth;
    }
    out
}

/// Largest total amount the group can lose proportionally while its smallest column stays at `min` or above.
fn max_shrink(widths: &[f32], group: &[usize], min: f32) -> f32 {
    let total: f32 = group.iter().map(|idx| widths[*idx]).sum();
    let smallest = group
        .iter()
        .map(|idx| widths[*idx])
        .filter(|w| *w > 0.0)
        .fold(f32::INFINITY, f32::min);
    if !smallest.is_finite() {
        return 0.0;
    }
    (total * (1.0 - min / smallest)).max(0.0)
}

fn shrink_group(widths: &mut [f32], group: &[usize], shrink: f32) {
    let total: f32 = group.iter().map(|idx| widths[*idx]).sum();
    if total <= 0.0 {
        return;
    }
    let factor = (total - shrink) / total;
    for idx in group {
        widths[*idx] *= factor;
    }
}

/// Converts the dragged pixel widths back to the stored form: locked columns keep pixels, the others become weights.
#[expect(clippy::float_cmp, reason = "Widths of untouched columns are exact copies")]
fn to_layout(base_sizes: &[f32], base_weights: &[f32], locked: &[bool], px: &[f32], scale: f32) -> ColumnLayout {
    let mut sizes = base_sizes.to_vec();
    let mut weights = base_weights.to_vec();
    for (idx, width) in px.iter().enumerate().take(sizes.len().min(weights.len())) {
        if locked.get(idx).copied().unwrap_or(false) {
            sizes[idx] = *width;
        } else if scale > 0.0 && *width != base_weights[idx] * scale {
            // Dividing also the untouched ones would change them a little with every drag, because of rounding
            weights[idx] = *width / scale;
        }
    }
    ColumnLayout {
        sizes: ModelRc::new(VecModel::from(sizes)),
        weights: ModelRc::new(VecModel::from(weights)),
    }
}

pub(crate) fn connect_column_drag(app: &MainWindow) {
    app.global::<Callabler>().on_drag_table_columns(
        |sizes, weights, locked, scale, count, divider, delta, ctrl, min| {
            let sizes: Vec<f32> = sizes.iter().collect();
            let weights: Vec<f32> = weights.iter().collect();
            let locked: Vec<bool> = locked.iter().collect();
            let base: Vec<f32> = (0..sizes.len().min(weights.len()))
                .map(|idx| {
                    if locked.get(idx).copied().unwrap_or(false) {
                        sizes[idx]
                    } else {
                        weights[idx] * scale
                    }
                })
                .collect();
            let px = drag_divider(
                &base,
                &locked,
                count.max(0) as usize,
                divider.max(0) as usize,
                delta,
                ctrl,
                min,
            );
            to_layout(&sizes, &weights, &locked, &px, scale)
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: f32 = 10.0;
    const BASE: [f32; 5] = [35.0, 100.0, 100.0, 200.0, 100.0];
    const NONE_LOCKED: [bool; 5] = [false; 5];

    fn drag(base: &[f32], locked: &[bool], divider: usize, delta: f32, ctrl: bool) -> Vec<f32> {
        drag_divider(base, locked, base.len(), divider, delta, ctrl, MIN)
    }

    fn total(columns: &[f32]) -> f32 {
        columns[1..].iter().sum()
    }

    #[test]
    fn plain_drag_changes_only_neighbours() {
        assert_eq!(
            drag(&BASE, &NONE_LOCKED, 1, 30.0, false),
            [35.0, 130.0, 70.0, 200.0, 100.0]
        );
    }

    #[test]
    fn untouched_columns_keep_exactly_the_same_weights() {
        let weights = [35.0, 80.0, 220.0, 350.0, 160.0];
        for step in 1..1000 {
            let scale = step as f32 / 300.0;
            let base = weights.map(|weight| weight * scale);
            let px = drag_divider(&base, &NONE_LOCKED, base.len(), 1, 5.0, false, 0.0);
            let layout = to_layout(&weights, &weights, &NONE_LOCKED, &px, scale);
            let after = layout.weights.iter().collect::<Vec<_>>();
            assert_eq!(after[3..], weights[3..], "scale {scale}");
        }
    }

    #[test]
    fn plain_drag_stops_at_minimum() {
        let out = drag(&BASE, &NONE_LOCKED, 1, 500.0, false);
        assert_eq!(out[2], MIN);
        assert_eq!(total(&out), total(&BASE));
    }

    #[test]
    fn plain_drag_moves_pixels_between_locked_and_flexible_neighbours() {
        let locked = [false, true, false, false, true];
        assert_eq!(drag(&BASE, &locked, 1, 20.0, false), [35.0, 120.0, 80.0, 200.0, 100.0]);
        assert_eq!(drag(&BASE, &locked, 3, 20.0, false), [35.0, 100.0, 100.0, 220.0, 80.0]);
    }

    #[test]
    fn ctrl_right_shrinks_right_columns_proportionally() {
        let out = drag(&BASE, &NONE_LOCKED, 2, 60.0, true);
        assert_eq!(out[1], 100.0);
        assert_eq!(out[2], 160.0);
        assert!((out[3] - 160.0).abs() < 1e-3 && (out[4] - 80.0).abs() < 1e-3);
        assert!((total(&out) - total(&BASE)).abs() < 1e-3);
    }

    #[test]
    fn ctrl_right_never_squeezes_locked_columns() {
        let locked = [false, false, false, false, true];
        let out = drag(&BASE, &locked, 2, 60.0, true);
        assert_eq!(out[4], 100.0);
        assert_eq!(out[3], 140.0);
        assert_eq!(out[2], 160.0);
    }

    #[test]
    fn ctrl_left_shrinks_left_columns_and_grows_right_neighbour() {
        let out = drag(&BASE, &NONE_LOCKED, 2, -40.0, true);
        assert!((out[1] - 80.0).abs() < 1e-3 && (out[2] - 80.0).abs() < 1e-3);
        assert_eq!(out[3], 240.0);
        assert_eq!(out[4], 100.0);
    }

    #[test]
    fn ctrl_with_only_locked_columns_on_the_squeezed_side_does_nothing() {
        let locked = [false, false, false, true, true];
        assert_eq!(drag(&BASE, &locked, 2, 60.0, true), BASE);
    }

    #[test]
    fn returning_to_start_restores_base_with_or_without_ctrl() {
        assert_eq!(drag(&BASE, &NONE_LOCKED, 2, 0.0, true), BASE);
        assert_eq!(drag(&BASE, &NONE_LOCKED, 2, 0.0, false), BASE);
    }

    #[test]
    fn ctrl_right_then_left_past_start_leaves_right_columns_untouched() {
        let out = drag(&BASE, &NONE_LOCKED, 2, -20.0, true);
        assert_eq!(out[4], 100.0);
        assert!(out[3] > BASE[3]);
    }

    #[test]
    fn ctrl_respects_minimum_of_every_column() {
        let out = drag(&BASE, &NONE_LOCKED, 1, 10_000.0, true);
        assert!(out[2..].iter().all(|w| *w >= MIN - 1e-3));
        assert!((total(&out) - total(&BASE)).abs() < 1e-2);
    }

    #[test]
    fn invalid_divider_changes_nothing() {
        assert_eq!(drag(&BASE, &NONE_LOCKED, 0, 30.0, false), BASE);
        assert_eq!(drag(&BASE, &NONE_LOCKED, 4, 30.0, false), BASE);
    }
}
