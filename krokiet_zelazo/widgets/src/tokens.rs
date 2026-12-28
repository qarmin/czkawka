//! The tokens the two looks of `krokiet.toml` add to the built-in ones: Slint's palette of the original, named here once.

pub const BUTTON: &str = "color.button";
pub const HINT: &str = "color.hint";
/// Slint Fluent text-disabled blended over a disabled control.
pub const TEXT_DISABLED: &str = "color.text_disabled";
pub const BUTTON_BORDER: &str = "color.button_border";
/// The edge of a checked button and of the primary one, a little lighter than their fill.
pub const CHECKED_BORDER: &str = "color.checked_border";
pub const PRIMARY_BORDER: &str = "color.primary_border";
pub const BUTTON_BORDER_DISABLED: &str = "color.button_border_disabled";
pub const PRIMARY_DISABLED: &str = "color.primary_disabled";
pub const PRIMARY_DISABLED_TEXT: &str = "color.primary_disabled_text";
pub const BUTTON_DISABLED: &str = "color.button_disabled";
pub const CHECKED_BUTTON: &str = "color.checked_button";
pub const CHECKED_DISABLED: &str = "color.checked_disabled";
pub const PRIMARY_BUTTON: &str = "color.primary_button";
pub const CHECKBOX_BORDER: &str = "color.checkbox_border";
pub const CHECKBOX_FILL: &str = "color.checkbox_fill";
pub const CHECKBOX_EDGE: &str = "color.checkbox_edge";
pub const CHECKBOX_EDGE_DISABLED: &str = "color.checkbox_edge_disabled";
pub const FIELD_DISABLED: &str = "color.field_disabled";
pub const GALLERY_FIELD: &str = "color.gallery_field";
pub const GALLERY_FIELD_DISABLED: &str = "color.gallery_field_disabled";
pub const FIELD_BORDER_DISABLED: &str = "color.field_border_disabled";
pub const SLIDER_TRACK: &str = "color.slider_track";
pub const FIELD: &str = "color.field";
pub const TEXT_EDIT: &str = "color.text_edit";
/// The multi-line field of a scope that is not overridden: Krokiet greys it against the row.
pub const TEXT_EDIT_DISABLED: &str = "color.text_edit_disabled";
/// The thin frame Krokiet draws around its multi-line fields.
pub const TEXT_EDIT_BORDER: &str = "color.text_edit_border";
pub const COMBO_BORDER: &str = "color.combo_border";
pub const COMBO_CHEVRON: &str = "color.combo_chevron";
pub const COMBO_TEXT_DISABLED: &str = "color.combo_text_disabled";
pub const COMBO_CHEVRON_DISABLED: &str = "color.combo_chevron_disabled";
pub const DIVIDER: &str = "color.divider";
pub const ROW: &str = "color.row";
pub const ROW_ZEBRA: &str = "color.row_zebra";
pub const TABLE_HEADER: &str = "color.table_header";
pub const ROW_SELECTED: &str = "color.row_selected";
pub const GROUP_HEADER: &str = "color.group_header";
pub const COLUMN_SEPARATOR: &str = "color.column_separator";
/// The background of the tool shown.
pub const TAB_MARKER: &str = "color.tab_marker";
/// A tool with results or a finished scan: its icon, its background and its border.
pub const TAB_DONE_ICON: &str = "color.tab_done_icon";
pub const TAB_DONE_BACKGROUND: &str = "color.tab_done_background";
pub const TAB_DONE_BORDER: &str = "color.tab_done_border";
pub const TABLE_DIVIDER: &str = "color.table_divider";
pub const LIST_HEADER: &str = "color.list_header";
/// A tool on the left and the fold arrow: clear, lit under the pointer.
pub const FRAMED_ICON: &str = "color.framed_icon";
pub const FRAMED_ICON_GLYPH: &str = "color.framed_icon_glyph";
pub const TAB_ITEM: &str = "color.tab";
pub const BACKDROP: &str = "color.backdrop";
pub const DIALOG_BODY: &str = "color.dialog_body";
pub const DIALOG_BORDER: &str = "color.dialog_border";
pub const DIALOG_FOOTER: &str = "color.dialog_footer";
pub const DIALOG_TITLE: &str = "color.dialog_title";
pub const TOOLBAR_DIVIDER: &str = "color.toolbar_divider";
pub const FIELD_FOCUSED: &str = "color.field_focused";
pub const SLIDER_THUMB: &str = "color.slider_thumb";
pub const SLIDER_DOT: &str = "color.slider_dot";
pub const SLIDER_DOT_HOVERED: &str = "color.slider_dot_hovered";
pub const SLIDER_DOT_PRESSED: &str = "color.slider_dot_pressed";
pub const SLIDER_DOT_DISABLED: &str = "color.slider_dot_disabled";
pub const SLIDER_FILL_DISABLED: &str = "color.slider_fill_disabled";
pub const SLIDER_RAIL_DISABLED: &str = "color.slider_rail_disabled";
pub const PLACEHOLDER: &str = "color.placeholder";
pub const ICON_MUTED: &str = "color.icon_muted";
pub const GALLERY_LABEL: &str = "color.gallery_label";
pub const GALLERY_FIELD_BORDER_DISABLED: &str = "color.gallery_field_border_disabled";
pub const FIELD_BORDER: &str = "color.field_border";
pub const DIALOG_FIELD_BORDER: &str = "color.dialog_field_border";
pub const COMBO_FILL: &str = "color.combo_fill";
pub const COMBO_FILL_DISABLED: &str = "color.combo_fill_disabled";
pub const COMBO_BORDER_DISABLED: &str = "color.combo_border_disabled";
pub const DIALOG_BUTTON: &str = "color.dialog_button";
pub const POPUP_ITEM: &str = "color.popup_item";
pub const DIALOG_BUTTON_DISABLED: &str = "color.dialog_button_disabled";
/// Slint's std-widgets `Button` as the Other Apps popup uses it: a 32 px frame with a lighter border than Krokiet's own buttons.
pub const MENU_ITEM: &str = "color.menu_item";
/// A row of the right-click menu: clear until the pointer is over it.
pub const MENU_ROW: &str = "color.menu_row";
pub const MENU_ITEM_BORDER: &str = "color.menu_item_border";
pub const STD_BUTTON: &str = "color.std_button";
pub const STD_BUTTON_BORDER: &str = "color.std_button_border";
/// Behind the items of the Select and Sort menus.
pub const POPUP: &str = "color.popup";
/// Between the groups of the right-click menu: the popup border at a quarter.
pub const DIVIDER_BAR: &str = "color.dialog_border/25";
pub const PROGRESS_RAIL: &str = "color.progress_rail";
pub const DISK_LINE: &str = "color.disk_line";
pub const DISK_HEADER_TEXT: &str = "color.disk_header_text";
/// A disabled or inactive icon.
pub const ICON_DIM: &str = "color.icon_dim";
/// The help icon's frame, its icon and its corners.
pub const TICK_DISABLED: &str = "color.tick_disabled";
pub const HELP_BORDER: &str = "color.help_border";
pub const HELP_ICON: &str = "color.help_icon";
pub const PROGRESS_LINE_RADIUS: &str = "radius.progress_line";
pub const HELP_RADIUS: &str = "radius.help";
/// The focus line of a text field.
pub const FOCUS_LINE_RADIUS: &str = "radius.focus_line";
pub const GALLERY_ICON_BOX_RADIUS: &str = "radius.gallery_icon_box";
/// The checkbox corners.
pub const CHECKBOX_RADIUS: &str = "radius.checkbox";
/// The Compare screen: the frames of the left and right image, the panels, the split line, the thumbnails.
pub const COMPARE_LEFT: &str = "color.compare_left";
pub const COMPARE_RIGHT: &str = "color.compare_right";
pub const COMPARE_RIGHT_BUTTON: &str = "color.compare_right_button";
pub const COMPARE_BACKGROUND: &str = "color.compare_background";
pub const COMPARE_PANEL: &str = "color.compare_panel";
pub const COMPARE_SPLIT: &str = "color.compare_split";
pub const COMPARE_THUMBNAIL: &str = "color.compare_thumbnail";
pub const COMPARE_INFO: &str = "color.compare_info";
pub const COMPARE_MISMATCH: &str = "color.compare_mismatch";
pub const ERROR_TEXT: &str = "color.error_text";
pub const FEATURE_OK: &str = "color.feature_ok";
pub const FEATURE_FAIL: &str = "color.feature_fail";
pub const BOLD: &str = "type.bold";
pub const SMALL: &str = "type.small";
pub const CHIP: &str = "type.chip";
pub const HEADER: &str = "type.header";
/// The body text where it wraps: Slint spaces its lines 17.7 px apart, one-line texts sit in fixed rows.
pub const WRAPPED: &str = "type.wrapped";
pub const AREA_TEXT: &str = "type.area";
pub const HEADING: &str = "type.heading";
pub const TAB: &str = "type.tab";

