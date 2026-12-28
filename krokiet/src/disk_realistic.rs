//! A made-up disk for the pictures of Disk Usage and File Search: about 80 000 files and a few terabytes in the folders
//! a real home has (photos by year, films, music by artist, installers, Rust projects with their `target`, backups).

use std::path::Path;

use czkawka_core::tools::{
    disk_usage::category::FileCategory,
    file_search::entry::{Entry, EntryKind, EntryTable, NO_PARENT},
};

use crate::{
    backend::{SharedTable, cells},
    disk_tree::{Category, Node, next_random},
};

const KIB: u64 = 1024;
const MIB: u64 = KIB * KIB;
const GIB: u64 = MIB * KIB;
const RANDOM_RANGE: f64 = (1_u64 << 31) as f64;
const SEED: u64 = 0xD15C_u64;
const FIRST_YEAR: usize = 2012;
const YEARS: usize = 13;
const EVENTS: [&str; 8] = [
    "Italy trip",
    "Birthday",
    "Wedding",
    "Mountains",
    "Christmas",
    "Seaside",
    "City break",
    "Family barbecue",
];
const ARTISTS: [&str; 24] = [
    "Pink Floyd",
    "Daft Punk",
    "Radiohead",
    "Miles Davis",
    "Massive Attack",
    "Nine Inch Nails",
    "Boards of Canada",
    "Kraftwerk",
    "Portishead",
    "Sigur Ros",
    "Bonobo",
    "Tool",
    "Aphex Twin",
    "Muse",
    "Queen",
    "Metallica",
    "Dire Straits",
    "Nightwish",
    "Hans Zimmer",
    "Ennio Morricone",
    "Led Zeppelin",
    "Depeche Mode",
    "The Prodigy",
    "Mike Oldfield",
];
const SHOWS: [&str; 6] = [
    "Breaking Point",
    "Deep Space Nine",
    "The Expanse",
    "Dark Matter",
    "Severance",
    "Mr Robot",
];
const PROJECTS: [&str; 12] = [
    "czkawka",
    "zelazo",
    "similario",
    "imagia",
    "space_finder",
    "audio_tagger",
    "web_gallery",
    "file_sync",
    "rust_bench",
    "log_viewer",
    "pdf_tools",
    "game_engine",
];
const GAMES: [&str; 8] = [
    "Factorio",
    "Cyberpunk 2077",
    "The Witcher 3",
    "Satisfactory",
    "Baldurs Gate 3",
    "Hollow Knight",
    "Cities Skylines",
    "Elden Ring",
];

struct Maker {
    seed: u64,
}

impl Maker {
    fn below(&mut self, limit: usize) -> usize {
        next_random(&mut self.seed) as usize % limit.max(1)
    }

    fn size(&mut self, smallest: u64, largest: u64) -> u64 {
        let share = next_random(&mut self.seed) as f64 / RANDOM_RANGE;
        smallest + ((largest - smallest) as f64 * share * share) as u64
    }

    fn file(&mut self, name: &str, smallest: u64, largest: u64) -> Node {
        let size = self.size(smallest, largest);
        let category = Category::from_file_category(FileCategory::from_path(Path::new(name)));
        Node::file(name, size, category)
    }

    fn files(&mut self, count: usize, smallest: u64, largest: u64, name: impl Fn(usize) -> String) -> Vec<Node> {
        (0..count)
            .map(|index| self.file(&name(index), smallest, largest))
            .collect()
    }

    fn photos(&mut self) -> Node {
        let years = (0..YEARS)
            .map(|offset| {
                let year = FIRST_YEAR + offset;
                let events = (0..EVENTS.len())
                    .map(|event| {
                        let count = 120 + self.below(260);
                        let mut files =
                            self.files(count, 2 * MIB, 11 * MIB, |index| format!("IMG_{:04}.jpg", index + 1));
                        let raws = self.files(count / 3, 18 * MIB, 38 * MIB, |index| {
                            format!("DSC_{:04}.cr2", index + 1)
                        });
                        files.extend(raws);
                        let month = 1 + (event * 3 + offset) % 12;
                        Node::folder(
                            &format!("{year}-{month:02} {}", EVENTS.get(event).copied().unwrap_or_default()),
                            files,
                        )
                    })
                    .collect();
                Node::folder(&year.to_string(), events)
            })
            .collect();
        Node::folder("Photos", years)
    }

