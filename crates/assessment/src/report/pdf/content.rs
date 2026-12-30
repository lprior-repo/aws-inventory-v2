use std::fmt::Write as FmtWrite;

use super::{MAX_PDF_FIELD_BYTES, MAX_PDF_PAGES, PAGE_LINES, PdfError, decision};

pub(super) const LINE_WIDTH_UNITS: usize = 51_000;
const MAX_PDF_LINE_INPUT_BYTES: usize = MAX_PDF_FIELD_BYTES * 12;

pub(super) fn pdf_text(value: &str, field: &'static str) -> Result<String, PdfError> {
    pdf_text_bounded(value, field, MAX_PDF_FIELD_BYTES)
}

pub(crate) fn pdf_text_bounded(
    value: &str,
    field: &'static str,
    maximum: usize,
) -> Result<String, PdfError> {
    pdf_text_with_style(value, field, maximum, false)
}

pub(super) fn pdf_resource_id(value: &str) -> Result<String, PdfError> {
    pdf_text_with_style(value, "resource.id", MAX_PDF_FIELD_BYTES, true)
}

fn pdf_text_with_style(
    value: &str,
    field: &'static str,
    maximum: usize,
    identifier: bool,
) -> Result<String, PdfError> {
    if !decision::field_fits(value.len(), maximum) {
        return Err(PdfError::FieldTooLong { field });
    }
    let encoded_length = value.chars().try_fold(0usize, |length, character| {
        length
            .checked_add(pdf_character_bytes(character, identifier).ok_or(PdfError::TooManyBytes)?)
            .ok_or(PdfError::TooManyBytes)
    })?;
    let mut output = String::new();
    output.try_reserve_exact(encoded_length)?;
    for character in value.chars() {
        if identifier && matches!(character, '\\' | ' ') {
            write!(&mut output, "\\u{{{:04X}}}", u32::from(character))?;
        } else if character.is_ascii_graphic() || character == ' ' {
            output.push(character);
        } else if character.is_whitespace() || character.is_control() {
            write!(&mut output, "\\u{{{:04X}}}", u32::from(character))?;
        } else {
            write!(&mut output, "\\u{{{:X}}}", u32::from(character))?;
        }
    }
    Ok(output)
}

fn pdf_character_bytes(character: char, identifier: bool) -> Option<usize> {
    if identifier && matches!(character, '\\' | ' ') {
        return Some(8);
    }
    if character.is_ascii_graphic() || character == ' ' {
        return Some(1);
    }
    let codepoint = u32::from(character);
    let hex_digits = if character.is_whitespace() || character.is_control() {
        4
    } else if codepoint <= 0xF {
        1
    } else if codepoint <= 0xFF {
        2
    } else if codepoint <= 0xFFF {
        3
    } else if codepoint <= 0xFFFF {
        4
    } else if codepoint <= 0xFFFFF {
        5
    } else {
        6
    };
    4usize.checked_add(hex_digits)
}

pub(super) fn push_line(lines: &mut Vec<String>, line: &str) -> Result<(), PdfError> {
    if lines.len() >= PAGE_LINES * MAX_PDF_PAGES {
        return Err(PdfError::TooManyPages);
    }
    let normalized = pdf_text(line, "line")?;
    if !line_fits(&normalized) {
        return push_wrapped(lines, &normalized);
    }
    lines.try_reserve(1)?;
    lines.push(normalized);
    Ok(())
}

pub(super) fn push_wrapped(lines: &mut Vec<String>, text: &str) -> Result<(), PdfError> {
    let text = pdf_text_bounded(text, "line", MAX_PDF_LINE_INPUT_BYTES)?;
    push_wrapped_normalized(lines, &text, "")
}

pub(super) fn push_wrapped_prefixed(
    lines: &mut Vec<String>,
    prefix: &str,
    text: &str,
) -> Result<(), PdfError> {
    let text = pdf_text_bounded(text, "line", MAX_PDF_LINE_INPUT_BYTES)?;
    push_wrapped_normalized(lines, &text, prefix)
}

