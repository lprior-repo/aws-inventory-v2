//! PostgreSQL rejects NUL and invalid UTF-8 in text and jsonb. These tests decode hostile
//! but well-formed (or nearly so) responses through real registry operations and check the
//! PGCOPY bytes: JSON and XML, text and jsonb columns.

#[allow(dead_code)]
#[path = "common/pgcopy.rs"]
mod pgcopy;

use fastpath::copy::{CopyBuf, row_prefix};
use fastpath::{OpEntry, ops};
use pgcopy::{Row, read_copy};
use serde_json::{Value, json};

const FFFD: char = '\u{FFFD}';

fn entry(table: &str) -> &'static OpEntry {
    ops::ALL
        .iter()
        .copied()
        .find(|e| e.meta.table == table)
        .unwrap_or_else(|| panic!("{table} is not generated"))
}

fn column(entry: &OpEntry, name: &str) -> usize {
    entry
        .columns
        .iter()
        .position(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("{name} is not a column of {}", entry.meta.table))
}

/// Decodes one page with the given sweep prefix and returns the rows.
fn decode(entry: &OpEntry, body: &[u8]) -> Vec<Row> {
    let mut out = CopyBuf::with_capacity(4096);
    let mut token = Vec::new();
    let prefix = row_prefix(7, "us-east-1");
    (entry.decode_page)(body, &mut out, &mut token, &prefix)
        .unwrap_or_else(|e| panic!("decode failed: {e:?}"));
    read_copy(&out.buf)
}

fn text_of(row: &Row, idx: usize) -> String {
    let v = row[idx].as_deref().expect("non-null");
    String::from_utf8(v.to_vec()).expect("PostgreSQL text is valid UTF-8")
}

/// A jsonb value: version byte 1, then JSON text that must parse and hold no `\u0000`.
fn jsonb_of(row: &Row, idx: usize) -> Value {
    let v = row[idx].as_deref().expect("non-null jsonb");
    assert_eq!(v[0], 1, "jsonb version byte");
    let text = &v[1..];
    assert!(
        !has_nul_escape(text),
        "jsonb must not hold a \\u0000 escape: {}",
        String::from_utf8_lossy(text)
    );
    serde_json::from_slice(text)
        .unwrap_or_else(|e| panic!("jsonb is not JSON ({e}): {}", String::from_utf8_lossy(text)))
}

