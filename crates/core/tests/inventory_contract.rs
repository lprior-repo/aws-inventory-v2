#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_core::inventory::{
    AccountId, Column, InventoryError, Kind, KindSchema, OperationId, PageSize, Region, RegionId,
    ResourceId, ResourceKey, ScalarType, ScopeKey, ServiceId, SqlName,
};
use inventory_core::record::FieldId;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn resource(account: &str, kind: &str, id: &str) -> Result<ResourceKey, InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

#[test]
fn regional_names_preserve_the_entire_prefix_and_numeric_suffix() {
    let maximum = format!("{}-9", "a".repeat(62));
    assert!(matches!(
        RegionId::parse("global"),
        Err(InventoryError::Region)
    ));
    assert!(matches!(Region::parse("global"), Ok(Region::Global)));
    for value in [
        "global",
        "x-0",
        "z-0",
        "a--b-012",
        "us-iso-east-1",
        &maximum,
    ] {
        assert!(Region::is_valid(value), "{value}");
        assert!(Region::parse(value).is_ok_and(|region| region.as_str() == value));
    }
    for value in [
        "",
        "us",
        "-1",
        "-us-1",
        "us-",
        "us--1",
        "us-1-2",
        "us-1a-2",
        "u2s-east-1",
        "9us-east-1",
        "us-east1-1",
        "us-east-1a",
        "us_east-1",
        "US-1",
        "us-١",
        "us-east-1\n",
        &format!("{maximum}0"),
    ] {
        assert!(!Region::is_valid(value), "{value:?}");
        assert!(matches!(Region::parse(value), Err(InventoryError::Region)));
    }
}

#[test]
fn resource_kinds_require_three_nonempty_ascii_components() {
    let maximum = format!("A::B::{}", "x".repeat(250));
    for value in ["0::1::2", "AWS::EC2::VPC", "a1::S3::B2", &maximum] {
        assert!(Kind::is_valid(value), "{value}");
        assert!(Kind::parse(value).is_ok_and(|kind| kind.as_str() == value));
    }
    for value in [
        "",
        "a:b::c",
        "a:xb::c",
        "a::b:xc",
        "a::b:c",
        "a::b",
        "::b::c",
        "a::::c",
        "a::b::",
        "a:::b::c",
        "a::b::c::d",
        "a::b::c:",
        "a::b::c-d",
        "a::β::c",
        &format!("{maximum}0"),
    ] {
        assert!(!Kind::is_valid(value), "{value:?}");
        assert!(matches!(Kind::parse(value), Err(InventoryError::Kind)));
    }
}

#[test]
fn identifier_scanners_match_the_wire_grammars_for_short_inputs() -> TestResult {
    let region = regex::Regex::new(r"\A[a-z](?:[a-z-]*[a-z])?-[0-9]+\z")?;
    let kind = regex::Regex::new(r"\A[A-Za-z0-9]+::[A-Za-z0-9]+::[A-Za-z0-9]+\z")?;
    for base in ["a-b-09", "a--z-1", "AWS::S3::Bucket"] {
        for offset in 0..base.len() {
            let mut input = base.to_owned();
            for byte in 0..=127u8 {
                input.replace_range(offset..=offset, char::from(byte).encode_utf8(&mut [0; 4]));
                if RegionId::is_valid(&input) != region.is_match(&input)
                    || Kind::is_valid(&input) != kind.is_match(&input)
                {
                    return Err(format!("ASCII grammar disagrees for {input:?}").into());
                }
            }
        }
    }
    let alphabet = ['a', 'Z', '0', '-', ':'];
    let mut input = String::with_capacity(8);
    for width in 0..=8 {
        for mut code in 0..alphabet.len().pow(width) {
            input.clear();
            for _ in 0..width {
                let digit = code % alphabet.len();
                input.push(*alphabet.get(digit).ok_or("invalid alphabet index")?);
                code /= alphabet.len();
            }
            if RegionId::is_valid(&input) != region.is_match(&input)
                || Kind::is_valid(&input) != kind.is_match(&input)
            {
                return Err(format!("wire grammar disagrees for {input:?}").into());
            }
        }
    }
    Ok(())
}

