//! Built by `tools/krokiet_help.py` from czkawka's `krokiet/src/help` and `krokiet/i18n/en/krokiet.ftl`; build it
//! again instead of editing it.

use krokiet_zelazo_widgets::help::{Block, Section, Tab};

pub const DUPLICATE_FILES: Section = Section {
    title: "Duplicate Files",
    is_tool: true,
    tabs: &[
        Tab {
            title: "Overview",
            blocks: &[
                Block::Heading("Finding identical files"),
                Block::Paragraph(
                    "Duplicate Files finds files with the same content, even if their names and locations differ. Files are grouped by size, then compared by a fast hash of the first and the last 4 KB of the file, and only the files that still match get a hash of the whole content. Smaller files are hashed whole at once.",
                ),
                Block::Paragraph(
                    "Only hashes are compared, the files are not compared byte by byte. Candidates must have exactly the same size and the same Blake3 hash, so a false match is practically impossible.",
                ),
                Block::Paragraph(
                    "Hard links are ignored by default, so one file with many names is not reported as duplicates, and symbolic links are never followed. The methods that compare only the size or the name do not read the files at all.",
                ),
            ],
        },
        Tab {
            title: "Options",
            blocks: &[
                Block::Heading("Options of the tool"),
                Block::Bullet(
                    "Check method: Hash compares the content and is recommended. Size and Name compare only the size or the name and give many false results. Size and Name combines both.",
                ),
                Block::Bullet(
                    "Hash type: Blake3 is the default and is both fast and strong. CRC32 and XXH3 are fast but not cryptographic. All three are good enough in practice.",
                ),
                Block::Bullet("Case sensitive: matters only for the methods that compare names."),
                Block::Bullet(
                    "Use prehash and the minimal sizes of cached files are in the general settings. The prehash stage always runs, the option controls only whether the partial hashes are saved in the cache. Files smaller than the minimal sizes are not stored in the cache, because reading them is cheaper than loading the cache.",
                ),
                Block::Bullet(
                    "Image preview: shown in the general settings, it shows a preview of the highlighted image.",
                ),
            ],
        },
        Tab {
            title: "Tips",
            blocks: &[
                Block::Heading("Good to know"),
                Block::Bullet(
                    "No duplicates found: the default minimal file size is 16 KB, smaller files are skipped. Lower it in Settings, the value there is in KB. Tiny files are skipped on purpose, because they are often equal by coincidence and would bury the important results.",
                ),
                Block::Bullet(
                    "The counter of the full hash stage shows only the files that reached it. Files that differ in size or in the partial hash do not need a full hash, so the number is smaller than the number of scanned files.",
                ),
                Block::Bullet(
                    "Files from the trash should not be found, because the default excluded items skip them. If they appear, the list of excluded items was probably changed or cleared.",
                ),
                Block::Bullet(
                    "Scanning a hard disk is slow because of seeks. Keep the cache and the prehash enabled and scan smaller parts of the drive.",
                ),
                Block::Bullet(
                    "To keep the originals safe, mark the folder with them as a reference folder. Hardlink and Softlink are available in this tool.",
                ),
                Block::Bullet("Stop reacts between files, so a very big file can delay stopping for a while."),
            ],
        },
    ],
};

pub const EMPTY_FOLDERS: Section = Section {
    title: "Empty Folders",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Finding empty folders"),
            Block::Paragraph(
                "Empty Folders finds folders that contain no files. A folder that contains only other empty folders is empty too, and only the topmost folder of such a branch is listed. Deleting it removes the whole branch.",
            ),
            Block::Paragraph(
                "A folder that contains any other entry, even a symbolic link, is not empty. A folder with an excluded subfolder or one that cannot be read is not empty either. The size and extension filters do not apply.",
            ),
            Block::Paragraph(
                "The tool has no options. Use Delete or Move on the checked folders, or Trash to be able to restore them.",
            ),
        ],
    }],
};

pub const BIG_FILES: Section = Section {
    title: "Big Files",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Finding the biggest files"),
            Block::Paragraph(
                "Big Files lists the biggest or the smallest files in the scanned folders, which is a quick way to find what takes the most space.",
            ),
            Block::Bullet("Method: The Biggest or The Smallest."),
            Block::Bullet("Number of files: how many entries are shown, 50 by default."),
            Block::Paragraph(
                "The global filters of the minimal and the maximal file size are ignored here, and files of 0 bytes are never listed.",
            ),
            Block::Paragraph(
                "For a visual overview of the whole disk use Disk Usage. Big Files is better when you need a list that can be selected and processed.",
            ),
        ],
    }],
};

pub const EMPTY_FILES: Section = Section {
    title: "Empty Files",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Finding empty files"),
            Block::Paragraph(
                "Empty Files finds files that have a size of 0 bytes. The options can extend the search to other files that carry no useful data.",
            ),
            Block::Bullet(
                "Files filled with null bytes: also reports files that are not empty, but contain only zero bytes. Disabled by default.",
            ),
            Block::Bullet(
                "Files filled with non-printable characters: also reports files in which every byte is not a visible ASCII character, so also files made only of bytes above 127, for example some text files in non-Latin alphabets. Disabled by default.",
            ),
            Block::Paragraph("The global filters of the file size are ignored in this tool."),
            Block::Paragraph(
                "Some programs create empty files on purpose, for example lock files or markers, so check the results before deleting.",
            ),
        ],
    }],
};

pub const TEMPORARY_FILES: Section = Section {
    title: "Temporary Files",
    is_tool: true,
    tabs: &[Tab {
        title: "Overview",
        blocks: &[
            Block::Heading("Finding temporary files"),
            Block::Paragraph(
                "Temporary Files finds files whose names end with one of the entries of a list of typical temporary suffixes, like partial downloads, backups and cache files. The comparison ignores the case of letters.",
            ),
            Block::Paragraph(
                "The list can be edited in the options of the tool and restored with the Reset button. The default list contains: #, thumbs.db, .bak, ~, .tmp, .temp, .ds_store, .crdownload, .part, .cache, .dmp, .download and .partial.",
            ),
            Block::Paragraph(
                "The list must not be empty and the size filters do not apply. Files that look temporary can still be in use, so close other programs before deleting them.",
            ),
        ],
    }],
};
