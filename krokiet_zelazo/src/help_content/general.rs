//! Built by `tools/krokiet_help.py` from czkawka's `krokiet/src/help` and `krokiet/i18n/en/krokiet.ftl`; build it
//! again instead of editing it.

use krokiet_zelazo_widgets::help::{Block, Section, Tab};

pub const GETTING_STARTED: Section = Section {
    title: "Getting started",
    is_tool: false,
    tabs: &[
        Tab {
            title: "Quick start",
            blocks: &[
                Block::Heading("Scanning in a few steps"),
                Block::Bullet("Choose a tool in the left panel."),
                Block::Bullet(
                    "Add the folders to search in the Included Paths list in the bottom panel. Folders listed in Excluded Paths are skipped.",
                ),
                Block::Bullet("Press Scan and wait for the results. A scan only reads files, it never changes them."),
                Block::Bullet(
                    "Review the results, check the items you want with the checkboxes in the first column and use the action buttons, for example Delete or Move.",
                ),
                Block::Paragraph(
                    "The gear icon under the tool list opens the general settings. The button on the right of it, when visible, opens the options of the currently selected tool.",
                ),
                Block::Paragraph(
                    "Results are only suggestions, so check them before deleting anything. Moving files to the trash instead of deleting them permanently lets you undo a mistake.",
                ),
                Block::Paragraph(
                    "Krokiet is the main graphical frontend of Czkawka. The same scanning engine is used by the command line tool czkawka_cli. The application does not use the Internet: there is no telemetry and no update checking.",
                ),
            ],
        },
        Tab {
            title: "Interface",
            blocks: &[
                Block::Heading("Main window"),
                Block::Bullet(
                    "Left panel: the list of tools. Clicking the logo opens the About page, the gear opens the settings, and the button with the cogs, shown only for tools that have options, opens a popup with the options of the selected tool. The small arrow in the top left corner collapses the whole panel, and the question mark near the logo opens this help.",
                ),
                Block::Bullet(
                    "Results area: found items are shown as rows. Bold rows are headers of groups, for example of a set of identical files.",
                ),
                Block::Bullet(
                    "Action bar: the Scan and Stop buttons, selection helpers and action buttons. Select, Save and Sort are available only when there are results and no scan is running. Move, Delete, Trash and the other actions that change files need at least one checked row.",
                ),
                Block::Bullet("Status line: shows the state of the scan or a short summary of the results."),
                Block::Bullet(
                    "Bottom panel: the folder button on the right side of the action bar shows the directory panel with Included Paths on the left and Excluded Paths on the right. The info button next to it shows the error log with messages collected during the scan. Both use the same place, clicking the active button hides the panel.",
                ),
                Block::Bullet(
                    "Preview: a picture of the highlighted row is shown on the right in Similar Images and Duplicate Files, if the image preview is enabled in the settings, and a video thumbnail in Similar Videos and Video Optimizer, if the thumbnail preview is enabled. The preview is hidden when several rows are highlighted. The splitter between the list and the preview can be dragged.",
                ),
                Block::Heading("Paths"),
                Block::Paragraph(
                    "Included paths are scanned, excluded paths are skipped. Use the buttons above each list to add a folder, add a file or type a path manually. Typing a path is the easiest way to add a network share on Windows.",
                ),
                Block::Paragraph(
                    "Every path has a button that removes it from the list. Double click on a path opens it and right click opens its parent folder.",
                ),
                Block::Paragraph(
                    "The Ref checkbox next to an included path makes it a reference folder, see the Selecting and actions page.",
                ),
            ],
        },
        Tab {
            title: "Results",
            blocks: &[
                Block::Heading("Highlighted and checked rows"),
                Block::Paragraph(
                    "Every row has two separate states. A highlighted row is the one you point at, and a checked row is marked with the checkbox in the first column. Actions such as Delete or Move work on the checked rows. Clicking a row only highlights it, it never checks it.",
                ),
                Block::Bullet(
                    "Click highlights a row and shows its preview. Ctrl+click adds or removes a single row from the highlighted ones, Shift+click highlights a range.",
                ),
                Block::Bullet(
                    "Check rows with the checkboxes, with the Space key on the highlighted rows, or with the Select button.",
                ),
                Block::Bullet("Double click a row to open the file in the default application."),
                Block::Heading("Context menu"),
                Block::Paragraph(
                    "Right click highlights a row and opens a menu. It is not available on group headers.",
                ),
                Block::Bullet("Open Item and Open Parent Folder."),
                Block::Bullet(
                    "Remove from Results hides the row, and Remove All from Folder hides all rows from the folder of the row, also with subfolders in the recursive variant. The files stay on the disk.",
                ),
                Block::Bullet(
                    "Select All from Folder, also recursive, checks all rows from that folder. In tools with groups one item of each group stays unchecked.",
                ),
                Block::Bullet(
                    "Exclude Parent Folder and Exclude Item add the path to Excluded Paths and remove the matching rows from the list.",
                ),
                Block::Bullet(
                    "Rename, which is useful for a single file, and Copy File Name, Copy Parent Folder and Copy Full Path.",
                ),
                Block::Paragraph(
                    "Rows from reference folders are protected from the removing, excluding and selecting entries.",
                ),
                Block::Heading("Sorting and columns"),
                Block::Bullet(
                    "Click a column header to sort by it. The first click sorts descending, the next ones change the direction. The header of the checkbox column sorts by the checked state.",
                ),
                Block::Bullet(
                    "The Sort button opens a popup with sorting by the full name, sorting by focus, which moves the highlighted rows to the top, and reversing the order.",
                ),
                Block::Bullet(
                    "Drag the dividers of the column headers to change the width of the columns. If some columns are not visible, use the horizontal scrollbar below the list.",
                ),
            ],
        },
    ],
};

