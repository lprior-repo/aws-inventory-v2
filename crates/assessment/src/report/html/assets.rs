use super::decision::external_assets_absent;

#[must_use]
pub fn external_assets_absent_in(document: &str) -> bool {
    let bytes = document.as_bytes();
    let no_src = bytes
        .split(|byte| *byte == b'<')
        .skip(1)
        .map(|tag| tag.split(|byte| *byte == b'>').next().unwrap_or_default())
        .all(|tag| {
            !attribute_is_external(tag, b"src", false)
                && !attribute_is_external(tag, b"srcset", false)
        });
    let no_href_network = bytes
        .split(|byte| *byte == b'<')
        .skip(1)
        .map(|tag| tag.split(|byte| *byte == b'>').next().unwrap_or_default())
        .all(|tag| !attribute_is_external(tag, b"href", true));
    external_assets_absent(!no_src, !no_href_network)
        && !contains_ascii_case_insensitive(bytes, b"url(")
        && !contains_ascii_case_insensitive(bytes, b"@import")
        && !contains_ascii_case_insensitive(bytes, b"<base")
}

fn attribute_is_external(tag: &[u8], name: &[u8], allow_anchor: bool) -> bool {
    tag.windows(name.len()).enumerate().any(|(index, window)| {
        if !window.eq_ignore_ascii_case(name) || !is_attribute_start(tag, index) {
            return false;
        }
        let Some(after_name) = index.checked_add(name.len()).and_then(|end| tag.get(end..)) else {
            return true;
        };
        let Some(assignment) = after_name.trim_ascii_start().strip_prefix(b"=") else {
            return false;
        };
        if !allow_anchor {
            return true;
        }
        parse_attribute_value(assignment).is_none_or(|value| !is_local_anchor(value))
    })
}

fn is_attribute_start(tag: &[u8], index: usize) -> bool {
    if index == 0 {
        return true;
    }
    index
        .checked_sub(1)
        .and_then(|prior| tag.get(prior))
        .is_some_and(|byte| byte.is_ascii_whitespace())
}

fn parse_attribute_value(value: &[u8]) -> Option<&[u8]> {
    let inner_value = value.trim_ascii_start();
    if let Some(quoted) = inner_value.strip_prefix(b"'") {
        return quoted
            .iter()
            .position(|byte| *byte == b'\'')
            .and_then(|end| quoted.get(..end));
    }
    if let Some(quoted) = inner_value.strip_prefix(b"\"") {
        return quoted
            .iter()
            .position(|byte| *byte == b'\"')
            .and_then(|end| quoted.get(..end));
    }
    let end = inner_value
        .iter()
        .position(|byte| byte.is_ascii_whitespace() || *byte == b'>')
        .unwrap_or(inner_value.len());
    inner_value.get(..end)
}

fn is_local_anchor(value: &[u8]) -> bool {
    value.split_first().is_some_and(|(first, rest)| {
        *first == b'#'
            && !rest.is_empty()
            && rest
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b'_')
    })
}

fn contains_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle))
}
