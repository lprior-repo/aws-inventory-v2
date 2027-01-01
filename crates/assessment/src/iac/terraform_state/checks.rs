use super::{MAX_TOKEN, Map, Value};
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

const MAX_MODULE_ADDRESS_BYTES: usize = 1024;
const MAX_MODULE_PREFIX_BYTES: usize = MAX_MODULE_ADDRESS_BYTES + ".".len();
const MAX_CHECK_SUBJECT_BYTES: usize = "ephemeral.".len() + 2 * MAX_TOKEN + ".".len();
const MAX_RENDERED_INDEX_BYTES: usize = r#"[""]"#.len() + r"\u0000".len() * MAX_TOKEN;
const MAX_CHECK_ADDRESS_BYTES: usize =
    MAX_MODULE_PREFIX_BYTES + MAX_CHECK_SUBJECT_BYTES + MAX_RENDERED_INDEX_BYTES;

pub(super) fn valid_check_results(value: &Value<'_>) -> bool {
    match value {
        Value::Null => true,
        Value::Array(results) => results.iter().all(valid_check_result),
        Value::Boolean | Value::Number(_) | Value::String(_) | Value::Object(_) => false,
    }
}

pub(super) fn valid_version(value: Option<&Value<'_>>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(version)) => version.is_empty() || valid_go_version(version),
        Some(_) => false,
    }
}

pub(super) fn valid_instance_wire(fields: &Map<'_>) -> bool {
    ["create_before_destroy", "skip_destroy"]
        .into_iter()
        .all(|key| matches!(fields.get(key), None | Some(Value::Null | Value::Boolean)))
        && fields
            .get("identity_schema_version")
            .is_none_or(|value| matches!(value, Value::Null) || value.as_u64().is_some())
        && matches!(
            fields.get("identity"),
            None | Some(Value::Null | Value::Object(_))
        )
        && match fields.get("private") {
            None | Some(Value::Null) => true,
            Some(Value::String(encoded)) => valid_padded_base64(encoded),
            Some(_) => false,
        }
}

pub(super) fn valid_instance_dependencies(fields: &Map<'_>) -> bool {
    fields
        .get("dependencies")
        .is_none_or(|value| valid_dependency_list(value, valid_config_dependency))
        && match fields.get("depends_on") {
            None | Some(Value::Null) => true,
            Some(value) => valid_dependency_list(value, valid_instance_dependency),
        }
}

fn valid_dependency_list(value: &Value<'_>, valid_address: impl Fn(&str) -> bool) -> bool {
    value.as_array().is_some_and(|items| {
        items
            .iter()
            .all(|item| item.as_str().is_some_and(&valid_address))
    })
}

fn valid_config_dependency(address: &str) -> bool {
    after_modules(address, |_, index| index.fits_signed_count()).and_then(dependency_resource_tail)
        == Some("")
}

fn valid_instance_dependency(address: &str) -> bool {
    after_modules(address, |_, index| index.fits_signed_count())
        .and_then(dependency_resource_tail)
        .and_then(|tail| instance_index(tail, QuotedKeySyntax::AllowEscapedAliases))
        .is_some_and(|(index, tail)| tail.is_empty() && index.fits_signed_count())
}

fn dependency_resource_tail(subject: &str) -> Option<&str> {
    let (kind, _) = subject.split_once('.')?;
    match kind {
        "check" | "count" | "each" | "local" | "output" | "path" | "resource" | "self"
        | "template" | "terraform" | "var" => None,
        _ => CheckAddressKind::Resource.after_subject(subject),
    }
}

fn valid_padded_base64(encoded: &str) -> bool {
    let mut bytes = encoded
        .bytes()
        .filter(|&byte| !matches!(byte, b'\r' | b'\n'));
    while let Some(first) = bytes.next() {
        if !is_base64_digit(first) || !bytes.next().is_some_and(is_base64_digit) {
            return false;
        }
        match (bytes.next(), bytes.next()) {
            (Some(third), Some(fourth)) if is_base64_digit(third) && is_base64_digit(fourth) => {}
            (Some(b'='), Some(b'=')) => return bytes.next().is_none(),
            (Some(third), Some(b'=')) if is_base64_digit(third) => return bytes.next().is_none(),
            _ => return false,
        }
    }
    true
}

fn is_base64_digit(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/')
}

