//! Built by `tools/krokiet_help.py` from czkawka's `krokiet/src/help` and `krokiet/i18n/en/krokiet.ftl`; build it
//! again instead of editing it.

use krokiet_zelazo_widgets::help::{Block, Section, Tab};

pub const SECTION: Section = Section {
    title: "File Search",
    is_tool: true,
    tabs: &[
        Tab {
            title: "Overview",
            blocks: &[
                Block::Heading("What File Search shows"),
                Block::Paragraph(
                    "File Search lists every file and folder found in the included paths in one flat list, like a file search tool. Scan once, then filter, sort, browse and delete without scanning again.",
                ),
                Block::Paragraph("The size of a folder is the sum of the sizes of everything inside it."),
            ],
        },
        Tab {
            title: "Usage",
            blocks: &[
                Block::Heading("Working with the list"),
                Block::Paragraph(
                    "Add folders to Included Paths in the bottom panel and press Scan. The list appears when the scan is finished.",
                ),
                Block::Bullet(
                    "Type in the filter field to narrow the list. By default the text is searched in the name, ignoring letter case. Regex treats it as a regular expression, Match case makes it case sensitive and Full path searches the whole path instead of the name only. An invalid regular expression turns the message red and leaves the list unchanged.",
                ),
                Block::Bullet(
                    "The icons below the filter show only the chosen kinds of entries, for example folders, audio or images. Hover an icon to see its name and how many entries of that kind match the text filter. Several can be active at once, with none chosen everything is shown.",
                ),
                Block::Bullet("Click a column header to sort by it, click it again to reverse the order."),
                Block::Bullet(
                    "Click a row to select it, Ctrl+click to add or remove a row and Shift+click to select a range. The check box toggles a single row. The Select button (Select all, Deselect all, Invert selection) works on the rows shown by the current filter.",
                ),
                Block::Bullet(
                    "The Trash and Delete buttons act on the selected rows that are shown. A selected folder is removed with everything inside it, entries selected inside a selected folder are not counted twice. A confirmation lists how many files and folders will be removed.",
                ),
                Block::Bullet(
                    "Double click a row or use its right click menu to open it, open the parent folder or copy the path.",
                ),
            ],
        },
        Tab {
            title: "Settings",
            blocks: &[
                Block::Heading("Options of the tool"),
                Block::Paragraph(
                    "These options are available after clicking the tool settings button in the left panel.",
                ),
                Block::Bullet(
                    "Ignore excluded items: on by default, so the excluded items patterns from the settings are not applied and hidden folders, caches and node_modules are listed.",
                ),
                Block::Bullet(
                    "Ignore excluded folders: lists also the folders from Excluded Paths in the bottom panel.",
                ),
                Block::Bullet(
                    "File type detection: files are recognized by extension, which is the fastest. Files with an unknown extension can also be recognized by reading their beginning, by default only for files of at least 1 MiB, or for all files, which is much slower.",
                ),
            ],
        },
        Tab {
            title: "Limitations",
            blocks: &[
                Block::Heading("Good to know"),
                Block::Bullet("Symbolic links are listed but not followed and have a size of zero."),
                Block::Bullet(
                    "A file with several hard links is counted once in the size of folders, but every name is listed with its own size.",
                ),
                Block::Bullet(
                    "The list shows the state from the moment of the scan. Files changed later are not reflected until the next scan.",
                ),
            ],
        },
    ],
};
