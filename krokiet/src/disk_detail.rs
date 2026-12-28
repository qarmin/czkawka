//! The "Detail" sliders of the Disk Usage settings popup: how the treemap groups and drops small entries.

/// The values of the "Detail" sliders of the settings popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Detail {
    pub group_exponent: u32,
    pub min_item_px: u32,
    pub folder_block_px: u32,
}

impl Default for Detail {
    fn default() -> Self {
        Self {
            group_exponent: 6,
            min_item_px: 1,
            folder_block_px: 0,
        }
    }
}

/// What the Disk Usage view keeps between runs: the rings depth, the treemap headers and borders and the detail sliders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DiskView {
    pub levels: usize,
    pub headers: bool,
    pub borders: bool,
    pub detail: Detail,
}

impl Default for DiskView {
    fn default() -> Self {
        Self {
            levels: 6,
            headers: true,
            borders: false,
            detail: Detail::default(),
        }
    }
}

/// One of the sliders: its label, the range it moves in and the text of its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailSlider {
    GroupBelow,
    MinItem,
    FolderBlock,
}

impl DetailSlider {
    pub const ALL: [Self; 3] = [Self::GroupBelow, Self::MinItem, Self::FolderBlock];

    pub const fn label(self) -> &'static str {
        match self {
            Self::GroupBelow => "Group entries smaller than",
            Self::MinItem => "Smallest entry shown",
            Self::FolderBlock => "Folders narrower than this are one block",
        }
    }

    pub const fn range(self) -> (u32, u32) {
        match self {
            Self::GroupBelow => (2, 7),
            Self::MinItem => (1, 10),
            Self::FolderBlock => (0, 60),
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::GroupBelow => "group-below",
            Self::MinItem => "min-item",
            Self::FolderBlock => "folder-block",
        }
    }

    pub fn value(self, detail: &Detail) -> u32 {
        match self {
            Self::GroupBelow => detail.group_exponent,
            Self::MinItem => detail.min_item_px,
            Self::FolderBlock => detail.folder_block_px,
        }
    }

    pub fn set(self, detail: &mut Detail, value: u32) {
        let (low, high) = self.range();
        let value = value.clamp(low, high);
        match self {
            Self::GroupBelow => detail.group_exponent = value,
            Self::MinItem => detail.min_item_px = value,
            Self::FolderBlock => detail.folder_block_px = value,
        }
    }

    /// The longest text the value can show, which sets the room it gets.
    pub const fn widest(self) -> &'static str {
        match self {
            Self::GroupBelow => "1/10000000",
            Self::MinItem => "10 px",
            Self::FolderBlock => "60 px",
        }
    }

    pub fn shown(self, detail: &Detail) -> String {
        let value = self.value(detail);
        match self {
            Self::GroupBelow => format!("1/{}", 10_u64.pow(value)),
            Self::FolderBlock if value == 0 => "-".to_owned(),
            Self::MinItem | Self::FolderBlock => format!("{value} px"),
        }
    }
}
