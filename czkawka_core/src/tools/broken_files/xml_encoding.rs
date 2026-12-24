use std::borrow::Cow;

const BOM_UTF8: &[u8] = &[0xEF, 0xBB, 0xBF];
const BOM_UTF16_LE: &[u8] = &[0xFF, 0xFE];
const BOM_UTF16_BE: &[u8] = &[0xFE, 0xFF];
const LT_UTF16_LE: &[u8] = &[b'<', 0];
const LT_UTF16_BE: &[u8] = &[0, b'<'];

#[derive(Clone, Copy)]
enum Utf16Order {
    Little,
    Big,
}

// quick-xml reads only UTF-8, so UTF-16 documents (with BOM, or starting with a UTF-16 '<') are transcoded first
pub(super) fn xml_bytes_as_utf8(data: &[u8]) -> Result<Cow<'_, [u8]>, String> {
    let (order, payload) = if let Some(rest) = data.strip_prefix(BOM_UTF16_LE) {
        (Utf16Order::Little, rest)
    } else if let Some(rest) = data.strip_prefix(BOM_UTF16_BE) {
        (Utf16Order::Big, rest)
    } else if data.starts_with(LT_UTF16_LE) {
        (Utf16Order::Little, data)
    } else if data.starts_with(LT_UTF16_BE) {
        (Utf16Order::Big, data)
    } else {
        return Ok(Cow::Borrowed(data.strip_prefix(BOM_UTF8).unwrap_or(data)));
    };

    if payload.len() % 2 != 0 {
        return Err("UTF-16 data has odd number of bytes".to_string());
    }
    let (pairs, _) = payload.as_chunks::<2>();
    let units = pairs.iter().map(|&pair| match order {
        Utf16Order::Little => u16::from_le_bytes(pair),
        Utf16Order::Big => u16::from_be_bytes(pair),
    });
    let mut text = String::with_capacity(payload.len() / 2);
    for decoded in char::decode_utf16(units) {
        text.push(decoded.map_err(|e| format!("invalid UTF-16 data: {e}"))?);
    }
    Ok(Cow::Owned(text.into_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str, order: Utf16Order, bom: bool) -> Vec<u8> {
        let mut out = Vec::new();
        if bom {
            out.extend_from_slice(match order {
                Utf16Order::Little => BOM_UTF16_LE,
                Utf16Order::Big => BOM_UTF16_BE,
            });
        }
        for unit in text.encode_utf16() {
            out.extend_from_slice(&match order {
                Utf16Order::Little => unit.to_le_bytes(),
                Utf16Order::Big => unit.to_be_bytes(),
            });
        }
        out
    }

    #[test]
    fn decodes_utf16_with_and_without_bom() {
        let xml = "<?xml version=\"1.0\" encoding=\"UTF-16\"?><r>zażółć</r>";
        for (order, bom) in [
            (Utf16Order::Little, true),
            (Utf16Order::Big, true),
            (Utf16Order::Little, false),
            (Utf16Order::Big, false),
        ] {
            let encoded = utf16(xml, order, bom);
            let decoded = xml_bytes_as_utf8(&encoded).unwrap();
            assert_eq!(decoded.as_ref(), xml.as_bytes());
        }
    }

    #[test]
    fn utf8_passes_through_and_strips_bom() {
        assert!(matches!(xml_bytes_as_utf8(b"<a/>").unwrap(), Cow::Borrowed(_)));
        assert_eq!(xml_bytes_as_utf8(b"\xEF\xBB\xBF<a/>").unwrap().as_ref(), b"<a/>");
    }

    #[test]
    fn rejects_invalid_utf16() {
        xml_bytes_as_utf8(&[0xFF, 0xFE, 0x3C]).unwrap_err();
        xml_bytes_as_utf8(&[0xFF, 0xFE, 0x00, 0xD8, 0x3C, 0x00]).unwrap_err();
    }
}
