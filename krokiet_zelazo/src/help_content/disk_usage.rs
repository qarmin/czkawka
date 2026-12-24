//! Built by `tools/krokiet_help.py` from czkawka's `krokiet/src/help` and `krokiet/i18n/en/krokiet.ftl`; build it
//! again instead of editing it.

use krokiet_zelazo_widgets::help::{Block, Section, Tab};

pub const SECTION: Section = Section {
    title: "Disk Usage",
    is_tool: true,
    tabs: &[
        Tab {
            title: "Overview",
            blocks: &[
                Block::Heading("What Disk Usage shows"),
                Block::Paragraph(
                    "Disk Usage shows which folders and files take the most space. Every file and folder is drawn as a shape whose area is proportional to its size, so the biggest space consumers are visible at a glance.",
                ),
                Block::Paragraph(
                    "There are two views. Treemap draws nested rectangles. Rings draws concentric rings, with the scanned folder in the middle and its subfolders in the rings around it.",
                ),
                Block::Paragraph(
                    "Colors show the type of a file, for example audio, video, images or archives. Folders have a color of their own.",
                ),
            ],
        },
        Tab {
            title: "Usage",
            blocks: &[
                Block::Heading("Working with the chart"),
                Block::Paragraph(
                    "Add folders to Included Paths in the bottom panel and press Scan. The chart appears when the scan is finished.",
                ),
                Block::Bullet("Hover over a shape to see the name, size and type of the item."),
                Block::Bullet(
                    "Click a shape to select it. The details of the selected item are shown below the chart.",
                ),
                Block::Bullet(
                    "Double click a shape to open the item in the system file manager or default application.",
                ),
                Block::Bullet(
                    "Scroll up to zoom one level into the selected folder, it works when an item is selected. Scroll down to zoom out by one level. The Zoom out button does the same.",
                ),
                Block::Bullet(
                    "In the Rings view a list of folders is shown on the left, it can be expanded, and the center of the rings shows the size and the name of the folder that is zoomed.",
                ),
                Block::Bullet(
                    "Right click a shape to open the menu: open the item or its parent folder, copy its path or use Move to trash. For now Move to trash only removes the item from the chart, the file stays on the disk.",
                ),
                Block::Bullet(
                    "The type icons above the chart hide or show a file type, and the icon with borders turns on nested borders. The Levels slider, available in the Rings view, sets how many levels of folders are drawn, from 2 to 8 and 6 by default.",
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
                    "Ignore excluded items: on by default, so the excluded items patterns from the settings are not applied and hidden folders, caches and node_modules are counted. Untick it to skip them, the total then can be lower than the real disk usage.",
                ),
                Block::Bullet(
                    "Ignore excluded folders: measures also the folders from Excluded Paths in the bottom panel.",
                ),
                Block::Bullet(
                    "File type detection: files are recognized by extension. Files with an unknown extension can also be recognized by reading their beginning, by default only for files of at least 1 MiB, which is fast and covers most of the used space, or for all files, which is much slower.",
                ),
                Block::Bullet(
                    "Detail: Group entries smaller than merges entries that are a smaller share of their folder than the chosen one, from 1/100 to 1/10000000 and 1/1000000 by default. Smallest entry shown hides entries narrower than 1 to 10 pixels. Folders narrower than this are one block, from 0 to 60 pixels, where 0 turns it off. Showing more entries gives a more precise chart, but it takes longer to draw. Changes are applied immediately.",
                ),
                Block::Paragraph(
                    "The options of Disk Usage are not saved in presets and are restored to their defaults after restarting the application.",
                ),
            ],
        },
        Tab {
            title: "Limitations",
            blocks: &[
                Block::Heading("Good to know"),
                Block::Bullet(
                    "Symbolic links are not followed and have a size of zero. Hard links are counted once for every name.",
                ),
                Block::Bullet("Very small entries are grouped into one block, because they would be too small to see."),
                Block::Bullet(
                    "The total is the sum of the sizes of the files found by the scan, not of the space allocated on the disk. It can differ from the usage reported by the system, for example because of excluded folders, other filesystems or files that cannot be read.",
                ),
                Block::Bullet(
                    "The chart shows the state from the moment of the scan. Files changed later are not reflected until the next scan.",
                ),
            ],
        },
    ],
};