    fn videos(&mut self) -> Node {
        let movies = self.files(70, 2 * GIB, 14 * GIB, |index| {
            format!("Movie {:02} (2160p).mkv", index + 1)
        });
        let shows = SHOWS
            .iter()
            .map(|show| {
                let seasons = (1..=4)
                    .map(|season| {
                        let episodes = self.files(10, 600 * MIB, 2 * GIB, |episode| {
                            format!("{show} S{season:02}E{:02}.mkv", episode + 1)
                        });
                        Node::folder(&format!("Season {season}"), episodes)
                    })
                    .collect();
                Node::folder(show, seasons)
            })
            .collect();
        let clips = self.files(420, 150 * MIB, 3 * GIB, |index| format!("VID_{:04}.mp4", index + 1));
        Node::folder(
            "Videos",
            vec![
                Node::folder("Movies", movies),
                Node::folder("Series", shows),
                Node::folder("Family clips", clips),
            ],
        )
    }

    fn music(&mut self) -> Node {
        let artists = ARTISTS
            .iter()
            .map(|artist| {
                let albums = (1..=4)
                    .map(|album| {
                        let lossless = album % 2 == 0;
                        let tracks = if lossless {
                            self.files(11, 18 * MIB, 48 * MIB, |track| format!("{:02} - Track.flac", track + 1))
                        } else {
                            self.files(13, 4 * MIB, 14 * MIB, |track| format!("{:02} - Track.mp3", track + 1))
                        };
                        Node::folder(&format!("Album {album}"), tracks)
                    })
                    .collect();
                Node::folder(artist, albums)
            })
            .collect();
        Node::folder("Music", artists)
    }

    fn project(&mut self, name: &str) -> Node {
        let modules: Vec<Node> = (0..8)
            .map(|module| {
                let count = 6 + self.below(30);
                Node::folder(
                    &format!("module_{module}"),
                    self.files(count, KIB, 60 * KIB, |index| format!("part_{index}.rs")),
                )
            })
            .collect();
        let mut source = self.files(5, 2 * KIB, 20 * KIB, |index| format!("lib_{index}.rs"));
        source.extend(modules);
        let dep_count = 500 + self.below(500);
        let deps = self.files(dep_count, 20 * KIB, 40 * MIB, |index| format!("libcrate_{index}.rlib"));
        let metadata = self.files(500, 4 * KIB, 3 * MIB, |index| format!("crate_{index}.rmeta"));
        let depinfo = self.files(500, 500, 6 * KIB, |index| format!("crate_{index}.d"));
        let binaries = self.files(4, 20 * MIB, 400 * MIB, |index| format!("{name}_{index}"));
        let mut debug = binaries;
        debug.push(Node::folder("deps", [deps, metadata, depinfo].concat()));
        let incremental = self.files(120, 100 * KIB, 60 * MIB, |index| format!("s-{index:04}.o"));
        debug.push(Node::folder("incremental", incremental));
        Node::folder(
            name,
            vec![
                Node::folder("src", source),
                Node::folder("target", vec![Node::folder("debug", debug)]),
                self.file("Cargo.lock", 20 * KIB, 90 * KIB),
                self.file("Cargo.toml", KIB, 4 * KIB),
                self.file("README.md", KIB, 12 * KIB),
            ],
        )
    }

    fn projects(&mut self) -> Node {
        let mut projects: Vec<Node> = PROJECTS.iter().map(|name| self.project(name)).collect();
        let modules = self.files(5000, 200, 600 * KIB, |index| format!("chunk_{index}.js"));
        projects.push(Node::folder("web_gallery_node_modules", modules));
        Node::folder("Projects", projects)
    }

    fn documents(&mut self) -> Node {
        let kinds = [
            ("Taxes", "pdf", 80 * KIB, 4 * MIB, 400),
            ("Work", "docx", 20 * KIB, 3 * MIB, 700),
            ("Spreadsheets", "xlsx", 15 * KIB, 8 * MIB, 500),
            ("Books", "epub", MIB, 25 * MIB, 600),
            ("Notes", "txt", 200, 80 * KIB, 800),
        ];
        let folders = kinds
            .iter()
            .map(|(name, extension, smallest, largest, count)| {
                Node::folder(
                    name,
                    self.files(*count, *smallest, *largest, |index| {
                        format!("{name}_{index:04}.{extension}")
                    }),
                )
            })
            .collect();
        Node::folder("Documents", folders)
    }