pub const SELECTION: Section = Section {
    title: "Selecting and actions",
    is_tool: false,
    tabs: &[
        Tab {
            title: "Selecting",
            blocks: &[
                Block::Heading("Checking results"),
                Block::Paragraph(
                    "Actions such as Delete, Move or Trash are applied to the checked rows. Check them with their checkboxes, with Space, or with the Select button, which opens a popup with ready to use modes. The modes depend on the tool.",
                ),
                Block::Bullet("Select all, Unselect all, Invert selection and Custom are available in every tool."),
                Block::Bullet(
                    "In Duplicate Files, Similar Images, Similar Videos and Music Duplicates there are also modes that work on each group: one oldest, newest, biggest or smallest file, all files except the oldest, newest, biggest or smallest, the shortest or the longest path and Invert selection in each group. Similar Images adds variants based on the resolution. Some of the modes can be hidden in the settings.",
                ),
                Block::Paragraph(
                    "The modes that choose one file or all except one always leave one file of the group unchecked. Select all and the inverting modes can check all files of a group, so the delete and trash popups tell how many groups would lose all their files.",
                ),
                Block::Heading("Custom selection"),
                Block::Paragraph(
                    "Custom checks or unchecks rows by the values of the columns, for example the full path, the file name, the path, the size or the date. The columns that you enable must all match.",
                ),
                Block::Bullet(
                    "Text columns use patterns with * as a wildcard. A pattern without * must match the whole value, and without a * at the beginning or at the end the pattern is anchored there. For example *.flac matches FLAC files and C:\\Users\\name\\Desktop* matches everything in that folder.",
                ),
                Block::Bullet("Number columns accept the operators >=, <=, >, < and =. The size is entered in KB."),
                Block::Bullet("Dates are entered as DD-MM-YYYY or YYYY-MM-DD, optionally followed by a time HH:MM:SS."),
                Block::Bullet(
                    "The Select button adds checks and the Unselect button removes them from the matching rows.",
                ),
                Block::Bullet(
                    "The option to select all items except one in each group is on by default and exists only in tools with groups. It is switched off automatically when reference folders were used.",
                ),
                Block::Bullet("The options Case sensitive and Save and restore filter data are also available."),
                Block::Paragraph(
                    "To check everything except one folder, check that folder with Custom and then invert the selection, or mark the folder as a reference folder.",
                ),
            ],
        },
        Tab {
            title: "Actions",
            blocks: &[
                Block::Heading("What the buttons do"),
                Block::Bullet(
                    "Delete: permanently removes the checked files. This cannot be undone. The popup shows how many items will be removed.",
                ),
                Block::Bullet(
                    "Trash: moves the checked files to the system trash, so they can be restored. It may fail on network shares and on drives without a trash folder, then use Delete.",
                ),
                Block::Bullet(
                    "Move: moves the checked files to a chosen folder. On the same drive it is instant, between drives the files are copied and then removed, which can take long. The popup can also copy instead of move, keep the folder structure and rename files on a name conflict instead of skipping them.",
                ),
                Block::Bullet(
                    "Hardlink and Softlink are available in Duplicate Files, Similar Images, Similar Videos and Music Duplicates. In a group with a reference file the links point to it. Otherwise the first checked file is kept and the other checked files of the group are replaced with links to it, so check at least two files in a group.",
                ),
                Block::Bullet(
                    "A hard link makes all names share the same data, so it takes the space only once. It works only inside one drive. On Windows a symbolic link needs administrator rights or enabled Developer Mode.",
                ),
                Block::Bullet(
                    "Save: asks for a folder and writes the results to three files there, a text file and a pretty and a compact JSON file. Saved results cannot be loaded back, a new scan is needed.",
                ),
                Block::Bullet(
                    "Rename is available in Bad Extensions and Bad Names, Optimize in Video Optimizer, Clean in Exif Remover and Compare in Similar Images.",
                ),
                Block::Paragraph(
                    "Do not hardlink system or application files. A change of one name would then change every name. Add system folders like C:\\Windows or /usr to the excluded paths before scanning.",
                ),
            ],
        },
        Tab {
            title: "Reference folders",
            blocks: &[
                Block::Heading("Protecting your originals"),
                Block::Paragraph(
                    "A reference folder is scanned, but its files can never be checked or changed. They are shown only as the originals that the other files were compared with. Reference folders work in tools with groups: Duplicate Files, Similar Images, Similar Videos and Music Duplicates.",
                ),
                Block::Paragraph(
                    "Check the Ref checkbox next to an included path to make it a reference folder. Typical use: add your curated library as a reference, add the downloads folder as a normal path, scan, check all rows and delete. Only the copies outside the library are removed.",
                ),
                Block::Paragraph(
                    "Only groups that contain a file from a reference folder are shown. A group made only of files from normal folders, or only from reference folders, is hidden. In a group the reference file is shown in the header row, only one file per group.",
                ),
                Block::Paragraph("If all included paths are marked as reference, the scan does not start."),
            ],
        },
    ],
};

