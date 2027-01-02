use super::content::{LINE_WIDTH_UNITS, helvetica_width};
use super::decision;
use super::{PAGE_LINES, PDF_HEADER};
use std::fmt::Write as FmtWrite;

pub(super) fn is_rendered_pdf(bytes: &[u8]) -> bool {
    if !bytes.starts_with(PDF_HEADER) {
        return false;
    }
    let Some(before_eof) = bytes.strip_suffix(b"%%EOF\n") else {
        return false;
    };
    let marker = b"startxref\n";
    let Some(marker_start) = before_eof
        .windows(marker.len())
        .rposition(|window| window == marker)
    else {
        return false;
    };
    let Some(offset_start) = marker_start.checked_add(marker.len()) else {
        return false;
    };
    let Some(offset_line) = before_eof.get(offset_start..) else {
        return false;
    };
    let Some(offset_text) = offset_line.strip_suffix(b"\n") else {
        return false;
    };
    let Ok(resolved_offset_text) = std::str::from_utf8(offset_text) else {
        return false;
    };
    let Ok(offset) = resolved_offset_text.parse::<usize>() else {
        return false;
    };
    if offset >= marker_start {
        return false;
    }
    let trailer_marker = b"trailer\n<< /Size ";
    let Some(trailer_start) = before_eof
        .windows(trailer_marker.len())
        .rposition(|window| window == trailer_marker)
    else {
        return false;
    };
    let Some(trailer) = before_eof.get(trailer_start..marker_start) else {
        return false;
    };
    let Some(size) = valid_pdf_trailer(trailer, trailer_marker.len()) else {
        return false;
    };
    if !decision::xref_size_fits(size, bytes.len()) {
        return false;
    }
    let Some(xref_table) = before_eof.get(offset..trailer_start) else {
        return false;
    };
    let has_valid_xref =
        valid_xref_table(bytes, xref_table, size) && xref_table.starts_with(b"xref\n0 ");
    decision::pdf_structure_is_present(true, has_valid_xref, true, before_eof.len() < bytes.len())
}

fn valid_pdf_trailer(trailer: &[u8], prefix_len: usize) -> Option<usize> {
    let suffix = b" /Root 1 0 R >>\n";
    let size_bytes = trailer.get(prefix_len..)?.strip_suffix(suffix)?;
    let size_text = std::str::from_utf8(size_bytes).ok()?;
    size_text.parse::<usize>().ok()
}

fn valid_xref_table(bytes: &[u8], table: &[u8], size: usize) -> bool {
    if !decision::xref_size_fits(size, bytes.len())
        || size < 6
        || !size.is_multiple_of(2)
        || size > 132
    {
        return false;
    }
    let Ok(resolved_table) = std::str::from_utf8(table) else {
        return false;
    };
    let Some(entries) = resolved_table.strip_prefix("xref\n0 ") else {
        return false;
    };
    let Some((count, present_entries)) = entries.split_once('\n') else {
        return false;
    };
    let Ok(resolved_count) = count.parse::<usize>() else {
        return false;
    };
    if resolved_count != size || !present_entries.ends_with('\n') {
        return false;
    }
    let mut offsets = Vec::new();
    if offsets.try_reserve_exact(size).is_err() {
        return false;
    }
    let mut seen = 0usize;
    for (object_id, line) in present_entries.lines().enumerate() {
        if object_id >= size {
            return false;
        }
        if object_id == 0 {
            if line.len() != 19 || line != "0000000000 65535 f " {
                return false;
            }
        } else {
            let Some(offset_text) = line.get(..10) else {
                return false;
            };
            if line.len() != 19 {
                return false;
            }
            let Some(entry) = line.get(10..) else {
                return false;
            };
            if !offset_text.bytes().all(|byte| byte.is_ascii_digit()) || entry != " 00000 n " {
                return false;
            }
            let Ok(offset) = offset_text.parse::<usize>() else {
                return false;
            };
            if !is_object_header(bytes, offset, object_id) {
                return false;
            }
            offsets.push(offset);
        }
        seen = match seen.checked_add(1) {
            Some(next) => next,
            None => return false,
        };
    }
    seen == size && validate_writer_objects(bytes, &offsets)
}

