//! Built by `tools/krokiet_help.py` from czkawka's `krokiet/src/help` and `krokiet/i18n/en/krokiet.ftl`; build it
//! again instead of editing it.

use krokiet_zelazo_widgets::help::{Block, Section, Tab};

pub const FAQ: Section = Section {
    title: "FAQ",
    is_tool: false,
    tabs: &[
        Tab {
            title: "General",
            blocks: &[
                Block::Question("Does the app delete files on its own?"),
                Block::Answer(
                    "No. A scan only reads files. Nothing is deleted, moved or renamed until you choose an action and confirm it.",
                ),
                Block::Question("Does the application use the Internet?"),
                Block::Answer(
                    "No. It has no telemetry, no update checks and no networking code. Official downloads are only on the GitHub releases page and on crates.io.",
                ),
                Block::Question("What is the difference between Czkawka, Krokiet and the CLI?"),
                Block::Answer(
                    "All of them use the same scanning engine. Krokiet is the current graphical interface, the GTK version is deprecated and receives no new features, and czkawka_cli is the command line version for scripts.",
                ),
                Block::Question("What is the license?"),
                Block::Answer(
                    "The engine, the command line tool, the GTK version and the zelazo versions of Krokiet and Cedinia are MIT. The Slint version of Krokiet is GPL-3.0 as a whole, because it uses Slint under its free license, but its own code is MIT. Images and audio are CC BY 4.0.",
                ),
                Block::Question("Which build should I download?"),
                Block::Answer(
                    "Take the krokiet build for your system with the default renderer. Use the other renderers only if the default one shows blurry text or crashes. Builds with heif, raw or avif in the name are needed only for those image formats. AppImage is no longer provided, and Snap and Flatpak are outdated.",
                ),
                Block::Question("Which systems are supported?"),
                Block::Answer(
                    "Windows 10 or newer, Linux like Ubuntu 22.04 or newer and macOS on Intel and Apple Silicon. Windows 7 and older are not supported.",
                ),
                Block::Question("Is there a version for Android?"),
                Block::Answer("Yes, Cedinia is an experimental Android application based on the same engine."),
                Block::Question("Can I use a nightly build?"),
                Block::Answer(
                    "Yes, builds of the newest code are published on the GitHub releases page under the Nightly tag. They contain new features and fixes, and also unknown bugs.",
                ),
                Block::Question("Can I run two instances at once?"),
                Block::Answer(
                    "Different tools can run at the same time, but never run the same tool twice, because the cache of that tool can be corrupted.",
                ),
            ],
        },
        Tab {
            title: "Scanning",
            blocks: &[
                Block::Question("Why are my identical files not found?"),
                Block::Answer(
                    "Probably they are smaller than the minimal file size, which is 16 KB by default. Lower it in Settings, the value is in KB.",
                ),
                Block::Question("Why are symbolic links not scanned?"),
                Block::Answer(
                    "Symbolic links are never followed. This avoids counting the same data twice and endless loops. To scan a folder behind a link, add its real path.",
                ),
                Block::Question("Are hard links reported as duplicates?"),
                Block::Answer(
                    "No, not by default. Names that share the same data are counted once. Disable the option that hides hard links to see them.",
                ),
                Block::Question("The scan looks frozen near the end and Stop does nothing."),
                Block::Answer(
                    "The work can be stopped only between files. A very big or slow file must be finished first. This is improved in some tools, for example in duplicates and similar videos.",
                ),
                Block::Question("Why are there permission errors in the log?"),
                Block::Answer(
                    "Some folders such as .ssh, /proc or C:\\System Volume Information cannot be read by a normal user. The errors are harmless and the scan continues. Add such folders to the excluded paths to hide them.",
                ),
                Block::Question("How do I scan a network share or an external drive?"),
                Block::Answer(
                    "On Windows type the UNC path in the manual add field, or map the share to a drive letter. Add patterns like */@ea* for Synology or */.Spotlight* for macOS to the excluded items to skip system metadata.",
                ),
                Block::Question("Scanning a hard disk is very slow."),
                Block::Answer(
                    "That is limited by the seek time of the disk. Keep the cache and prehash enabled and scan smaller folders at once.",
                ),
                Block::Question("Why is the CPU used so much?"),
                Block::Answer(
                    "Hashing and decoding use all cores, other stages mostly wait for the disk. Lower the thread number in Settings to limit it, a restart is needed.",
                ),
                Block::Question("Can I scan a phone?"),
                Block::Answer(
                    "Not through MTP, because it is not a normal filesystem. Mount the storage with a tool that exposes it as a folder, or copy the files to the computer.",
                ),
            ],
        },
        Tab {
            title: "Results",
            blocks: &[
                Block::Question("If I check everything and delete, are all copies removed?"),
                Block::Answer(
                    "The modes that choose one file or all except one always leave one file per group. Select all and Invert can check every file of a group, and then the delete popup tells how many groups would lose all their files.",
                ),
                Block::Question("How do I delete duplicates from one folder and keep the other?"),
                Block::Answer(
                    "Mark the folder you want to keep as a reference folder, scan, select all and delete. Files from reference folders are never selected.",
                ),
                Block::Question("Delete or Trash does nothing, or fails."),
                Block::Answer(
                    "Moving to the trash does not work on network shares and on drives without a trash folder, use Delete there. Also check if the parent folder is writable.",
                ),
                Block::Question("Why is Move so slow?"),
                Block::Answer(
                    "Inside one drive a move is instant. Between drives the file is copied and then removed.",
                ),
                Block::Question("What does Hardlink do and can it break something?"),
                Block::Answer(
                    "It replaces the checked duplicates with links to one kept file. It cannot join different drives, then an error is reported and the file stays untouched. Do not use it on system files.",
                ),
                Block::Question("Can I load saved results back?"),
                Block::Answer(
                    "No. Saving always writes a text file and two JSON files, which are for reading and for your own scripts. To see the results in the application, scan again.",
                ),
                Block::Question("Bad Extensions suggests a strange extension."),
                Block::Answer(
                    "Many formats share the same beginning, for example docx, xlsx and jar are all ZIP files. The tool can only name the family of the format, so check before renaming.",
                ),
                Block::Question("What are the .fuse_hidden files?"),
                Block::Answer(
                    "They are created by the operating system when a file that is still open is deleted on a FUSE filesystem. They are not duplicates, add */.fuse_hidden* to the excluded items to skip them.",
                ),
                Block::Question("Broken Files reports an MP3 with an invalid main_data offset."),
                Block::Answer("The decoder is very strict, and the file usually plays fine. You can keep it."),
            ],
        },
        Tab {
            title: "Troubleshooting",
            blocks: &[
                Block::Question("The window is black, empty or crashes."),
                Block::Answer(
                    "Try another renderer. Start the build with all backends through its launcher scripts, or set SLINT_BACKEND=software before starting the application. Also update the graphics drivers.",
                ),
                Block::Question("The text is too small or too big."),
                Block::Answer(
                    "Check Use manual application scale in Settings, set the application scale and restart the application. Without the checkbox the scale is detected automatically.",
                ),
                Block::Question("Similar Videos or Broken Files report that ffmpeg is missing."),
                Block::Answer(
                    "Install ffmpeg so that ffmpeg and ffprobe are in PATH, and restart the application. On Windows ffmpeg.exe can be put next to the Krokiet executable.",
                ),
                Block::Question("HEIC, AVIF or RAW pictures are not found."),
                Block::Answer(
                    "Use a build with the matching feature and install its library. Plain builds do not include HEIF and AVIF.",
                ),
                Block::Question("The antivirus reports Krokiet as a threat."),
                Block::Answer(
                    "This is a known false positive of optimized Rust binaries. The files are built from open source code on a public CI. Allow the file or report it to the antivirus vendor.",
                ),
                Block::Question("Results look wrong or the application crashes while loading the cache."),
                Block::Answer("Delete the cache folder, the next scan builds it again, a bit slower."),
                Block::Question("The interface is slow with a lot of text in the bottom panel."),
                Block::Answer(
                    "A very long text in the bottom panel is slow to draw. Hide the panel, the list of the results itself is not affected.",
                ),
                Block::Question("Can I add folders by drag and drop?"),
                Block::Answer(
                    "Not yet, because the interface library does not support it. Use the add buttons or type the path.",
                ),
                Block::Question("Where can I read more?"),
                Block::Answer(
                    "In the instructions and the FAQ in the instructions folder of the repository, and on the GitHub page of the project, where you can also report problems.",
                ),
            ],
        },
    ],
};