/// True for a `\u0000` escape. An escaped backslash followed by `u0000` is not one.
fn has_nul_escape(t: &[u8]) -> bool {
    let mut i = 0;
    while i < t.len() {
        if t[i] == b'\\' {
            if t.get(i + 1) == Some(&b'u') && t.get(i + 2..i + 6) == Some(b"0000") {
                return true;
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    false
}

/// The start of a `SecretList` document; the caller writes the elements and closes it.
fn secrets_prefix() -> Vec<u8> {
    b"{\"SecretList\":[".to_vec()
}

fn json_secrets(list: &str) -> Vec<u8> {
    format!("{{\"SecretList\":[{list}]}}").into_bytes()
}

#[test]
fn json_text_drops_nul_lone_surrogates_and_invalid_utf8() {
    let e = entry("secrets_manager_list_secrets");
    // A raw invalid byte inside a string, then the rest of the element and the document.
    let mut body = secrets_prefix();
    body.extend_from_slice(br#"{"Name":"a\u0000b\ud800c\udc00d\ud83d\ude00e","Description":"bad "#);
    body.extend_from_slice(
        b"\xff byte\", \"Tags\":[{\"Key\":\"k\\u0000\",\"Value\":\"v\\ud800\"}]}]}",
    );
    let rows = decode(e, &body);
    assert_eq!(rows.len(), 1);
    let name = column(e, "name");
    let description = column(e, "description");
    assert_eq!(
        text_of(&rows[0], name),
        format!("a{FFFD}b{FFFD}c{FFFD}d😀e")
    );
    assert_eq!(text_of(&rows[0], description), format!("bad {FFFD} byte"));
}

#[test]
fn json_text_with_a_raw_nul_byte_is_replaced() {
    let e = entry("secrets_manager_list_secrets");
    let mut body = secrets_prefix();
    body.extend_from_slice(br#"{"Name":"x"#);
    body.push(0);
    body.extend_from_slice(br#"y"}]}"#);
    let rows = decode(e, &body);
    assert_eq!(text_of(&rows[0], column(e, "name")), format!("x{FFFD}y"));
}

#[test]
fn json_jsonb_is_valid_json_with_no_nul_escape_and_no_lone_surrogate() {
    let e = entry("secrets_manager_list_secrets");
    let body = json_secrets(
        r#"{"Name":"n","Tags":[{"Key":"k\u0000A","Value":"\ud800\\u0000\"q\"😀"},{"Key":"raw"}]}"#,
    );
    let rows = decode(e, &body);
    let tags = jsonb_of(&rows[0], column(e, "tags"));
    assert_eq!(
        tags,
        json!([
            {"Key": format!("k{FFFD}A"), "Value": format!("{FFFD}\\u0000\"q\"😀")},
            {"Key": "raw"}
        ])
    );
}

#[test]
fn json_jsonb_replaces_invalid_utf8_bytes_too() {
    let e = entry("secrets_manager_list_secrets");
    let mut body = secrets_prefix();
    body.extend_from_slice(br#"{"Name":"n","Tags":[{"Key":"k"#);
    body.extend_from_slice(b"\xc3\x28\xff\"}]}]}");
    let rows = decode(e, &body);
    let tags = jsonb_of(&rows[0], column(e, "tags"));
    // c3 28 is an invalid pair (the 28 is kept), ff is invalid alone.
    assert_eq!(tags[0]["Key"], json!(format!("k{FFFD}({FFFD}")));
}

#[test]
fn clean_json_text_is_copied_unchanged() {
    let e = entry("secrets_manager_list_secrets");
    let body = json_secrets(r#"{"Name":"plain \"quoted\" \\ tab\t café 😀"}"#);
    let rows = decode(e, &body);
    assert_eq!(
        text_of(&rows[0], column(e, "name")),
        "plain \"quoted\" \\ tab\t café 😀"
    );
}

/// `<DescribeVpcsResponse>` with one VPC: `vpc_id`, `cidr_block` and one tag, each with the
/// given raw element contents.
fn vpc_response(vpc_id: &[u8], cidr: &[u8], key: &[u8], value: &[u8]) -> Vec<u8> {
    let mut body = b"<DescribeVpcsResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>r</requestId><vpcSet><item><vpcId>".to_vec();
    body.extend_from_slice(vpc_id);
    body.extend_from_slice(b"</vpcId><cidrBlock>");
    body.extend_from_slice(cidr);
    body.extend_from_slice(b"</cidrBlock><tagSet><item><key>");
    body.extend_from_slice(key);
    body.extend_from_slice(b"</key><value>");
    body.extend_from_slice(value);
    body.extend_from_slice(b"</value></item></tagSet></item></vpcSet></DescribeVpcsResponse>");
    body
}

#[test]
fn xml_character_references_that_name_no_character_become_replacements() {
    let e = entry("ec2_describe_vpcs");
    let body = vpc_response(
        b"vpc-1&#0;&#xD800;a&#x110000;&#x1;b&amp;&#x41;&#65;",
        b"10.0.0.0/16",
        b"k&#0;",
        b"v&#x1F600;",
    );
    let rows = decode(e, &body);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        text_of(&rows[0], column(e, "vpc_id")),
        format!("vpc-1{FFFD}{FFFD}a{FFFD}{FFFD}b&AA")
    );
    let tags = jsonb_of(&rows[0], column(e, "tags"));
    assert_eq!(tags, json!([{"Key": format!("k{FFFD}"), "Value": "v😀"}]));
}

#[test]
fn xml_raw_invalid_bytes_and_nul_are_replaced_in_text_and_jsonb() {
    let e = entry("ec2_describe_vpcs");
    let body = vpc_response(b"vpc-\xff\xc3\x28", b"10.\x00", b"\xe2\x82", b"ok");
    let rows = decode(e, &body);
    assert_eq!(
        text_of(&rows[0], column(e, "vpc_id")),
        format!("vpc-{FFFD}{FFFD}(")
    );
    assert_eq!(
        text_of(&rows[0], column(e, "cidr_block")),
        format!("10.{FFFD}")
    );
    let tags = jsonb_of(&rows[0], column(e, "tags"));
    assert_eq!(tags, json!([{"Key": FFFD.to_string(), "Value": "ok"}]));
}

#[test]
fn xml_clean_text_is_unchanged_and_jsonb_keeps_its_content() {
    let e = entry("ec2_describe_vpcs");
    let body = vpc_response(
        b"vpc-abc",
        b"10.0.0.0/16",
        b"Name &amp; co",
        "naïve".as_bytes(),
    );
    let rows = decode(e, &body);
    assert_eq!(text_of(&rows[0], column(e, "vpc_id")), "vpc-abc");
    let tags = jsonb_of(&rows[0], column(e, "tags"));
    assert_eq!(tags, json!([{"Key": "Name & co", "Value": "naïve"}]));
}

#[test]
fn a_bad_row_does_not_stop_the_good_rows_around_it() {
    let e = entry("secrets_manager_list_secrets");
    let body = json_secrets(r#"{"Name":"one"},{"Name":"bad\u0000two"},{"Name":"three\udc00"}"#);
    let rows = decode(e, &body);
    let names: Vec<String> = rows.iter().map(|r| text_of(r, column(e, "name"))).collect();
    assert_eq!(
        names,
        vec![
            "one".to_owned(),
            format!("bad{FFFD}two"),
            format!("three{FFFD}")
        ]
    );
}

#[test]
fn a_bad_byte_is_caught_at_every_position_around_the_block_boundaries() {
    // Lengths straddle the 32-byte blocks of the copy and its 256-byte fast-path limit.
    let e = entry("secrets_manager_list_secrets");
    let lengths = [
        1usize, 7, 8, 9, 31, 32, 33, 40, 63, 64, 65, 255, 256, 257, 300,
    ];
    for len in lengths {
        for at in 0..len {
            for bad in [0u8, 0xff] {
                let mut raw = vec![b'a'; len];
                raw[at] = bad;
                let mut body = secrets_prefix();
                body.extend_from_slice(br#"{"Name":""#);
                body.extend_from_slice(&raw);
                body.extend_from_slice(br#""}]}"#);
                let rows = decode(e, &body);
                let expected = String::from_utf8(raw.clone())
                    .unwrap_or_else(|_| "a".repeat(len))
                    .replace('\0', "\u{FFFD}");
                let expected = if bad == 0xff {
                    let mut s = String::new();
                    for (i, c) in raw.iter().enumerate() {
                        if i == at {
                            s.push(FFFD);
                        } else {
                            s.push(*c as char);
                        }
                    }
                    s
                } else {
                    expected
                };
                assert_eq!(
                    text_of(&rows[0], column(e, "name")),
                    expected,
                    "len {len} at {at} byte {bad:#x}"
                );
            }
        }
    }
}

#[test]
fn xml_bad_byte_is_caught_at_every_position_around_the_scan_windows() {
    // The XML text scanner looks at 32-byte windows before the `<` that ends the text.
    let e = entry("ec2_describe_vpcs");
    for len in [1usize, 7, 31, 32, 33, 40, 63, 64, 65, 70] {
        for at in 0..len {
            for bad in [0u8, 0xff] {
                let mut raw = vec![b'a'; len];
                raw[at] = bad;
                let body = vpc_response(&raw, b"10.0.0.0/16", b"k", b"v");
                let rows = decode(e, &body);
                let expected: String = raw
                    .iter()
                    .enumerate()
                    .map(|(i, &c)| if i == at { FFFD } else { c as char })
                    .collect();
                assert_eq!(
                    text_of(&rows[0], column(e, "vpc_id")),
                    expected,
                    "len {len} at {at} byte {bad:#x}"
                );
            }
        }
    }
}

#[test]
fn jsonb_container_bad_byte_is_caught_at_every_position_around_the_skip_blocks() {
    // The Tags array is captured as one container: its bytes are scanned in 64-byte blocks.
    let e = entry("secrets_manager_list_secrets");
    for len in [1usize, 7, 8, 40, 63, 64, 65, 100, 127, 128, 129, 200] {
        for at in 0..len {
            for bad in [0u8, 0xff] {
                let mut value = vec![b'a'; len];
                value[at] = bad;
                let mut body = secrets_prefix();
                body.extend_from_slice(br#"{"Name":"n","Tags":[{"Key":"k","Value":""#);
                body.extend_from_slice(&value);
                body.extend_from_slice(br#""}]}]}"#);
                let rows = decode(e, &body);
                let expected: String = value
                    .iter()
                    .enumerate()
                    .map(|(i, &c)| if i == at { FFFD } else { c as char })
                    .collect();
                let tags = jsonb_of(&rows[0], column(e, "tags"));
                assert_eq!(
                    tags,
                    json!([{"Key": "k", "Value": expected}]),
                    "len {len} at {at} byte {bad:#x}"
                );
            }
        }
    }
}

#[test]
fn jsonb_container_control_byte_is_escaped_at_every_position_around_the_skip_blocks() {
    // A raw control byte inside a nested string must become a \u00XX escape (jsonb rejects
    // it); the same byte as whitespace between tokens is legal and must stay as it is.
    let e = entry("secrets_manager_list_secrets");
    for len in [1usize, 7, 40, 63, 64, 65, 129] {
        for at in 0..len {
            for bad in [0x01u8, 0x0a, 0x1f] {
                let mut value = vec![b'a'; len];
                value[at] = bad;
                let mut body = secrets_prefix();
                body.extend_from_slice(br#"{"Name":"n","Tags":[{"Key":"k","Value":""#);
                body.extend_from_slice(&value);
                body.extend_from_slice(br#""}]}]}"#);
                let rows = decode(e, &body);
                let expected: String = value.iter().map(|&c| c as char).collect();
                let tags = jsonb_of(&rows[0], column(e, "tags"));
                assert_eq!(
                    tags,
                    json!([{"Key": "k", "Value": expected}]),
                    "len {len} at {at} byte {bad:#x}"
                );
            }
        }
    }
}

#[test]
fn whitespace_between_container_tokens_is_kept_and_text_keeps_control_bytes() {
    let e = entry("secrets_manager_list_secrets");
    // Newlines and tabs between tokens of a nested container (not inside strings).
    let body =
        json_secrets("{\"Name\":\"a\u{1}b\",\n\"Tags\":[\n\t{\"Key\":\"k\",\n\"Value\":\"v\"}\n]}");
    let rows = decode(e, &body);
    // Text columns keep raw control bytes, which PostgreSQL accepts.
    assert_eq!(text_of(&rows[0], column(e, "name")), "a\u{1}b");
    assert_eq!(
        jsonb_of(&rows[0], column(e, "tags")),
        json!([{"Key": "k", "Value": "v"}])
    );
}

/// Deterministic xorshift, so the random strings are the same on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// One random character as (JSON form, the character). Escapes, raw and \u00XX forms of
/// controls, raw and escaped NUL, and multi-byte UTF-8 are all mixed.
fn random_char(rng: &mut Rng) -> (String, char) {
    match rng.below(10) {
        0 => ("\\\"".to_string(), '"'),
        1 => ("\\\\".to_string(), '\\'),
        2 => ("\\u0000".to_string(), '\u{0}'),
        3 => ("\u{0}".to_string(), '\u{0}'),
        4 => {
            let c = char::from(1 + rng.below(0x1f) as u8);
            if rng.below(2) == 0 {
                (c.to_string(), c)
            } else {
                (format!("\\u{:04x}", c as u32), c)
            }
        }
        5 => ("é".to_string(), 'é'),
        6 => ("€".to_string(), '€'),
        7 => ("\u{7f}".to_string(), '\u{7f}'),
        _ => {
            let c = char::from(b'a' + rng.below(26) as u8);
            (c.to_string(), c)
        }
    }
}

/// A JSON string body (no quotes) and the text it must decode to, with NUL replaced.
fn random_string(rng: &mut Rng, len: usize) -> (String, String) {
    let (mut json, mut text) = (String::new(), String::new());
    for _ in 0..len {
        let (j, c) = random_char(rng);
        json.push_str(&j);
        text.push(if c == '\u{0}' { FFFD } else { c });
    }
    (json, text)
}

#[test]
fn random_strings_with_escapes_and_bad_bytes_decode_at_every_length() {
    // Lengths straddle the 8-byte words, the 32-byte windows and the 64-byte blocks, and the
    // string position moves the escapes and bad bytes across those boundaries.
    let e = entry("secrets_manager_list_secrets");
    let (name, tags) = (column(e, "name"), column(e, "tags"));
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for len in (0..=140).chain([255, 256, 257]) {
        for _ in 0..6 {
            let pad = rng.below(12) as usize;
            let (name_json, name_text) = random_string(&mut rng, len + pad);
            let (value_json, value_text) = random_string(&mut rng, len);
            let body = json_secrets(&format!(
                "{{\"Name\":\"{name_json}\",\"Tags\":[{{\"Key\":\"k\",\"Value\":\"{value_json}\"}}]}}"
            ));
            let rows = decode(e, &body);
            assert_eq!(rows.len(), 1, "len {len}");
            assert_eq!(text_of(&rows[0], name), name_text, "text, len {len}");
            assert_eq!(
                jsonb_of(&rows[0], tags),
                json!([{"Key": "k", "Value": value_text}]),
                "jsonb, len {len}"
            );
        }
    }
}