fn validate_writer_objects(bytes: &[u8], offsets: &[usize]) -> bool {
    let Some(object_count) = offsets.len().checked_sub(3) else {
        return false;
    };
    let page_count = object_count / 2;
    if page_count == 0
        || page_count
            .checked_mul(2)
            .and_then(|count| count.checked_add(3))
            != Some(offsets.len())
    {
        return false;
    }
    let Some(catalog_offset) = offsets.first().copied() else {
        return false;
    };
    let Some(catalog) = object_body(bytes, catalog_offset, 1) else {
        return false;
    };
    if catalog != b"<< /Type /Catalog /Pages 2 0 R >>" {
        return false;
    }
    let Some(pages_offset) = offsets.get(1).copied() else {
        return false;
    };
    let Some(pages) = object_body(bytes, pages_offset, 2) else {
        return false;
    };
    if !valid_pages_body(pages, page_count) {
        return false;
    }
    let Some(font_offset) = offsets.get(2).copied() else {
        return false;
    };
    if object_body(bytes, font_offset, 3)
        != Some(&b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"[..])
    {
        return false;
    }
    (0..page_count).all(|index| valid_page_pair(bytes, offsets, index))
}

fn valid_pages_body(body: &[u8], page_count: usize) -> bool {
    let Some(capacity) = page_count
        .checked_mul(12)
        .and_then(|value| value.checked_add(64))
    else {
        return false;
    };
    let mut expected = String::new();
    if expected.try_reserve_exact(capacity).is_err()
        || write!(&mut expected, "<< /Type /Pages /Count {page_count} /Kids [").is_err()
    {
        return false;
    }
    for index in 0..page_count {
        let Some(page_id) = index.checked_mul(2).and_then(|id| id.checked_add(4)) else {
            return false;
        };
        if write!(&mut expected, " {page_id} 0 R").is_err() {
            return false;
        }
    }
    expected.push_str(" ] >>");
    body == expected.as_bytes()
}

fn valid_page_pair(bytes: &[u8], offsets: &[usize], index: usize) -> bool {
    let Some(page_id) = index.checked_mul(2).and_then(|id| id.checked_add(4)) else {
        return false;
    };
    let Some(content_id) = page_id.checked_add(1) else {
        return false;
    };
    let Some(page_offset_index) = page_id.checked_sub(1) else {
        return false;
    };
    let Some(page_offset) = offsets.get(page_offset_index).copied() else {
        return false;
    };
    let Some(page) = object_body(bytes, page_offset, page_id) else {
        return false;
    };
    let mut expected_page = String::new();
    if expected_page.try_reserve_exact(160).is_err()
        || write!(
            &mut expected_page,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>"
        )
        .is_err()
    {
        return false;
    }
    if page != expected_page.as_bytes() {
        return false;
    }
    let Some(content_offset_index) = content_id.checked_sub(1) else {
        return false;
    };
    let Some(content_offset) = offsets.get(content_offset_index).copied() else {
        return false;
    };
    object_body(bytes, content_offset, content_id).is_some_and(valid_content_body)
}

fn valid_content_body(body: &[u8]) -> bool {
    let Some(separator) = body
        .windows(b"\nstream\n".len())
        .position(|window| window == b"\nstream\n")
    else {
        return false;
    };
    let Some(header) = body.get(..separator) else {
        return false;
    };
    let Some(content_start) = separator.checked_add(b"\nstream\n".len()) else {
        return false;
    };
    let Some(stream_with_end) = body.get(content_start..) else {
        return false;
    };
    let Some(stream) = stream_with_end.strip_suffix(b"endstream") else {
        return false;
    };
    let Some(length_prefix) = header.strip_prefix(b"<< /Length ") else {
        return false;
    };
    let Some(length_text) = length_prefix.strip_suffix(b" >>") else {
        return false;
    };
    let Ok(resolved_length_text) = std::str::from_utf8(length_text) else {
        return false;
    };
    let Ok(length) = resolved_length_text.parse::<usize>() else {
        return false;
    };
    length == stream.len() && valid_text_stream(stream)
}

fn valid_text_stream(stream: &[u8]) -> bool {
    let Some(present_stream) = stream.strip_prefix(b"BT\n/F1 10 Tf\n50 738 Td\n12 TL\n") else {
        return false;
    };
    let Some(mut records) = present_stream.strip_suffix(b"ET\n") else {
        return false;
    };
    let mut line_count = 0usize;
    while !records.is_empty() {
        line_count = match line_count.checked_add(1) {
            Some(count) if count <= PAGE_LINES => count,
            _ => return false,
        };
        let Some(literal) = records.strip_prefix(b"(") else {
            return false;
        };
        let Some(end) = pdf_literal_end(literal) else {
            return false;
        };
        let Some(literal_text) = literal.get(..end) else {
            return false;
        };
        let Some(width) = pdf_literal_width(literal_text) else {
            return false;
        };
        if width > LINE_WIDTH_UNITS {
            return false;
        }
        let Some(after_literal) = literal.get(end..) else {
            return false;
        };
        let Some(next) = after_literal.strip_prefix(b") Tj\nT*\n") else {
            return false;
        };
        records = next;
    }
    true
}

fn pdf_literal_width(literal: &[u8]) -> Option<usize> {
    let mut width = 0usize;
    let mut position = 0usize;
    while let Some(byte) = literal.get(position).copied() {
        let (character, next) = decode_literal_character(literal, position, byte)?;
        position = next;
        if !(0x20..=0x7e).contains(&character) {
            return None;
        }
        width = width.checked_add(helvetica_width(char::from(character)))?;
    }
    Some(width)
}

fn decode_literal_character(literal: &[u8], position: usize, byte: u8) -> Option<(u8, usize)> {
    if byte != b'\\' {
        return Some((byte, position.checked_add(1)?));
    }
    let start = position.checked_add(1)?;
    let escaped = literal.get(start).copied()?;
    if (b'0'..=b'7').contains(&escaped) {
        decode_octal_escape(literal, start)
    } else if matches!(escaped, b'(' | b')' | b'\\') {
        Some((escaped, start.checked_add(1)?))
    } else {
        None
    }
}

fn decode_octal_escape(literal: &[u8], start: usize) -> Option<(u8, usize)> {
    let mut value = 0u16;
    let mut digits = 0usize;
    while digits < 3 {
        let index = start.checked_add(digits)?;
        let Some(digit) = literal.get(index).copied() else {
            break;
        };
        if !(b'0'..=b'7').contains(&digit) {
            break;
        }
        let octal_digit = digit.checked_sub(b'0')?;
        value = value.checked_mul(8)?.checked_add(u16::from(octal_digit))?;
        digits = digits.checked_add(1)?;
    }
    let next = start.checked_add(digits)?;
    Some((u8::try_from(value).ok()?, next))
}

fn pdf_literal_end(literal: &[u8]) -> Option<usize> {
    let mut position = 0usize;
    while let Some(byte) = literal.get(position).copied() {
        match literal_byte_end(literal, position, byte)? {
            LiteralByteEnd::Close => return Some(position),
            LiteralByteEnd::Next(next) => position = next,
        }
    }
    None
}

enum LiteralByteEnd {
    Close,
    Next(usize),
}

fn literal_byte_end(literal: &[u8], position: usize, byte: u8) -> Option<LiteralByteEnd> {
    match byte {
        b'(' => None,
        b')' => Some(LiteralByteEnd::Close),
        b'\\' => escaped_literal_byte_end(literal, position),
        0x20..=0x7e => Some(LiteralByteEnd::Next(position.checked_add(1)?)),
        _ => None,
    }
}

fn escaped_literal_byte_end(literal: &[u8], position: usize) -> Option<LiteralByteEnd> {
    let escaped = position
        .checked_add(1)
        .and_then(|index| literal.get(index))
        .copied()?;
    if (b'0'..=b'7').contains(&escaped) {
        let end = position.checked_add(4)?;
        let octal = literal.get(position.checked_add(1)?..end)?;
        if !octal.iter().all(|digit| (b'0'..=b'7').contains(digit)) {
            return None;
        }
        Some(LiteralByteEnd::Next(end))
    } else if matches!(escaped, b'(' | b')' | b'\\') {
        Some(LiteralByteEnd::Next(position.checked_add(2)?))
    } else {
        None
    }
}

fn object_body(bytes: &[u8], offset: usize, object_id: usize) -> Option<&[u8]> {
    if !is_object_header(bytes, offset, object_id) {
        return None;
    }
    let remainder = bytes.get(offset..)?;
    let separator = remainder.iter().position(|byte| *byte == b' ')?;
    let header_len = separator.checked_add(b" 0 obj\n".len())?;
    let body = remainder.get(header_len..)?;
    let end = body
        .windows(b"\nendobj\n".len())
        .position(|window| window == b"\nendobj\n")?;
    body.get(..end)
}

fn is_object_header(bytes: &[u8], offset: usize, object_id: usize) -> bool {
    let Some(remainder) = bytes.get(offset..) else {
        return false;
    };
    let Some(separator) = remainder.iter().position(|byte| *byte == b' ') else {
        return false;
    };
    let Some(id_bytes) = remainder.get(..separator) else {
        return false;
    };
    let Ok(id_text) = std::str::from_utf8(id_bytes) else {
        return false;
    };
    let Ok(found_id) = id_text.parse::<usize>() else {
        return false;
    };
    found_id == object_id
        && remainder
            .get(separator..)
            .is_some_and(|suffix| suffix.starts_with(b" 0 obj\n"))
}

#[cfg(test)]
mod tests {
    use super::is_rendered_pdf;
    use crate::report::pdf::{MAX_PDF_BYTES, encode::encode_document, paginate};
    use std::error::Error;

    #[test]
    fn accepts_writer_output_and_rejects_invalid_structure_boundaries() -> Result<(), Box<dyn Error>>
    {
        let lines = ["safe".to_owned()];
        let pages = paginate(&lines)?;
        let pdf = encode_document(&pages, MAX_PDF_BYTES)?;
        assert!(is_rendered_pdf(&pdf));
        assert!(
            pdf.windows(b"xref\n0 ".len())
                .any(|window| window == b"xref\n0 ")
        );
        assert!(
            pdf.windows(b"trailer\n<< /Size ".len())
                .any(|window| window == b"trailer\n<< /Size ")
        );
        let missing_eof = pdf
            .strip_suffix(b"%%EOF\n")
            .ok_or_else(|| std::io::Error::other("missing expected EOF marker"))?;
        assert!(!is_rendered_pdf(missing_eof));
        let mut missing_header = pdf.clone();
        let header = missing_header
            .get_mut(..PDF_HEADER_LEN)
            .ok_or_else(|| std::io::Error::other("missing mutable PDF header bytes"))?;
        header.fill(b'X');
        assert!(!is_rendered_pdf(&missing_header));
        let forged_object = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n1 0 obj\ntruncated\ntrailer\n<< /Size 2 /Root 1 0 R >>\nstartxref\n32\n%%EOF\n";
        assert!(!is_rendered_pdf(forged_object));

        let mut invalid_offset = pdf.clone();
        let marker = invalid_offset
            .windows(b"startxref\n".len())
            .rposition(|window| window == b"startxref\n")
            .ok_or_else(|| std::io::Error::other("missing startxref marker"))?;
        let offset_start = marker
            .checked_add(b"startxref\n".len())
            .ok_or_else(|| std::io::Error::other("startxref offset overflow"))?;
        let offset = invalid_offset
            .get_mut(offset_start..)
            .and_then(|suffix| suffix.first_mut())
            .ok_or_else(|| std::io::Error::other("missing startxref offset"))?;
        *offset = b'X';
        assert!(!is_rendered_pdf(&invalid_offset));
        Ok(())
    }

    const PDF_HEADER_LEN: usize = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".len();
}
