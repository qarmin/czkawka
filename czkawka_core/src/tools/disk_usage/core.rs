use std::sync::{Arc, atomic::AtomicBool};

use crate::common::scope_timer::ScopeTimer;
use crossbeam_channel::Sender;

use crate::{
    common::{
        model::{CheckingMethod, ToolType, WorkContinueStatus},
        progress_data::{ProgressData, ToolStage},
        progress_stop_handler::{check_if_stop_received, prepare_thread_handler_common},
        tool_data::CommonToolData,
    },
    tools::disk_usage::{
        DiskUsage, DiskUsageParameters, Info,
        scan::{ScanContext, TreeSource, portable::PortableSource},
        tree::{DiskNode, DiskTree, NodeKind},
    },
};

impl DiskUsage {
    pub fn new(params: DiskUsageParameters) -> Self {
        Self {
            common_data: CommonToolData::new(ToolType::DiskUsage),
            information: Info::default(),
            tree: DiskTree::default(),
            params,
        }
    }

    pub(crate) fn scan_disk_usage(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("scan_disk_usage");
        let directories = &self.common_data.directories;
        let roots = directories
            .included_directories
            .iter()
            .chain(&directories.included_files)
            .cloned()
            .collect::<Vec<_>>();

        let progress_handler =
            prepare_thread_handler_common(progress_sender, ToolStage::CollectingFiles(CheckingMethod::None), 0, 0);
        let context = ScanContext {
            directories,
            stop_flag,
            entries_counter: progress_handler.items_counter(),
            content_detection: self.params.content_detection,
            excluded_items: &self.common_data.excluded_items,
        };
        let tree = PortableSource.scan(&roots, &context);
        progress_handler.join_thread();

        self.information = count_entries(&tree);
        self.tree = tree;

        if check_if_stop_received(stop_flag) {
            WorkContinueStatus::Stop
        } else {
            WorkContinueStatus::Continue
        }
    }
}

fn count_entries(tree: &DiskTree) -> Info {
    let mut info = Info {
        total_size: tree.total_size(),
        ..Info::default()
    };
    tree.roots.iter().for_each(|root| count_node(root, &mut info));
    info
}

fn count_node(node: &DiskNode, info: &mut Info) {
    match node.kind {
        NodeKind::File => info.number_of_files += 1,
        NodeKind::Directory => info.number_of_directories += 1,
        NodeKind::Inaccessible => info.number_of_inaccessible_entries += 1,
        NodeKind::Symlink => {}
    }
    node.children.iter().for_each(|child| count_node(child, info));
}
