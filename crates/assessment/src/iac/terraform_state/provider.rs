use super::checks::printable_key_character;
use super::{MAX_TOKEN, TfStateError, decision};
use idna::uts46::{AsciiDenyList, DnsLength, Hyphens, Uts46};
use std::borrow::Cow;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

const MAX_MODULE: usize = 1024;
const MAX_DECLARED_ADDRESS: usize = MAX_MODULE + 2 * MAX_TOKEN + 16;
const MAX_PROVIDER_SEGMENT: usize = 128;
const LEGACY_PROVIDER_PREFIX: &str = "provider.";
const PROVIDER_PREFIX: &str = "provider[\"";
const PROVIDER_SUFFIX: &str = "\"]";
const SCOPED_PROVIDER_PUNCTUATION: usize = 1 + PROVIDER_PREFIX.len() + PROVIDER_SUFFIX.len();
const MAX_PROVIDER: usize = MAX_MODULE
    + PROVIDER_PREFIX.len()
    + MAX_PROVIDER_SEGMENT * 4
    + 3
    + MAX_TOKEN * 12
    + PROVIDER_SUFFIX.len();

pub(super) type ProviderConfiguration<'a> = (Option<Cow<'a, str>>, Cow<'a, str>, Option<&'a str>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ParsedProvider<'a> {
    pub(super) address: Cow<'a, str>,
    pub(super) configuration: ProviderConfiguration<'a>,
}

pub(super) fn parse_resource_provider(raw: &str) -> Result<ParsedProvider<'_>, TfStateError> {
    parse_address(raw, false)
}

pub(super) fn parse_provider(raw: &str) -> Result<ParsedProvider<'_>, TfStateError> {
    parse_address(raw, true)
}

fn parse_address(raw: &str, allow_instance_key: bool) -> Result<ParsedProvider<'_>, TfStateError> {
    validate_address_text(raw, MAX_PROVIDER)?;
    if raw.starts_with(PROVIDER_PREFIX) {
        return parse_provider_reference(raw, None, raw, allow_instance_key);
    }
    if raw.starts_with("module.") && raw.contains('[') {
        let (scope, reference) = canonical_module_prefix(raw, MAX_MODULE)?;
        return parse_provider_reference(raw, Some(scope), reference, allow_instance_key);
    }
    if raw.contains(['[', ']']) {
        return Err(TfStateError::InvalidIdentity);
    }
    if (raw.starts_with(LEGACY_PROVIDER_PREFIX) || raw.starts_with("module.")) && !raw.contains('/')
    {
        return parse_legacy_provider(raw);
    }
    let (body, alias) = provider_parts(raw)?;
    let address = if matches!(&body, Cow::Borrowed(_)) {
        Cow::Borrowed(raw)
    } else {
        Cow::Owned(render_provider(None, &body, alias, None)?)
    };
    Ok(ParsedProvider {
        address,
        configuration: (None, body, alias),
    })
}

fn parse_legacy_provider(raw: &str) -> Result<ParsedProvider<'_>, TfStateError> {
    let (scope, reference) = if raw.starts_with("module.") {
        let (scope, reference) = canonical_module_prefix(raw, MAX_MODULE)?;
        (Some(scope), reference)
    } else {
        (None, raw)
    };
    let local = reference
        .strip_prefix(LEGACY_PROVIDER_PREFIX)
        .ok_or(TfStateError::InvalidIdentity)?;
    let (name, alias) = match local.split_once('.') {
        Some((name, alias)) if valid_alias(alias) => (name, Some(alias)),
        Some(_) => return Err(TfStateError::InvalidIdentity),
        None => (local, None),
    };
    if !valid_hcl_identifier(name, MAX_PROVIDER_SEGMENT) {
        return Err(TfStateError::InvalidIdentity);
    }
    Ok(ParsedProvider {
        address: Cow::Borrowed(raw),
        configuration: (scope, Cow::Borrowed(name), alias),
    })
}

fn parse_provider_reference<'a>(
    raw: &'a str,
    scope: Option<Cow<'a, str>>,
    reference: &'a str,
    allow_instance_key: bool,
) -> Result<ParsedProvider<'a>, TfStateError> {
    let (source, suffix) = reference
        .strip_prefix(PROVIDER_PREFIX)
        .and_then(|rest| rest.split_once(PROVIDER_SUFFIX))
        .ok_or(TfStateError::InvalidIdentity)?;
    let (body, source_alias) = provider_parts(source)?;
    let (suffix_alias, index) = parse_provider_suffix(suffix)?;
    let alias = source_alias.or(suffix_alias);
    if (source_alias.is_some() && suffix_alias.is_some())
        || (index.is_some() && (!allow_instance_key || alias.is_none()))
    {
        return Err(TfStateError::InvalidIdentity);
    }
    let address = match (&body, &scope) {
        (Cow::Borrowed(_), None) if suffix.is_empty() => Cow::Borrowed(source),
        (Cow::Borrowed(_), Some(Cow::Borrowed(_)))
            if source_alias.is_none() && index.as_ref().is_none_or(Index::is_canonical) =>
        {
            Cow::Borrowed(raw)
        }
        _ => Cow::Owned(render_provider(
            scope.as_deref(),
            &body,
            alias,
            index.as_ref(),
        )?),
    };
    Ok(ParsedProvider {
        address,
        configuration: (scope, body, alias),
    })
}

