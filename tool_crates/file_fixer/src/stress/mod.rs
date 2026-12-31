//! Test files that are broken in many different ways, made from one healthy file by byte surgery alone (no look at
//! the structure of the format), and the means to compare a file before and after its repair.
//!
//! Phase one ([`variants`], [`write_variants`]) writes `Q-CUT60.mp4`, `Q-FLIP.mp4` and so on next to a manifest.
//! Phase two ([`health`]) measures a file, so a damaged one and its repair can be set side by side.

pub mod health;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::corrupt::{ByteSpan, DamageKind, DamageSpec, Fraction, apply_damage};

/// Name of the manifest `write_variants` leaves in the output directory, so a check knows the original.
pub const MANIFEST_NAME: &str = "stress.json";

const KIB: u64 = 1024;
const MIB: u64 = 1024 * KIB;

/// One way of breaking a file, with the tag that goes into the name of the file.
#[derive(Debug, Clone, Copy)]
pub struct Variant {
    pub name: &'static str,
    pub spec: DamageSpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub original: PathBuf,
    pub variants: Vec<ManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub name: String,
    pub file: PathBuf,
    /// What was done, in the words of `DamageKind::label`.
    pub damage: String,
    pub size: u64,
}

fn fraction(value: f64) -> Fraction {
    Fraction::new(value).unwrap_or(Fraction::ZERO)
}

fn bytes(count: u64) -> ByteSpan {
    ByteSpan::Bytes(count)
}

fn share(value: f64) -> ByteSpan {
    ByteSpan::Fraction(fraction(value))
}