    fn downloads(&mut self) -> Node {
        let installers = [
            "ubuntu-24.04-desktop-amd64.iso",
            "debian-12-netinst.iso",
            "windows11_x64.iso",
            "archlinux-2025.iso",
            "fedora-workstation.iso",
            "proxmox-ve.iso",
            "truenas-scale.iso",
            "kali-linux.iso",
        ];
        let mut images: Vec<Node> = installers
            .iter()
            .map(|name| self.file(name, 900 * MIB, 6 * GIB))
            .collect();
        images.extend(self.files(30, GIB, 9 * GIB, |index| format!("vm_disk_{index}.qcow2")));
        let mixed = self.files(300, 50 * KIB, 800 * MIB, |index| match index % 4 {
            0 => format!("setup_{index}.exe"),
            1 => format!("archive_{index}.zip"),
            2 => format!("photo_{index}.png"),
            _ => format!("manual_{index}.pdf"),
        });
        Node::folder(
            "Downloads",
            vec![Node::folder("ISO and VM images", images), Node::folder("Misc", mixed)],
        )
    }

    fn backups(&mut self) -> Node {
        let mut archives = self.files(40, 2 * GIB, 36 * GIB, |index| format!("home_backup_{index:02}.tar.zst"));
        archives.extend(self.files(24, 500 * MIB, 20 * GIB, |index| format!("phone_{index:02}.zip")));
        Node::folder("Backups", archives)
    }

    fn games(&mut self) -> Node {
        let games = GAMES
            .iter()
            .map(|game| {
                let packs = self.files(14, 500 * MIB, 9 * GIB, |index| format!("data_{index:02}.pak"));
                let libraries = self.files(350, 20 * KIB, 60 * MIB, |index| format!("lib_{index}.dll"));
                let asset_count = 700 + self.below(600);
                let assets = self.files(asset_count, 2 * KIB, 30 * MIB, |index| format!("asset_{index:04}.bin"));
                let mut children = [packs, libraries].concat();
                children.push(Node::folder("assets", assets));
                Node::folder(game, children)
            })
            .collect();
        Node::folder("Games", games)
    }
}

/// The whole made-up home, the same on every run.
pub fn home() -> Node {
    let mut maker = Maker { seed: SEED };
    Node::folder(
        "user",
        vec![
            maker.photos(),
            maker.videos(),
            maker.music(),
            maker.projects(),
            maker.documents(),
            maker.downloads(),
            maker.backups(),
            maker.games(),
        ],
    )
}

/// The summary line of a scan of `tree`, as Krokiet words it.
pub fn summary(tree: &Node) -> String {
    format!(
        "Measured {} files in 3.2s, {} in total",
        tree.file_count(),
        cells::size(tree.size)
    )
}

const NEWEST: u64 = 1_760_000_000;
const MODIFIED_SPAN: u64 = 220_000_000;

/// Every file and folder of `tree` as File Search's table, below one root folder named after the tree.
pub fn table(tree: &Node) -> SharedTable {
    fn add(node: &Node, parent: u32, entries: &mut Vec<Entry>, seed: &mut u64) {
        let is_folder = node.is_folder();
        let category = if is_folder {
            FileCategory::Folder
        } else {
            FileCategory::from_path(Path::new(&node.name))
        };
        let index = u32::try_from(entries.len()).unwrap_or(NO_PARENT);
        entries.push(Entry {
            name: node.name.as_str().into(),
            parent,
            kind: if is_folder {
                EntryKind::Directory
            } else {
                EntryKind::File
            },
            category,
            size: node.size,
            modified: NEWEST - next_random(seed) % MODIFIED_SPAN,
            removed: false,
            repeated_hardlink: false,
        });
        for child in &node.children {
            add(child, index, entries, seed);
        }
    }
    let mut entries = Vec::new();
    let mut seed = SEED;
    let mut root = tree.clone();
    root.name = "/home/user".to_owned();
    add(&root, NO_PARENT, &mut entries, &mut seed);
    SharedTable::new(EntryTable::new(entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN_FILES: usize = 50_000;
    const TIB: u64 = GIB * KIB;

    #[test]
    fn the_made_up_home_is_big_and_the_same_every_time() {
        let tree = home();
        assert!(tree.file_count() >= MIN_FILES);
        assert!(tree.size >= TIB);
        assert_eq!(tree, home());
    }

    #[test]
    fn the_table_holds_every_file_and_folder_of_the_tree() {
        fn nodes(node: &Node) -> usize {
            1 + node.children.iter().map(nodes).sum::<usize>()
        }
        let tree = home();
        assert_eq!(table(&tree).read().len(), nodes(&tree));
    }
}
