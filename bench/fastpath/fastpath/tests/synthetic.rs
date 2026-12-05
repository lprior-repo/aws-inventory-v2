//! Codegen features that no A1 operation uses, exercised on the synthetic
//! models in `testdata/`: nested pagination paths (JSON and awsQuery), scalar
//! lists, a single-row output, and query list inputs.

use fastpath::copy::{CopyBuf, row_prefix};
use fastpath::{RequestParts, synth_json, synth_query};

#[path = "common/pgcopy.rs"]
mod pgcopy;
use pgcopy::{read_copy, text};

#[test]
fn nested_json_page_decodes_items_and_token_under_an_object() {
    let body = br#"{"Page":{"Things":[{"Id":"a\"x","Count":-3,"Ratio":2.25,"When":1700000000.5,"Detail":{"Note":"n"}},{"Id":"b","Count":9007199254740993}],"NextToken":"n2"},"Ignored":[1,2]}"#;
    for simd in [false, true] {
        let mut out = CopyBuf::with_capacity(4096);
        let mut token = Vec::new();
        let page = synth_json::list_things::decode_page_with(
            body,
            &mut out,
            &mut token,
            &row_prefix(5, "us-west-2"),
            simd,
        )
        .expect("decode");
        assert_eq!(page.rows, 2, "simd={simd}");
        assert!(page.has_token);
        assert_eq!(token, b"n2");
        let rows = read_copy(&out.buf);
        assert_eq!(rows[0].len(), 2 + 5, "sweep_id, region, then five members");
        assert_eq!(text(&rows[0], 2), "a\"x", "escaped string member");
        assert_eq!(pgcopy::int8(&rows[0], 3), -3);
        assert!(rows[0][6].is_some(), "nested member is jsonb");
        assert_eq!(pgcopy::int8(&rows[1], 3), 9007199254740993);
        assert!(rows[1][6].is_none(), "missing nested member is NULL");
    }
}

#[test]
fn nested_json_page_without_items_or_token_is_empty() {
    for body in [
        &br#"{"Page":null}"#[..],
        br#"{"Page":{"Things":[]}}"#,
        b"{}",
    ] {
        let mut out = CopyBuf::with_capacity(256);
        let mut token = Vec::new();
        let page =
            synth_json::list_things::decode_page(body, &mut out, &mut token, &row_prefix(1, "r"))
                .expect("decode");
        assert_eq!((page.rows, page.has_token), (0, false));
        assert!(token.is_empty());
    }
}

#[test]
fn nested_query_page_decodes_items_and_token_under_result_element() {
    let body = b"<ListThingsQResponse><ListThingsQResult><Page>\
        <Things><member><Id>a&amp;b</Id><Count>4</Count></member><member><Id>c</Id></member></Things>\
        <NextMarker>m9</NextMarker></Page></ListThingsQResult></ListThingsQResponse>";
    let mut out = CopyBuf::with_capacity(4096);
    let mut token = Vec::new();
    let page = synth_query::list_things_q::decode_page(
        body,
        &mut out,
        &mut token,
        &row_prefix(2, "us-east-1"),
    )
    .expect("decode");
    assert_eq!(page.rows, 2);
    assert_eq!(token, b"m9");
    let rows = read_copy(&out.buf);
    assert_eq!(text(&rows[0], 2), "a&b");
    assert_eq!(pgcopy::int8(&rows[0], 3), 4);
    assert!(rows[1][3].is_none());
}

#[test]
fn query_decoder_rejects_wrong_response_root_but_accepts_valid_empty_response() {
    let mut out = CopyBuf::with_capacity(256);
    let mut token = Vec::new();
    let empty = synth_query::list_things_q::decode_page(
        b"<ListThingsQResponse/>",
        &mut out,
        &mut token,
        &row_prefix(1, "us-east-1"),
    )
    .expect("the modeled empty response is a valid page");
    assert_eq!((empty.rows, empty.has_token), (0, false));
    assert!(synth_query::list_things_q::decode_page(
        b"<OtherResponse/>",
        &mut out,
        &mut token,
        &row_prefix(1, "us-east-1"),
    )
    .is_err());
}