fn push_wrapped_normalized(
    lines: &mut Vec<String>,
    text: &str,
    prefix: &str,
) -> Result<(), PdfError> {
    let mut current = String::new();
    current.try_reserve_exact(LINE_WIDTH_UNITS / 500)?;
    current.try_reserve(prefix.len())?;
    current.push_str(prefix);
    for word in text.split_ascii_whitespace() {
        current.try_reserve(word.len())?;
        let word_width = line_width(word).ok_or(PdfError::TooManyBytes)?;
        let current_width = line_width(&current).ok_or(PdfError::TooManyBytes)?;
        let separator = usize::from(!current.is_empty() && !current.ends_with(' '));
        let width = separator
            .checked_mul(helvetica_width(' '))
            .and_then(|separator_width| current_width.checked_add(separator_width))
            .and_then(|width| width.checked_add(word_width))
            .ok_or(PdfError::TooManyBytes)?;
        if word_width > LINE_WIDTH_UNITS {
            if separator == 1 {
                if current_width
                    .checked_add(helvetica_width(' '))
                    .ok_or(PdfError::TooManyBytes)?
                    > LINE_WIDTH_UNITS
                {
                    flush_line(lines, &mut current)?;
                }
                current.try_reserve(1)?;
                current.push(' ');
            }
            push_long_word(lines, &mut current, word, LINE_WIDTH_UNITS)?;
            continue;
        }
        if width > LINE_WIDTH_UNITS {
            flush_line(lines, &mut current)?;
        }
        if !current.is_empty() && !current.ends_with(' ') {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        flush_line(lines, &mut current)?;
    }
    Ok(())
}

fn push_long_word(
    lines: &mut Vec<String>,
    current: &mut String,
    word: &str,
    available: usize,
) -> Result<(), PdfError> {
    for character in word.chars() {
        let width = line_width(current)
            .and_then(|width| width.checked_add(helvetica_width(character)))
            .ok_or(PdfError::TooManyBytes)?;
        if !current.is_empty() && width > available {
            flush_line(lines, current)?;
        }
        current.push(character);
    }
    flush_line(lines, current)
}

fn flush_line(lines: &mut Vec<String>, current: &mut String) -> Result<(), PdfError> {
    if current.is_empty() {
        return Ok(());
    }
    if lines.len() >= PAGE_LINES * MAX_PDF_PAGES {
        return Err(PdfError::TooManyPages);
    }
    lines.try_reserve(1)?;
    lines.push(std::mem::take(current));
    current.try_reserve_exact(LINE_WIDTH_UNITS / 500)?;
    Ok(())
}

fn line_fits(line: &str) -> bool {
    line_width(line).is_some_and(|width| width <= LINE_WIDTH_UNITS)
}

fn line_width(text: &str) -> Option<usize> {
    text.chars().try_fold(0usize, |width, character| {
        width.checked_add(helvetica_width(character))
    })
}

pub(super) fn helvetica_width(character: char) -> usize {
    match character {
        'A'..='Z' => uppercase_helvetica_width(character),
        'a'..='z' => lowercase_helvetica_width(character),
        ' ' => 278,
        '!' => 278,
        '|' => 260,
        '"' => 355,
        '#' | '$' | '0'..='9' => 556,
        '=' => 584,
        '%' => 889,
        '&' => 667,
        '\'' => 191,
        '(' | ')' => 333,
        '*' => 389,
        '+' | '<' | '>' => 584,
        ',' | '.' | ':' | ';' => 278,
        '-' => 333,
        '/' => 278,
        '?' => 556,
        '@' => 1015,
        '[' | ']' => 278,
        '\\' => 278,
        '^' => 469,
        '_' => 556,
        '`' => 333,
        '{' | '}' => 334,
        '~' => 584,
        _ => 667,
    }
}

fn uppercase_helvetica_width(character: char) -> usize {
    match character {
        'A' | 'B' | 'S' => 667,
        'C' | 'D' | 'H' | 'N' | 'R' | 'U' => 722,
        'E' => 611,
        'F' | 'L' => 556,
        'G' | 'Q' | 'O' => 778,
        'I' => 278,
        'J' => 500,
        'K' | 'P' => 667,
        'M' => 833,
        'T' => 611,
        'V' | 'X' | 'Y' => 667,
        'W' => 944,
        'Z' => 611,
        _ => 667,
    }
}

fn lowercase_helvetica_width(character: char) -> usize {
    match character {
        'a' | 'b' | 'd' | 'e' | 'h' | 'n' | 'o' | 'p' | 'q' | 'u' => 556,
        'g' => 556,
        'k' | 'v' | 'x' | 'y' | 'z' => 500,
        'c' => 500,
        'f' => 278,
        'i' | 'j' | 'l' => 222,
        'm' => 833,
        'r' => 333,
        'w' => 722,
        's' => 500,
        't' => 278,
        _ => 556,
    }
}

#[cfg(test)]
mod tests {
    use super::{PdfError, line_fits, push_wrapped};

    #[test]
    fn long_word_separator_stays_within_line_width() -> Result<(), PdfError> {
        let first = "W".repeat(54);
        let text = format!("{first} {}", "W".repeat(55));
        let mut lines = Vec::new();
        push_wrapped(&mut lines, &text)?;
        assert!(lines.iter().all(|line| line_fits(line)));
        assert_eq!(lines.concat(), text);
        assert_eq!(lines.first(), Some(&first));
        Ok(())
    }
}
