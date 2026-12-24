use crate::tools::file_search::entry::{EntryTable, NO_PARENT};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemovalPlan {
    /// Selected entries without a selected ancestor; removing these removes everything selected.
    pub top_level: Vec<u32>,
    /// Files, symlinks and inaccessible entries covered by the plan; directories are not counted.
    pub files: usize,
    pub directories: usize,
    pub bytes: u64,
}

impl EntryTable {
    pub fn removal_plan(&self, selected: &[u32]) -> RemovalPlan {
        let covered = self.covered_by(selected);
        let mut plan = RemovalPlan::default();
        for (index, entry) in self.iter() {
            if !covered[index as usize] || entry.removed {
                continue;
            }
            if entry.is_directory() {
                plan.directories += 1;
            } else {
                plan.files += 1;
                plan.bytes += entry.counted_size();
            }
            if !self.has_covered_ancestor(&covered, index) {
                plan.top_level.push(index);
            }
        }
        plan
    }

    /// Marks the entries and everything below them as removed and shrinks the ancestors.
    pub fn remove(&mut self, indices: &[u32]) {
        let plan = self.removal_plan(indices);
        for &index in &plan.top_level {
            let size = self.entries[index as usize].counted_size();
            let mut ancestor = self.entries[index as usize].parent;
            while ancestor != NO_PARENT {
                let entry = &mut self.entries[ancestor as usize];
                entry.size = entry.size.saturating_sub(size);
                ancestor = entry.parent;
            }
        }
        let covered = self.covered_by(indices);
        for (entry, covered) in self.entries.iter_mut().zip(covered) {
            entry.removed |= covered;
        }
    }

    fn covered_by(&self, selected: &[u32]) -> Vec<bool> {
        let mut covered = vec![false; self.entries.len()];
        for &index in selected {
            covered[index as usize] = true;
        }
        for (index, entry) in self.entries.iter().enumerate() {
            if entry.parent != NO_PARENT && covered[entry.parent as usize] {
                covered[index] = true;
            }
        }
        covered
    }

    fn has_covered_ancestor(&self, covered: &[bool], index: u32) -> bool {
        let parent = self.entries[index as usize].parent;
        parent != NO_PARENT && covered[parent as usize]
    }
}
