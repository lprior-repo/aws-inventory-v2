use super::decision::external_assets_absent;

pub fn external_assets_absent_in(document: &str) -> bool {
    let bytes = document.as_bytes();
    let mut cursor = 0usize;
    let mut no_src = true;
    let mut no_href_external = true;
    let mut in_tag = false;
    while cursor < bytes.len() {
        let remaining = &bytes[cursor..];
        if bytes[cursor] == b'<' {
            in_tag = true;
        }
        if bytes[cursor] == b'>' {
            in_tag = false;
        }
        if in_tag {
            for (name, length) in [(b"src".as_slice(), 3usize), (b"srcset", 6)] {
                if remaining.len() >= length
                    && remaining[..length].eq_ignore_ascii_case(name)
                    && cursor > 0
                    && (bytes[cursor - 1].is_ascii_whitespace() || bytes[cursor - 1] == b'<')
                {
                    let mut value = cursor + length;
                    while value < bytes.len() && bytes[value].is_ascii_whitespace() {
                        value += 1;
                    }
                    if bytes.get(value) == Some(&b'=') {
                        no_src = false;
                    }
                }
            }
            let is_href = remaining.len() >= 4
                && remaining[..4].eq_ignore_ascii_case(b"href")
                && cursor > 0
                && (bytes[cursor - 1].is_ascii_whitespace() || bytes[cursor - 1] == b'<');
            if is_href {
                let mut value = cursor + 4;
                while value < bytes.len() && bytes[value].is_ascii_whitespace() {
                    value += 1;
                }
                if bytes.get(value) == Some(&b'=') {
                    value += 1;
                    while value < bytes.len() && bytes[value].is_ascii_whitespace() {
                        value += 1;
                    }
                    let Some(&quote) = bytes.get(value) else {
                        return false;
                    };
                    let start = if quote == b'\'' || quote == b'"' {
                        value + 1
                    } else {
                        value
                    };
                    let end = if quote == b'\'' || quote == b'"' {
                        bytes[start..]
                            .iter()
                            .position(|byte| *byte == quote)
                            .map_or(bytes.len(), |offset| start + offset)
                    } else {
                        bytes[start..]
                            .iter()
                            .position(|byte| byte.is_ascii_whitespace() || *byte == b'>')
                            .map_or(bytes.len(), |offset| start + offset)
                    };
                    let target = &bytes[start..end];
                    let local_anchor = target.first() == Some(&b'#')
                        && target.len() > 1
                        && target[1..].iter().all(|byte| {
                            byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b'_'
                        });
                    if !local_anchor {
                        no_href_external = false;
                    }
                }
            }
        }
        cursor += 1;
    }
    external_assets_absent(!no_src, !no_href_external)
        && !contains_ascii_case_insensitive(bytes, b"url(")
        && !contains_ascii_case_insensitive(bytes, b"@import")
        && !contains_ascii_case_insensitive(bytes, b"<base")
}

fn contains_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle))
}