fn valid_go_version(version: &str) -> bool {
    let inner_version = version.strip_prefix('v').unwrap_or(version);
    let core_end = inner_version
        .bytes()
        .position(|byte| matches!(byte, b'-' | b'+'))
        .unwrap_or(inner_version.len());
    let Some((core, suffix)) = inner_version.split_at_checked(core_end) else {
        return false;
    };
    if !core
        .split('.')
        .all(|segment| segment.parse::<i64>().is_ok())
    {
        return false;
    }
    match suffix.as_bytes().first() {
        None => true,
        Some(b'-') => {
            let Some(prerelease) = suffix.strip_prefix('-') else {
                return false;
            };
            let (inner_prerelease, build) = prerelease
                .split_once('+')
                .map_or((prerelease, None), |(item_prerelease, build)| {
                    (item_prerelease, Some(build))
                });
            (valid_version_identifiers(inner_prerelease)
                || inner_prerelease
                    .strip_prefix('.')
                    .is_some_and(valid_version_identifiers))
                && build.is_none_or(valid_version_identifiers)
        }
        Some(b'+') => suffix
            .strip_prefix('+')
            .is_some_and(valid_version_identifiers),
        _ => false,
    }
}

fn valid_version_identifiers(identifiers: &str) -> bool {
    identifiers.split('.').all(|identifier| {
        !identifier.is_empty()
            && identifier
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

fn valid_check_result(value: &Value<'_>) -> bool {
    let Value::Object(fields) = value else {
        return false;
    };
    let (Some(object_kind), Some(config_addr)) = (
        fields.get("object_kind").and_then(Value::as_str),
        fields.get("config_addr").and_then(Value::as_str),
    ) else {
        return false;
    };
    if !valid_status(fields, "status") {
        return false;
    }
    match object_kind {
        "resource" => valid_resource_check(fields, config_addr),
        "output" | "output_value" => valid_named_check(fields, config_addr, "output"),
        "var" => valid_named_check(fields, config_addr, "var"),
        "check" => valid_named_check(fields, config_addr, "check"),
        _ => false,
    }
}

fn valid_resource_check(fields: &Map<'_>, config_addr: &str) -> bool {
    let Some(config) = CheckAddressKind::Resource.parse_config(config_addr) else {
        return false;
    };
    let objects = fields.get("objects");
    let instances = fields.get("instances");
    if matches!(
        (objects, instances),
        (Some(Value::Array(_)), Some(Value::Array(_)))
    ) {
        return false;
    }
    valid_check_rows_with(objects, "object_addr", |address| {
        config.matches_object(address)
    }) && valid_check_rows_with(instances, "address", |address| {
        config.matches_object(address)
    })
}

fn valid_named_check(fields: &Map<'_>, config_addr: &str, name: &'static str) -> bool {
    let Some(config) = CheckAddressKind::Named(name).parse_config(config_addr) else {
        return false;
    };
    matches!(fields.get("instances"), None | Some(Value::Null))
        && valid_check_rows_with(fields.get("objects"), "object_addr", |address| {
            config.matches_object(address) || (name == "check" && valid_check_subject(address))
        })
}

fn valid_check_subject(address: &str) -> bool {
    let Some(subject) = after_modules(address, |_, _| true) else {
        return false;
    };
    !subject.starts_with("check.")
        && CheckAddressKind::Resource
            .after_subject(subject)
            .is_some_and(|tail| CheckAddressKind::Resource.valid_object_tail(tail))
}

fn valid_status(fields: &Map<'_>, name: &str) -> bool {
    fields
        .get(name)
        .and_then(Value::as_str)
        .is_some_and(|status| matches!(status, "pass" | "fail" | "unknown" | "error"))
}

fn valid_check_rows_with(
    rows: Option<&Value<'_>>,
    address_field: &str,
    valid_address: impl Fn(&str) -> bool,
) -> bool {
    match rows {
        None | Some(Value::Null) => true,
        Some(Value::Array(objects)) => objects.iter().all(|row| {
            let Value::Object(fields) = row else {
                return false;
            };
            fields
                .get(address_field)
                .and_then(Value::as_str)
                .is_some_and(&valid_address)
                && valid_status(fields, "status")
                && fields
                    .get("failure_messages")
                    .is_none_or(valid_check_failure_messages)
        }),
        _ => false,
    }
}

fn valid_check_failure_messages(value: &Value<'_>) -> bool {
    match value {
        Value::Null => true,
        Value::Array(messages) => messages
            .iter()
            .all(|message| matches!(message, Value::String(_))),
        Value::Boolean | Value::Number(_) | Value::String(_) | Value::Object(_) => false,
    }
}

#[derive(Clone, Copy)]
enum CheckAddressKind {
    Resource,
    Named(&'static str),
}

struct CheckConfigAddress<'a> {
    kind: CheckAddressKind,
    address: &'a str,
}

impl CheckAddressKind {
    fn parse_config(self, address: &str) -> Option<CheckConfigAddress<'_>> {
        let subject = after_modules(address, |_, _| true)?;
        self.after_subject(subject)?
            .is_empty()
            .then_some(CheckConfigAddress {
                kind: self,
                address,
            })
    }

    fn after_subject(self, subject: &str) -> Option<&str> {
        let (first, tail) = address_identifier(subject)?;
        let resolved_tail = tail.strip_prefix('.')?;
        let name = match self {
            Self::Resource if matches!(first, "data" | "ephemeral") => {
                address_identifier(resolved_tail)?.1.strip_prefix('.')?
            }
            Self::Resource => resolved_tail,
            Self::Named(kind) if first == kind => resolved_tail,
            Self::Named(_) => return None,
        };
        Some(address_identifier(name)?.1)
    }

    fn valid_object_tail(self, tail: &str) -> bool {
        match self {
            Self::Resource => matches!(
                instance_index(tail, QuotedKeySyntax::Canonical),
                Some((_, ""))
            ),
            Self::Named(_) => tail.is_empty(),
        }
    }
}

impl CheckConfigAddress<'_> {
    fn matches_object(&self, address: &str) -> bool {
        let mut config = self.address;
        let object = after_modules(address, |name, index| {
            let Some((configured_name, configured_index, tail)) =
                config.strip_prefix("module.").and_then(module_step)
            else {
                return false;
            };
            if configured_name != name || !configured_index.matches(index) {
                return false;
            }
            config = tail;
            true
        });
        object
            .and_then(|subject| subject.strip_prefix(config))
            .is_some_and(|tail| self.kind.valid_object_tail(tail))
    }
}

fn after_modules<'a>(
    mut address: &'a str,
    mut accept_step: impl FnMut(&'a str, InstanceIndex<'a>) -> bool,
) -> Option<&'a str> {
    let length = address.len();
    if length > MAX_CHECK_ADDRESS_BYTES {
        return None;
    }
    while let Some(module) = address.strip_prefix("module.") {
        let (name, index, tail) = module_step(module)?;
        if length.checked_sub(tail.len())? > MAX_MODULE_PREFIX_BYTES || !accept_step(name, index) {
            return None;
        }
        address = tail;
    }
    Some(address)
}