pub const SETTINGS: Section = Section {
    title: "Settings",
    is_tool: false,
    tabs: &[
        Tab {
            title: "Filters",
            blocks: &[
                Block::Heading("Scan filters"),
                Block::Paragraph("The filters are in Settings, not in the directory panel. They apply to all tools."),
                Block::Bullet(
                    "Allowed extensions: leave empty to scan all files or enter a list like jpg,png. The keywords image, video, music and text expand to the matching extensions.",
                ),
                Block::Bullet("Excluded extensions: extensions that are skipped."),
                Block::Bullet(
                    "Excluded items: comma separated wildcard patterns matched against the whole path, for example */tmp*,*/.git/*. Every pattern must contain *. The keyword DEFAULT inserts the default patterns. The defaults skip the trash, .git, node_modules, caches and on Linux the hidden folders in /home.",
                ),
                Block::Bullet("File size: the minimal and the maximal size of scanned files, in KB."),
                Block::Bullet("Recursive search: scan the subfolders too."),
                Block::Bullet("Hide hard links: count files that share the same data only once. On by default."),
                Block::Heading("Excluded paths or excluded items"),
                Block::Paragraph(
                    "Excluded paths are whole folders chosen in the directory panel. They are pre-filled with system folders such as /proc, /dev, /sys and /snap on Linux or C:\\Windows on Windows. Excluded items are patterns, so they can skip a kind of folder everywhere, for example */@ea* for Synology metadata or */.fuse_hidden* for temporary files of FUSE filesystems.",
                ),
            ],
        },
        Tab {
            title: "General",
            blocks: &[
                Block::Heading("General options"),
                Block::Bullet("Language: changes immediately, no restart is needed."),
                Block::Bullet("Dark theme: changes immediately."),
                Block::Bullet("Show only icons: hides the labels of the action buttons; a tooltip names each one."),
                Block::Bullet(
                    "Thread number: how many CPU threads the scans use, 0 means all. Needs a restart. Lower it to keep the computer responsive during big scans.",
                ),
                Block::Bullet(
                    "Application scale: manual scale of the interface, useful on high resolution screens. It works only when Use manual application scale is checked, otherwise the scale is detected automatically. Needs a restart.",
                ),
                Block::Bullet(
                    "Use cache: remembers the results of costly calculations, for example hashes, so repeated scans are much faster.",
                ),
                Block::Bullet(
                    "Delete automatically outdated cache entries: checks at most once a week if the cached files still exist and are unchanged.",
                ),
                Block::Bullet(
                    "Ignore other filesystems: on Linux, does not enter folders that are on other drives than the scanned folder. Off by default.",
                ),
                Block::Bullet("Load window size at startup, play a sound and show a notification when a scan ends."),
                Block::Bullet(
                    "The buttons for opening the configuration and the cache folder, and counters of the size of the cache, thumbnails and logs.",
                ),
                Block::Paragraph(
                    "The settings are saved when the application is closed normally. After a crash the changes made in that session are lost, except presets saved with their buttons.",
                ),
            ],
        },
        Tab {
            title: "Presets",
            blocks: &[
                Block::Heading("Presets"),
                Block::Paragraph(
                    "A preset stores the included and excluded paths, the filters and the options of all tools. Switch between presets to keep, for example, one configuration for photos and another for backups. Language, theme, scale and window size are global and are not part of presets.",
                ),
                Block::Paragraph(
                    "There are ten user presets and one reserved slot used for folders passed on the command line.",
                ),
                Block::Paragraph(
                    "The presets are saved in files named config_preset_0.json to config_preset_10.json in the configuration folder, the number is one less than the number shown in the application. The global settings are in config_general.json. The preset buttons save, load and reset a preset immediately.",
                ),
            ],
        },
        Tab {
            title: "Config and cache",
            blocks: &[
                Block::Heading("Where the files are stored"),
                Block::Bullet("Linux: configuration in ~/.config/krokiet and cache in ~/.cache/czkawka."),
                Block::Bullet(
                    "macOS: configuration in ~/Library/Application Support/pl.Qarmin.Krokiet and cache in ~/Library/Caches/pl.Qarmin.Czkawka.",
                ),
                Block::Bullet(
                    "Windows: configuration in %APPDATA%\\Qarmin\\Krokiet\\config and cache in %LOCALAPPDATA%\\Qarmin\\Czkawka\\cache.",
                ),
                Block::Paragraph(
                    "The cache is shared by Krokiet and the command line tool. It stores only metadata such as hashes, sizes and dates, so even a huge scan produces a cache of at most a few hundred megabytes.",
                ),
                Block::Paragraph(
                    "The Clean outdated cache button in the settings removes the entries of files that no longer exist or have changed. If results look wrong or the application crashes while loading the cache, delete the cache folder, the next scan rebuilds it.",
                ),
                Block::Paragraph(
                    "Do not run two instances of the same tool at the same time, because they can corrupt its cache. Different tools use different cache files.",
                ),
                Block::Heading("Portable mode"),
                Block::Paragraph(
                    "Set the environment variables CZKAWKA_CONFIG_PATH and CZKAWKA_CACHE_PATH before starting the application to keep the configuration and the cache in a chosen folder, for example on a USB drive.",
                ),
                Block::Paragraph(
                    "The option to also save the cache as JSON makes it possible to inspect or edit it. The JSON file is read only when the binary cache file does not exist, so delete the binary file after editing the JSON.",
                ),
            ],
        },
    ],
};

