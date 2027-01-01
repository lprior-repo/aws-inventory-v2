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
        } else if character == '\\' {
            output.push_str(r"\\");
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
    if character == '\\' {
        return Some(2);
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
        return push_wrapped_normalized(lines, &normalized, "");
    }
    lines.try_reserve(1)?;
    lines.push(normalized);
    Ok(())
}

pub(super) fn push_wrapped(lines: &mut Vec<String>, text: &str) -> Result<(), PdfError> {
    let resolved_text = pdf_text_bounded(text, "line", MAX_PDF_LINE_INPUT_BYTES)?;
    push_wrapped_normalized(lines, &resolved_text, "")
}

pub(super) fn push_appendix_line(lines: &mut Vec<String>, text: &str) -> Result<(), PdfError> {
    const MARKER: &str = r"\u{0020}";
    const EXTRA_BYTES: usize = MARKER.len() - 1;
    let normalized = pdf_text_bounded(text, "line", MAX_PDF_LINE_INPUT_BYTES)?;
    let body = normalized.trim_matches(' ');
    let repeats = body
        .as_bytes()
        .windows(2)
        .filter(|pair| *pair == b"  ")
        .count();
    if repeats == 0 {
        return push_wrapped_normalized(lines, body, "");
    }
    let length = repeats
        .checked_mul(EXTRA_BYTES)
        .and_then(|extra| body.len().checked_add(extra))
        .ok_or(PdfError::TooManyBytes)?;
    let mut marked = String::new();
    marked.try_reserve_exact(length)?;
    let mut after_space = false;
    for character in body.chars() {
        if after_space && character == ' ' {
            marked.push_str(MARKER);
        } else {
            marked.push(character);
        }
        after_space = character == ' ';
    }
    push_wrapped_normalized(lines, &marked, "")
}

// Composed rows already contain display escapes from their individual fields.
pub(super) fn push_composed(lines: &mut Vec<String>, text: &str) -> Result<(), PdfError> {
    if !decision::field_fits(text.len(), MAX_PDF_LINE_INPUT_BYTES) {
        return Err(PdfError::FieldTooLong { field: "line" });
    }
    push_wrapped_normalized(lines, text, "")
}

pub(super) fn push_wrapped_normalized(
    lines: &mut Vec<String>,
    text: &str,
    prefix: &str,
) -> Result<(), PdfError> {
    let mut current = String::new();
    current.try_reserve(prefix.len())?;
    current.push_str(prefix);
    let mut previous_long = false;
    for word in text.split_ascii_whitespace() {
        let word_width = line_width(word).ok_or(PdfError::TooManyBytes)?;
        let long = word_width > LINE_WIDTH_UNITS;
        let separator = !current.is_empty() && !current.ends_with(' ');
        let width = line_width(&current)
            .and_then(|width| width.checked_add(if separator { helvetica_width(' ') } else { 0 }))
            .ok_or(PdfError::TooManyBytes)?;
        let fits = width
            .checked_add(word_width)
            .is_some_and(|sum| sum <= LINE_WIDTH_UNITS);
        if !fits && !long && !previous_long {
            flush_line(lines, &mut current)?;
        } else if separator {
            if width > LINE_WIDTH_UNITS {
                make_separator_room(lines, &mut current)?;
            }
            let trailing = !current.is_empty();
            current.try_reserve(1)?;
            current.push(' ');
            // A short word following a long one still belongs on one line.
            if !fits && !long && trailing {
                flush_line(lines, &mut current)?;
            }
        }
        if long || (!fits && !current.is_empty()) {
            push_long_word(lines, &mut current, word)?;
        } else {
            current.try_reserve(word.len())?;
            current.push_str(word);
        }
        previous_long = long;
    }
    flush_line(lines, &mut current)
}

// Keep the separator with the preceding word if a word boundary is available.
// For a single full-width word, only a leading space preserves concatenation.
fn make_separator_room(lines: &mut Vec<String>, current: &mut String) -> Result<(), PdfError> {
    let mut next = String::new();
    if let Some((before, last)) = current.rsplit_once(' ')
        && !before.trim_ascii().is_empty()
    {
        next.try_reserve_exact(last.len())?;
        next.push_str(last);
        current.truncate(
            current
                .len()
                .checked_sub(next.len())
                .ok_or(PdfError::TooManyBytes)?,
        );
    }
    flush_line(lines, current)?;
    *current = next;
    Ok(())
}