#[test]
fn graph_keys_distinguish_accounts_and_tuple_boundaries() -> TestResult {
    let first = resource("123456789012", "AWS::EC2::VPC", "x:y")?;
    let boundary = resource("123456789012", "AWS::EC2::VPCx", ":y")?;
    let account = resource("210987654321", "AWS::EC2::VPC", "x:y")?;
    assert_ne!(first.digest(), boundary.digest());
    assert_ne!(first.digest(), account.digest());
    assert!(matches!(
        ResourceId::parse("vpc\0other"),
        Err(InventoryError::Resource)
    ));
    Ok(())
}

#[test]
fn child_scope_cannot_cross_account_authorization_boundaries() -> TestResult {
    let parent = resource("123456789012", "AWS::EC2::VPC", "vpc-1")?;
    let scope = ScopeKey::new(
        AccountId::parse("210987654321")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeSubnets")?,
        Some(parent),
    );
    assert!(matches!(scope, Err(InventoryError::ParentAccount)));
    Ok(())
}

#[test]
fn materialized_paths_reject_conflicting_scalar_types() -> TestResult {
    let field = FieldId::new(1)?;
    let columns = vec![
        Column::new(vec![field], ScalarType::Integer)?,
        Column::new(vec![field], ScalarType::Text)?,
    ];
    let schema = KindSchema::new(
        Kind::parse("AWS::EC2::VPC")?,
        SqlName::parse("aws_ec2_vpc")?,
        columns,
    );
    assert!(matches!(schema, Err(InventoryError::DuplicateColumn)));
    assert!(matches!(
        SqlName::parse("x\"; DROP TABLE resources;--"),
        Err(InventoryError::SqlName)
    ));
    Ok(())
}

#[test]
fn schema_budget_includes_timestamp_and_nonfinite_float_columns() -> TestResult {
    for scalar in [ScalarType::Timestamp, ScalarType::Real] {
        let columns = (1..=997)
            .map(|number| Column::new(vec![FieldId::new(number)?], scalar))
            .collect::<Result<Vec<_>, InventoryError>>()?;
        let schema = KindSchema::new(
            Kind::parse("AWS::EC2::VPC")?,
            SqlName::parse("aws_ec2_vpc")?,
            columns,
        );
        assert!(matches!(schema, Err(InventoryError::Columns)));
    }
    Ok(())
}

#[test]
fn resource_queries_cannot_request_zero_or_unbounded_pages() {
    assert!(matches!(PageSize::new(0), Err(InventoryError::PageSize)));
    assert!(matches!(PageSize::new(1001), Err(InventoryError::PageSize)));
}

#[test]
fn tag_validation_uses_owned_values_not_disagreeing_borrowed_views() -> TestResult {
    use inventory_core::inventory::Tag;

    struct DisagreeingText {
        borrowed: &'static str,
        owned: String,
    }
    impl AsRef<str> for DisagreeingText {
        fn as_ref(&self) -> &str {
            self.borrowed
        }
    }
    impl From<DisagreeingText> for String {
        fn from(value: DisagreeingText) -> Self {
            value.owned
        }
    }
    assert!(matches!(
        Tag::new(
            DisagreeingText {
                borrowed: "valid",
                owned: String::new()
            },
            "value",
        ),
        Err(InventoryError::TagKey)
    ));
    assert!(matches!(
        Tag::new(
            "key",
            DisagreeingText {
                borrowed: "valid",
                owned: "\0".to_owned()
            },
        ),
        Err(InventoryError::TagValue)
    ));
    let tag = Tag::new(
        DisagreeingText {
            borrowed: "",
            owned: "actual-key".to_owned(),
        },
        DisagreeingText {
            borrowed: "\0",
            owned: "actual-value".to_owned(),
        },
    )?;
    assert_eq!(tag.key(), "actual-key");
    assert_eq!(tag.value(), "actual-value");
    Ok(())
}
