use std::fmt::Write as FmtWrite;

use super::{CONTENT_HEADER, MAX_PDF_PAGES, PAGE_LINES, PDF_HEADER, PdfError};

pub(super) fn paginate(lines: &[String]) -> Result<Vec<&[String]>, PdfError> {
    let count = lines.len().div_ceil(PAGE_LINES).max(1);
    if count > MAX_PDF_PAGES {
        return Err(PdfError::TooManyPages);
    }
    let mut pages = Vec::new();
    pages
        .try_reserve_exact(count)
        .map_err(|_| PdfError::Allocation)?;
    if lines.is_empty() {
        pages.push(lines);
    } else {
        pages.extend(lines.chunks(PAGE_LINES));
    }
    Ok(pages)
}

pub(crate) fn encode_document(pages: &[&[String]], limit: usize) -> Result<Vec<u8>, PdfError> {
    if pages.is_empty() {
        return Err(PdfError::InvalidDocument);
    }
    let object_count = pages
        .len()
        .checked_mul(2)
        .and_then(|count| count.checked_add(3))
        .ok_or(PdfError::TooManyBytes)?;
    let mut output = PdfBuffer::new(limit);
    output.push(PDF_HEADER)?;
    let mut offsets = Vec::new();
    offsets
        .try_reserve_exact(object_count.checked_add(1).ok_or(PdfError::TooManyBytes)?)
        .map_err(|_| PdfError::Allocation)?;
    offsets.push(0u64);
    write_object(
        &mut output,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    )?;
    write_pages_object(&mut output, &mut offsets, pages.len())?;
    write_object(
        &mut output,
        &mut offsets,
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    )?;
    for (index, page) in pages.iter().enumerate() {
        let page_id = 4usize
            .checked_add(index.checked_mul(2).ok_or(PdfError::TooManyBytes)?)
            .ok_or(PdfError::TooManyBytes)?;
        let content_id = page_id.checked_add(1).ok_or(PdfError::TooManyBytes)?;
        write_page_object(&mut output, &mut offsets, page_id, content_id)?;
        write_content_object(&mut output, &mut offsets, content_id, page)?;
    }
    write_xref(output, &offsets)
}

fn write_pages_object(
    output: &mut PdfBuffer,
    offsets: &mut Vec<u64>,
    count: usize,
) -> Result<(), PdfError> {
    let mut body = String::new();
    let capacity = count
        .checked_mul(12)
        .and_then(|value| value.checked_add(64))
        .ok_or(PdfError::TooManyBytes)?;
    body.try_reserve_exact(capacity)
        .map_err(|_| PdfError::Allocation)?;
    write!(&mut body, "<< /Type /Pages /Count {count} /Kids [")
        .map_err(|_| PdfError::Allocation)?;
    for index in 0..count {
        let page_id = 4usize
            .checked_add(index.checked_mul(2).ok_or(PdfError::TooManyBytes)?)
            .ok_or(PdfError::TooManyBytes)?;
        write!(&mut body, " {page_id} 0 R").map_err(|_| PdfError::Allocation)?;
    }
    body.push_str(" ] >>");
    write_object(output, offsets, 2, body.as_bytes())
}

fn write_page_object(
    output: &mut PdfBuffer,
    offsets: &mut Vec<u64>,
    object_id: usize,
    content_id: usize,
) -> Result<(), PdfError> {
    let mut body = String::new();
    body.try_reserve_exact(128)
        .map_err(|_| PdfError::Allocation)?;
    write!(
        &mut body,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>"
    )
    .map_err(|_| PdfError::Allocation)?;
    write_object(output, offsets, object_id, body.as_bytes())
}

fn write_content_object(
    output: &mut PdfBuffer,
    offsets: &mut Vec<u64>,
    object_id: usize,
    lines: &[String],
) -> Result<(), PdfError> {
    let content = page_content(lines)?;
    let mut header = String::new();
    write!(&mut header, "<< /Length {} >>\nstream\n", content.len())
        .map_err(|_| PdfError::Allocation)?;
    let body_limit = content
        .len()
        .checked_add(header.len())
        .and_then(|length| length.checked_add(b"endstream".len()))
        .ok_or(PdfError::TooManyBytes)?;
    let mut body = PdfBuffer::new(body_limit);
    body.push(header.as_bytes())?;
    body.push(&content)?;
    body.push(b"endstream")?;
    write_object(output, offsets, object_id, body.as_slice())
}

