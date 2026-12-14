use super::{bullet, heading, paragraph, tab, tool_section};
use crate::{ActiveTab, HelpSection, flk};

pub(super) fn section() -> HelpSection {
    tool_section(
        flk!("tool_file_search"),
        ActiveTab::FileSearch,
        vec![overview(), usage(), settings(), limitations()],
    )
}

fn overview() -> crate::HelpTab {
    tab(
        flk!("help_tab_overview"),
        vec![
            heading(flk!("help_file_search_overview_heading")),
            paragraph(flk!("help_file_search_overview_what")),
            paragraph(flk!("help_file_search_overview_folders")),
        ],
    )
}

fn usage() -> crate::HelpTab {
    tab(
        flk!("help_tab_usage"),
        vec![
            heading(flk!("help_file_search_usage_heading")),
            paragraph(flk!("help_file_search_usage_start")),
            bullet(flk!("help_file_search_usage_filter")),
            bullet(flk!("help_file_search_usage_types")),
            bullet(flk!("help_file_search_usage_sort")),
            bullet(flk!("help_file_search_usage_select")),
            bullet(flk!("help_file_search_usage_delete")),
            bullet(flk!("help_file_search_usage_menu")),
        ],
    )
}

fn settings() -> crate::HelpTab {
    tab(
        flk!("help_tab_settings"),
        vec![
            heading(flk!("help_file_search_settings_heading")),
            paragraph(flk!("help_file_search_settings_where")),
            bullet(flk!("help_file_search_settings_excluded_items")),
            bullet(flk!("help_file_search_settings_excluded_folders")),
            bullet(flk!("help_file_search_settings_detection")),
        ],
    )
}

fn limitations() -> crate::HelpTab {
    tab(
        flk!("help_tab_limitations"),
        vec![
            heading(flk!("help_file_search_limits_heading")),
            bullet(flk!("help_file_search_limits_symlinks")),
            bullet(flk!("help_file_search_limits_hardlinks")),
            bullet(flk!("help_file_search_limits_changes")),
        ],
    )
}