#[test]
fn scalar_list_writes_one_value_column_per_element() {
    let mut out = CopyBuf::with_capacity(256);
    let mut token = Vec::new();
    let page = synth_json::list_names::decode_page(
        br#"{"Names":["x","y","z"]}"#,
        &mut out,
        &mut token,
        &row_prefix(1, "r"),
    )
    .expect("decode");
    assert_eq!((page.rows, page.has_token), (3, false));
    let rows = read_copy(&out.buf);
    assert_eq!(text(&rows[2], 2), "z");
    let mut out = CopyBuf::with_capacity(256);
    let page = synth_query::list_names_q::decode_page(
        b"<ListNamesQResponse><ListNamesQResult><Names><member>p</member><member>q</member></Names></ListNamesQResult></ListNamesQResponse>",
        &mut out,
        &mut token,
        &row_prefix(1, "r"),
    )
    .expect("decode");
    assert_eq!(page.rows, 2);
    assert_eq!(text(&read_copy(&out.buf)[1], 2), "q");
}

#[test]
fn single_row_output_is_one_row_per_response() {
    let mut out = CopyBuf::with_capacity(256);
    let mut token = Vec::new();
    let page = synth_json::get_one::decode_page(
        br#"{"Count":3,"Label":"hi"}"#,
        &mut out,
        &mut token,
        &row_prefix(1, "r"),
    )
    .expect("decode");
    assert_eq!(page.rows, 1);
    let row = &read_copy(&out.buf)[0];
    assert_eq!(pgcopy::int8(row, 2), 3);
    assert_eq!(text(row, 3), "hi");

    let mut out = CopyBuf::with_capacity(256);
    let page = synth_query::get_one_q::decode_page(
        b"<GetOneQResponse><GetOneQResult><Count>3</Count><Label>hi</Label></GetOneQResult></GetOneQResponse>",
        &mut out,
        &mut token,
        &row_prefix(1, "r"),
    )
    .expect("decode");
    assert_eq!(page.rows, 1);
    assert_eq!(text(&read_copy(&out.buf)[0], 3), "hi");
}

#[test]
fn fixed_members_and_page_size_default_are_encoded_on_every_request() {
    let mut parts = RequestParts::default();
    synth_json::list_things::encode_request(Some(b"tok"), &mut parts);
    let body = String::from_utf8(parts.body.clone()).expect("utf-8");
    assert!(body.contains("\"Owners\":[\"self\"]"), "{body}");
    assert!(body.contains("\"Scope\":\"Local\""), "{body}");
    assert!(body.contains("\"MaxResults\":50"), "{body}");
    assert!(body.contains("\"NextToken\":\"tok\""), "{body}");
    assert_eq!(parts.target, Some("SynthJson.ListThings"));

    synth_query::list_things_q::encode_request(None, &mut parts);
    let form = String::from_utf8(parts.body.clone()).expect("utf-8");
    assert!(
        form.starts_with("Action=ListThingsQ&Version=2020-01-01"),
        "{form}"
    );
    assert!(form.contains("&Owners.member.1=self"), "{form}");
    assert!(form.contains("&MaxItems=100"), "{form}");
    assert!(!form.contains("Marker="), "{form}");
    assert_eq!(parts.target, None);
}

#[test]
fn map_members_become_json_objects_and_reject_a_key_without_value() {
    let mut token = Vec::new();
    let mut out = CopyBuf::with_capacity(256);
    let body = b"<GetOneQResponse><GetOneQResult><Count>1</Count><Label>x</Label><Tags><entry><key>a</key><value>1</value></entry><entry><key>b</key><value>2</value></entry></Tags></GetOneQResult></GetOneQResponse>";
    synth_query::get_one_q::decode_page(body, &mut out, &mut token, &row_prefix(1, "r"))
        .expect("decode");
    let jsonb = read_copy(&out.buf)[0][4].clone().expect("tags");
    assert_eq!(jsonb[0], 1, "jsonb version byte");
    let value: serde_json::Value = serde_json::from_slice(&jsonb[1..]).expect("JSON text");
    assert_eq!(value, serde_json::json!({"a": "1", "b": "2"}));

    for bad in [
        // key with no value before the entry closes
        "<Tags><entry><key>a</key></entry></Tags>",
        // value before its key
        "<Tags><entry><value>1</value><key>a</key></entry></Tags>",
        // two keys before a value
        "<Tags><entry><key>a</key><key>b</key><value>1</value></entry></Tags>",
    ] {
        let doc = format!(
            "<GetOneQResponse><GetOneQResult><Count>1</Count><Label>x</Label>{bad}</GetOneQResult></GetOneQResponse>"
        );
        let mut out = CopyBuf::with_capacity(256);
        assert!(
            synth_query::get_one_q::decode_page(
                doc.as_bytes(),
                &mut out,
                &mut token,
                &row_prefix(1, "r")
            )
            .is_err(),
            "accepted {bad}"
        );
    }
}

