//! Disk Usage: the tree `czkawka_core` measures, turned into the nodes the treemap and the rings draw.

use std::sync::Arc;

use czkawka_core::{
    common::{tool_data::CommonData, traits::Search},
    tools::disk_usage::{
        ContentDetection, DiskUsage, DiskUsageParameters,
        category::FileCategory,
        tree::{DiskNode, NodeKind},
    },
};

use super::{Context, ScanOutput, SharedTree, messages_of};
use crate::{
    data::Tool,
    disk_tree::{Category, Node},
    options::{Combo, SubCheck, Switch},
};

fn category(category: FileCategory) -> Category {
    Category::from_file_category(category)
}

fn node(source: &DiskNode) -> Node {
    let is_directory = source.kind == NodeKind::Directory;
    Node {
        name: source.name.to_string(),
        size: source.size,
        category: if is_directory {
            Category::Folder
        } else {
            category(source.category)
        },
        children: source.children.iter().map(node).collect(),
        totals: crate::disk_tree::Totals::default(),
    }
}

/// One node for the whole tree: the only root, or a folder over several.
fn root_of(roots: &[DiskNode]) -> Option<Node> {
    match roots {
        [] => None,
        [only] => Some(node(only)),
        many => {
            let children: Vec<Node> = many.iter().map(node).collect();
            Some(Node {
                name: String::new(),
                size: children.iter().map(|child| child.size).sum(),
                category: Category::Folder,
                children,
                totals: crate::disk_tree::Totals::default(),
            })
        }
    }
}

pub fn disk_usage(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let on = |check| request.on(Switch::Sub(Tool::DiskUsage, check));
    let params = DiskUsageParameters {
        ignore_excluded_items: on(SubCheck::IgnoreExcludedItems),
        ignore_excluded_directories: on(SubCheck::IgnoreExcludedFolders),
        ..DiskUsageParameters::new(
            request
                .settings
                .pick(
                    Combo::ContentDetection,
                    [
                        ContentDetection::ExtensionOnly,
                        ContentDetection::LargeFiles,
                        ContentDetection::AllFiles,
                    ],
                )
                .unwrap_or_default(),
        )
    };
    let mut tool = DiskUsage::new(params);
    request.configure(&mut tool);
    tool.search(context.stop, Some(&context.progress));
    let (critical, messages) = messages_of(&tool);
    let failed = critical.is_some();
    let stopped = tool.get_stopped_search();
    let information = tool.get_information();
    let tree = root_of(&tool.get_tree().roots).map(|root| SharedTree(Arc::new(root)));
    let summary = critical.unwrap_or_else(|| {
        let size = crate::disk_tree::format_size(information.total_size);
        let english = format!(
            "Measured {} files in {}, {size} in total",
            information.number_of_files,
            context.elapsed()
        );
        context.found(
            super::flat_key(Tool::DiskUsage),
            (information.number_of_files, None),
            Some(size),
            english,
            stopped,
        )
    });
    ScanOutput {
        rows: Vec::new(),
        summary,
        messages,
        stopped,
        failed,
        table: None,
        tree,
        saver: Some(super::Saver::new(tool, Tool::DiskUsage)),
    }
}
