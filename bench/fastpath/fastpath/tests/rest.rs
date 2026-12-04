//! restJson1 GET and restXml: request encoding (labels, query, headers, signing) and
//! response decoding (payload roots, wrapped lists, nested pagination paths).

use fastpath::copy::{CopyBuf, row_prefix};
use fastpath::sigv4::canonical_uri;
use fastpath::sigv4::{Credentials, Signer};
use fastpath::{OpEntry, Query, RequestParts, Value, ops, push_label, write_parts};

#[allow(dead_code)] // this file reads text columns only
#[path = "common/pgcopy.rs"]
mod pgcopy;
use pgcopy::{read_copy, text};

fn find(table: &str) -> &'static OpEntry {
    ops::ALL
        .iter()
        .copied()
        .find(|e| e.meta.table == table)
        .unwrap_or_else(|| panic!("{table} is not in the registry"))
}

fn column(entry: &OpEntry, name: &str) -> usize {
    entry
        .columns
        .iter()
        .position(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("{}: no column {name}", entry.meta.table))
}

/// Sign `parts` for `table`'s operation with the AWS SigV4 test-suite credentials and date.
fn sign(table: &str, parts: &RequestParts, host: &str) -> String {
    let entry = find(table);
    let mut signer = Signer::new(
        Credentials {
            access_key_id: "AKIDEXAMPLE".to_owned(),
            secret_access_key: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_owned(),
            session_token: None,
        },
        "us-east-1",
        "service",
    );
    let mut out = Vec::new();
    write_parts(
        &mut out,
        &entry.meta,
        parts,
        host,
        b"20150830T123600Z",
        None,
        &mut signer,
    );
    String::from_utf8(out).expect("ASCII request")
}

fn signature(request: &str) -> &str {
    let at = request.find("Signature=").expect("Signature") + "Signature=".len();
    &request[at..at + 64]
}

#[test]
fn sigv4_matches_the_get_vanilla_test_vector() {
    // AWS SigV4 test suite, "get-vanilla": GET / with Host and X-Amz-Date only.
    let parts = RequestParts {
        method: "GET",
        path: b"/".to_vec(),
        ..RequestParts::default()
    };
    let request = sign("lambda_list_functions", &parts, "example.amazonaws.com");
    assert!(request.contains("Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request"));
    assert!(request.contains("SignedHeaders=host;x-amz-date"));
    assert_eq!(
        signature(&request),
        "5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31"
    );
}

#[test]
fn sigv4_matches_the_query_order_key_case_test_vector() {
    // "get-vanilla-query-order-key-case": the query arrives unsorted; the canonical
    // request (and so the signature) uses the sorted, encoded form.
    let mut query = Query::default();
    query.push("Param2", Value::Bytes(b"value2"));
    query.push("Param1", Value::Bytes(b"value1"));
    let mut path = b"/".to_vec();
    query.finish_into(&mut path);
    assert_eq!(path, b"/?Param1=value1&Param2=value2");
    let parts = RequestParts {
        method: "GET",
        path,
        ..RequestParts::default()
    };
    let request = sign("lambda_list_functions", &parts, "example.amazonaws.com");
    assert_eq!(
        signature(&request),
        "b97d918cfa904a5beff61c982a1b6f458b799221646efd99d3219ec94cdf2500"
    );
}

#[test]
fn s3_requests_sign_the_empty_payload_hash() {
    let parts = RequestParts {
        method: "GET",
        path: b"/?x-id=ListBuckets".to_vec(),
        ..RequestParts::default()
    };
    let request = sign("s3_list_buckets", &parts, "s3.us-east-1.amazonaws.com");
    assert!(request.contains(
        "x-amz-content-sha256: e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\r\n"
    ));
    assert!(request.contains("SignedHeaders=host;x-amz-content-sha256;x-amz-date"));
}

#[test]
fn query_pairs_are_sorted_and_rfc3986_encoded() {
    // `~` is unreserved and stays; `/`, `&` and `+` are encoded; the empty pair list adds nothing.
    let mut query = Query::default();
    query.push("b", Value::Bytes(b"x y"));
    query.push("a", Value::Bytes(b"~/&+"));
    query.push("a", Value::Bytes(b"~"));
    let mut path = b"/x".to_vec();
    query.finish_into(&mut path);
    assert_eq!(path, b"/x?a=~&a=~%2F%26%2B&b=x%20y");
    let mut none = b"/x".to_vec();
    Query::default().finish_into(&mut none);
    assert_eq!(none, b"/x");
}

#[test]
fn non_s3_canonical_uri_encodes_the_encoded_path_again() {
    // The request line carries `a%20b%2Fc` (label `a b/c`, greedy off). SigV4 signs it once
    // more for every service but S3, which signs the path as sent.
    let mut out = Vec::new();
    canonical_uri("synthrest", b"/x/a%20b%2Fc", &mut out);
    assert_eq!(out, b"/x/a%2520b%252Fc");
    out.clear();
    canonical_uri("s3", b"/x/a%20b%2Fc", &mut out);
    assert_eq!(out, b"/x/a%20b%2Fc");
}