fn module_step(module: &str) -> Option<(&str, InstanceIndex<'_>, &str)> {
    let (name, tail) = address_identifier(module)?;
    let (index, resolved_tail) = instance_index(tail, QuotedKeySyntax::AllowEscapedAliases)?;
    Some((name, index, resolved_tail.strip_prefix('.')?))
}

fn address_identifier(address: &str) -> Option<(&str, &str)> {
    let end = address
        .char_indices()
        .find(|&(_, character)| !super::provider::hcl_identifier_continue(character))
        .map_or(address.len(), |(offset, _)| offset);
    let (identifier, tail) = address.split_at_checked(end)?;
    super::provider::valid_hcl_identifier(identifier, MAX_TOKEN).then_some((identifier, tail))
}

#[derive(Clone, Copy)]
enum QuotedKeySyntax {
    Canonical,
    AllowEscapedAliases,
}

enum InstanceIndex<'a> {
    Unindexed,
    Count(u64),
    Key(&'a str),
}

impl InstanceIndex<'_> {
    fn fits_signed_count(&self) -> bool {
        match self {
            Self::Count(count) => i64::try_from(*count).is_ok(),
            Self::Unindexed | Self::Key(_) => true,
        }
    }

    fn matches(&self, object: InstanceIndex<'_>) -> bool {
        match (self, object) {
            (Self::Unindexed, _) => true,
            (Self::Count(config), InstanceIndex::Count(count_object)) => *config == count_object,
            (Self::Key(config), InstanceIndex::Key(key_object)) => {
                equal_quoted_keys(config, key_object)
            }
            _ => false,
        }
    }
}

fn instance_index(address: &str, syntax: QuotedKeySyntax) -> Option<(InstanceIndex<'_>, &str)> {
    let Some(index) = address.strip_prefix('[') else {
        return Some((InstanceIndex::Unindexed, address));
    };
    if let Some(key) = index.strip_prefix('"') {
        let (resolved_key, tail) = quoted_key(key, syntax)?;
        return Some((InstanceIndex::Key(resolved_key), tail));
    }
    let (digits, tail) = index.split_once(']')?;
    if digits.len() > 20
        || (digits != "0" && !matches!(digits.as_bytes().first(), Some(b'1'..=b'9')))
    {
        return None;
    }
    Some((InstanceIndex::Count(digits.parse().ok()?), tail))
}