fn render_provider(
    scope: Option<&str>,
    body: &str,
    alias: Option<&str>,
    index: Option<&Index<'_>>,
) -> Result<String, TfStateError> {
    let mut address = reserve_provider([
        scope.map_or(0, str::len),
        if scope.is_some() {
            SCOPED_PROVIDER_PUNCTUATION
        } else {
            0
        },
        body.len(),
        usize::from(alias.is_some()),
        alias.map_or(0, str::len),
        index.map_or(0, |present| present.rendered_len()),
    ])?;
    if let Some(present_scope) = scope {
        address.push_str(present_scope);
        address.push('.');
        address.push_str(PROVIDER_PREFIX);
    }
    address.push_str(body);
    if scope.is_some() {
        address.push_str(PROVIDER_SUFFIX);
    }
    if let Some(present_alias) = alias {
        address.push('.');
        address.push_str(present_alias);
    }
    if let Some(present_index) = index {
        present_index.append_to(&mut address)?;
    }
    Ok(address)
}

fn reserve_provider(lengths: impl IntoIterator<Item = usize>) -> Result<String, TfStateError> {
    let length = lengths
        .into_iter()
        .try_fold(0_usize, usize::checked_add)
        .filter(|length| *length <= MAX_PROVIDER)
        .ok_or(TfStateError::InvalidIdentity)?;
    let mut address = String::new();
    address
        .try_reserve(length)
        .map_err(|_| TfStateError::InvalidIdentity)?;
    Ok(address)
}

fn provider_parts(source: &str) -> Result<(Cow<'_, str>, Option<&str>), TfStateError> {
    let mut segments = source.split('/');
    let first = segments.next().ok_or(TfStateError::InvalidIdentity)?;
    let second = segments.next().ok_or(TfStateError::InvalidIdentity)?;
    let third = segments.next();
    if segments.next().is_some() {
        return Err(TfStateError::InvalidIdentity);
    }
    let (host, namespace, provider) = match third {
        Some(provider) => (Some(first), second, provider),
        None => (None, first, second),
    };
    if host.is_some_and(|value| !valid_provider_host(value)) {
        return Err(TfStateError::InvalidIdentity);
    }
    if host.is_none() && first.contains('.') {
        return Err(TfStateError::InvalidIdentity);
    }
    let (inner_provider, alias) = match provider.split_once('.') {
        Some((matched_provider, alias)) if valid_alias(alias) => (matched_provider, Some(alias)),
        Some(_) => return Err(TfStateError::InvalidIdentity),
        None => (provider, None),
    };
    let body = match alias {
        Some(_) => source
            .rsplit_once('.')
            .map(|(body, _)| body)
            .ok_or(TfStateError::InvalidIdentity)?,
        None => source,
    };
    let resolved_body = normalize_provider_source(body, host, namespace, inner_provider)?;
    if resolved_body.starts_with("terraform.io/builtin/")
        && (resolved_body != "terraform.io/builtin/terraform" || alias.is_some())
    {
        return Err(TfStateError::InvalidIdentity);
    }
    Ok((resolved_body, alias))
}

fn normalize_provider_source<'a>(
    body: &'a str,
    host: Option<&str>,
    namespace: &str,
    provider: &str,
) -> Result<Cow<'a, str>, TfStateError> {
    let inner_namespace = if namespace == "-"
        && matches!(
            host,
            Some("registry.terraform.io" | "registry.opentofu.org")
        ) {
        Cow::Borrowed(namespace)
    } else {
        normalize_provider_segment(namespace)?
    };
    let resolved_provider = normalize_provider_segment(provider)?;
    if matches!(
        (&inner_namespace, &resolved_provider),
        (Cow::Borrowed(_), Cow::Borrowed(_))
    ) {
        return Ok(Cow::Borrowed(body));
    }
    let (inner_host, separator) = host.map_or(("", ""), |inner_host_2| (inner_host_2, "/"));
    let parts = [
        inner_host,
        separator,
        inner_namespace.as_ref(),
        "/",
        resolved_provider.as_ref(),
    ];
    let mut normalized = reserve_provider(parts.into_iter().map(str::len))?;
    for part in parts {
        normalized.push_str(part);
    }
    Ok(Cow::Owned(normalized))
}