pub(super) fn page_content(lines: &[String]) -> Result<Vec<u8>, PdfError> {
    let base_capacity = CONTENT_HEADER
        .len()
        .checked_add(b"ET\n".len())
        .ok_or(PdfError::TooManyBytes)?;
    let capacity = lines.iter().try_fold(base_capacity, |total, line| {
        let escaped = line.bytes().try_fold(0usize, |count, byte| {
            let extra = if matches!(byte, b'(' | b')' | b'\\') {
                1
            } else if !(0x20..=0x7e).contains(&byte) {
                4
            } else {
                0
            };
            count.checked_add(extra).ok_or(PdfError::TooManyBytes)
        })?;
        total
            .checked_add(line.len())
            .and_then(|value| value.checked_add(escaped))
            .and_then(|value| value.checked_add(b"() Tj\\nT*\\n".len()))
            .ok_or(PdfError::TooManyBytes)
    })?;
    let mut content = Vec::new();
    content
        .try_reserve_exact(capacity)
        .map_err(|_| PdfError::Allocation)?;
    content.extend_from_slice(CONTENT_HEADER);
    for line in lines {
        content.extend_from_slice(b"(");
        for byte in line.bytes() {
            match byte {
                b'(' | b')' | b'\\' => {
                    content.push(b'\\');
                    content.push(byte);
                }
                0x20..=0x7e => content.push(byte),
                _ => {
                    content.push(b'\\');
                    content.push(
                        b'0'.checked_add((byte >> 6) & 0x07)
                            .ok_or(PdfError::TooManyBytes)?,
                    );
                    content.push(
                        b'0'.checked_add((byte >> 3) & 0x07)
                            .ok_or(PdfError::TooManyBytes)?,
                    );
                    content.push(
                        b'0'.checked_add(byte & 0x07)
                            .ok_or(PdfError::TooManyBytes)?,
                    );
                }
            }
        }
        content.extend_from_slice(b") Tj\nT*\n");
    }
    content.extend_from_slice(b"ET\n");
    Ok(content)
}

fn write_object(
    output: &mut PdfBuffer,
    offsets: &mut Vec<u64>,
    object_id: usize,
    body: &[u8],
) -> Result<(), PdfError> {
    let offset = u64::try_from(output.len()).map_err(|_| PdfError::InvalidOffset)?;
    offsets.try_reserve(1).map_err(|_| PdfError::Allocation)?;
    offsets.push(offset);
    output.push(format!("{object_id} 0 obj\n").as_bytes())?;
    output.push(body)?;
    output.push(b"\nendobj\n")
}

fn write_xref(mut output: PdfBuffer, offsets: &[u64]) -> Result<Vec<u8>, PdfError> {
    let start = u64::try_from(output.len()).map_err(|_| PdfError::InvalidOffset)?;
    output.push(format!("xref\n0 {}\n", offsets.len()).as_bytes())?;
    output.push(b"0000000000 65535 f \n")?;
    for offset in offsets.iter().skip(1) {
        if *offset > 9_999_999_999 {
            return Err(PdfError::InvalidOffset);
        }
        output.push(format!("{offset:010} 00000 n \n").as_bytes())?;
    }
    output.push(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n",
            offsets.len()
        )
        .as_bytes(),
    )?;
    Ok(output.into_vec())
}

struct PdfBuffer {
    bytes: Vec<u8>,
    limit: usize,
}

impl PdfBuffer {
    fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
        }
    }

    fn len(&self) -> usize {
        self.bytes.len()
    }

    fn as_slice(&self) -> &[u8] {
        &self.bytes
    }

    fn push(&mut self, bytes: &[u8]) -> Result<(), PdfError> {
        let total = self
            .bytes
            .len()
            .checked_add(bytes.len())
            .filter(|total| *total <= self.limit)
            .ok_or(PdfError::TooManyBytes)?;
        self.bytes
            .try_reserve(total.saturating_sub(self.bytes.len()))
            .map_err(|_| PdfError::Allocation)?;
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }

    fn into_vec(self) -> Vec<u8> {
        self.bytes
    }
}
