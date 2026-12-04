//! Every operation in `fastpath::ops::ALL` must encode a request and decode a
//! minimal empty response without panicking. Four representative operations
//! (one per protocol) also decode a hand-written two-item body, checked
//! through a small PGCOPY reader.

use fastpath::copy::{CopyBuf, row_prefix};
use fastpath::{OpEntry, RequestParts, ops};

#[path = "common/pgcopy.rs"]
mod pgcopy;
use pgcopy::{read_copy, text};

fn column(entry: &OpEntry, name: &str) -> usize {
    entry
        .columns
        .iter()
        .position(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("{}: no column {name}", entry.meta.operation))
}

/// Smallest response each protocol accepts for an empty list.
fn empty_body(entry: &OpEntry) -> String {
    let op = entry.meta.operation;
    match entry.meta.protocol {
        "awsQuery" => format!("<{op}Response><{op}Result></{op}Result></{op}Response>"),
        "ec2Query" => format!("<{op}Response></{op}Response>"),
        _ => "{}".to_owned(),
    }
}

#[test]
fn every_operation_encodes_and_decodes_an_empty_page() {
    assert!(!ops::ALL.is_empty());
    let prefix = row_prefix(1, "us-east-1");
    for entry in ops::ALL {
        let meta = entry.meta;
        assert_eq!(entry.columns[0], ("sweep_id", "int8"), "{}", meta.operation);
        assert_eq!(entry.columns[1], ("region", "text"), "{}", meta.operation);
        assert!(
            meta.table.starts_with(char::is_alphabetic),
            "{}",
            meta.table
        );
        assert!((entry.create_table)("t").starts_with("CREATE TABLE t ("));

        let mut first = RequestParts::default();
        (entry.encode_request)(None, &mut first);
        assert_eq!(first.method, "POST", "{}", meta.operation);
        assert_eq!(first.content_type, meta.content_type);
        assert!(!first.body.is_empty(), "{}", meta.operation);

        let mut next = RequestParts::default();
        (entry.encode_request)(Some(b"cursor-7"), &mut next);
        if meta.paginated {
            assert!(
                next.body.windows(8).any(|w| w == b"cursor-7"),
                "{}: token is sent on the next page",
                meta.operation
            );
        }

        let mut out = CopyBuf::with_capacity(256);
        let mut token = Vec::new();
        let page = (entry.decode_page)(empty_body(entry).as_bytes(), &mut out, &mut token, &prefix)
            .unwrap_or_else(|e| panic!("{}: empty page: {e}", meta.operation));
        // GetCallerIdentity has no list: its single row is the result itself.
        let rows = if meta.operation == "GetCallerIdentity" {
            1
        } else {
            0
        };
        assert_eq!(page.rows, rows, "{}: rows on an empty page", meta.operation);
        assert!(!page.has_token && token.is_empty(), "{}", meta.operation);

        let mut out = CopyBuf::with_capacity(256);
        let garbage = (entry.decode_page)(b"<not> \"a page\"", &mut out, &mut token, &prefix);
        assert!(
            garbage.is_err(),
            "{}: garbage input is an error",
            meta.operation
        );
    }
}

#[test]
fn restjson1_list_decodes_two_items_and_escaped_token() {
    let entry = ops::ALL
        .iter()
        .find(|e| e.meta.operation == "ListResources")
        .expect("ListResources");
    let body = br#"{"Resources":[{"Arn":"arn:one","Region":"us-east-1","Service":"s3"},{"Arn":"arn:two \"q\"","Properties":[{"Name":"x"}]}],"NextToken":"tokA"}"#;
    let mut out = CopyBuf::with_capacity(4096);
    let mut token = Vec::new();
    let prefix = row_prefix(42, "eu-west-1");
    let page = (entry.decode_page)(body, &mut out, &mut token, &prefix).expect("decode");
    assert_eq!(page.rows, 2);
    assert!(page.has_token);
    assert_eq!(token, b"tokA");
    let rows = read_copy(&out.buf);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].len(), entry.columns.len());
    assert_eq!(pgcopy::int8(&rows[0], 0).to_string(), "42");
    assert_eq!(text(&rows[0], column(entry, "region")), "eu-west-1");
    assert_eq!(text(&rows[0], column(entry, "arn")), "arn:one");
    assert_eq!(text(&rows[1], column(entry, "arn")), "arn:two \"q\"");
    assert!(rows[1][column(entry, "service")].is_none());
}