fn valid_provider_host(host: &str) -> bool {
    if host.is_empty() || host.len() > MAX_PROVIDER_SEGMENT {
        return false;
    }
    let hostname = match host.split_once(':') {
        Some((hostname, port))
            if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            let Ok(resolved_port) = port.parse::<u16>() else {
                return false;
            };
            if resolved_port == 0 {
                return false;
            }
            hostname
        }
        Some(_) => return false,
        None => host,
    };
    if !hostname.is_ascii() {
        return idna::domain_to_ascii_strict(hostname)
            .is_ok_and(|ascii| !ascii.is_empty() && ascii.len() <= MAX_PROVIDER_SEGMENT);
    }
    !hostname.is_empty()
        && hostname.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && label
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && label
                    .as_bytes()
                    .last()
                    .is_some_and(u8::is_ascii_alphanumeric)
        })
}

fn parse_provider_suffix(after: &str) -> Result<(Option<&str>, Option<Index<'_>>), TfStateError> {
    let (alias, remainder) = if let Some(rest) = after.strip_prefix('.') {
        let end = rest
            .split_once('[')
            .map_or(rest.len(), |(name, _)| name.len());
        let (alias, remainder) = rest
            .split_at_checked(end)
            .ok_or(TfStateError::InvalidIdentity)?;
        if !valid_alias(alias) {
            return Err(TfStateError::InvalidIdentity);
        }
        (Some(alias), remainder)
    } else {
        (None, after)
    };
    if remainder.is_empty() {
        return Ok((alias, None));
    }
    let (index, tail) = parse_index(remainder)?;
    if !tail.is_empty() {
        return Err(TfStateError::InvalidIdentity);
    }
    Ok((alias, Some(index)))
}

fn valid_alias(value: &str) -> bool {
    valid_hcl_identifier(value, MAX_PROVIDER_SEGMENT)
}

fn normalize_provider_segment(value: &str) -> Result<Cow<'_, str>, TfStateError> {
    if valid_provider_label(value) {
        return Ok(Cow::Borrowed(value));
    }
    if value.len() > MAX_PROVIDER_SEGMENT || value.is_ascii() {
        return Err(TfStateError::InvalidIdentity);
    }
    let label = Uts46::new()
        .to_ascii(
            value.as_bytes(),
            AsciiDenyList::STD3,
            Hyphens::Check,
            DnsLength::Ignore,
        )
        .map_err(|_| TfStateError::InvalidIdentity)?;
    if valid_provider_label(&label) {
        Ok(label)
    } else {
        Err(TfStateError::InvalidIdentity)
    }
}

fn valid_provider_label(label: &str) -> bool {
    let mut bytes = label.bytes();
    label.len() <= MAX_PROVIDER_SEGMENT
        && bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphanumeric())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        && label
            .as_bytes()
            .last()
            .is_some_and(u8::is_ascii_alphanumeric)
}

pub(in crate::iac) fn valid_hcl_identifier(value: &str, max: usize) -> bool {
    let bounded = value.len() <= max;
    let mut characters = value.chars();
    let clean = bounded
        && characters.next().is_some_and(hcl_identifier_start)
        && characters.all(hcl_identifier_continue);
    decision::identity_fields_valid(!value.is_empty(), bounded, clean)
}

fn hcl_identifier_start(character: char) -> bool {
    if character.is_ascii() {
        return character.is_ascii_alphabetic() || character == '_';
    }
    unicode_ident::is_xid_start(character)
        || unicode_id_start(character, character.general_category())
}

pub(super) fn hcl_identifier_continue(character: char) -> bool {
    if character.is_ascii() {
        return character.is_ascii_alphanumeric() || matches!(character, '_' | '-');
    }
    if unicode_ident::is_xid_continue(character) {
        return true;
    }
    let category = character.general_category();
    matches!(
        category,
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::DecimalNumber
            | GeneralCategory::ConnectorPunctuation
    ) || matches!(
        character,
        '\u{00b7}'
            | '\u{0387}'
            | '\u{1369}'..='\u{1371}'
            | '\u{19da}'
            | '\u{200c}'..='\u{200d}'
            | '\u{30fb}'
            | '\u{ff65}'
    ) || unicode_id_start(character, category)
}

fn unicode_id_start(character: char, category: GeneralCategory) -> bool {
    match character {
        '\u{2e2f}' => false,
        '\u{1885}'..='\u{1886}' | '\u{2118}' | '\u{212e}' | '\u{309b}'..='\u{309c}' => true,
        _ => matches!(
            category,
            GeneralCategory::UppercaseLetter
                | GeneralCategory::LowercaseLetter
                | GeneralCategory::TitlecaseLetter
                | GeneralCategory::ModifierLetter
                | GeneralCategory::OtherLetter
                | GeneralCategory::LetterNumber
        ),
    }
}

pub(super) fn canonicalize_module(value: &str) -> Result<Cow<'_, str>, TfStateError> {
    validate_address_text(value, MAX_MODULE)?;
    let (module, tail) = canonical_module_prefix(value, MAX_MODULE)?;
    if !tail.is_empty() {
        return Err(TfStateError::InvalidIdentity);
    }
    Ok(module)
}

