use super::identity::node_identity_id;
use super::labels::hex_digit;
use super::{LINE_HEIGHT, NODE_TEXT_WIDTH, NODE_WIDTH, NODE_X_STEP, RenderError, escaped};
use inventory_core::inventory::ResourceKey;
use std::fmt::{self, Write as FmtWrite};

pub(super) fn render_node(
    output: &mut impl FmtWrite,
    key: &ResourceKey,
    node_index: usize,
    column: usize,
    row: usize,
    node_height: usize,
    row_step: usize,
) -> Result<(), RenderError> {
    let x = column
        .checked_mul(NODE_X_STEP)
        .and_then(|value| value.checked_add(24))
        .ok_or(RenderError::SizeOverflow)?;
    let y = row
        .checked_mul(row_step)
        .and_then(|value| value.checked_add(24))
        .ok_or(RenderError::SizeOverflow)?;
    write!(output, "<g id=\"resource-{}-{node_index}\" class=\"node change-unknown\" data-change=\"unknown\" data-account=\"", node_identity_id(key)?).map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.account.as_str())?;
    output
        .write_str("\" data-region=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.region.as_str())?;
    output
        .write_str("\" data-kind=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.kind.as_str())?;
    output
        .write_str("\" data-resource-id=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.id.as_str())?;
    let text_x = x.checked_add(16).ok_or(RenderError::SizeOverflow)?;
    let text_y = y.checked_add(24).ok_or(RenderError::SizeOverflow)?;
    let coordinate_y = y
        .checked_add(node_height)
        .and_then(|value| value.checked_sub(12))
        .ok_or(RenderError::SizeOverflow)?;
    write!(output, "\"><rect x=\"{x}\" y=\"{y}\" width=\"{NODE_WIDTH}\" height=\"{node_height}\" rx=\"8\"/><text class=\"identity\" x=\"{text_x}\" y=\"{text_y}\">").map_err(|_| RenderError::SizeOverflow)?;
    render_wrapped_identity(output, key, text_x, text_y)?;
    write!(output, "</text><text class=\"coordinate\" x=\"{text_x}\" y=\"{coordinate_y}\">layout column {column}, row {row}</text></g>").map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn render_wrapped_identity(
    output: &mut impl FmtWrite,
    key: &ResourceKey,
    x: usize,
    y: usize,
) -> Result<(), RenderError> {
    let mut state = TextWrap {
        output,
        x,
        y,
        column: 0,
        line: 0,
        open: false,
        max_width: NODE_TEXT_WIDTH,
        line_height: LINE_HEIGHT,
    };
    state.push(key.account.as_str())?;
    state.push(" / ")?;
    state.push(key.region.as_str())?;
    state.push(" / ")?;
    state.push(key.kind.as_str())?;
    state.push(" / ")?;
    state.push(key.id.as_str())?;
    state.finish()
}

pub(super) struct TextWrap<'a> {
    pub(super) output: &'a mut dyn FmtWrite,
    pub(super) x: usize,
    pub(super) y: usize,
    pub(super) column: usize,
    pub(super) line: usize,
    pub(super) open: bool,
    pub(super) max_width: usize,
    pub(super) line_height: usize,
}

impl fmt::Write for TextWrap<'_> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        self.push(value).map_err(|_| fmt::Error)
    }
}

impl TextWrap<'_> {
    pub(super) fn push(&mut self, value: &str) -> Result<(), RenderError> {
        for character in value.chars() {
            self.push_character(character)?;
        }
        Ok(())
    }

    fn push_character(&mut self, character: char) -> Result<(), RenderError> {
        let width = unicode_width::UnicodeWidthChar::width(character).unwrap_or(1);
        if self.open
            && self.column > 0
            && self
                .column
                .checked_add(width)
                .ok_or(RenderError::SizeOverflow)?
                > self.max_width
        {
            self.output
                .write_str("</tspan>")
                .map_err(|_| RenderError::SizeOverflow)?;
            self.open = false;
            self.column = 0;
            self.line = self.line.checked_add(1).ok_or(RenderError::SizeOverflow)?;
        }
        if !self.open {
            let y = self
                .y
                .checked_add(
                    self.line
                        .checked_mul(self.line_height)
                        .ok_or(RenderError::SizeOverflow)?,
                )
                .ok_or(RenderError::SizeOverflow)?;
            write!(self.output, "<tspan x=\"{}\" y=\"{y}\">", self.x)
                .map_err(|_| RenderError::SizeOverflow)?;
            self.open = true;
        }
        let mut encoded = [0; 4];
        escaped(self.output, character.encode_utf8(&mut encoded))?;
        self.column = self
            .column
            .checked_add(width)
            .ok_or(RenderError::SizeOverflow)?;
        Ok(())
    }

    pub(super) fn push_bytes(&mut self, value: &[u8]) -> Result<(), RenderError> {
        let text = std::str::from_utf8(value).map_err(|_| RenderError::InvalidXmlCharacter)?;
        self.push(text)
    }

    pub(super) fn push_u64(&mut self, mut value: u64) -> Result<(), RenderError> {
        let mut digits = [0u8; 20];
        let mut length = 0usize;
        loop {
            let digit = u8::try_from(value % 10).map_err(|_| RenderError::SizeOverflow)?;
            let Some(slot) = digits.get_mut(length) else {
                return Err(RenderError::SizeOverflow);
            };
            *slot = b"0123456789"
                .get(usize::from(digit))
                .copied()
                .ok_or(RenderError::SizeOverflow)?;
            length = length.checked_add(1).ok_or(RenderError::SizeOverflow)?;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        while let Some(previous) = length.checked_sub(1) {
            length = previous;
            let character = char::from(*digits.get(length).ok_or(RenderError::SizeOverflow)?);
            self.push_character(character)?;
        }
        Ok(())
    }

    pub(super) fn push_hex(&mut self, value: &[u8]) -> Result<(), RenderError> {
        for byte in value {
            self.push_character(hex_digit(byte >> 4)?)?;
            self.push_character(hex_digit(byte & 0x0f)?)?;
        }
        Ok(())
    }

    pub(super) fn finish(&mut self) -> Result<(), RenderError> {
        if self.open {
            self.output
                .write_str("</tspan>")
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        Ok(())
    }
}
