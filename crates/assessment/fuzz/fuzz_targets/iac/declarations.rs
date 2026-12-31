use inventory_assessment::iac::pulumi_export::{PulumiError, PulumiExport, parse_pulumi_export};
use serde_json::Value;
use std::{collections::BTreeSet, io};

const VALID_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::pulumi:providers:aws::default","type":"pulumi:providers:aws","custom":true,"id":"provider-id"},{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket","type":"aws:s3/bucket:Bucket","custom":true,"id":"bucket-id","provider":"urn:pulumi:dev::proj::pulumi:providers:aws::default::provider-id","inputs":{"name":"bucket"}},{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::without-id","type":"aws:s3/bucket:Bucket","custom":true}]}}"#;
const EMPTY_EXPORT: &[u8] = br#"{"version":3,"deployment":{"resources":[]}}"#;
const METADATA_OVERFLOW: &[u8] =
    br#"{"version":3,"deployment":{"resources":[],"metadata":{"n":1e400}}}"#;

fn after_json_digits(input: &[u8]) -> Option<&[u8]> {
    let digits = input
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    input.get(digits..).filter(|_| digits != 0)
}

fn after_json_number(input: &[u8]) -> Option<&[u8]> {
    let unsigned = input.strip_prefix(b"-").unwrap_or(input);
    let mut tail = match unsigned {
        [b'0', tail @ ..] => tail,
        [b'1'..=b'9', ..] => after_json_digits(unsigned)?,
        _ => return None,
    };
    if let [b'.', fraction @ ..] = tail {
        tail = after_json_digits(fraction)?;
    }
    if let [b'e' | b'E', exponent @ ..] = tail {
        let digits = match exponent {
            [b'+' | b'-', digits @ ..] => digits,
            _ => exponent,
        };
        tail = after_json_digits(digits)?;
    }
    matches!(
        tail.first(),
        None | Some(b' ' | b'\t' | b'\r' | b'\n' | b',' | b']' | b'}')
    )
    .then_some(tail)
}

#[derive(Clone, Copy)]
enum JsonStringState {
    Outside,
    Inside,
    Escaped,
}

struct JsonNumberSyntax<'a> {
    input: &'a [u8],
    string: JsonStringState,
}

impl io::Read for JsonNumberSyntax<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        use JsonStringState::{Escaped, Inside, Outside};

        let (Some(slot), Some((&byte, rest))) = (buf.first_mut(), self.input.split_first()) else {
            return Ok(0);
        };
        let (byte, rest, string) = match (self.string, byte) {
            (Outside, b'"') | (Escaped, _) => (byte, rest, Inside),
            (Inside, b'"') => (byte, rest, Outside),
            (Inside, b'\\') => (byte, rest, Escaped),
            (Outside, b'-' | b'0'..=b'9') => {
                let tail = after_json_number(self.input).ok_or(io::ErrorKind::InvalidData)?;
                let digit = if tail.len() == rest.len() { byte } else { b'0' };
                (digit, tail, Outside)
            }
            (state, _) => (byte, rest, state),
        };
        *slot = byte;
        self.input = rest;
        self.string = string;
        Ok(1)
    }
}

fn json_with_bounded_numbers(data: &[u8]) -> serde_json::Result<Value> {
    serde_json::from_reader(JsonNumberSyntax {
        input: data,
        string: JsonStringState::Outside,
    })
}