/// Every kind of damage the generator knows, in sizes from a speck to most of the file.
pub fn variants(seed: u64) -> Vec<Variant> {
    let at = fraction;
    let kinds: [(&'static str, DamageKind); 36] = [
        ("CUT90", DamageKind::TruncateTail { keep: at(0.9) }),
        ("CUT60", DamageKind::TruncateTail { keep: at(0.6) }),
        ("CUT30", DamageKind::TruncateTail { keep: at(0.3) }),
        ("CUT10", DamageKind::TruncateTail { keep: at(0.1) }),
        ("CUT1", DamageKind::TruncateTail { keep: at(0.01) }),
        ("CUTHEAD1K", DamageKind::DropHead { len: bytes(KIB) }),
        ("CUTHEAD10", DamageKind::DropHead { len: share(0.1) }),
        ("FLIP", DamageKind::FlipBits { count: 100 }),
        ("FLIPMANY", DamageKind::FlipBits { count: 20_000 }),
        ("FLIP1", DamageKind::FlipBits { count: 1 }),
        (
            "ZERO4K",
            DamageKind::ZeroRange {
                at: at(0.5),
                len: bytes(4 * KIB),
            },
        ),
        (
            "ZERO1M",
            DamageKind::ZeroRange {
                at: at(0.5),
                len: bytes(MIB),
            },
        ),
        (
            "ZERO10",
            DamageKind::ZeroRange {
                at: at(0.4),
                len: share(0.1),
            },
        ),
        (
            "ZEROHEAD",
            DamageKind::ZeroRange {
                at: at(0.0),
                len: bytes(64 * KIB),
            },
        ),
        (
            "ZEROTAIL",
            DamageKind::ZeroRange {
                at: at(0.9),
                len: share(0.1),
            },
        ),
        (
            "ZEROEND4K",
            DamageKind::ZeroRange {
                at: at(1.0),
                len: bytes(4 * KIB),
            },
        ),
        (
            "NOISE4K",
            DamageKind::RandomRange {
                at: at(0.3),
                len: bytes(4 * KIB),
            },
        ),
        (
            "NOISE1M",
            DamageKind::RandomRange {
                at: at(0.3),
                len: bytes(MIB),
            },
        ),
        (
            "NOISEEND4K",
            DamageKind::RandomRange {
                at: at(1.0),
                len: bytes(4 * KIB),
            },
        ),
        ("NOISEHEAD32", DamageKind::HeaderNoise { len: bytes(32) }),
        ("NOISEHEAD4K", DamageKind::HeaderNoise { len: bytes(4 * KIB) }),
        ("SCATTER", DamageKind::Scatter { count: 200, len: 512 }),
        (
            "SCATTERBIG",
            DamageKind::Scatter {
                count: 30,
                len: 64 * KIB,
            },
        ),
        (
            "HOLE4K",
            DamageKind::RemoveRange {
                at: at(0.5),
                len: bytes(4 * KIB),
            },
        ),
        (
            "HOLE1M",
            DamageKind::RemoveRange {
                at: at(0.5),
                len: bytes(MIB),
            },
        ),
        (
            "HOLE10",
            DamageKind::RemoveRange {
                at: at(0.3),
                len: share(0.1),
            },
        ),
        (
            "INSERT4K",
            DamageKind::InsertGarbage {
                at: at(0.5),
                len: bytes(4 * KIB),
            },
        ),
        (
            "INSERT1M",
            DamageKind::InsertGarbage {
                at: at(0.5),
                len: bytes(MIB),
            },
        ),
        (
            "INSERTHEAD",
            DamageKind::InsertGarbage {
                at: at(0.0),
                len: bytes(512),
            },
        ),
        (
            "DUP1M",
            DamageKind::DuplicateRange {
                at: at(0.5),
                len: bytes(MIB),
            },
        ),
        (
            "DUP64K",
            DamageKind::DuplicateRange {
                at: at(0.2),
                len: bytes(64 * KIB),
            },
        ),
        (
            "SWAP",
            DamageKind::SwapRanges {
                first: at(0.2),
                second: at(0.7),
                len: bytes(64 * KIB),
            },
        ),
        (
            "SWAPBIG",
            DamageKind::SwapRanges {
                first: at(0.1),
                second: at(0.6),
                len: share(0.2),
            },
        ),
        ("TAILJUNK", DamageKind::AppendGarbage { len: bytes(MIB) }),
        ("TAILZERO", DamageKind::AppendZeros { len: bytes(4 * MIB) }),
        ("TAILJUNK1", DamageKind::AppendGarbage { len: bytes(1) }),
    ];
    kinds
        .into_iter()
        .map(|(name, kind)| Variant {
            name,
            spec: DamageSpec::new(kind, seed),
        })
        .collect()
}

/// `Q.mp4` and `CUT60` give `Q-CUT60.mp4` in `directory`.
pub fn variant_path(input: &Path, name: &str, directory: &Path) -> PathBuf {
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let file = match input.extension() {
        Some(extension) => format!("{stem}-{name}.{}", extension.to_string_lossy()),
        None => format!("{stem}-{name}"),
    };
    directory.join(file)
}

/// Writes every variant of `input` into `directory` and a manifest naming them.
pub fn write_variants(input: &Path, directory: &Path, seed: u64) -> std::io::Result<Manifest> {
    std::fs::create_dir_all(directory)?;
    let original = std::fs::read(input)?;
    let mut entries = Vec::new();
    for variant in variants(seed) {
        let damaged = apply_damage(&original, &variant.spec);
        let file = variant_path(input, variant.name, directory);
        std::fs::write(&file, &damaged.data)?;
        entries.push(ManifestEntry {
            name: variant.name.to_owned(),
            file,
            damage: variant.spec.kind.label(),
            size: damaged.data.len() as u64,
        });
    }
    let manifest = Manifest {
        original: input.to_path_buf(),
        variants: entries,
    };
    let json = serde_json::to_vec_pretty(&manifest).map_err(std::io::Error::other)?;
    std::fs::write(directory.join(MANIFEST_NAME), json)?;
    Ok(manifest)
}

pub fn read_manifest(directory: &Path) -> Option<Manifest> {
    serde_json::from_slice(&std::fs::read(directory.join(MANIFEST_NAME)).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_has_its_own_name_and_changes_a_file() {
        let original: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8 ^ 0x5A).collect();
        let all = variants(1);
        let mut names: Vec<_> = all.iter().map(|variant| variant.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len(), "names are unique");
        for variant in all {
            let damaged = apply_damage(&original, &variant.spec);
            assert_ne!(damaged.data, original, "{} must change the file", variant.name);
        }
    }

    #[test]
    fn the_name_of_a_variant_keeps_the_extension() {
        let path = variant_path(Path::new("/videos/Q.mp4"), "CUT60", Path::new("/out"));
        assert_eq!(path, Path::new("/out/Q-CUT60.mp4"));
    }
}
