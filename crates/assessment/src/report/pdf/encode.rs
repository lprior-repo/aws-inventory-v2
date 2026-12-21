use std::fmt::Write as FmtWrite;
use std::io::Write as IoWrite;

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

pub(crate) trait PdfLine {
    fn text(&self) -> &str;
    fn style(&self) -> PdfTextStyle;
    fn position(&self) -> Option<(usize, usize)>;
    fn vector(&self) -> Option<PdfVector>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PdfTextStyle {
    Regular,
    Evidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PdfVector {
    Node {
        x: usize,
        y: usize,
        width: usize,
        height: usize,
    },
    Edge {
        x1: usize,
        y1: usize,
        x2: usize,
        y2: usize,
    },
}

pub(crate) struct StyledPdfLine {
    text: String,
    style: PdfTextStyle,
    position: Option<(usize, usize)>,
    vector: Option<PdfVector>,
}

impl StyledPdfLine {
    pub(crate) fn regular(text: String) -> Self {
        Self {
            text,
            style: PdfTextStyle::Regular,
            position: None,
            vector: None,
        }
    }

    pub(crate) fn evidence(text: String) -> Self {
        Self {
            text,
            style: PdfTextStyle::Evidence,
            position: None,
            vector: None,
        }
    }
}

impl StyledPdfLine {
    pub(crate) fn positioned(mut self, position: (usize, usize)) -> Self {
        self.position = Some(position);
        self
    }

    pub(crate) fn with_vector(mut self, vector: PdfVector) -> Self {
        self.vector = Some(vector);
        self
    }
}

impl PdfLine for String {
    fn text(&self) -> &str {
        self
    }
    fn style(&self) -> PdfTextStyle {
        PdfTextStyle::Regular
    }
    fn position(&self) -> Option<(usize, usize)> {
        None
    }
    fn vector(&self) -> Option<PdfVector> {
        None
    }
}

impl PdfLine for StyledPdfLine {
    fn text(&self) -> &str {
        &self.text
    }
    fn style(&self) -> PdfTextStyle {
        self.style
    }
    fn position(&self) -> Option<(usize, usize)> {
        self.position
    }
    fn vector(&self) -> Option<PdfVector> {
        self.vector
    }
}

pub(crate) fn encode_document<L: PdfLine>(
    pages: &[&[L]],
    limit: usize,
) -> Result<Vec<u8>, PdfError> {
    encode_document_with_page_size(pages, limit, (612, 792))
}

pub(crate) fn encode_document_with_page_size<L: PdfLine>(
    pages: &[&[L]],
    limit: usize,
    page_size: (usize, usize),
) -> Result<Vec<u8>, PdfError> {
    if pages.is_empty() {
        return Err(PdfError::InvalidDocument);
    }
    if page_size.0 == 0 || page_size.1 == 0 {
        return Err(PdfError::InvalidDocument);
    }
    let includes_evidence = pages
        .iter()
        .flat_map(|page| page.iter())
        .any(|line| line.style() == PdfTextStyle::Evidence);
    let first_page_id = if includes_evidence { 5usize } else { 4usize };
    let object_count = pages
        .len()
        .checked_mul(2)
        .and_then(|count| count.checked_add(3))
        .and_then(|count| count.checked_add(usize::from(includes_evidence)))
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
    write_pages_object(&mut output, &mut offsets, pages.len(), first_page_id)?;
    write_object(
        &mut output,
        &mut offsets,
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    )?;
    if includes_evidence {
        write_object(
            &mut output,
            &mut offsets,
            4,
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold >>",
        )?;
    }
    for (index, page) in pages.iter().enumerate() {
        let page_id = first_page_id
            .checked_add(index.checked_mul(2).ok_or(PdfError::TooManyBytes)?)
            .ok_or(PdfError::TooManyBytes)?;
        let content_id = page_id.checked_add(1).ok_or(PdfError::TooManyBytes)?;
        write_page_object(
            &mut output,
            &mut offsets,
            page_id,
            content_id,
            includes_evidence,
            page_size,
        )?;
        write_content_object(&mut output, &mut offsets, content_id, page, page_size)?;
    }
    write_xref(output, &offsets)
}

fn write_pages_object(
    output: &mut PdfBuffer,
    offsets: &mut Vec<u64>,
    count: usize,
    first_page_id: usize,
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
        let page_id = first_page_id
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
    includes_evidence: bool,
    page_size: (usize, usize),
) -> Result<(), PdfError> {
    let mut body = String::new();
    body.try_reserve_exact(128)
        .map_err(|_| PdfError::Allocation)?;
    if includes_evidence {
        write!(
            &mut body,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_id} 0 R >>",
            page_size.0, page_size.1
        )
    } else {
        write!(
            &mut body,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>",
            page_size.0, page_size.1
        )
    }
    .map_err(|_| PdfError::Allocation)?;
    write_object(output, offsets, object_id, body.as_bytes())
}

fn write_content_object<L: PdfLine>(
    output: &mut PdfBuffer,
    offsets: &mut Vec<u64>,
    object_id: usize,
    lines: &[L],
    page_size: (usize, usize),
) -> Result<(), PdfError> {
    let content = page_content_for_page(lines, page_size)?;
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

#[cfg(test)]
pub(super) fn page_content<L: PdfLine>(lines: &[L]) -> Result<Vec<u8>, PdfError> {
    page_content_for_page(lines, (612, 792))
}

fn page_content_for_page<L: PdfLine>(
    lines: &[L],
    page_size: (usize, usize),
) -> Result<Vec<u8>, PdfError> {
    let positioned = lines.iter().any(|line| line.position().is_some());
    if positioned && lines.iter().any(|line| line.position().is_none()) {
        return Err(PdfError::InvalidDocument);
    }
    let content_header = if positioned {
        b"BT\n/F1 10 Tf\n12 TL\n".as_slice()
    } else {
        CONTENT_HEADER
    };
    let base_capacity = content_header
        .len()
        .checked_add(b"ET\n".len())
        .ok_or(PdfError::TooManyBytes)?;
    let capacity = lines.iter().try_fold(base_capacity, |total, line| {
        let text = line.text();
        let escaped = text.bytes().try_fold(0usize, |count, byte| {
            let extra = if matches!(byte, b'(' | b')' | b'\\') {
                1
            } else if !(0x20..=0x7e).contains(&byte) {
                4
            } else {
                0
            };
            count.checked_add(extra).ok_or(PdfError::TooManyBytes)
        })?;
        let position_bytes = match line.position() {
            Some((x, y))
                if x < page_size.0
                    && y > 0
                    && y.checked_add(10).is_some_and(|top| top <= page_size.1) =>
            {
                64
            }
            Some(_) => return Err(PdfError::InvalidDocument),
            None => 0,
        };
        let style_bytes = match line.style() {
            PdfTextStyle::Regular => 0,
            PdfTextStyle::Evidence => {
                b"0.322 0.400 0.478 rg\n/F2 9 Tf\n0 0 0 rg\n/F1 10 Tf\n".len()
            }
        };
        let vector_bytes = match line.vector() {
            Some(PdfVector::Node { .. }) => 256,
            Some(PdfVector::Edge { .. }) => 256,
            None => 0,
        };
        total
            .checked_add(text.len())
            .and_then(|value| value.checked_add(escaped))
            .and_then(|value| value.checked_add(position_bytes))
            .and_then(|value| value.checked_add(style_bytes))
            .and_then(|value| value.checked_add(vector_bytes))
            .and_then(|value| value.checked_add(b"() Tj\nT*\n".len()))
            .ok_or(PdfError::TooManyBytes)
    })?;
    let mut content = Vec::new();
    content
        .try_reserve_exact(capacity)
        .map_err(|_| PdfError::Allocation)?;
    for line in lines
        .iter()
        .filter(|line| matches!(line.vector(), Some(PdfVector::Edge { .. })))
    {
        if let Some(PdfVector::Edge { x1, y1, x2, y2 }) = line.vector() {
            writeln!(
                content,
                "q 0.282 0.400 0.506 RG 1.5 w {x1} {y1} m {x2} {y2} l S Q"
            )
            .map_err(|_| PdfError::Allocation)?;
        }
    }
    for line in lines
        .iter()
        .filter(|line| matches!(line.vector(), Some(PdfVector::Node { .. })))
    {
        if let Some(PdfVector::Node {
            x,
            y,
            width,
            height,
        }) = line.vector()
        {
            writeln!(
                content,
                "q 0.510 0.647 0.757 RG 1.000 1.000 1.000 rg 1 w {x} {y} {width} {height} re B Q"
            )
            .map_err(|_| PdfError::Allocation)?;
        }
    }
    content.extend_from_slice(content_header);
    for line in lines {
        if let Some((x, y)) = line.position() {
            writeln!(content, "1 0 0 1 {x} {y} Tm").map_err(|_| PdfError::Allocation)?;
        }
        if line.style() == PdfTextStyle::Evidence {
            content.extend_from_slice(b"0.322 0.400 0.478 rg\n/F2 9 Tf\n");
        }
        content.extend_from_slice(b"(");
        for byte in line.text().bytes() {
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
        if line.style() == PdfTextStyle::Evidence {
            content.extend_from_slice(b"0 0 0 rg\n/F1 10 Tf\n");
        }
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