fn quoted_key(key: &str, syntax: QuotedKeySyntax) -> Option<(&str, &str)> {
    let mut rest = key;
    let mut decoded_len = 0_usize;
    loop {
        if let Some(tail) = rest.strip_prefix("\"]") {
            return Some((key.get(..key.len().checked_sub(rest.len())?)?, tail));
        }
        let (character, tail) = quoted_key_character(rest, syntax)?;
        decoded_len = decoded_len
            .checked_add(character.len_utf8())
            .filter(|&len| len <= MAX_TOKEN)?;
        rest = tail;
    }
}

fn equal_quoted_keys(mut config: &str, mut object: &str) -> bool {
    if config == object {
        return true;
    }
    let syntax = QuotedKeySyntax::AllowEscapedAliases;
    while let (Some((configured, config_tail)), Some((actual, object_tail))) = (
        quoted_key_character(config, syntax),
        quoted_key_character(object, syntax),
    ) {
        if configured != actual {
            return false;
        }
        config = config_tail;
        object = object_tail;
    }
    config.is_empty() && object.is_empty()
}

fn quoted_key_character(key: &str, syntax: QuotedKeySyntax) -> Option<(char, &str)> {
    if key.starts_with("$${") || key.starts_with("%%{") {
        return Some((key.chars().next()?, key.get(2..)?));
    }
    if key.starts_with("${") || key.starts_with("%{") {
        return None;
    }
    if let Some(escape) = key.strip_prefix('\\') {
        return quoted_key_escape(escape, syntax);
    }
    let character = key.chars().next()?;
    (character != '"' && printable_key_character(character))
        .then_some((character, key.get(character.len_utf8()..)?))
}

fn quoted_key_escape(escape: &str, syntax: QuotedKeySyntax) -> Option<(char, &str)> {
    let (code, tail) = escape.split_at_checked(1)?;
    let character = match code {
        "\"" => '"',
        "\\" => '\\',
        "n" => '\n',
        "r" => '\r',
        "t" => '\t',
        "u" => return unicode_key_escape(tail, 4, syntax),
        "U" => return unicode_key_escape(tail, 8, syntax),
        _ => return None,
    };
    Some((character, tail))
}

fn unicode_key_escape(value: &str, digits: usize, syntax: QuotedKeySyntax) -> Option<(char, &str)> {
    let (hex, tail) = value.split_at_checked(digits)?;
    let canonical = matches!(syntax, QuotedKeySyntax::Canonical);
    if !hex
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit() && (!canonical || !byte.is_ascii_uppercase()))
    {
        return None;
    }
    let scalar = u32::from_str_radix(hex, 16).ok()?;
    let character = char::from_u32(scalar)?;
    if canonical
        && ((digits == 4) != (scalar <= u32::from(u16::MAX))
            || printable_key_character(character)
            || matches!(character, '\n' | '\r' | '\t'))
    {
        return None;
    }
    Some((character, tail))
}

pub(super) fn printable_key_character(character: char) -> bool {
    if character.is_ascii() {
        return !character.is_ascii_control();
    }
    !matches!(
        character.general_category_group(),
        GeneralCategoryGroup::Separator | GeneralCategoryGroup::Other
    )
}