pub(super) fn declared_address_matches(declared: &str, expected: &str) -> bool {
    if declared.len() > MAX_DECLARED_ADDRESS {
        return false;
    }
    if declared == expected {
        return true;
    }
    let Ok((module, suffix)) = canonical_module_prefix(declared, MAX_DECLARED_ADDRESS) else {
        return false;
    };
    !suffix.is_empty()
        && expected
            .strip_prefix(module.as_ref())
            .and_then(|tail| tail.strip_prefix('.'))
            == Some(suffix)
}

fn validate_address_text(value: &str, max: usize) -> Result<(), TfStateError> {
    let bounded = value.len() <= max;
    let clean = bounded && !value.chars().any(char::is_control);
    if decision::identity_fields_valid(!value.is_empty(), bounded, clean) {
        Ok(())
    } else {
        Err(TfStateError::InvalidIdentity)
    }
}

fn canonical_module_prefix(
    raw: &str,
    raw_limit: usize,
) -> Result<(Cow<'_, str>, &str), TfStateError> {
    let mut remainder = raw;
    let mut pending = raw;
    let mut output = String::new();
    loop {
        let after_name = after_module_name(remainder)?;
        let tail = if after_name.starts_with('[') {
            let (index, tail) = parse_index(after_name)?;
            if !index.is_canonical() {
                append_module_text(
                    &mut output,
                    consumed_prefix(pending, after_name)?,
                    Some(&index),
                )?;
                pending = tail;
            }
            tail
        } else {
            after_name
        };
        let module = consumed_prefix(raw, tail)?;
        if module.len() > raw_limit {
            return Err(TfStateError::InvalidIdentity);
        }
        let suffix = match tail.strip_prefix('.') {
            Some(suffix) if !suffix.is_empty() => suffix,
            None if tail.is_empty() => tail,
            _ => return Err(TfStateError::InvalidIdentity),
        };
        if suffix.starts_with("module.") {
            remainder = suffix;
            continue;
        }
        if output.is_empty() {
            if module.len() > MAX_MODULE {
                return Err(TfStateError::InvalidIdentity);
            }
            return Ok((Cow::Borrowed(module), suffix));
        }
        append_module_text(&mut output, consumed_prefix(pending, tail)?, None)?;
        return Ok((Cow::Owned(output), suffix));
    }
}

fn after_module_name(value: &str) -> Result<&str, TfStateError> {
    let after = value
        .strip_prefix("module.")
        .ok_or(TfStateError::InvalidIdentity)?;
    let end = after
        .split_once(['.', '[', ']'])
        .map_or(after.len(), |(name, _)| name.len());
    let (name, tail) = after
        .split_at_checked(end)
        .ok_or(TfStateError::InvalidIdentity)?;
    if !valid_hcl_identifier(name, MAX_TOKEN) {
        return Err(TfStateError::InvalidIdentity);
    }
    Ok(tail)
}

fn consumed_prefix<'a>(start: &'a str, tail: &str) -> Result<&'a str, TfStateError> {
    start
        .len()
        .checked_sub(tail.len())
        .and_then(|length| start.get(..length))
        .ok_or(TfStateError::InvalidIdentity)
}

fn append_module_text(
    output: &mut String,
    unchanged: &str,
    index: Option<&Index<'_>>,
) -> Result<(), TfStateError> {
    let extra = unchanged
        .len()
        .checked_add(index.map_or(0, |present| present.rendered_len()))
        .ok_or(TfStateError::InvalidIdentity)?;
    output
        .len()
        .checked_add(extra)
        .filter(|length| *length <= MAX_MODULE)
        .ok_or(TfStateError::InvalidIdentity)?;
    output
        .try_reserve(extra)
        .map_err(|_| TfStateError::InvalidIdentity)?;
    output.push_str(unchanged);
    if let Some(present_index) = index {
        present_index.append_to(output)?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Index<'a> {
    Canonical(&'a str),
    Rewrite { inner: &'a str, rendered_len: usize },
}

impl Index<'_> {
    fn is_canonical(&self) -> bool {
        matches!(self, Self::Canonical(_))
    }

    fn rendered_len(&self) -> usize {
        match self {
            Self::Canonical(raw) => raw.len(),
            Self::Rewrite { rendered_len, .. } => *rendered_len,
        }
    }

    fn append_to(&self, output: &mut String) -> Result<(), TfStateError> {
        match self {
            Self::Canonical(raw) => output.push_str(raw),
            Self::Rewrite { inner, .. } => {
                output.push_str("[\"");
                walk_quoted_key(inner, |encoded, _| {
                    encoded.append_to(output);
                    Ok(())
                })?;
                output.push_str("\"]");
            }
        }
        Ok(())
    }
}

fn parse_index(raw: &str) -> Result<(Index<'_>, &str), TfStateError> {
    if let Some(inner) = raw.strip_prefix("[\"") {
        return parse_quoted_index(raw, inner);
    }
    let (digits, tail) = raw
        .strip_prefix('[')
        .and_then(|inner| inner.split_once(']'))
        .ok_or(TfStateError::InvalidIdentity)?;
    if digits.is_empty()
        || digits.len() > 20
        || (digits.len() > 1 && digits.starts_with('0'))
        || !digits.bytes().all(|byte| byte.is_ascii_digit())
        || digits.parse::<u64>().is_err()
    {
        return Err(TfStateError::InvalidIdentity);
    }
    Ok((Index::Canonical(consumed_prefix(raw, tail)?), tail))
}

fn parse_quoted_index<'a>(
    raw: &'a str,
    inner: &'a str,
) -> Result<(Index<'a>, &'a str), TfStateError> {
    let mut rendered_len = 4_usize;
    let mut canonical = true;
    let after_quote = walk_quoted_key(inner, |encoded, segment| {
        rendered_len = rendered_len
            .checked_add(encoded.len())
            .ok_or(TfStateError::InvalidIdentity)?;
        canonical &= encoded.matches(segment);
        Ok(())
    })?;
    let tail = after_quote
        .strip_prefix(']')
        .ok_or(TfStateError::InvalidIdentity)?;
    let index = if canonical {
        Index::Canonical(consumed_prefix(raw, tail)?)
    } else {
        Index::Rewrite {
            inner,
            rendered_len,
        }
    };
    Ok((index, tail))
}

pub(super) fn quoted_key_length(value: &str) -> Result<usize, TfStateError> {
    key_spellings(value)
        .try_fold(0_usize, |length, spelling| {
            length.checked_add(spelling.len())
        })
        .ok_or(TfStateError::InvalidIdentity)
}

pub(super) fn quote_key(output: &mut String, value: &str) {
    for spelling in key_spellings(value) {
        spelling.append_to(output);
    }
}

fn key_spellings(value: &str) -> impl Iterator<Item = KeySpelling> + '_ {
    let mut characters = value.chars().peekable();
    std::iter::from_fn(move || {
        let character = characters.next()?;
        Some(KeySpelling::new(character, characters.peek() == Some(&'{')))
    })
}

