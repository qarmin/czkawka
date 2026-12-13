use imagia::meta::{Exif, Ifd, Tag};

pub(crate) type TagList = Vec<(String, u16, String)>;

const THUMBNAIL_GROUP: &str = "THUMBNAIL";

pub(crate) fn extract_tags(bytes: &[u8]) -> Result<TagList, String> {
    let Some(exif) = imagia::read_exif(bytes).map_err(|e| e.to_string())? else {
        return Ok(Vec::new());
    };
    Ok(exif
        .entries()
        .into_iter()
        .filter(|entry| exif.clone().remove(entry.tag).is_ok())
        .map(|entry| {
            let name = entry
                .name()
                .map_or_else(|| format!("Unknown{:#06x}", entry.tag.id), str::to_string);
            (name, entry.tag.id, group_to_string(entry.tag.ifd).to_string())
        })
        .collect())
}

/// Returns the new file content and the number of removed tags.
pub(crate) fn clean_tags(bytes: &[u8], tags_to_remove: &[(u16, String)]) -> Result<(Vec<u8>, u32), String> {
    let mut removed = 0;
    let cleaned = imagia::edit_exif(bytes, |exif: &mut Exif| {
        for (id, group) in tags_to_remove {
            let Some(ifd) = string_to_group(group) else {
                log::error!("Unknown EXIF tag group string: {group}, skipping tag removal.");
                continue;
            };
            if exif.remove(Tag { ifd, id: *id })? {
                removed += 1;
            }
        }
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    Ok((cleaned.into_owned(), removed))
}

fn group_to_string(ifd: Ifd) -> &'static str {
    match ifd {
        Ifd::Primary => "GENERIC",
        Ifd::Exif => "EXIF",
        Ifd::Gps => "GPS",
        Ifd::Interop => "INTEROP",
        Ifd::Thumbnail => THUMBNAIL_GROUP,
    }
}

fn string_to_group(group: &str) -> Option<Ifd> {
    match group {
        "GENERIC" => Some(Ifd::Primary),
        "EXIF" => Some(Ifd::Exif),
        "GPS" => Some(Ifd::Gps),
        "INTEROP" => Some(Ifd::Interop),
        THUMBNAIL_GROUP => Some(Ifd::Thumbnail),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_listed_and_removed_from_a_jpeg() {
        let bytes = std::fs::read("test_resources/images/rotated.jpg").unwrap();
        let tags = extract_tags(&bytes).unwrap();
        assert!(!tags.is_empty());

        let to_remove: Vec<(u16, String)> = tags.iter().map(|(_, id, group)| (*id, group.clone())).collect();
        let (cleaned, removed) = clean_tags(&bytes, &to_remove).unwrap();
        assert_eq!(removed as usize, tags.len());
        assert!(extract_tags(&cleaned).unwrap().is_empty());
        imagia::decode(&cleaned).unwrap();
    }
}
