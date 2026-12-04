use std::cell::RefCell;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::connect_row_selection::checker::change_number_of_enabled_items;
use crate::connect_select::custom_select::ItemMatcher;
use crate::{ActiveTab, Callabler, CustomSelectColumnModel, GuiState, MainWindow, SingleMainListModel, flk};

thread_local! {
    // Rows of groups hidden by the group filter, per tab; only touched from the UI thread
    static HIDDEN_GROUPS: RefCell<Vec<(ActiveTab, HiddenGroups)>> = const { RefCell::new(Vec::new()) };
}

#[derive(Default)]
struct HiddenGroups {
    rows: Vec<SingleMainListModel>,
    group_count: usize,
}

struct SplitGroups {
    visible: Vec<SingleMainListModel>,
    hidden: Vec<SingleMainListModel>,
    hidden_group_count: usize,
    unchecked_items: usize,
}

pub(crate) fn connect_group_filter(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_filter_groups_custom_columns(move |case_sensitive| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();
        let columns: Vec<CustomSelectColumnModel> = app.global::<GuiState>().get_custom_select_columns().iter().collect();
        let Some(matcher) = ItemMatcher::new(active_tab, &columns, case_sensitive) else {
            return;
        };
        filter_groups(&app, active_tab, &matcher);
    });

    let a = app.as_weak();
    app.global::<Callabler>().on_show_all_groups(move || {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        show_all_groups(&app, app.global::<GuiState>().get_active_tab());
    });

    refresh_hidden_groups_count(app);
}

/// Forgets hidden groups of `active_tab`, e.g. because a new scan replaces its results.
pub(crate) fn clear_hidden_groups(app: &MainWindow, active_tab: ActiveTab) {
    take_hidden_groups(active_tab);
    refresh_hidden_groups_count(app);
}

/// Shows the number of hidden groups of the currently active tab.
pub(crate) fn refresh_hidden_groups_count(app: &MainWindow) {
    let active_tab = app.global::<GuiState>().get_active_tab();
    let count = HIDDEN_GROUPS.with_borrow(|hidden| hidden.iter().find(|(tab, _)| *tab == active_tab).map_or(0, |(_, groups)| groups.group_count));
    app.global::<GuiState>().set_hidden_groups_count(count as i32);
    app.global::<GuiState>()
        .set_show_all_groups_button_text(flk!("popup_custom_show_all_groups_button_text", hidden = count).into());
}

fn filter_groups(app: &MainWindow, active_tab: ActiveTab, matcher: &ItemMatcher) {
    let rows: Vec<SingleMainListModel> = active_tab.get_tool_model(app).iter().collect();
    let split = split_groups(rows, |row| matcher.matches(row));

    HIDDEN_GROUPS.with_borrow_mut(|hidden| {
        let index = hidden.iter().position(|(tab, _)| *tab == active_tab).unwrap_or_else(|| {
            hidden.push((active_tab, HiddenGroups::default()));
            hidden.len() - 1
        });
        let groups = &mut hidden[index].1;
        groups.rows.extend(split.hidden);
        groups.group_count += split.hidden_group_count;
    });

    let visible_groups = split.visible.iter().filter(|row| row.header_row).count();
    active_tab.set_tool_model(app, ModelRc::new(VecModel::from(split.visible)));
    change_number_of_enabled_items(app, active_tab, -(split.unchecked_items as i64));
    refresh_hidden_groups_count(app);
    app.global::<GuiState>().set_info_text(
        flk!(
            "rust_groups_filtered",
            visible = visible_groups,
            hidden = app.global::<GuiState>().get_hidden_groups_count()
        )
        .into(),
    );
}

fn show_all_groups(app: &MainWindow, active_tab: ActiveTab) {
    let hidden = take_hidden_groups(active_tab);
    if hidden.rows.is_empty() {
        return;
    }
    let mut rows: Vec<SingleMainListModel> = active_tab.get_tool_model(app).iter().collect();
    rows.extend(hidden.rows);
    active_tab.set_tool_model(app, ModelRc::new(VecModel::from(rows)));
    refresh_hidden_groups_count(app);
    app.global::<GuiState>().set_info_text(flk!("rust_groups_restored", restored = hidden.group_count).into());
}

