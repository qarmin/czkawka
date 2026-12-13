use gtk4::prelude::*;

use crate::{CZK_ICON_INFO, CZK_ICON_KROKIET, CZK_ICON_SETTINGS, flg, helpers::image_operations::set_icon_of_button};

#[derive(Clone)]
pub struct GuiHeader {
    pub button_settings: gtk4::Button,
    pub button_app_info: gtk4::Button,
    pub button_krokiet: gtk4::Button,
}

impl GuiHeader {
    pub(crate) fn create_from_builder(builder: &gtk4::Builder) -> Self {
        let button_settings: gtk4::Button = builder.object("button_settings").expect("Cambalache");
        let button_app_info: gtk4::Button = builder.object("button_app_info").expect("Cambalache");
        let button_krokiet: gtk4::Button = builder.object("button_krokiet").expect("Cambalache");

        set_icon_of_button(&button_settings, CZK_ICON_SETTINGS);
        set_icon_of_button(&button_app_info, CZK_ICON_INFO);
        set_icon_of_button(&button_krokiet, CZK_ICON_KROKIET);

        Self {
            button_settings,
            button_app_info,
            button_krokiet,
        }
    }

    pub(crate) fn update_language(&self) {
        self.button_settings
            .set_tooltip_text(Some(&flg!("header_setting_button_tooltip")));
        self.button_app_info
            .set_tooltip_text(Some(&flg!("header_about_button_tooltip")));
        self.button_krokiet
            .set_tooltip_text(Some(&flg!("header_krokiet_button_tooltip")));
    }
}
