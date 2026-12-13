use gdk4::gdk_pixbuf::Pixbuf;
use gtk4::{Builder, Button, Orientation, Picture, Window, prelude::*};

use crate::{flg, gtk_traits::WidgetTraits};

#[derive(Clone)]
pub struct GuiAbout {
    pub about_dialog: gtk4::AboutDialog,

    pub button_repository: Button,
    pub button_donation: Button,
    pub button_krokiet: Button,
    pub button_instruction: Button,
    pub button_translation: Button,
    pub button_other_apps: Button,
}

impl GuiAbout {
    pub(crate) fn create_from_builder(window_main: &Window, logo: &Pixbuf) -> Self {
        let glade_src = include_str!("../../ui/about_dialog.ui").to_string();
        let builder = Builder::from_string(glade_src.as_str());

        let about_dialog: gtk4::AboutDialog = builder.object("about_dialog").expect("Cambalache");
        about_dialog.set_modal(true);
        about_dialog.set_transient_for(Some(window_main));

        about_dialog.set_logo(Picture::for_pixbuf(logo).paintable().as_ref());

        // Taken from command - "git shortlog -s -n -e > a.txt" - remember to remove duplicates
        // First clean it with regex " \<[^\n]+" and next with " +[0-9]+\t" and at end replace "([^\n]+)" with ""$1"," (or ""\0",")
        // This should be updated only before releasing new version
        about_dialog.set_authors(&[
            "Rafał Mikrut",
            "Alexis Lefebvre",
            "Thomas Andreas Jung",
            "Peter Blackson",
            "TheEvilSkeleton",
            "Ben Bodenmiller",
            "ChihWei Wang",
            "Dan Dascalescu",
            "Dominik Piątkowski",
            "Igor",
            "Jocelyn Le Sage",
            "Kerfuffle",
            "Shriraj Hegde",
            "krzysdz",
            "0x4A6F",
            "0xflotus",
            "Aarni Koskela",
            "Adam Boguszewski",
            "Alex",
            "Andreas Gerstmayr",
            "AshesOfEther",
            "Caduser2020",
            "CalunVier",
            "Danny Kirkham",
            "Dariusz Niedoba",
            "Douman",
            "Elazar Fine",
            "Farmadupe",
            "Fr_Dae",
            "Gitoffthelawn",
            "Integral",
            "Ivan Habernal",
            "Jan Jurec",
            "Joey Babcock",
            "Jona",
            "Jonathan Hult",
            "Kian-Meng Ang",
            "Liru Wilkowski",
            "Meir Klemfner",
            "Mek101",
            "Michael Grigoryan",
            "Mitchel Stewart",
            "Nick Gallimore",
            "Nikita Karamov",
            "OMEGA_RAZER",
            "Renner0E",
            "Rodrigo Torres",
            "Samuel",
            "Sbgodin",
            "Spirit",
            "Stefan Seering",
            "Syfaro",
            "Sébastien",
            "Tom Paine",
            "Tom Praschan",
            "Torsten Homberger",
            "Yuri Slobodyanyuk",
            "alexdraconian",
            "bakeromso",
            "bellrise",
            "codingnewcode",
            "cyqsimon",
            "endolith",
            "freeducks-debug",
            "jann",
            "kamilek96",
            "kuskov",
            "leapwill",
            "rugk",
            "santiago fn",
            "tecome",
            "tenninjas",
            "undefined-landmark",
        ]);

        let custom_box = about_dialog.get_all_boxes()[2].clone(); // TODO may not be stable enough between GTK versions
        let new_box = gtk4::Box::new(Orientation::Horizontal, 5);

        let button_repository = Button::builder().label("Repository").build();
        let button_donation = Button::builder().label("Donation").build();
        let button_krokiet = Button::builder().label("Krokiet").build();
        let button_instruction = Button::builder().label("Instruction").build();
        let button_translation = Button::builder().label("Translation").build();
        let button_other_apps = Button::builder().label("Other Apps").build();

        new_box.append(&button_repository);
        new_box.append(&button_donation);
        new_box.append(&button_krokiet);
        new_box.append(&button_instruction);
        new_box.append(&button_translation);
        new_box.append(&button_other_apps);

        custom_box.append(&new_box);

        Self {
            about_dialog,
            button_repository,
            button_donation,
            button_krokiet,
            button_instruction,
            button_translation,
            button_other_apps,
        }
    }

    pub(crate) fn update_language(&self) {
        let mut comment_text: String = "2020 - 2026  Rafał Mikrut(qarmin)\n\n".to_string();
        comment_text += &flg!("about_window_motto");
        comment_text += "\n\n";
        comment_text += &flg!("krokiet_new_app");
        self.about_dialog.set_comments(Some(&comment_text));

        self.button_repository
            .set_tooltip_text(Some(&flg!("about_repository_button_tooltip")));
        self.button_donation
            .set_tooltip_text(Some(&flg!("about_donation_button_tooltip")));
        self.button_instruction
            .set_tooltip_text(Some(&flg!("about_instruction_button_tooltip")));
        self.button_translation
            .set_tooltip_text(Some(&flg!("about_translation_button_tooltip")));

        self.button_repository.set_label(&flg!("about_repository_button"));
        self.button_donation.set_label(&flg!("about_donation_button"));
        self.button_krokiet.set_label("Krokiet");
        self.button_instruction.set_label(&flg!("about_instruction_button"));
        self.button_translation.set_label(&flg!("about_translation_button"));
        self.button_other_apps.set_label(&flg!("about_other_apps_button"));
    }
}