fn take_hidden_groups(active_tab: ActiveTab) -> HiddenGroups {
    HIDDEN_GROUPS.with_borrow_mut(|hidden| {
        hidden
            .iter()
            .position(|(tab, _)| *tab == active_tab)
            .map(|index| hidden.swap_remove(index).1)
            .unwrap_or_default()
    })
}

// A group starts at a header row; it stays visible when any of its files matches.
// Hidden rows are unchecked, so actions on selected files never touch something that is not shown.
fn split_groups(rows: Vec<SingleMainListModel>, matches: impl Fn(&SingleMainListModel) -> bool) -> SplitGroups {
    let mut split = SplitGroups {
        visible: Vec::with_capacity(rows.len()),
        hidden: Vec::new(),
        hidden_group_count: 0,
        unchecked_items: 0,
    };
    let mut group: Vec<SingleMainListModel> = Vec::new();
    for row in rows {
        if row.header_row && !group.is_empty() {
            move_group(&mut split, std::mem::take(&mut group), &matches);
        }
        group.push(row);
    }
    if !group.is_empty() {
        move_group(&mut split, group, &matches);
    }
    split
}

fn move_group(split: &mut SplitGroups, mut group: Vec<SingleMainListModel>, matches: &impl Fn(&SingleMainListModel) -> bool) {
    let is_file = |row: &SingleMainListModel| !row.header_row || row.filled_header_row;
    if group.iter().any(|row| is_file(row) && matches(row)) {
        split.visible.extend(group);
        return;
    }
    for row in &mut group {
        if row.checked {
            row.checked = false;
            split.unchecked_items += 1;
        }
    }
    split.hidden_group_count += 1;
    split.hidden.extend(group);
}

#[cfg(test)]
mod tests {
    use slint::{Model, ModelRc, SharedString, VecModel};

    use super::split_groups;
    use crate::SingleMainListModel;

    fn header() -> SingleMainListModel {
        SingleMainListModel {
            header_row: true,
            ..Default::default()
        }
    }

    fn file(name: &str, checked: bool) -> SingleMainListModel {
        SingleMainListModel {
            checked,
            val_str: ModelRc::new(VecModel::from(vec![SharedString::from(name)])),
            ..Default::default()
        }
    }

    fn name(row: &SingleMainListModel) -> String {
        row.val_str.iter().next().map(|s| s.to_string()).unwrap_or_default()
    }

    fn starts_with_keep(row: &SingleMainListModel) -> bool {
        name(row).starts_with("keep")
    }

    #[test]
    fn keeps_whole_groups_with_any_matching_file() {
        let rows = vec![
            header(),
            file("keep_1", false),
            file("other_1", false),
            header(),
            file("other_2", true),
            file("other_3", false),
            header(),
            file("keep_2", false),
            file("keep_3", false),
        ];
        let split = split_groups(rows, starts_with_keep);

        let visible: Vec<_> = split.visible.iter().filter(|r| !r.header_row).map(name).collect();
        assert_eq!(visible, vec!["keep_1", "other_1", "keep_2", "keep_3"]);
        assert_eq!(split.visible.iter().filter(|r| r.header_row).count(), 2);

        let hidden: Vec<_> = split.hidden.iter().filter(|r| !r.header_row).map(name).collect();
        assert_eq!(hidden, vec!["other_2", "other_3"]);
        assert!(split.hidden[0].header_row);
        assert_eq!(split.hidden_group_count, 1);
        assert_eq!(split.unchecked_items, 1);
        assert!(split.hidden.iter().all(|r| !r.checked));
    }

    #[test]
    fn filled_header_counts_as_file() {
        let mut reference = file("keep_reference", false);
        reference.header_row = true;
        reference.filled_header_row = true;
        let split = split_groups(vec![reference, file("other", false)], starts_with_keep);
        assert_eq!(split.visible.len(), 2);
        assert_eq!(split.hidden_group_count, 0);
    }

    #[test]
    fn empty_model_stays_empty() {
        let split = split_groups(Vec::new(), starts_with_keep);
        assert!(split.visible.is_empty());
        assert!(split.hidden.is_empty());
        assert_eq!(split.hidden_group_count, 0);
    }
}