/// The scan scope: the colour of a value that follows the set, of a tool default and of a value the tool owns.
pub const SCOPE_PRESET: &str = "color.scope_preset";
pub const SCOPE_TOOL: &str = "color.scope_tool";
pub const SCOPE_OWN: &str = "color.scope_own";
pub const SCOPE_BORDER: &str = "color.scope_border";
/// The dot of a setting that differs from the saved preset.
pub const UNSAVED: &str = "color.unsaved";
pub const DESTRUCTIVE: &str = "color.destructive";
pub const CLOSE: &str = "color.close";
pub const ON_DESTRUCTIVE: &str = "color.white";

#[cfg(test)]
mod tests {
    use zelazo::ir::Token;

    use super::*;

    #[test]
    fn every_token_is_in_both_themes() {
        for dark in [true, false] {
            in_theme(&crate::theme(dark));
        }
    }

    fn in_theme(theme: &zelazo::theme::Theme) {
        for color in [
            BUTTON,
            BUTTON_BORDER,
            BUTTON_BORDER_DISABLED,
            BUTTON_DISABLED,
            PRIMARY_DISABLED,
            PRIMARY_DISABLED_TEXT,
            CHECKED_BUTTON,
            CHECKED_BORDER,
            PRIMARY_BORDER,
            CHECKED_DISABLED,
            PRIMARY_BUTTON,
            CHECKBOX_BORDER,
            CHECKBOX_FILL,
            CHECKBOX_EDGE,
            CHECKBOX_EDGE_DISABLED,
            SLIDER_TRACK,
            FIELD_DISABLED,
            GALLERY_FIELD,
            GALLERY_FIELD_DISABLED,
            GALLERY_FIELD_BORDER_DISABLED,
            FIELD_BORDER_DISABLED,
            FIELD,
            TEXT_EDIT,
            TEXT_EDIT_DISABLED,
            TEXT_EDIT_BORDER,
            COMBO_CHEVRON,
            COMBO_BORDER,
            COMBO_CHEVRON_DISABLED,
            COMBO_TEXT_DISABLED,
            DIVIDER,
            ROW,
            ROW_ZEBRA,
            TABLE_HEADER,
            ROW_SELECTED,
            GROUP_HEADER,
            COLUMN_SEPARATOR,
            TAB_MARKER,
            TAB_DONE_ICON,
            TAB_DONE_BACKGROUND,
            TAB_DONE_BORDER,
            TABLE_DIVIDER,
            LIST_HEADER,
            TAB_ITEM,
            FRAMED_ICON,
            FRAMED_ICON_GLYPH,
            BACKDROP,
            DIALOG_BODY,
            DIALOG_BORDER,
            DIALOG_FOOTER,
            DIALOG_TITLE,
            POPUP_ITEM,
            DIALOG_BUTTON,
            FIELD_BORDER,
            COMBO_FILL,
            DIALOG_FIELD_BORDER,
            COMBO_FILL_DISABLED,
            COMBO_BORDER_DISABLED,
            GALLERY_LABEL,
            ICON_MUTED,
            PLACEHOLDER,
            SLIDER_THUMB,
            SLIDER_DOT,
            SLIDER_DOT_HOVERED,
            SLIDER_DOT_PRESSED,
            SLIDER_DOT_DISABLED,
            SLIDER_FILL_DISABLED,
            SLIDER_RAIL_DISABLED,
            FIELD_FOCUSED,
            TOOLBAR_DIVIDER,
            DIALOG_BUTTON_DISABLED,
            STD_BUTTON,
            MENU_ITEM,
            MENU_ROW,
            MENU_ITEM_BORDER,
            STD_BUTTON_BORDER,
            POPUP,
            PROGRESS_RAIL,
            DISK_LINE,
            DISK_HEADER_TEXT,
            ICON_DIM,
            TICK_DISABLED,
            HELP_BORDER,
            HELP_ICON,
            COMPARE_LEFT,
            COMPARE_RIGHT,
            COMPARE_RIGHT_BUTTON,
            COMPARE_BACKGROUND,
            COMPARE_PANEL,
            COMPARE_SPLIT,
            COMPARE_THUMBNAIL,
            COMPARE_INFO,
            COMPARE_MISMATCH,
            ERROR_TEXT,
            FEATURE_OK,
            FEATURE_FAIL,
        ] {
            assert!(theme.color(&Token::new(color)).is_ok(), "{color}");
        }
        for typography in [BOLD, SMALL, HEADER, HEADING, WRAPPED, TAB, AREA_TEXT] {
            assert!(theme.typography(&Token::new(typography)).is_ok(), "{typography}");
        }
    }
}