#[test]
fn awsquery_list_decodes_two_roles_and_marker() {
    let entry = ops::ALL
        .iter()
        .find(|e| e.meta.operation == "ListRoles")
        .expect("ListRoles");
    let body = b"<ListRolesResponse><ListRolesResult><IsTruncated>true</IsTruncated><Marker>m2</Marker><Roles>\
        <member><RoleName>r1</RoleName><Arn>arn:r1</Arn></member>\
        <member><RoleName>r2 &amp; co</RoleName></member>\
        </Roles></ListRolesResult><ResponseMetadata><RequestId>x</RequestId></ResponseMetadata></ListRolesResponse>";
    let mut out = CopyBuf::with_capacity(4096);
    let mut token = Vec::new();
    let page = (entry.decode_page)(body, &mut out, &mut token, &row_prefix(3, "us-east-1"))
        .expect("decode");
    assert_eq!(page.rows, 2);
    assert!(page.has_token);
    assert_eq!(token, b"m2");
    let rows = read_copy(&out.buf);
    assert_eq!(text(&rows[0], column(entry, "role_name")), "r1");
    assert_eq!(text(&rows[0], column(entry, "arn")), "arn:r1");
    assert_eq!(text(&rows[1], column(entry, "role_name")), "r2 & co");
}

#[test]
fn ec2query_list_decodes_two_vpcs_and_next_token() {
    let entry = ops::ALL
        .iter()
        .find(|e| e.meta.operation == "DescribeVpcs")
        .expect("DescribeVpcs");
    let body = b"<DescribeVpcsResponse><requestId>r</requestId><vpcSet>\
        <item><vpcId>vpc-1</vpcId><cidrBlock>10.0.0.0/16</cidrBlock></item>\
        <item><vpcId>vpc-2</vpcId></item>\
        </vpcSet><nextToken>t2</nextToken></DescribeVpcsResponse>";
    let mut out = CopyBuf::with_capacity(4096);
    let mut token = Vec::new();
    let page = (entry.decode_page)(body, &mut out, &mut token, &row_prefix(3, "us-east-1"))
        .expect("decode");
    assert_eq!(page.rows, 2);
    assert_eq!(token, b"t2");
    let rows = read_copy(&out.buf);
    assert_eq!(text(&rows[0], column(entry, "vpc_id")), "vpc-1");
    assert_eq!(text(&rows[0], column(entry, "cidr_block")), "10.0.0.0/16");
    assert_eq!(text(&rows[1], column(entry, "vpc_id")), "vpc-2");
    assert!(rows[1][column(entry, "cidr_block")].is_none());
}

#[test]
fn awsjson_scalar_list_decodes_two_values_into_value_column() {
    let entry = ops::ALL
        .iter()
        .find(|e| e.meta.operation == "ListTables")
        .expect("ListTables");
    let body = br#"{"TableNames":["orders","users"],"LastEvaluatedTableName":"users"}"#;
    let mut out = CopyBuf::with_capacity(4096);
    let mut token = Vec::new();
    let page = (entry.decode_page)(body, &mut out, &mut token, &row_prefix(9, "us-east-1"))
        .expect("decode");
    assert_eq!(page.rows, 2);
    assert_eq!(token, b"users");
    let rows = read_copy(&out.buf);
    assert_eq!(rows[0].len(), 3);
    assert_eq!(text(&rows[0], 2), "orders");
    assert_eq!(text(&rows[1], 2), "users");
}