fn push_long_word(
    lines: &mut Vec<String>,
    current: &mut String,
    mut word: &str,
) -> Result<(), PdfError> {
    let mut available = line_width(current)
        .and_then(|width| LINE_WIDTH_UNITS.checked_sub(width))
        .ok_or(PdfError::TooManyBytes)?;
    if word.is_empty() {
        return Ok(());
    }
    for _ in 0..=word.len() {
        let (part, rest) = split_normalized(word, available, line_width)?;
        if part.is_empty() && current.is_empty() {
            return Err(PdfError::InvalidDocument);
        }
        current.try_reserve(part.len())?;
        current.push_str(part);
        if rest.is_empty() {
            return Ok(());
        }
        flush_line(lines, current)?;
        available = LINE_WIDTH_UNITS;
        word = rest;
    }
    Err(PdfError::InvalidDocument)
}

// Normalized text is ASCII. A doubled backslash, binary byte or Unicode
// escape represents one input character and must stay on a single line.
pub(crate) fn split_normalized(
    text: &str,
    mut available: usize,
    measure: impl Fn(&str) -> Option<usize>,
) -> Result<(&str, &str), PdfError> {
    let mut end = 0usize;
    while end < text.len() {
        let rest = text.get(end..).ok_or(PdfError::InvalidDocument)?;
        let len = match rest.as_bytes() {
            [b'\\', b'\\', ..] => 2,
            [b'\\', b'x', ..] => 4,
            [b'\\', b'u', b'{', ..] => rest
                .find('}')
                .and_then(|index| index.checked_add(1))
                .ok_or(PdfError::InvalidDocument)?,
            _ => 1,
        };
        let token = rest.get(..len).ok_or(PdfError::InvalidDocument)?;
        let width = measure(token).ok_or(PdfError::TooManyBytes)?;
        let Some(space) = available.checked_sub(width) else {
            break;
        };
        available = space;
        end = end.checked_add(len).ok_or(PdfError::TooManyBytes)?;
    }
    text.split_at_checked(end).ok_or(PdfError::InvalidDocument)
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
    use super::{
        LINE_WIDTH_UNITS, PdfError, line_fits, line_width, pdf_character_bytes, push_composed,
        push_wrapped,
    };

    #[test]
    fn oversized_escape_cannot_stall_wrapping() {
        let token = format!("\\u{{{}}}", "0".repeat(128));
        assert!(matches!(
            super::push_long_word(&mut Vec::new(), &mut String::new(), &token),
            Err(super::PdfError::InvalidDocument)
        ));
    }

    #[test]
    fn appendix_space_runs_after_backslashes_survive_wrapping() -> Result<(), PdfError> {
        for slashes in [0, 1, 2, 4] {
            for spaces in [1, 2, 3, 5, 8, 13, 16, 63, 127, 1024] {
                let input = format!("A{}{}B", r"\".repeat(slashes), " ".repeat(spaces));
                let mut lines = Vec::new();
                super::push_appendix_line(&mut lines, &input)?;
                let expected = format!(
                    "A{} {}B",
                    r"\\".repeat(slashes),
                    r"\u{0020}".repeat(spaces - 1)
                );
                assert_eq!(
                    lines.concat(),
                    expected,
                    "{slashes} slashes, {spaces} spaces"
                );
                assert!(lines.iter().all(|line| line_fits(line)));
            }
        }
        Ok(())
    }

    #[test]
    fn adjacent_literal_and_generated_space_markers_remain_distinct() -> Result<(), PdfError> {
        let mut lines = Vec::new();
        super::push_appendix_line(&mut lines, r"A\u{0020}   \u{0020}B")?;
        assert_eq!(lines, [r"A\\u{0020} \u{0020}\u{0020}\\u{0020}B"]);
        Ok(())
    }

    #[test]
    fn appendix_wrap_preserves_every_extra_space_as_one_whole_marker() -> Result<(), PdfError> {
        for extra in [16, 127, 1024] {
            let mut lines = Vec::new();
            let input = format!("A {}B", " ".repeat(extra));
            super::push_appendix_line(&mut lines, &input)?;
            assert!(lines.len() > 1);
            assert_eq!(lines.concat(), format!("A {}B", r"\u{0020}".repeat(extra)));
            for line in lines {
                assert!(line_fits(&line));
                let markers = line.trim_start_matches("A ").trim_end_matches('B');
                assert!(markers.trim_start_matches(r"\u{0020}").is_empty());
            }
        }
        Ok(())
    }

    #[test]
    fn full_line_retries_the_entire_escape_once_on_a_fresh_line() -> Result<(), PdfError> {
        let mut lines = Vec::new();
        let mut current = "x".repeat(102);
        let word = r"\u{1F600}tail";
        assert_eq!(line_width(&current), Some(LINE_WIDTH_UNITS));
        super::push_long_word(&mut lines, &mut current, word)?;
        assert_eq!(lines, ["x".repeat(102)]);
        assert_eq!(current, word);
        Ok(())
    }

    #[test]
    fn unbreakable_escape_wider_than_an_empty_line_is_rejected() {
        let mut lines = Vec::new();
        let mut current = String::new();
        let word = format!(r"\u{{{}}}", "0".repeat(128));
        assert!(matches!(
            super::push_long_word(&mut lines, &mut current, &word),
            Err(PdfError::InvalidDocument)
        ));
        assert!(lines.is_empty());
        assert!(current.is_empty());
    }

    #[test]
    fn escaped_literals_and_generated_tokens_wrap_as_units() -> Result<(), PdfError> {
        assert_eq!(pdf_character_bytes('\\', false), Some(2));
        assert_eq!(pdf_character_bytes('\\', true), Some(8));
        // Only the first backslash would fit at the end of this line.
        let first = format!("{}x", "W".repeat(53));
        for (raw, token) in [
            ("\\", r"\\"),
            ("\0", r"\u{0000}"),
            ("\t", r"\u{0009}"),
            ("é", r"\u{E9}"),
            ("Ж", r"\u{416}"),
            ("東", r"\u{6771}"),
            ("\u{10000}", r"\u{10000}"),
            ("\u{10ffff}", r"\u{10FFFF}"),
        ] {
            let mut lines = Vec::new();
            push_wrapped(&mut lines, &format!("{first}{raw}end"))?;
            assert_eq!(lines, [first.clone(), format!("{token}end")]);
            assert!(lines.iter().all(|line| line_fits(line)));
        }
        let mut lines = Vec::new();
        push_composed(&mut lines, &format!(r"{first}\x5Cend"))?;
        assert_eq!(lines, [first, r"\x5Cend".to_owned()]);
        Ok(())
    }

    #[test]
    fn exact_width_and_consecutive_long_words_keep_separators() -> Result<(), PdfError> {
        let full = "x".repeat(102);
        assert_eq!(line_width(&full), Some(LINE_WIDTH_UNITS));
        let long = "x".repeat(204);
        let text = format!("{full} {long} {long} end");
        let mut lines = Vec::new();
        push_wrapped(&mut lines, &text)?;
        assert_eq!(lines.first(), Some(&full));
        assert_eq!(lines.concat(), text);
        assert!(lines.iter().all(|line| line_fits(line)));

        let next_full = format!("x {}i", "x".repeat(100));
        assert_eq!(line_width(&next_full), Some(LINE_WIDTH_UNITS));
        let next_text = format!("{next_full} {long}");
        lines.clear();
        push_wrapped(&mut lines, &next_text)?;
        assert_eq!(lines.concat(), next_text);
        assert!(
            lines
                .iter()
                .all(|line| line_fits(line) && !line.starts_with(' '))
        );

        let wrapped_text = format!("{} item", "x".repeat(203));
        lines.clear();
        push_wrapped(&mut lines, &wrapped_text)?;
        assert_eq!(lines.concat(), wrapped_text);
        assert_eq!(lines.last().map(String::as_str), Some("item"));
        Ok(())
    }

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
