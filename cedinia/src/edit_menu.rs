//! The toolbar of a text field that is held down, as Android floats it over the field: cut and copy while there is a
//! selection, paste, and select all until everything is selected. Each action is the key chord of it, sent to the
//! field, so the framework's own clipboard handling does the work and the selection stays where the user left it.

use zelazo::{
    app::{Element, Hold, Key, Modifiers, Task, ViewCx},
    ir::{Anchor, AnchorAlign, AnchorSide, Edges, FlexDirection, Layer, LayoutStyle, Style, Token, tokens::color},
    widgets::FieldLook,
};

use crate::{
    Cedinia, Msg,
    edit_caret::{End, Line},
    i18n::{ids, tr},
    keys,
    look::{self, tokens},
};

const BUTTON_HEIGHT: f32 = 44.0;
const TOOLBAR_PADDING: f32 = 4.0;
const TOOLBAR_GAP: f32 = 2.0;
const TOOLBAR_MARGIN: f32 = 8.0;
const FIELD_GAP: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditAction {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

impl EditAction {
    pub fn label(self) -> String {
        tr(match self {
            Self::Cut => ids::EDIT_CUT,
            Self::Copy => ids::EDIT_COPY,
            Self::Paste => ids::EDIT_PASTE,
            Self::SelectAll => ids::SELECT_ALL,
        })
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Cut => "edit-cut",
            Self::Copy => "edit-copy",
            Self::Paste => keys::EDIT_PASTE,
            Self::SelectAll => "edit-select-all",
        }
    }

    const fn letter(self) -> char {
        match self {
            Self::Cut => 'x',
            Self::Copy => 'c',
            Self::Paste => 'v',
            Self::SelectAll => 'a',
        }
    }

    /// Gives the focus back to the field the toolbar was opened for, then presses the chord there.
    pub fn task(self, field: &str) -> Task<Msg> {
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        };
        Task::batch([Task::focus(field), Task::press_key(Key::Char(self.letter()), ctrl)])
    }
}

/// What the toolbar of a field offers, in Android's order.
fn offered(selected: bool, all_selected: bool) -> Vec<EditAction> {
    let mut actions = Vec::new();
    if selected {
        actions.extend([EditAction::Cut, EditAction::Copy]);
    }
    actions.push(EditAction::Paste);
    if !all_selected {
        actions.push(EditAction::SelectAll);
    }
    actions
}

/// Makes `field` open its toolbar when it is held down, or when a tap meets the caret again or takes a word by a
/// double tap. While the field has the focus it also gets the handles of its caret or selection, and the toolbar floats
/// at the selection.
pub fn attach(
    cx: &ViewCx,
    app: &Cedinia,
    field: Element<Msg>,
    key: &str,
    value: &str,
    look: &FieldLook,
) -> Element<Msg> {
    let owned = key.to_owned();
    let field = field
        .on_text_menu(Msg::ToggleEditMenu(key.to_owned()))
        .on_hold(move |hold| (hold == Hold::Started).then(|| Msg::OpenEditMenu(owned.clone())));
    let Some(cursor) = cx.caret(key) else {
        return field;
    };
    if cx.composition(key).is_some() {
        return field;
    }
    let Some(line) = Line::of(cx, key, value, look) else {
        return field;
    };
    let chars_before = |byte: usize| value.get(..byte).map_or(line.chars(), |head| head.chars().count());
    let (anchor, caret) = (chars_before(cursor.anchor), chars_before(cursor.caret));
    let mut field = field;
    if app.edit_menu.as_deref() == Some(key) {
        let actions = offered(anchor != caret, anchor.abs_diff(caret) == line.chars());
        field = field
            .on_blur(Msg::CloseEditMenu)
            .child(line.marker(key, anchor, caret).child(toolbar(key, &actions)));
    }
    if anchor != caret {
        field = field.child(line.handle(key, End::Anchor, anchor, caret));
    }
    field.child(line.handle(key, End::Caret, caret, anchor))
}

fn toolbar(field: &str, actions: &[EditAction]) -> Element<Msg> {
    let buttons = actions.iter().map(|action| {
        look::sized_button(
            action.key(),
            &action.label(),
            color::SURFACE_VARIANT,
            tokens::ACCENT_LIGHT,
            BUTTON_HEIGHT,
            false,
            Msg::EditAction(field.to_owned(), *action),
        )
        .keeps_focus()
    });
    Element::container(keys::EDIT_SHEET)
        .layout(LayoutStyle {
            direction: FlexDirection::Row,
            gap: TOOLBAR_GAP,
            padding: Edges::all(TOOLBAR_PADDING),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE_VARIANT)),
            border: Some(Token::new(tokens::DIVIDER)),
            radius: Some(Token::new(tokens::RADIUS_DIALOG_MEDIUM)),
            ..Style::default()
        })
        .layer(Layer::Popup)
        .anchored(Anchor {
            gap: FIELD_GAP,
            margin: TOOLBAR_MARGIN,
            ..Anchor::new(AnchorSide::Top).align(AnchorAlign::Center)
        })
        .keeps_focus()
        .on_press_outside(Msg::EditMenuPressedAway(field.to_owned()))
        .with_children(buttons)
}
