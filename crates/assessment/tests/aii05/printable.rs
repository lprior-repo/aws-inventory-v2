use inventory_assessment::iac::terraform_state::{
    TfCapturedState, TfInstanceKey, TfMode, TfResourceLookup,
};
use serde_json::json;

#[test]
fn terraform_v4_index_keys_have_exact_printable_addresses_and_lookup() {
    let cases = [
        (
            "zero-width space",
            "\u{200b}west",
            r#"aws_item.by_key["\u200bwest"]"#,
        ),
        (
            "zero-width joiner",
            "west\u{200d}",
            r#"aws_item.by_key["west\u200d"]"#,
        ),
        (
            "byte order mark",
            "\u{feff}west",
            r#"aws_item.by_key["\ufeffwest"]"#,
        ),
        (
            "non-breaking space",
            "north\u{00a0}west",
            r#"aws_item.by_key["north\u00a0west"]"#,
        ),
        ("emoji", "bucket-😀", r#"aws_item.by_key["bucket-😀"]"#),
        (
            "basic multilingual plane private-use character",
            "west\u{e000}",
            r#"aws_item.by_key["west\ue000"]"#,
        ),
        (
            "Terraform interpolation sequences",
            "west-${name}-%{ if true }",
            r#"aws_item.by_key["west-$${name}-%%{ if true }"]"#,
        ),
        (
            "supplementary format character",
            "west\u{e0001}",
            r#"aws_item.by_key["west\U000e0001"]"#,
        ),
        (
            "supplementary private-use character",
            "west\u{f0000}",
            r#"aws_item.by_key["west\U000f0000"]"#,
        ),
        (
            "supplementary noncharacter",
            "west\u{10ffff}",
            r#"aws_item.by_key["west\U0010ffff"]"#,
        ),
    ];

    for (case, key, expected_address) in cases {
        let bytes = serde_json::to_vec(&json!({
            "version": 4,
            "serial": 1,
            "lineage": "L",
            "resources": [{
                "mode": "managed",
                "type": "aws_item",
                "name": "by_key",
                "provider": "hashicorp/aws",
                "instances": [{
                    "index_key": key,
                    "id": "item-1"
                }]
            }]
        }))
        .expect("fixture serializes");
        let captured = TfCapturedState::parse(&bytes).expect("valid state parses");
        let resource = match captured.lookup_resource(expected_address) {
            TfResourceLookup::Managed(resource) => resource,
            other => panic!("{case}: expected managed lookup, got {other:?}"),
        };

        assert_eq!(resource.address(), expected_address, "{case}");
        assert_eq!(resource.provider(), "hashicorp/aws", "{case}");
        assert_eq!(resource.resource_type(), "aws_item", "{case}");
        assert_eq!(resource.mode(), TfMode::Managed, "{case}");
        assert_eq!(
            resource.instance_key(),
            Some(&TfInstanceKey::Key(key.to_owned())),
            "{case}"
        );
        assert_eq!(resource.id().map(String::as_str), Some("item-1"), "{case}");

        let literal_address = format!(r#"aws_item.by_key["{key}"]"#);
        if literal_address != expected_address {
            assert_eq!(
                captured.lookup_resource(&literal_address),
                TfResourceLookup::Absent,
                "{case}: unescaped key must not alias the canonical address"
            );
        }
    }
}
