//! The system file chooser runs on a worker; until it answers, a plate covers the window and no second chooser can be opened.

use zelazo::{
    app::{Element, Task},
    ir::{
        Align, Edges, Justify, Layer, LayoutStyle, Position,
        tokens::{color, typography},
    },
};

use crate::{
    Krokiet, Msg,
    widgets::{
        controls::{style, text},
        tokens,
    },
};

impl Krokiet {
    /// Runs `ask` (it opens a chooser and turns the answer into a message) on a worker; `Task::none()` while a chooser is open.
    pub(crate) fn choose_task(&mut self, ask: impl FnOnce() -> Msg + Send + 'static) -> Task<Msg> {
        if self.chooser_open {
            return Task::none();
        }
        self.chooser_open = true;
        Task::run(move || Msg::ChooserAnswered(Box::new(ask())))
    }

    pub(crate) fn chooser_answered(&mut self, answer: Msg) -> Task<Msg> {
        self.chooser_open = false;
        self.handle(answer)
    }
}

/// The dim plate over the window while the system chooser is open.
pub fn plate() -> Element<Msg> {
    Element::container("chooser-plate")
        .layer(Layer::Modal)
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                right: Some(0.0),
                bottom: Some(0.0),
                left: Some(0.0),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::BACKDROP), None, None))
        .child(text(
            "chooser-plate-text",
            "Waiting for the file chooser...",
            typography::BODY,
            color::ON_SURFACE,
        ))
}
