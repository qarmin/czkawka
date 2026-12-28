//! The disk usage tool: the tree of a scan and the directory that the list shows, biggest entries first.

use std::{
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

use czkawka_core::{
    common::{
        path_utils::{path_to_text, text_for_display},
        progress_data::ProgressData,
        tool_data::CommonData,
        traits::Search,
    },
    tools::disk_usage::{
        DiskUsage, DiskUsageParameters,
        category::FileCategory,
        tree::{DiskNode, DiskTree, NodeKind},
    },
};
use humansize::{BINARY, format_size};

use crate::{
    backend::{ScanOutput, ScanRequest},
    data::Row,
    i18n::{found_text, ids, mark_stopped, tr_with},
};

/// The list shows only the biggest entries of a directory so that huge directories stay fast on phones.
pub const MAX_ROWS: usize = 200;
/// The fractions of a row are kept as parts of this many.
pub const SHARE_SCALE: u32 = 1000;

/// Scans the included directories; the rows are made by the application from the returned tree.
pub fn scan(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> ScanOutput {
    let mut tool = DiskUsage::new(DiskUsageParameters::new(request.content_detection()));
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let info = tool.get_information();
    let stopped = tool.get_stopped_search();
    let mut disk = Disk::new(std::mem::take(tool.get_tree_mut()));
    disk.stopped = stopped;
    disk.refresh_summary();
    ScanOutput {
        rows: Vec::new(),
        summary: found_text(info.number_of_files, stopped),
        stopped,
        found: Some(info.number_of_files),
        disk: Some(disk),
        search: None,
    }
}

#[derive(Clone, Debug, Default)]
pub struct Disk {
    tree: DiskTree,
    /// The line over the list: the total size and the number of files.
    pub summary: String,
    files: usize,
    stopped: bool,
    current: Vec<u32>,
    /// The tree address of every row of the list, `None` for rows that are not an entry.
    addresses: Vec<Option<Vec<u32>>>,
}

impl Disk {
    pub fn new(tree: DiskTree) -> Self {
        Self {
            files: tree.roots.iter().map(count_files).sum(),
            tree,
            ..Self::default()
        }
    }

    /// Writes the line over the list again from the current size and number of files.
    pub fn refresh_summary(&mut self) {
        self.summary = mark_stopped(
            tr_with(
                ids::DISK_USAGE_SUMMARY,
                &[
                    ("size", format_size(self.total(), BINARY).into()),
                    ("files", self.files.into()),
                ],
            ),
            self.stopped,
        );
    }

    pub fn total(&self) -> u64 {
        self.tree.total_size()
    }

    fn children(&self) -> &[DiskNode] {
        if self.current.is_empty() {
            &self.tree.roots
        } else {
            self.tree
                .node(&self.current)
                .map_or(&[], |node| node.children.as_slice())
        }
    }

    fn level_size(&self) -> u64 {
        if self.current.is_empty() {
            self.tree.total_size()
        } else {
            self.tree.node(&self.current).map_or(0, |node| node.size)
        }
    }

    /// The names from the whole scan down to the shown directory; the label stands for the whole scan.
    pub fn breadcrumb(&self, all: &str) -> Vec<String> {
        let names = (1..=self.current.len())
            .filter_map(|length| self.current.get(..length))
            .filter_map(|address| self.tree.node(address).map(|node| node.name.to_string()));
        std::iter::once(all.to_owned()).chain(names).collect()
    }

    /// Shows the directory behind breadcrumb segment `level` (0 is the whole scan).
    pub fn go_up_to(&mut self, level: usize) {
        self.current.truncate(level);
    }

    /// Enters the directory shown as row `index`; false when that row is not a directory.
    pub fn enter(&mut self, index: usize) -> bool {
        let Some(Some(address)) = self.addresses.get(index) else {
            return false;
        };
        if !self.tree.node(address).is_some_and(DiskNode::is_directory) {
            return false;
        }
        self.current.clone_from(address);
        true
    }

    /// Takes removed paths out of the tree.
    pub fn forget(&mut self, paths: &[String]) {
        for path in paths {
            if let Some(address) = self.tree.address_of_path(Path::new(path)) {
                if let Some(removed) = self.tree.remove(&address) {
                    self.files = self.files.saturating_sub(count_files(&removed));
                }
                if self.current.starts_with(&address) {
                    self.current.truncate(address.len().saturating_sub(1));
                }
            }
        }
        self.refresh_summary();
    }

    /// The rows of the shown directory; the entries that do not fit [`MAX_ROWS`] become one header row.
    pub fn rows(&mut self) -> Vec<Row> {
        let total = self.level_size();
        let children = self.children();
        let mut addresses = Vec::new();
        let mut rows = Vec::new();
        for (index, node) in children.iter().take(MAX_ROWS).enumerate() {
            let address: Vec<u32> = self.current.iter().copied().chain([index as u32]).collect();
            let path = self.tree.path(&address).map(|path| path_to_text(&path).into_owned());
            let share = share(node.size, total);
            let detail = format!("{:.1}%", f64::from(share) * 100.0 / f64::from(SHARE_SCALE));
            let mut row = Row::file(
                path.unwrap_or_default(),
                text_for_display(&node.name).into_owned(),
                detail,
            )
            .with_size(node.size);
            row.dir = node.is_directory();
            row.category = if row.dir { FileCategory::Folder } else { node.category };
            row.share = share;
            row.inert = node.kind == NodeKind::Inaccessible;
            rows.push(row);
            addresses.push(Some(address));
        }
        let hidden = children.get(MAX_ROWS..).unwrap_or_default();
        if !hidden.is_empty() {
            let size: u64 = hidden.iter().map(|node| node.size).sum();
            rows.push(Row::header(format!(
                "{} - {}",
                tr_with(ids::DISK_USAGE_OTHERS, &[("count", hidden.len().into())]),
                format_size(size, BINARY)
            )));
            addresses.push(None);
        }
        self.addresses = addresses;
        rows
    }
}

fn count_files(node: &DiskNode) -> usize {
    if node.is_directory() {
        node.children.iter().map(count_files).sum()
    } else {
        usize::from(node.kind == NodeKind::File)
    }
}

fn share(size: u64, total: u64) -> u32 {
    if total == 0 {
        return 0;
    }
    u32::try_from(u128::from(size) * u128::from(SHARE_SCALE) / u128::from(total)).unwrap_or(SHARE_SCALE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Disk {
        let photos = DiskNode::directory(
            "photos",
            vec![
                DiskNode::file("a.jpg", 600, FileCategory::Image),
                DiskNode::file("b.jpg", 200, FileCategory::Image),
            ],
        );
        let root = DiskNode::directory(
            "/data",
            vec![photos, DiskNode::file("movie.mkv", 200, FileCategory::Video)],
        );
        Disk::new(DiskTree::new(vec![root]))
    }

    #[test]
    fn rows_of_a_directory_carry_their_share_and_path() {
        let mut disk = sample();
        disk.rows();
        assert!(disk.enter(0));
        let rows = disk.rows();
        assert_eq!(
            rows.iter().map(|row| row.title.as_str()).collect::<Vec<_>>(),
            ["photos", "movie.mkv"]
        );
        assert_eq!(rows[0].share, 800);
        assert!(rows[0].dir && !rows[1].dir);
        assert_eq!(rows[0].path, "/data/photos");
        assert_eq!(rows[0].category, FileCategory::Folder);
        assert_eq!(rows[1].category, FileCategory::Video);
    }

    #[test]
    fn entering_a_directory_and_going_up_follow_the_breadcrumb() {
        let mut disk = sample();
        disk.rows();
        assert!(disk.enter(0));
        disk.rows();
        assert!(disk.enter(0));
        assert_eq!(disk.breadcrumb("All"), ["All", "/data", "photos"]);
        disk.rows();
        assert!(!disk.enter(0), "a file is not entered");
        disk.go_up_to(1);
        assert_eq!(disk.breadcrumb("All"), ["All", "/data"]);
    }

    #[test]
    fn forgetting_a_path_shrinks_the_tree() {
        let mut disk = sample();
        disk.rows();
        disk.enter(0);
        disk.rows();
        disk.forget(&["/data/photos/a.jpg".to_owned()]);
        assert_eq!(disk.total(), 400);
        assert!(disk.summary.contains('2'), "{}", disk.summary);
        assert_eq!(disk.rows().len(), 2);
    }

    #[test]
    fn unreadable_entries_are_inert() {
        let mut inaccessible = DiskNode::file("secret", 5, FileCategory::Other);
        inaccessible.kind = NodeKind::Inaccessible;
        let root = DiskNode::directory("/data", vec![inaccessible, DiskNode::file("a", 1, FileCategory::Other)]);
        let mut disk = Disk::new(DiskTree::new(vec![root]));
        disk.rows();
        disk.enter(0);
        let rows = disk.rows();
        assert!(rows[0].inert && !rows[1].inert);
    }

    #[test]
    fn entries_over_the_limit_become_one_header() {
        let files = (0..MAX_ROWS + 3)
            .map(|index| DiskNode::file(format!("f{index:04}"), 10, FileCategory::Other))
            .collect();
        let mut disk = Disk::new(DiskTree::new(vec![DiskNode::directory("/many", files)]));
        disk.rows();
        disk.enter(0);
        let rows = disk.rows();
        assert_eq!(rows.len(), MAX_ROWS + 1);
        assert!(rows.last().is_some_and(|row| row.header));
    }
}
