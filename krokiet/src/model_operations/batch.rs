use std::sync::atomic::{AtomicBool, Ordering};

use czkawka_core::common::progress_data::ProgressData;
use czkawka_core::helpers::delayed_sender::DelayedSender;

use super::ProcessingResult;
use crate::simpler_model::SimplerSingleMainListModel;

const BATCH_SIZE: usize = 64;

pub(super) type BatchOperation = dyn Fn(&[&SimplerSingleMainListModel]) -> Vec<Result<(), String>> + Send + Sync;

pub(super) fn process_batches(
    items: Vec<(usize, SimplerSingleMainListModel)>,
    stop: &AtomicBool,
    operation: &BatchOperation,
    size_idx: Option<usize>,
    sender: &DelayedSender<ProgressData>,
    mut progress: ProgressData,
) -> ProcessingResult {
    let mut output: ProcessingResult = items.into_iter().map(|(index, item)| (index, item, None)).collect();
    let mut selected = output.iter_mut().filter(|(_, item, _)| item.checked && !item.header_row);
    while !stop.load(Ordering::Relaxed) {
        let batch: Vec<_> = selected.by_ref().take(BATCH_SIZE).collect();
        if batch.is_empty() {
            break;
        }
        let inputs: Vec<_> = batch.iter().map(|(_, item, _)| item).collect();
        let results = operation(&inputs);
        assert_eq!(results.len(), batch.len(), "A batch operation must report one outcome per row");
        for ((_, item, result), outcome) in batch.into_iter().zip(results) {
            *result = Some(outcome);
            progress.entries_checked += 1;
            progress.bytes_checked += size_idx.map(|index| item.get_size(index)).unwrap_or_default();
        }
        sender.send(progress);
    }
    output
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use czkawka_core::common::progress_data::ToolStage;

    use super::*;

    #[test]
    fn stops_before_sending_the_next_batch_and_preserves_unprocessed_rows() {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_after_batch = Arc::clone(&stop);
        let operation = move |items: &[&SimplerSingleMainListModel]| {
            assert_eq!(items.len(), BATCH_SIZE);
            stop_after_batch.store(true, Ordering::Relaxed);
            items.iter().map(|_| Ok(())).collect()
        };
        let items = (0..BATCH_SIZE + 2)
            .map(|index| {
                (
                    index,
                    SimplerSingleMainListModel {
                        checked: true,
                        header_row: index == 0,
                        filled_header_row: false,
                        focused_row: false,
                        val_int: Vec::new(),
                        val_str: Vec::new(),
                    },
                )
            })
            .collect();
        let (sender, _receiver) = crossbeam_channel::unbounded();
        let sender = DelayedSender::new(sender, Duration::from_millis(0));
        let result = process_batches(items, &stop, &operation, None, &sender, ProgressData::new(ToolStage::DeletingFiles, 0, 0));
        assert!(result[0].2.is_none());
        assert_eq!(result.iter().filter(|(_, _, outcome)| outcome.as_ref().is_some_and(Result::is_ok)).count(), BATCH_SIZE);
        assert!(result.last().unwrap().2.is_none());
    }
}