pub const SHORTCUTS: Section = Section {
    title: "Shortcuts",
    is_tool: false,
    tabs: &[Tab {
        title: "Shortcuts",
        blocks: &[
            Block::Heading("Result lists"),
            Block::Paragraph(
                "The keys work when the list has the focus and a row was clicked before. They move the highlight and skip the headers of groups.",
            ),
            Block::Bullet(
                "Up and Down arrows: move the highlight by one row. Hold Shift to extend the highlighted range.",
            ),
            Block::Bullet("Page Up and Page Down: move by a whole page."),
            Block::Bullet("Home and End: jump to the first or the last row."),
            Block::Bullet("Space: check or uncheck all highlighted rows."),
            Block::Bullet("Enter: open the current item."),
            Block::Bullet(
                "Ctrl+A: highlight all rows. It does not check them, press Space afterwards to check them all.",
            ),
            Block::Heading("Mouse"),
            Block::Bullet(
                "Click highlights a row, Ctrl+click adds or removes one row and Shift+click highlights a range.",
            ),
            Block::Bullet("Double click opens the item."),
            Block::Bullet(
                "Right click opens a menu with actions for the row, for example opening the parent folder or excluding the item from further scans.",
            ),
            Block::Bullet("In Disk Usage the mouse wheel zooms the chart."),
        ],
    }],
};
