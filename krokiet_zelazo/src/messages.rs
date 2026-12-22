//! The messages panel: the log of the last scan, read-only as Krokiet's `TextEdit`, so it can be selected and
//! copied but not edited.

use krokiet_zelazo_widgets::tokens;
use zelazo::{
    app::{Element, Task, ViewCx},
    ir::tokens::{radius, typography},
    text_core::Editor,
    widgets::{EditorInput, apply_read_only_input, code_editor},
};

use crate::{Krokiet, Msg};

const KEY: &str = "messages";

/// The text the panel shows and the editor over it, made again only when the messages change.
pub struct MessagesView {
    shown: Vec<String>,
    editor: Editor,
}

impl Default for MessagesView {
    fn default() -> Self {
        Self {
            shown: Vec::new(),
            editor: Editor::new(&text(&[])),
        }
    }
}

fn text(messages: &[String]) -> String {
    let mut lines = vec!["--------------------------------MESSAGES--------------------------------".to_owned()];
    lines.extend(messages.iter().cloned());
    lines.push("----------------------------END OF MESSAGES-----------------------------".to_owned());
    lines.join("\n")
}

impl MessagesView {
    /// Follows the messages after an update; the selection survives an update that did not change them.
    pub fn sync(&mut self, messages: &[String]) {
        if self.shown != messages {
            self.shown = messages.to_vec();
            self.editor = Editor::new(&text(messages));
        }
    }
}

impl Krokiet {
    pub(crate) fn messages_input(&mut self, input: EditorInput) -> Task<Msg> {
        apply_read_only_input(&mut self.messages_view.editor, input).into_task()
    }
}

pub fn view(app: &Krokiet, cx: &ViewCx, height: f32) -> Element<Msg> {
    code_editor(cx, KEY, "Messages", &app.messages_view.editor)
        .height(height)
        .line_numbers(false)
        .typography(typography::BODY)
        .read_only(true)
        .build(Msg::MessagesInput)
        .style(krokiet_zelazo_widgets::controls::style(
            Some(tokens::FIELD),
            Some(tokens::BUTTON_BORDER),
            Some(radius::SM),
        ))
}