#[test]
fn labels_are_percent_encoded_and_greedy_labels_keep_slashes() {
    let mut plain = Vec::new();
    push_label(&mut plain, b"a b/c", false);
    assert_eq!(plain, b"a%20b%2Fc");
    let mut greedy = Vec::new();
    push_label(&mut greedy, b"a b/c", true);
    assert_eq!(greedy, b"a%20b/c");
}

#[test]
fn get_encodes_labels_static_and_bound_query_and_headers() {
    // Operations with labels get no registry entry; the module carries META and encode_get.
    use fastpath::synth_rest::get_thing;
    assert_eq!(get_thing::META.method, "GET");
    let mut parts = RequestParts::default();
    let filter: [&[u8]; 2] = [b"x", b"y&z"];
    let input = get_thing::Input {
        name: b"a b",
        verbose: Some(true),
        filter: Some(&filter),
        tag: Some(b"t"),
    };
    get_thing::encode_get(&input, &mut parts);
    assert_eq!(parts.method, "GET");
    assert!(parts.body.is_empty());
    assert_eq!(parts.content_type, "");
    assert_eq!(
        String::from_utf8(parts.path.clone()).unwrap(),
        "/things/a%20b?filter=x&filter=y%26z&fixed=yes&verbose=true"
    );
    assert_eq!(parts.headers.len(), 1);
    assert_eq!(parts.headers.get(0), Some(("x-tag", &b"t"[..])));

    // An empty label still encodes to an empty segment; the static pair stays.
    let mut empty = RequestParts::default();
    get_thing::encode_get(&get_thing::Input::default(), &mut empty);
    assert_eq!(String::from_utf8(empty.path).unwrap(), "/things/?fixed=yes");
}

#[test]
fn restxml_root_is_the_output_and_wrapped_lists_are_items() {
    let entry = find("s3_list_buckets");
    let body = b"<?xml version=\"1.0\"?><ListAllMyBucketsResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Owner><ID>o</ID></Owner><Buckets><Bucket><Name>b1</Name><CreationDate>2020-01-01T00:00:00.000Z</CreationDate></Bucket><Bucket><Name>b2</Name><CreationDate>2021-06-01T12:00:00Z</CreationDate></Bucket></Buckets><ContinuationToken>tok-9</ContinuationToken></ListAllMyBucketsResult>";
    let mut out = CopyBuf::with_capacity(1024);
    let mut token = Vec::new();
    let page = (entry.decode_page)(body, &mut out, &mut token, &row_prefix(1, "us-east-1"))
        .expect("decode");
    assert_eq!(page.rows, 2);
    assert!(page.has_token);
    assert_eq!(token, b"tok-9");
    let rows = read_copy(&out.buf);
    assert_eq!(text(&rows[0], column(entry, "name")), "b1");
    assert_eq!(text(&rows[1], column(entry, "name")), "b2");
}

#[test]
fn restxml_payload_root_is_the_body_and_paths_start_below_it() {
    // CloudFront: the httpPayload member DistributionList is the root element, so the
    // pagination paths (`DistributionList.NextMarker`, `DistributionList.Items`) start inside it.
    let entry = find("cloudfront_list_distributions");
    let body = b"<DistributionList xmlns=\"http://cloudfront.amazonaws.com/doc/2020-05-31/\"><Marker>m1</Marker><NextMarker>n2</NextMarker><MaxItems>1</MaxItems><IsTruncated>true</IsTruncated><Quantity>2</Quantity><Items><DistributionSummary><Id>E1</Id></DistributionSummary><DistributionSummary><Id>E2</Id></DistributionSummary></Items></DistributionList>";
    let mut out = CopyBuf::with_capacity(1024);
    let mut token = Vec::new();
    let page = (entry.decode_page)(body, &mut out, &mut token, &row_prefix(1, "us-east-1"))
        .expect("decode");
    assert_eq!(page.rows, 2);
    assert_eq!(token, b"n2");
    let rows = read_copy(&out.buf);
    assert_eq!(text(&rows[1], column(entry, "id")), "E2");
}

#[test]
fn restxml_decoder_does_not_check_the_root_element_name() {
    let entry = find("route_53_list_hosted_zones");
    let body = b"<SomethingElse><HostedZones><HostedZone><Id>/hostedzone/Z1</Id><Name>example.com.</Name><CallerReference>c</CallerReference></HostedZone></HostedZones><Marker>m</Marker><IsTruncated>false</IsTruncated><MaxItems>100</MaxItems></SomethingElse>";
    let mut out = CopyBuf::with_capacity(1024);
    let mut token = Vec::new();
    let page = (entry.decode_page)(body, &mut out, &mut token, &row_prefix(1, "us-east-1"))
        .expect("decode");
    assert_eq!(page.rows, 1);
    assert!(!page.has_token, "no NextMarker, so no token");
    let rows = read_copy(&out.buf);
    assert_eq!(text(&rows[0], column(entry, "name")), "example.com.");
}