#[derive(Clone, Copy)]
enum KeySpelling {
    Text(&'static str),
    Literal(char),
    Unicode(char),
}

impl KeySpelling {
    fn new(character: char, before_brace: bool) -> Self {
        match character {
            '\\' => Self::Text("\\\\"),
            '"' => Self::Text("\\\""),
            '\n' => Self::Text("\\n"),
            '\r' => Self::Text("\\r"),
            '\t' => Self::Text("\\t"),
            '$' if before_brace => Self::Text("$$"),
            '%' if before_brace => Self::Text("%%"),
            other if !printable_key_character(other) => Self::Unicode(other),
            other => Self::Literal(other),
        }
    }

    fn len(self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Literal(character) => character.len_utf8(),
            Self::Unicode(character) if u16::try_from(u32::from(character)).is_ok() => 6,
            Self::Unicode(_) => 10,
        }
    }

    fn matches(self, raw: &str) -> bool {
        match self {
            Self::Text(text) => raw == text,
            Self::Literal(character) => {
                raw.len() == character.len_utf8() && raw.starts_with(character)
            }
            Self::Unicode(_) => {
                let len = self.len();
                raw.len() == len
                    && raw.starts_with(if len == 6 { "\\u" } else { "\\U" })
                    && !raw.bytes().any(|byte| matches!(byte, b'A'..=b'F'))
            }
        }
    }

    fn append_to(self, output: &mut String) {
        match self {
            Self::Text(text) => output.push_str(text),
            Self::Literal(character) => output.push(character),
            Self::Unicode(character) => push_unicode_escape(output, character),
        }
    }
}

fn push_unicode_escape(output: &mut String, character: char) {
    let shifts: &[u32] = if u32::from(character) <= u32::from(u16::MAX) {
        output.push_str("\\u");
        &[12, 8, 4, 0]
    } else {
        output.push_str("\\U");
        &[28, 24, 20, 16, 12, 8, 4, 0]
    };
    for &shift in shifts {
        if let Some(digit) = char::from_digit((u32::from(character) >> shift) & 0xf, 16) {
            output.push(digit);
        }
    }
}

fn walk_quoted_key(
    mut raw: &str,
    mut visit: impl FnMut(KeySpelling, &str) -> Result<(), TfStateError>,
) -> Result<&str, TfStateError> {
    let mut token = key_character(raw)?;
    let mut decoded_len = 0_usize;
    while let Some((character, tail)) = token {
        decoded_len = decoded_len
            .checked_add(character.len_utf8())
            .filter(|length| *length <= MAX_TOKEN)
            .ok_or(TfStateError::InvalidIdentity)?;
        token = key_character(tail)?;
        let spelling = KeySpelling::new(character, token.is_some_and(|(next, _)| next == '{'));
        visit(spelling, consumed_prefix(raw, tail)?)?;
        raw = tail;
    }
    raw.strip_prefix('"').ok_or(TfStateError::InvalidIdentity)
}