pub(super) fn assert_pulumi_export(data: &[u8], root: Option<&Value>, export: &PulumiExport) {
    let syntax_root;
    let root = match root {
        Some(root) => root,
        None => {
            syntax_root = json_with_bounded_numbers(data)
                .expect("Pulumi accepted malformed JSON with an unsupported numeric range");
            &syntax_root
        }
    };
    assert!(parse_pulumi_export(&with_trailing_fragment(data)).is_err());
    assert!(matches!(
        root.get("version").and_then(Value::as_u64),
        Some(3 | 4)
    ));
    let live = root
        .pointer("/deployment/resources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|row| row.get("delete").and_then(Value::as_bool) != Some(true));
    let mut urns = BTreeSet::new();
    let mut projected = export.resources().iter();
    for row in live {
        let resource = projected.next().expect("Pulumi omitted a live resource");
        let urn = resource.urn().as_str();
        assert_eq!(row.get("urn").and_then(Value::as_str), Some(urn));
        assert_eq!(
            row.get("type").and_then(Value::as_str),
            Some(resource.resource_type())
        );
        assert_eq!(row.get("id").and_then(Value::as_str), resource.id());
        assert_eq!(
            row.get("provider").and_then(Value::as_str),
            resource.provider().map(|provider| provider.as_str())
        );
        assert!(urns.insert(urn));
        assert_eq!(export.by_urn(urn), Some(resource));
        let mut parts = urn
            .strip_prefix("urn:pulumi:")
            .expect("invalid Pulumi URN")
            .splitn(3, "::");
        let stack = parts.next();
        let project = parts.next();
        let (Some(stack), Some(project)) = (stack, project) else {
            panic!("accepted Pulumi resource has no stack identity in its URN");
        };
        let identity = export
            .stack()
            .expect("live Pulumi resource has no stack identity");
        assert_eq!(identity.as_str().split_once("::"), Some((stack, project)));
    }
    assert!(projected.next().is_none());
}

fn with_trailing_fragment(data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(data.len().saturating_add(5));
    bytes.extend_from_slice(data);
    bytes.extend_from_slice(b" null");
    bytes
}

pub(super) fn exercise(data: &[u8]) {
    if let Ok(export) = parse_pulumi_export(data) {
        let root = serde_json::from_slice::<Value>(data);
        assert_pulumi_export(data, root.as_ref().ok(), &export);
        let repeated = parse_pulumi_export(data);
        assert_eq!(repeated.as_ref(), Ok(&export));
    }
}

pub(super) fn seed() {
    let accepted = parse_pulumi_export(VALID_EXPORT).expect("valid Pulumi export was rejected");
    let root = serde_json::from_slice::<Value>(VALID_EXPORT).expect("valid fixture JSON");
    assert_pulumi_export(VALID_EXPORT, Some(&root), &accepted);
    assert_eq!(
        accepted.stack().map(|stack| stack.as_str()),
        Some("dev::proj")
    );
    assert_eq!(accepted.resources().len(), 3);
    let provider = accepted
        .by_urn("urn:pulumi:dev::proj::pulumi:providers:aws::default")
        .expect("provider resource was not published");
    assert_eq!(provider.resource_type(), "pulumi:providers:aws");
    assert_eq!(provider.id(), Some("provider-id"));
    assert!(provider.provider().is_none());
    let bucket_urn = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::bucket";
    let bucket = accepted
        .by_urn(bucket_urn)
        .expect("bucket declaration was not published");
    assert_eq!(bucket.resource_type(), "aws:s3/bucket:Bucket");
    assert_eq!(bucket.id(), Some("bucket-id"));
    assert_eq!(
        bucket.provider().map(|provider| provider.as_str()),
        Some("urn:pulumi:dev::proj::pulumi:providers:aws::default::provider-id")
    );
    let without_id = accepted
        .by_urn("urn:pulumi:dev::proj::aws:s3/bucket:Bucket::without-id")
        .expect("resource without an exported ID was not published");
    assert_eq!(without_id.id(), None);
    assert!(without_id.provider().is_none());
    assert!(
        accepted
            .declarations()
            .map(|resource| resource.urn().key())
            .eq([
                "urn:pulumi:dev::proj::pulumi:providers:aws::default",
                bucket_urn,
                "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::without-id"
            ])
    );

    let empty = parse_pulumi_export(EMPTY_EXPORT).expect("empty Pulumi export was rejected");
    assert!(empty.resources().is_empty());
    assert!(empty.stack().is_none());
    assert!(empty.declarations().next().is_none());

    let overflow = parse_pulumi_export(METADATA_OVERFLOW)
        .expect("valid out-of-range Pulumi metadata was rejected");
    assert_pulumi_export(METADATA_OVERFLOW, None, &overflow);
    assert!(overflow.resources().is_empty());
    assert!(overflow.stack().is_none());

    let malformed = with_trailing_fragment(VALID_EXPORT);
    assert_eq!(
        parse_pulumi_export(&malformed),
        Err(PulumiError::MalformedExport)
    );
    let recovered = parse_pulumi_export(VALID_EXPORT)
        .expect("valid Pulumi export was not recoverable after a malformed export");
    assert_eq!(recovered, accepted);
    assert_eq!(
        recovered.by_urn(bucket_urn).map(|resource| resource.id()),
        Some(Some("bucket-id"))
    );

    for malformed in [
        br#"{"version":3,"deployment":{"resources":[],"metadata":{"n":1e400,}}}"#.as_slice(),
        br#"{"version":3,"deployment":{"resources":[],"metadata":{"n":01e400}}}"#.as_slice(),
        br#"{"version":3,"deployment":{"resources":[],"metadata":{"n":1e+}}}"#.as_slice(),
        br#"{"version":3,"deployment":{"resources":[],"metadata":{"n":1e400,"s":"\x"}}}"#
            .as_slice(),
    ] {
        assert!(json_with_bounded_numbers(malformed).is_err());
        assert!(parse_pulumi_export(malformed).is_err());
    }
}