#[test]
fn empty_token_means_no_token_in_json_and_xml() {
    let mut token = Vec::new();
    let mut out = CopyBuf::with_capacity(256);
    let page = synth_json::list_things::decode_page(
        br#"{"Page":{"Things":[],"NextToken":""}}"#,
        &mut out,
        &mut token,
        &row_prefix(1, "r"),
    )
    .expect("decode");
    assert!(!page.has_token);
    assert!(token.is_empty());

    let page = synth_json::list_things::decode_page(
        br#"{"Page":{"Things":[],"NextToken":"abc"}}"#,
        &mut out,
        &mut token,
        &row_prefix(1, "r"),
    )
    .expect("decode");
    assert!(page.has_token);
    assert_eq!(token, b"abc");

    let page = synth_query::list_things_q::decode_page(
        b"<ListThingsQResponse><ListThingsQResult><Page><NextMarker></NextMarker></Page></ListThingsQResult></ListThingsQResponse>",
        &mut out,
        &mut token,
        &row_prefix(1, "r"),
    )
    .expect("decode");
    assert!(!page.has_token);
}

/// Decodes one `ListThingsQ` page whose only member is `<Id>` with the given text
/// and end tag, inside the usual envelope. Returns whether the decoder accepted it.
fn list_things_q_accepts(member: &str) -> bool {
    let body = format!(
        "<ListThingsQResponse><ListThingsQResult><Page><Things><member>{member}</member></Things></Page></ListThingsQResult></ListThingsQResponse>"
    );
    let mut out = CopyBuf::with_capacity(256);
    let mut token = Vec::new();
    synth_query::list_things_q::decode_page(
        body.as_bytes(),
        &mut out,
        &mut token,
        &row_prefix(1, "us-east-1"),
    )
    .is_ok()
}

#[test]
fn a_mismatched_close_on_a_structure_is_rejected() {
    let body = b"<ListThingsQResponse><ListThingsQResult><Page>\
        <Things><member><Id>a</Id></memb></Things></Page></ListThingsQResult></ListThingsQResponse>";
    let mut out = CopyBuf::with_capacity(256);
    let mut token = Vec::new();
    assert!(
        synth_query::list_things_q::decode_page(
            body,
            &mut out,
            &mut token,
            &row_prefix(1, "us-east-1"),
        )
        .is_err(),
        "member closed by </memb>"
    );
}

#[test]
fn scalar_closing_tags_get_a_structural_check() {
    assert!(
        list_things_q_accepts("<Id>a</Id>"),
        "matching close is accepted"
    );
    assert!(
        list_things_q_accepts("<Id>a</Ix>"),
        "same length, other name: structural check only, so accepted"
    );
    assert!(
        list_things_q_accepts("<Id>a</ID>"),
        "same length, other case: structural check only, so accepted"
    );
    assert!(
        !list_things_q_accepts("<Id>a</Id >"),
        "whitespace before > is not the structural form, so rejected"
    );
    assert!(!list_things_q_accepts("<Id>a</Idx>"), "longer close name");
    assert!(!list_things_q_accepts("<Id>a</I>"), "shorter close name");
    assert!(!list_things_q_accepts("<Id>a</Id/>"), "junk after the name");
    assert!(!list_things_q_accepts("<Id>a</>"), "empty close name");
    assert!(!list_things_q_accepts("<Id>a</Id"), "truncated close tag");
    assert!(!list_things_q_accepts("<Id>a</"), "close cut off after </");
    assert!(
        !list_things_q_accepts("<Id>a</Id></Id>"),
        "extra close tag for the member"
    );
}