fn key_character(raw: &str) -> Result<Option<(char, &str)>, TfStateError> {
    match raw.chars().next() {
        Some('"') => Ok(None),
        Some('\\') => {
            let escape = raw.get(1..).ok_or(TfStateError::InvalidIdentity)?;
            key_escape(escape).map(Some)
        }
        Some(character) if !character.is_control() => {
            literal_key_character(raw, character).map(Some)
        }
        _ => Err(TfStateError::InvalidIdentity),
    }
}

fn literal_key_character(raw: &str, character: char) -> Result<(char, &str), TfStateError> {
    let tail = raw
        .get(character.len_utf8()..)
        .ok_or(TfStateError::InvalidIdentity)?;
    if !matches!(character, '$' | '%') {
        return Ok((character, tail));
    }
    if let Some(brace) = tail
        .strip_prefix(character)
        .filter(|item_tail| item_tail.starts_with('{'))
    {
        return Ok((character, brace));
    }
    if tail.starts_with('{') {
        return Err(TfStateError::InvalidIdentity);
    }
    Ok((character, tail))
}

fn key_escape(escape: &str) -> Result<(char, &str), TfStateError> {
    let (code, digits) = escape
        .split_at_checked(1)
        .ok_or(TfStateError::InvalidIdentity)?;
    let character = match code {
        "\"" => '"',
        "\\" => '\\',
        "n" => '\n',
        "r" => '\r',
        "t" => '\t',
        "u" => return unicode_key_escape(digits, 4),
        "U" => return unicode_key_escape(digits, 8),
        _ => return Err(TfStateError::InvalidIdentity),
    };
    Ok((character, digits))
}

fn unicode_key_escape(raw: &str, width: usize) -> Result<(char, &str), TfStateError> {
    let (digits, tail) = raw
        .split_at_checked(width)
        .ok_or(TfStateError::InvalidIdentity)?;
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(TfStateError::InvalidIdentity);
    }
    let character = u32::from_str_radix(digits, 16)
        .ok()
        .and_then(char::from_u32)
        .ok_or(TfStateError::InvalidIdentity)?;
    Ok((character, tail))
}

#[cfg(test)]
mod tests {
    use super::{MAX_MODULE, canonicalize_module, declared_address_matches, parse_provider};
    use crate::iac::terraform_state::{TfCapturedState, TfResourceLookup, TfStateError};
    use std::borrow::Cow;

    #[test]
    fn canonical_numeric_module_and_scoped_provider_are_borrowed() {
        let module = "module.Net[0]";
        assert!(matches!(canonicalize_module(module), Ok(Cow::Borrowed(value)) if value == module));
        let reference = r#"module.Net[0].provider["Registry.Example/Acme/Widget"].West[0]"#;
        assert!(matches!(
            parse_provider(reference),
            Ok(provider)
                if matches!(&provider.address, Cow::Borrowed(value) if *value == reference)
                    && provider.configuration == (
                        Some(Cow::Borrowed(module)),
                        Cow::Borrowed("Registry.Example/Acme/Widget"),
                        Some("West"),
                    )
        ));
    }

    #[test]
    fn normalizes_idna_source_labels_without_changing_the_authority_or_alias() {
        let unicode = r#"module.Net[0].provider["Registry.Example:8443/café/café"].West[0]"#;
        let ascii =
            r#"module.Net[0].provider["Registry.Example:8443/xn--caf-dma/xn--caf-dma"].West[0]"#;
        let parsed = parse_provider(unicode);
        assert!(matches!(&parsed, Ok(provider) if provider.address.as_ref() == ascii));
        assert_eq!(parsed, parse_provider(ascii));

        let root = "Registry.Example:8443/café/widget.West";
        assert!(matches!(parse_provider(root), Ok(provider)
            if provider.address.as_ref() == "Registry.Example:8443/xn--caf-dma/widget.West"
                && provider.configuration.1 == "Registry.Example:8443/xn--caf-dma/widget"
                && provider.configuration.2 == Some("West")));

        for malformed in [
            r#"provider["Registry.Example/café。acme/widget"]"#,
            r#"provider["Registry.Example/acme/café_"]"#,
            r#"provider["Registry.Example/acme/－café"]"#,
            r#"provider["terraform.io/ｂｕｉｌｔｉｎ/widget"]"#,
            r#"provider["terraform.io/ｂｕｉｌｔｉｎ/terraform.West"]"#,
        ] {
            assert_eq!(
                parse_provider(malformed),
                Err(TfStateError::InvalidIdentity)
            );
        }
    }

    #[test]
    fn distinguishes_hostnames_from_traversal_prefixes() {
        for (raw, expected) in [
            ("module.example/acme/widget", "module.example/acme/widget"),
            (
                r#"provider["module.example/acme/widget"]"#,
                "module.example/acme/widget",
            ),
            (
                "provider.example/acme/widget",
                "provider.example/acme/widget",
            ),
        ] {
            assert!(matches!(parse_provider(raw), Ok(provider)
                if matches!(provider.address, Cow::Borrowed(value) if value == expected)));
        }
    }

