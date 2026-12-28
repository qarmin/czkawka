//! The text of the cells of a row, as Krokiet's lists show them.

use std::path::Path;

use chrono::{Local, TimeZone, Utc};
use czkawka_core::common::split_path;
use humansize::{BINARY, format_size};

use crate::data::{Column, Row, Tool};

pub fn size(bytes: u64) -> String {
    format_size(bytes, BINARY)
}

pub fn date(timestamp: u64) -> String {
    format_date(timestamp, "%Y-%m-%d %H:%M:%S")
}

/// File Search shows the time without seconds, as Krokiet does.
pub fn date_minutes(timestamp: u64) -> String {
    format_date(timestamp, "%Y-%m-%d %H:%M")
}

fn format_date(timestamp: u64, format: &str) -> String {
    if timestamp == 0 {
        return String::new();
    }
    Utc.timestamp_opt(i64::try_from(timestamp).unwrap_or_default(), 0)
        .single()
        .unwrap_or_default()
        .with_timezone(&Local)
        .format(format)
        .to_string()
}

/// The folder and the file name of `path`.
pub fn split(path: &Path) -> (String, String) {
    split_path(path)
}

/// A row of `tool` from the cells that are known, in the order of the tool's columns; the other columns stay empty.
pub fn row(tool: Tool, cells: &[(Column, String)]) -> Row {
    let values = tool
        .columns()
        .into_iter()
        .map(|(column, _)| {
            cells
                .iter()
                .find(|(known, _)| *known == column)
                .map_or_else(String::new, |(_, text)| text.clone())
        })
        .collect();
    Row::from_values(values)
}