#[cfg(test)]
mod tests {
    use super::{
        valid_check_results, valid_instance_dependencies, valid_instance_wire, valid_padded_base64,
        valid_version,
    };
    use crate::iac::terraform_coverage::preflight::{Map, Value, inspect};
    use crate::iac::terraform_coverage::{
        CoverageFailure, StateFileEvidence, TerraformCoverage, classify_state_source,
        read_state_source,
    };
    use crate::iac::terraform_state::{
        TfCapturedState, TfInstanceKey, TfResourceLookup, TfStateError,
    };
    use serde_json::json;
    use std::borrow::Cow;
    use std::fs;
    use std::io;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn text(value: &str) -> Value<'_> {
        Value::String(Cow::Borrowed(value))
    }

    fn object<'a>(fields: impl IntoIterator<Item = (&'a str, Value<'a>)>) -> Value<'a> {
        Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (Cow::Borrowed(key), value))
                .collect::<Map<'a>>(),
        )
    }

    fn check_row<'a>(address_field: &'a str, address: &'a str) -> Value<'a> {
        object([(address_field, text(address)), ("status", text("pass"))])
    }

    #[test]
    fn validates_optional_terraform_version() {
        assert!(valid_version(None));
        assert!(valid_version(Some(&Value::Null)));
        assert!(valid_version(Some(&text(""))));
        assert!(valid_version(Some(&text("1.10.0-rc.1+build.7"))));
        assert!(valid_version(Some(&text("1.10.0+build.7"))));
        assert!(!valid_version(Some(&text("garbage"))));
        assert!(!valid_version(Some(&Value::Boolean)));
    }

    #[test]
    fn terraform_version_grammar_and_signed_bounds_replay_through_state_sources() -> io::Result<()>
    {
        let directory = StateReplayDir::new("terraform-version")?;
        let path = directory.0.join("state.tfstate");
        for (version, valid) in [
            ("v1.10.0", true),
            ("v1.10", true),
            ("1", true),
            ("01.002.0003.4", true),
            ("1.10.0garbage", false),
            ("1.10.0-rc.1+build.7", true),
            ("1.10.0+build.7", true),
            ("1.10.0~rc.1+build-~.007", false),
            ("1.10.0-01.002", true),
            ("1.10.0-.1", true),
            ("vv1.10", false),
            ("1..2", false),
            ("1.10.0-rc..1", false),
            ("1.10.0+", false),
            ("1.10.0+build+extra", false),
            ("1.10.0-rc+build+extra", false),
            ("1.10.0-rc+build", true),
            ("1.10.0\\n", false),
            (
                "9223372036854775807.9223372036854775807.9223372036854775807-rc.1+build.7",
                true,
            ),
            ("9223372036854775808.0.0", false),
            ("1.9223372036854775808.0", false),
            ("1.2.9223372036854775808-rc.1+build.7", false),
            ("v1.2.3.0009223372036854775807-rc.1", true),
            ("v1.2.3.0009223372036854775808-rc.1", false),
            ("1.2.3-9223372036854775808+18446744073709551616", true),
        ] {
            let document = json!({
                "version": 4, "terraform_version": version, "serial": 7, "lineage": "L",
                "resources": []
            })
            .to_string();
            let bytes = document.as_bytes();
            let parsed = TfCapturedState::parse(bytes);
            if valid {
                assert!(
                    matches!(&parsed, Ok(capture) if capture.state().version == 4
                        && capture.state().serial == 7 && capture.state().lineage == "L"
                        && capture.state().resources.is_empty()),
                    "{version:?}: {parsed:?}"
                );
            } else {
                assert_eq!(parsed, Err(TfStateError::MalformedState), "{version:?}");
            }
            let expected = match parsed {
                Ok(state) => TerraformCoverage::Complete(state),
                Err(error) => TerraformCoverage::Failed(CoverageFailure::InvalidState(error)),
            };
            assert_eq!(
                classify_state_source(StateFileEvidence::Readable(bytes)),
                expected,
                "{version:?}"
            );
            fs::write(&path, bytes)?;
            assert_eq!(read_state_source(Some(&path)), expected, "{version:?}");
        }
        Ok(())
    }

    #[test]
    fn validates_optional_instance_wire_field_shapes() {
        for (document, expected) in [
            ("{}", true),
            (
                r#"{"create_before_destroy":null,"identity_schema_version":null,"private":null}"#,
                true,
            ),
            (r#"{"create_before_destroy":false}"#, true),
            (r#"{"create_before_destroy":true}"#, true),
            (r#"{"create_before_destroy":42}"#, false),
            (r#"{"identity_schema_version":0}"#, true),
            (r#"{"identity_schema_version":18446744073709551615}"#, true),
            (r#"{"identity_schema_version":18446744073709551616}"#, false),
            (r#"{"identity_schema_version":-1}"#, false),
            (r#"{"identity_schema_version":1.0}"#, false),
            (r#"{"identity_schema_version":1e0}"#, false),
            (r#"{"identity_schema_version":"1"}"#, false),
            (r#"{"private":false}"#, false),
            (r#"{"private":[1]}"#, false),
            (r#"{"private":"!"}"#, false),
            (r#"{"private":"\r+/8=\n"}"#, true),
        ] {
            assert!(
                matches!(inspect(document.as_bytes()), Ok(Value::Object(fields))
                    if valid_instance_wire(&fields) == expected),
                "{document}"
            );
        }
    }

    #[test]
    fn dependency_fields_use_distinct_wire_and_address_types() {
        for (fields, expected) in [
            (r#"{}"#, true),
            (r#"{"depends_on":null}"#, true),
            (r#"{"depends_on":[]}"#, true),
            (r#"{"depends_on":["aws_item.a"]}"#, true),
            (
                r#"{"dependencies":["module.net.data.aws_item.b"],"depends_on":["module.net[1].module.app[\"west\"].data.aws_item.b[\"east\"]","aws_item.a[0]"]}"#,
                true,
            ),
            (
                r#"{"dependencies":["module.net[0].module.app[\"west\"].data.aws_item.b"]}"#,
                true,
            ),
            (
                r#"{"depends_on":["module.net[9223372036854775807].aws_item.a[9223372036854775807]"]}"#,
                true,
            ),
            (r#"{"depends_on":42}"#, false),
            (r#"{"depends_on":{}}"#, false),
            (r#"{"depends_on":"aws_item.a"}"#, false),
            (r#"{"depends_on":["aws_item.a",null]}"#, false),
            (r#"{"depends_on":[""]}"#, false),
            (r#"{"depends_on":["module.net[0]"]}"#, false),
            (r#"{"depends_on":["module.net[0].var.region"]}"#, false),
            (r#"{"depends_on":["aws_item.a[0].id"]}"#, false),
            (r#"{"depends_on":["aws_item.a[\"${key}\"]"]}"#, false),
            (
                r#"{"depends_on":["aws_item.a[9223372036854775808]"]}"#,
                false,
            ),
            (
                r#"{"depends_on":["module.net[9223372036854775808].aws_item.a"]}"#,
                false,
            ),
            (
                r#"{"depends_on":["aws_item.a[18446744073709551616]"]}"#,
                false,
            ),
            (r#"{"dependencies":null,"depends_on":[]}"#, false),
            (
                r#"{"dependencies":["aws_item.a[0]"],"depends_on":[]}"#,
                false,
            ),
            (
                r#"{"dependencies":["module.net[0].aws_item.a"],"depends_on":[]}"#,
                true,
            ),
            (
                r#"{"dependencies":["module.net[0].aws_item.a[0]"],"depends_on":[]}"#,
                false,
            ),
        ] {
            assert!(
                matches!(inspect(fields.as_bytes()), Ok(Value::Object(instance))
                    if valid_instance_dependencies(&instance) == expected),
                "{fields}"
            );
        }
    }

    struct StateReplayDir(PathBuf);

    impl StateReplayDir {
        fn new(label: &str) -> io::Result<Self> {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(io::Error::other)?
                .as_nanos();
            let directory = std::env::temp_dir()
                .join(format!("assessment-{label}-{}-{stamp}", std::process::id()));
            fs::create_dir(&directory)?;
            Ok(Self(directory))
        }
    }

    impl Drop for StateReplayDir {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.0) {
                eprintln!("failed to remove state replay fixture: {error}");
            }
        }
    }

    #[test]
    fn file_consumer_rejects_late_opentofu_dependencies_and_recovers_at_same_path() -> io::Result<()>
    {
        let directory = StateReplayDir::new("opentofu-dependencies")?;
        let path = directory.0.join("state.tfstate");
        let provider = "registry.opentofu.org/hashicorp/aws";
        let replay = |serial: u64,
                      id: &str,
                      dependency: &str,
                      depends_on|
         -> io::Result<TerraformCoverage> {
            let document = json!({
                "version": 4, "serial": serial, "lineage": "dependency-replay", "depends_on": 42,
                "resources": [{
                    "mode": "managed", "type": "aws_item", "name": "b", "provider": provider,
                    "depends_on": false,
                    "instances": [
                        {"index_key": 0, "attributes": {"id": "first", "depends_on": false}},
                        {"index_key": 1, "id": "retired", "deposed": "zzzzzzzz"},
                        {"index_key": 1, "id": id, "dependencies": [dependency],
                         "depends_on": depends_on}
                    ]
                }]
            });
            fs::write(&path, document.to_string())?;
            Ok(read_state_source(Some(&path)))
        };
        let assert_capture = |coverage: TerraformCoverage, serial, id| {
            assert!(matches!(&coverage, TerraformCoverage::Complete(state)
                if state.state().serial == serial && state.state().lineage == "dependency-replay"
                    && matches!(state.state().resources.as_ref(), [first, retired, second]
                        if state.lookup_resource("aws_item.b[0]") == TfResourceLookup::Managed(first)
                            && first.id.as_deref() == Some("first") && first.provider == provider
                            && retired.address == "aws_item.b[1]" && retired.provider == provider
                            && retired.deposed.as_deref() == Some("zzzzzzzz")
                            && retired.id.as_deref() == Some("retired")
                            && state.lookup_resource("aws_item.b[1]") == TfResourceLookup::Managed(second)
                            && second.id.as_deref() == Some(id) && second.provider == provider)));
        };
        let dependency = "module.net[0].aws_item.a";
        let address = r#"module.net["west"].aws_item.upstream[9223372036854775807]"#;
        assert_capture(
            replay(7, "before", dependency, json!([address]))?,
            7,
            "before",
        );
        for (serial, current_dependency, depends_on) in [
            (8, "module.net[0].aws_item.a[0]", json!([address])),
            (9, dependency, json!(["aws_item.a[9223372036854775808]"])),
            (10, dependency, json!(42)),
            (11, dependency, json!([address, "var.region"])),
        ] {
            assert_eq!(
                replay(serial, "unpublished", current_dependency, depends_on)?,
                TerraformCoverage::Failed(CoverageFailure::InvalidState(
                    TfStateError::MalformedState
                )),
                "serial {serial}"
            );
        }
        assert_capture(
            replay(
                12,
                "fresh",
                "module.net.aws_item.upstream",
                serde_json::Value::Null,
            )?,
            12,
            "fresh",
        );
        Ok(())
    }

    #[test]
    fn validates_go_standard_base64_without_requiring_canonical_padding_bits() {
        for valid in ["", "\r\n", "Zm9v", "Zh==", "Zm9=", "Zm9vZ\rh=\n=\r\n"] {
            assert!(valid_padded_base64(valid), "{valid:?}");
        }
        for invalid in [
            "=m9v",
            "Zg",
            "Zg=",
            "Zg===",
            "Zg==\nZm9v",
            "Zg=Z",
            "Zg== ",
            "Zg==\t",
            "-_8=",
        ] {
            assert!(!valid_padded_base64(invalid), "{invalid:?}");
        }
    }

    #[test]
    fn accepts_empty_check_results_and_rejects_invalid_config_addresses() {
        assert!(valid_check_results(&Value::Array(Vec::new())));
        assert!(!valid_check_results(&Value::Object(Map::new())));
        assert!(!valid_check_results(&Value::Array(vec![object([
            ("object_kind", text("resource")),
            ("config_addr", text("[")),
            ("status", text("pass")),
        ])])));
    }

    fn valid_resource_check_addresses(config: &str, instance: &str) -> bool {
        let result = object([
            ("object_kind", text("resource")),
            ("config_addr", text(config)),
            ("status", text("pass")),
            (
                "objects",
                Value::Array(vec![check_row("object_addr", instance)]),
            ),
        ]);
        valid_check_results(&Value::Array(vec![result]))
    }

    #[test]
    fn matches_resource_instances_to_deindexed_module_configuration_addresses() {
        assert!(valid_resource_check_addresses(
            "module.net.aws_bucket.b",
            r#"module.net["west"].aws_bucket.b[0]"#,
        ));
    }

    #[test]
    fn accepts_other_id_start_in_resource_check_address() {
        assert!(valid_resource_check_addresses(
            "aws_item.゛bucket",
            r#"aws_item.゛bucket[0]"#,
        ));
    }

    #[test]
    fn matches_indexed_module_config_and_object_addresses() {
        let module = "module.net[0]";
        let config = "module.net[0].aws_item.b";
        let address = r#"module.net[0].aws_item.b["item"]"#;
        let valid = classify_checked_resource(module, "item", config, address);
        assert!(matches!(valid, TerraformCoverage::Complete(captured)
            if matches!(captured.lookup_resource(address), TfResourceLookup::Managed(resource)
                if resource.id.as_deref() == Some("item-id"))));
        for instance in [
            r#"module.net[1].aws_item.b["item"]"#,
            r#"module.net.aws_item.b["item"]"#,
            r#"module.net["0"].aws_item.b["item"]"#,
        ] {
            assert_eq!(
                classify_checked_resource(module, "item", config, instance),
                TerraformCoverage::Failed(CoverageFailure::InvalidState(
                    TfStateError::MalformedState
                )),
                "{instance}",
            );
        }
    }

    #[test]
    fn matches_nested_module_keys_across_equivalent_escape_spellings() {
        let config = r#"module.net["\u0077est"].module.app["$${x}a\"b\\c\u000a"].aws_bucket.b"#;
        let equal =
            r#"module.net["west"].module.app["\u0024{x}a\u0022b\u005Cc\n"].aws_bucket.b[7]"#;
        assert!(valid_resource_check_addresses(config, equal));
        for instance in [
            r#"module.net["east"].module.app["\u0024{x}a\u0022b\u005Cc\n"].aws_bucket.b[7]"#,
            r#"module.net["west"].module.app["\u0024{x}a\u0022b\u005Cc\r"].aws_bucket.b[7]"#,
            r#"module.net["west"].module.app["\u0024{x}a\u0022b\u005Cc\nx"].aws_bucket.b[7]"#,
        ] {
            assert!(
                !valid_resource_check_addresses(config, instance),
                "{instance}"
            );
        }
    }

    #[test]
    fn wildcard_module_steps_still_require_valid_nested_addresses() {
        let config = r#"module.net.module.app["west"].aws_bucket.b"#;
        assert!(valid_resource_check_addresses(
            config,
            r#"module.net[3].module.app["\u0077est"].aws_bucket.b[0]"#,
        ));
        for instance in [
            r#"module.net[3].module.app["east"].aws_bucket.b[0]"#,
            r#"module.net["\uD800"].module.app["west"].aws_bucket.b[0]"#,
            r#"module.net[3].module.app["${west}"].aws_bucket.b[0]"#,
        ] {
            assert!(
                !valid_resource_check_addresses(config, instance),
                "{instance}"
            );
        }
        assert!(!valid_resource_check_addresses(
            r#"module.net.module.app["\q"].aws_bucket.b"#,
            r#"module.net[3].module.app["west"].aws_bucket.b[0]"#,
        ));
    }

    fn classify_checked_resource(
        module: &str,
        key: &str,
        config_addr: &str,
        object_addr: &str,
    ) -> TerraformCoverage {
        let document = json!({
            "version": 4,
            "serial": 1,
            "lineage": "L",
            "resources": [{
                "module": module,
                "mode": "managed",
                "type": "aws_item",
                "name": "b",
                "provider": "provider[\"registry.terraform.io/hashicorp/aws\"]",
                "instances": [{
                    "index_key": key,
                    "schema_version": 0,
                    "attributes": {"id": "item-id"}
                }]
            }],
            "check_results": [{
                "object_kind": "resource",
                "config_addr": config_addr,
                "status": "pass",
                "objects": [{"object_addr": object_addr, "status": "pass"}]
            }]
        })
        .to_string();
        classify_state_source(StateFileEvidence::Readable(document.as_bytes()))
    }

    #[test]
    fn writer_resource_checks_bound_decoded_utf8_not_escape_spelling() {
        let config = "module.m.aws_item.b";
        for (scalar, spelling, count) in [
            ("\0", r"\u0000", 256),
            ("\u{7f}", r"\u007f", 256),
            ("\u{a0}", r"\u00a0", 128),
            ("\u{e0001}", r"\U000e0001", 64),
            ("é", "é", 128),
        ] {
            let key = scalar.repeat(count);
            let rendered = spelling.repeat(count);
            let address = format!(r#"{config}["{rendered}"]"#);
            let valid = classify_checked_resource("module.m", &key, config, &address);
            assert!(
                matches!(valid, TerraformCoverage::Complete(captured)
                    if matches!(captured.lookup_resource(&address), TfResourceLookup::Managed(resource)
                        if resource.id.as_deref() == Some("item-id")
                            && matches!(&resource.instance_key, Some(TfInstanceKey::Key(actual)) if actual == &key))),
                "writer spelling {spelling:?} at the decoded limit"
            );

            let over = format!(r#"{config}["{rendered}x"]"#);
            assert_eq!(
                classify_checked_resource("module.m", &key, config, &over),
                TerraformCoverage::Failed(CoverageFailure::InvalidState(
                    TfStateError::MalformedState
                )),
                "writer spelling {spelling:?} one decoded byte over the limit"
            );
        }
    }

    #[test]
    fn writer_checks_bound_the_rendered_module_path_separately() {
        let escaped = r"\u007f".repeat(167);
        let module = format!(r#"module.a.module.m["{escaped}x"]"#);
        let config = "module.a.module.m.aws_item.b";
        let address = format!(r#"{module}.aws_item.b["item"]"#);
        let valid = classify_checked_resource(&module, "item", config, &address);
        assert!(matches!(valid, TerraformCoverage::Complete(captured)
            if matches!(captured.lookup_resource(&address), TfResourceLookup::Managed(resource)
                if resource.id.as_deref() == Some("item-id"))));

        let over = format!(r#"module.a.module.m["{escaped}xx"].aws_item.b"#);
        let over_object = format!(r#"{over}["item"]"#);
        for (current_config, current_address) in [
            (config, over_object.as_str()),
            (over.as_str(), address.as_str()),
        ] {
            assert_eq!(
                classify_checked_resource(&module, "item", current_config, current_address),
                TerraformCoverage::Failed(CoverageFailure::InvalidState(
                    TfStateError::MalformedState
                )),
            );
        }
    }

    #[test]
    fn validates_typed_check_subject_addresses() {
        let valid = object([
            ("object_kind", text("check")),
            ("config_addr", text("module.network.check.connectivity")),
            ("status", text("pass")),
            (
                "objects",
                Value::Array(vec![check_row("object_addr", "aws_instance.web[0]")]),
            ),
        ]);
        assert!(valid_check_results(&Value::Array(vec![valid])));

        let invalid = object([
            ("object_kind", text("check")),
            ("config_addr", text("check.connectivity")),
            ("status", text("pass")),
            (
                "objects",
                Value::Array(vec![check_row("object_addr", "not-an-address")]),
            ),
        ]);
        assert!(!valid_check_results(&Value::Array(vec![invalid])));
    }
}