    #[test]
    fn legacy_provider_configurations_preserve_scope_alias_and_source() {
        for (raw, scope, alias) in [
            ("provider.aws", None, None),
            ("provider.aws.West", None, Some("West")),
            (
                "module.Net.module.Child.provider.aws.West",
                Some("module.Net.module.Child"),
                Some("West"),
            ),
        ] {
            assert!(matches!(parse_provider(raw), Ok(provider)
            if matches!(provider.address, Cow::Borrowed(value) if value == raw)
                && provider.configuration == (
                    scope.map(Cow::Borrowed), Cow::Borrowed("aws"), alias
                )));
        }
    }

    #[test]
    fn opentofu_keyed_provider_requires_alias_in_parser_and_capture() {
        assert_eq!(
            parse_provider(r#"provider["registry.opentofu.org/hashicorp/aws"][0]"#),
            Err(TfStateError::InvalidIdentity)
        );
        assert_eq!(
            parse_provider(r#"provider["registry.opentofu.org/hashicorp/aws.regional"].west[0]"#),
            Err(TfStateError::InvalidIdentity)
        );
        assert!(matches!(
            parse_provider(r#"provider["registry.opentofu.org/hashicorp/aws"].regional[0]"#),
            Ok(provider)
                if provider.address == r#"registry.opentofu.org/hashicorp/aws.regional[0]"#
                    && provider.configuration == (
                        None,
                        Cow::Borrowed("registry.opentofu.org/hashicorp/aws"),
                        Some("regional"),
                    )
        ));
        assert_eq!(
            parse_provider(r#"provider["registry.terraform.io/hashicorp/aws"][0]"#),
            Err(TfStateError::InvalidIdentity)
        );

        let state = br#"{
            "version": 4, "serial": 2, "lineage": "L", "resources": [{
                "mode": "managed", "type": "aws_item", "name": "regional",
                "provider": "provider[\"registry.opentofu.org/hashicorp/aws.regional\"]",
                "instances": [{
                    "schema_version": 0,
                    "attributes": {"id": "regional-id"},
                    "provider": "provider[\"registry.opentofu.org/hashicorp/aws\"].regional[0]"
                }]
            }]
        }"#;
        let captured = TfCapturedState::parse(state);
        assert!(matches!(
            captured.as_ref().map(|item_state| item_state.lookup_resource("aws_item.regional")),
            Ok(TfResourceLookup::Managed(resource))
                if resource.id.as_deref() == Some("regional-id")
                    && resource.provider
                        == r#"registry.opentofu.org/hashicorp/aws.regional[0]"#
        ));

        let next_state = br#"{
            "version": 4, "serial": 2, "lineage": "L", "resources": [{
                "mode": "managed", "type": "aws_item", "name": "regional",
                "provider": "provider[\"registry.opentofu.org/hashicorp/aws\"]",
                "instances": [{
                    "schema_version": 0,
                    "attributes": {"id": "regional-id"},
                    "provider": "provider[\"registry.opentofu.org/hashicorp/aws\"][0]"
                }]
            }]
        }"#;
        assert_eq!(
            TfCapturedState::parse(next_state),
            Err(TfStateError::InvalidIdentity)
        );
    }

    #[test]
    fn legacy_provider_parser_rejects_non_attribute_traversals() {
        for raw in [
            "aws",
            "provider.",
            "provider..West",
            "provider.0aws",
            "provider.aws.",
            "provider.aws.0West",
            "provider.aws.West.extra",
            "provider.aws.West[0]",
            r#"provider["aws"].West"#,
            "module..provider.aws",
            "module.Net[0].provider.aws.West",
            "module.Net.other.provider.aws",
        ] {
            assert_eq!(parse_provider(raw), Err(TfStateError::InvalidIdentity));
        }
    }

    #[test]
    fn capture_retains_legacy_writer_provider_addresses() {
        let raw = br#"{
            "version": 4, "terraform_version": "0.12.31", "serial": 2, "lineage": "L",
            "resources": [{
                "mode": "managed", "type": "aws_item", "name": "root",
                "provider": "provider.aws",
                "instances": [{"schema_version": 0, "attributes": {"id": "root-id"}}]
            }, {
                "module": "module.Net.module.Child",
                "mode": "managed", "type": "aws_item", "name": "scoped",
                "provider": "module.Net.module.Child.provider.aws.West",
                "instances": [{"schema_version": 0, "attributes": {"id": "scoped-id"}}]
            }]
        }"#;
        let captured = TfCapturedState::parse(raw);
        assert!(matches!(
            captured.as_ref().map(|state| state.lookup_resource("aws_item.root")),
            Ok(TfResourceLookup::Managed(resource))
                if resource.provider == "provider.aws" && resource.id.as_deref() == Some("root-id")
        ));
        assert!(matches!(
            captured.as_ref().map(|state| state.lookup_resource("module.Net.module.Child.aws_item.scoped")),
            Ok(TfResourceLookup::Managed(resource))
                if resource.provider == "module.Net.module.Child.provider.aws.West"
                    && resource.id.as_deref() == Some("scoped-id")
        ));
    }

    #[test]
    fn scoped_provider_canonicalizes_source_alias_and_both_keys() {
        let expected = r#"module.provider["West"].module.Net[0].provider["Registry.Example/Acme/Widget"].WeSt["X$${p}%%{q}\n\u007f"]"#;
        let raw = r#"module.provider["\u0057est"].module.Net[0].provider["Registry.Example/Acme/Widget.WeSt"]["\u0058\u0024{p}%\u007bq}\U0000000A\u007F"]"#;
        let escaped = parse_provider(raw);
        assert_eq!(
            escaped.as_ref().map(|provider| provider.address.as_ref()),
            Ok(expected)
        );
        assert_eq!(escaped, parse_provider(expected));
        assert_eq!(
            escaped.map(|provider| provider.configuration),
            Ok((
                Some(Cow::Borrowed(r#"module.provider["West"].module.Net[0]"#)),
                Cow::Borrowed("Registry.Example/Acme/Widget"),
                Some("WeSt"),
            ))
        );
    }

    #[test]
    fn root_provider_normalizes_an_escaped_key_without_folding_case() {
        let raw = r#"provider["Registry.Example/Acme/Widget"].West["\U00000058"]"#;
        let literal = r#"provider["Registry.Example/Acme/Widget.West"]["X"]"#;
        let result = parse_provider(raw);
        assert_eq!(result, parse_provider(literal));
        assert_eq!(
            result.as_ref().map(|provider| provider.address.as_ref()),
            Ok(r#"Registry.Example/Acme/Widget.West["X"]"#)
        );
    }

    #[test]
    fn capture_retains_the_canonical_provider_with_an_instance_override() {
        let raw = br#"{
            "version": 4, "serial": 2, "lineage": "L", "resources": [{
                "mode": "managed", "type": "aws_item", "name": "Bucket",
                "module": "module.Net[\"\\u0058\"]",
                "address": "module.Net[\"X\"].aws_item.Bucket",
                "provider": "module.Net[\"X\"].provider[\"registry.opentofu.org/Acme/Widget.West\"]",
                "instances": [{
                    "index_key": "Key", "id": "bucket-id",
                    "provider": "module.Net[\"\\u0058\"].provider[\"registry.opentofu.org/Acme/Widget\"].West[\"\\u004bey\"]"
                }]
            }]
        }"#;
        let captured = TfCapturedState::parse(raw);
        let resource = captured
            .as_ref()
            .map(|state| state.lookup_resource(r#"module.Net["X"].aws_item.Bucket["Key"]"#));
        assert!(matches!(
            resource,
            Ok(TfResourceLookup::Managed(managed_resource))
                if managed_resource.id.as_deref() == Some("bucket-id")
                    && managed_resource.provider
                        == r#"module.Net["X"].provider["registry.opentofu.org/Acme/Widget"].West["Key"]"#
        ));
    }

    #[test]
    fn module_and_provider_reject_the_same_invalid_indices() {
        for index in [
            r#"["${x}"]"#,
            r#"["%{x}"]"#,
            r#"["\uD800"]"#,
            "[00]",
            "[18446744073709551616]",
            "[1][2]",
        ] {
            let module = format!("module.m{index}");
            let provider = format!(r#"provider["acme/widget"].West{index}"#);
            assert_eq!(
                canonicalize_module(&module),
                Err(TfStateError::InvalidIdentity)
            );
            assert_eq!(
                parse_provider(&provider),
                Err(TfStateError::InvalidIdentity)
            );
        }
        let accepted = r#"module.m["$${x}%%{y}"]"#;
        assert!(
            matches!(canonicalize_module(accepted), Ok(Cow::Borrowed(value)) if value == accepted)
        );
        assert!(declared_address_matches(
            r#"module.m["\u0078"].aws_item.B"#,
            r#"module.m["x"].aws_item.B"#,
        ));
        assert!(!declared_address_matches(
            r#"module.m["\u0058"].aws_item.B"#,
            r#"module.m["x"].aws_item.B"#,
        ));
    }

    #[test]
    fn declared_address_compares_the_rendered_module_at_its_existing_limit() {
        let escaped = r"\u0058".repeat(180);
        let literal = "X".repeat(180);
        assert!(declared_address_matches(
            &format!(r#"module.Net["{escaped}"].aws_item.B"#),
            &format!(r#"module.Net["{literal}"].aws_item.B"#),
        ));
    }

    #[test]
    fn expanded_module_key_respects_the_rendered_byte_limit() {
        let key = "\u{a0}".repeat(128);
        let exact = format!(r#"module.{}["{key}"]"#, "m".repeat(245));
        let over = format!(r#"module.{}["{key}"]"#, "m".repeat(246));
        assert!(matches!(canonicalize_module(&exact), Ok(Cow::Owned(value))
            if value.len() == MAX_MODULE && value.ends_with(r#"\u00a0"]"#)));
        assert_eq!(
            canonicalize_module(&over),
            Err(TfStateError::InvalidIdentity)
        );
    }
}
