//! The help popup of the question mark: Krokiet's help text, opened on the section of the tool shown.

use krokiet_zelazo_widgets::help::{self, HelpMsgs, HelpState};
use zelazo::app::Element;

use crate::{
    Msg, Screen,
    help_content::{SECTIONS, TOOL_SECTIONS},
};

const MSGS: HelpMsgs<Msg> = HelpMsgs {
    section: Msg::HelpSection,
    tab: Msg::HelpTab,
    toggle_tools: Msg::HelpTools,
    close: Msg::ClosePopup,
};

/// On the shown tool's section, or on the first one.
pub fn opened_for(screen: Screen) -> HelpState {
    let section = match screen {
        Screen::Tool(tool) => TOOL_SECTIONS
            .iter()
            .find(|(of, _)| *of == tool)
            .map_or(0, |(_, section)| *section),
        Screen::About => 0,
    };
    HelpState::at(SECTIONS, section)
}

pub fn update(state: &mut HelpState, msg: &Msg) {
    match *msg {
        Msg::HelpSection(section) => {
            *state = HelpState {
                section,
                tab: 0,
                ..*state
            }
        }
        Msg::HelpTab(tab) => state.tab = tab,
        Msg::HelpTools => state.tools_expanded = !state.tools_expanded,
        _ => {}
    }
}

pub fn view(state: HelpState) -> Element<Msg> {
    help::view(SECTIONS, state, &MSGS)
}
