use inventory_assessment::evidence::estate::{
    classify_estate, EstateCounts, EstateError, MAX_ESTATE_INPUT_BYTES, MAX_ESTATE_ROWS,
};
use inventory_core::record::{Key, Record, Value, MAX_RECORD_BYTES};
use inventory_deployment::Stored;
use std::collections::BTreeMap;
use std::error::Error;

const CATALOG: &[u8] = include_bytes!("../../../catalog/aws-api.catalog");
const ACCOUNT: &str = "000000000000";
const REGION: &str = "us-east-1";

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn encode_map(entries: impl IntoIterator<Item = (&'static str, Value)>) -> TestResult<Vec<u8>> {
    let value = Value::Map(
        entries
            .into_iter()
            .map(|(name, value)| (Key::Name(name.to_owned()), value))
            .collect::<BTreeMap<_, _>>(),
    );
    Ok(Record::encode(&value)?.into_bytes())
}

fn stored<'a>(kind: &'a str, id: &'a str, record: &'a [u8]) -> Stored<'a> {
    Stored {
        account: ACCOUNT,
        region: REGION,
        kind,
        id,
        record,
    }
}

fn vpc(is_default: Option<bool>, id: &'static str) -> TestResult<Vec<u8>> {
    let mut fields = vec![("VpcId", Value::Text(id.to_owned()))];
    if let Some(is_default) = is_default {
        fields.push(("IsDefault", Value::Bool(is_default)));
    }
    encode_map(fields)
}

fn internet_gateway(vpc_id: &str) -> TestResult<Vec<u8>> {
    encode_map([(
        "Attachments",
        Value::List(vec![Value::Map(BTreeMap::from([(
            Key::Name("VpcId".to_owned()),
            Value::Text(vpc_id.to_owned()),
        )]))]),
    )])
}

fn counts(counts: EstateCounts) -> (usize, usize, usize, usize, usize) {
    (
        counts.total(),
        counts.deployed(),
        counts.excluded(),
        counts.unknown(),
        counts.unreadable(),
    )
}

#[test]
fn classifies_real_deployment_rows_and_separates_unknown_from_unreadable() -> TestResult {
    let deployed_vpc = vpc(Some(false), "vpc-owned")?;
    let excluded_vpc = vpc(Some(true), "vpc-default")?;
    let unknown_vpc = vpc(None, "vpc-unknown")?;
    let account_attribute = encode_map([])?;
    let rows = [
        stored("AWS::EC2::VPC", "vpc-owned", &deployed_vpc),
        stored("AWS::EC2::VPC", "vpc-default", &excluded_vpc),
        stored("AWS::EC2::VPC", "vpc-unknown", &unknown_vpc),
        stored(
            "AWS::ApiOnly::Ec2AccountAttribute",
            "max-instances",
            &account_attribute,
        ),
        stored("AWS::EC2::VPC", "vpc-unreadable", b"\xff"),
    ];

    let result = classify_estate(&rows, CATALOG)?;

    assert_eq!(counts(result), (5, 1, 2, 1, 1));
    Ok(())
}

#[test]
fn missing_context_evidence_stays_unknown_and_complete_default_context_is_excluded() -> TestResult {
    let gateway = internet_gateway("vpc-default")?;
    let without_context = [stored(
        "AWS::EC2::InternetGateway",
        "igw-default",
        &gateway,
    )];
    let missing = classify_estate(&without_context, CATALOG)?;
    assert_eq!(counts(missing), (1, 0, 0, 1, 0));

    let default_vpc = vpc(Some(true), "vpc-default")?;
    let complete_context = [
        stored("AWS::EC2::VPC", "vpc-default", &default_vpc),
        stored("AWS::EC2::InternetGateway", "igw-default", &gateway),
    ];
    let complete = classify_estate(&complete_context, CATALOG)?;
    assert_eq!(counts(complete), (2, 0, 2, 0, 0));
    Ok(())
}

#[test]
fn catalog_only_estate_has_no_deployed_rows() -> TestResult {
    let account_attribute = encode_map([])?;
    let rows = [stored(
        "AWS::ApiOnly::Ec2AccountAttribute",
        "max-instances",
        &account_attribute,
    )];

    let result = classify_estate(&rows, CATALOG)?;

    assert_eq!(counts(result), (1, 0, 1, 0, 0));
    Ok(())
}

#[test]
fn incomplete_role_does_not_poison_vpc_but_makes_its_policies_unreadable() -> TestResult {
    let default_vpc = vpc(Some(true), "vpc-default")?;
    let gateway = internet_gateway("vpc-default")?;
    let malformed_role = encode_map([(
        "Path",
        Value::Text("/aws-reserved/sso.amazonaws.com/".to_owned()),
    )])?;
    let role_policy = encode_map([])?;
    let role_policy_id = "14:malformed-role|6:inline";
    let rows = [
        stored("AWS::EC2::VPC", "vpc-default", &default_vpc),
        stored("AWS::EC2::InternetGateway", "igw-default", &gateway),
        stored("AWS::IAM::Role", "malformed-role", &malformed_role),
        stored("AWS::IAM::RolePolicy", role_policy_id, &role_policy),
    ];

    let role_and_policy = classify_estate(&rows[2..], CATALOG)?;
    assert_eq!(counts(role_and_policy), (2, 0, 0, 0, 2));

    let network = classify_estate(&rows[..2], CATALOG)?;
    assert_eq!(counts(network), (2, 0, 2, 0, 0));

    let result = classify_estate(&rows, CATALOG)?;
    assert_eq!(counts(result), (4, 0, 2, 0, 2));
    Ok(())
}

#[test]
fn malformed_role_policy_ids_never_enter_the_deployed_estate_count() -> TestResult {
    let role = encode_map([
        ("RoleName", Value::Text("owner-role".to_owned())),
        ("Path", Value::Text("/".to_owned())),
    ])?;
    let policy = encode_map([("$", Value::Text("inline".to_owned()))])?;
    let policy_ids = [
        "10:owner-role|6:inline",
        "010:owner-role|06:inline",
        "010:owner-role|6:inline",
        "10:owner-role|06:inline",
        "+10:owner-role|6:inline",
        "10:owner-role|+6:inline",
        "10:owner-role",
        "x:owner-role|6:inline",
        "11:owner-role|6:inline",
        "184467440737095516160:owner-role|6:inline",
        "10:owner-role/6:inline",
        "10:owner-role|x:inline",
        "10:owner-role|184467440737095516160:inline",
        "10:owner-role|7:inline",
        "10:owner-role|5:inline",
        "10:owner-role|6:inline|1:x",
        "10:owner-role|0:",
    ];
    let mut rows = Vec::with_capacity(policy_ids.len() + 1);
    rows.push(stored("AWS::IAM::Role", "owner-role", &role));
    rows.extend(
        policy_ids
            .iter()
            .map(|id| stored("AWS::IAM::RolePolicy", id, &policy)),
    );

    let result = classify_estate(&rows, CATALOG)?;

    assert_eq!(counts(result), (policy_ids.len() + 1, 2, 0, policy_ids.len() - 1, 0));
    Ok(())
}

#[test]
fn role_policy_identity_mismatch_is_not_counted_as_deployed_and_invalid_values_are_unreadable() -> TestResult {
    let role = encode_map([
        ("RoleName", Value::Text("owner-role".to_owned())),
        ("Path", Value::Text("/".to_owned())),
    ])?;
    let valid_id = "10:owner-role|6:inline";
    let policy = encode_map([("$", Value::Text("inline".to_owned()))])?;
    let exact_counterexample = "10:owner-role|6:other";
    let inconsistent_id = "10:owner-role|5:other";
    let missing_name = encode_map([])?;
    let malformed_value = encode_map([("$", Value::Bool(true))])?;
    let empty_value = encode_map([("$", Value::Text(String::new()))])?;
    let rows = [
        stored("AWS::IAM::Role", "owner-role", &role),
        stored("AWS::IAM::RolePolicy", valid_id, &policy),
        stored("AWS::IAM::RolePolicy", exact_counterexample, &policy),
        stored("AWS::IAM::RolePolicy", inconsistent_id, &policy),
        stored("AWS::IAM::RolePolicy", valid_id, &missing_name),
        stored("AWS::IAM::RolePolicy", valid_id, &malformed_value),
        stored("AWS::IAM::RolePolicy", valid_id, &empty_value),
    ];

    let result = classify_estate(&rows, CATALOG)?;

    assert_eq!(counts(result), (7, 2, 0, 2, 3));
    Ok(())
}

#[test]
fn malformed_payloads_are_unreadable_even_when_kind_alone_decides() -> TestResult {
    let rows = [
        stored("AWS::ApiOnly::Ec2AccountAttribute", "setting", b"\xff"),
        stored("AWS::Fictional::Resource", "unknown", b"\xff"),
    ];

    let result = classify_estate(&rows, CATALOG)?;

    assert_eq!(counts(result), (2, 0, 0, 0, 2));
    Ok(())
}

#[test]
fn unreadable_context_only_poisons_its_account_and_region() -> TestResult {
    let gateway = internet_gateway("vpc-default")?;
    let default_vpc = vpc(Some(true), "vpc-default")?;
    let rows = [
        Stored {
            account: "111111111111",
            region: REGION,
            kind: "AWS::EC2::VPC",
            id: "vpc-default",
            record: b"\xff",
        },
        Stored {
            account: "111111111111",
            region: REGION,
            kind: "AWS::EC2::InternetGateway",
            id: "igw-default",
            record: &gateway,
        },
        stored("AWS::EC2::VPC", "vpc-default", &default_vpc),
        stored("AWS::EC2::InternetGateway", "igw-default", &gateway),
        Stored {
            account: "111111111111",
            region: "us-west-2",
            kind: "AWS::EC2::VPC",
            id: "vpc-default",
            record: &default_vpc,
        },
        Stored {
            account: "111111111111",
            region: "us-west-2",
            kind: "AWS::EC2::InternetGateway",
            id: "igw-default",
            record: &gateway,
        },
    ];

    let result = classify_estate(&rows, CATALOG)?;

    assert_eq!(counts(result), (6, 0, 4, 0, 2));
    Ok(())
}

#[test]
fn unreadable_context_after_success_is_not_counted_owned_and_recovers() -> TestResult {
    let default_vpc = vpc(Some(true), "vpc-default")?;
    let gateway = internet_gateway("vpc-default")?;
    let valid_rows = [
        stored("AWS::EC2::VPC", "vpc-default", &default_vpc),
        stored("AWS::EC2::InternetGateway", "igw-default", &gateway),
    ];
    let accepted = classify_estate(&valid_rows, CATALOG)?;
    assert_eq!(counts(accepted), (2, 0, 2, 0, 0));
    assert!(classify_estate(&valid_rows, b"invalid catalog").is_err());

    let unreadable_rows = [
        stored("AWS::EC2::VPC", "vpc-default", b"\xff"),
        stored("AWS::EC2::InternetGateway", "igw-default", &gateway),
    ];
    let unreadable = classify_estate(&unreadable_rows, CATALOG)?;
    assert_eq!(counts(unreadable), (2, 0, 0, 0, 2));

    let recovered = classify_estate(&valid_rows, CATALOG)?;
    assert_eq!(counts(recovered), counts(accepted));
    Ok(())
}

#[test]
fn enforces_estate_row_record_and_input_byte_limits() -> TestResult {
    let empty_record = [0xa0];
    let row = stored("AWS::Fictional::Resource", "", &empty_record);
    let at_row_limit = vec![row; MAX_ESTATE_ROWS];
    let result = classify_estate(&at_row_limit, CATALOG)?;
    assert_eq!(counts(result), (MAX_ESTATE_ROWS, 0, 0, MAX_ESTATE_ROWS, 0));

    let over_row_limit = vec![row; MAX_ESTATE_ROWS + 1];
    assert!(matches!(
        classify_estate(&over_row_limit, CATALOG),
        Err(EstateError::TooManyRows { actual, max })
            if actual == MAX_ESTATE_ROWS + 1 && max == MAX_ESTATE_ROWS
    ));

    let oversized_record = vec![0; MAX_RECORD_BYTES + 1];
    let oversized_row = stored("AWS::Fictional::Resource", "", &oversized_record);
    assert!(matches!(
        classify_estate(&[oversized_row], CATALOG),
        Err(EstateError::RecordTooLarge { actual, max })
            if actual == MAX_RECORD_BYTES + 1 && max == MAX_RECORD_BYTES
    ));

    let fixed_bytes = ACCOUNT.len() + REGION.len() + empty_record.len();
    let mut id = String::from_utf8(vec![b'x'; MAX_ESTATE_INPUT_BYTES - fixed_bytes])?;
    let at_byte_limit = [stored("", &id, &empty_record)];
    assert_eq!(
        counts(classify_estate(&at_byte_limit, CATALOG)?),
        (1, 0, 0, 1, 0)
    );
    id.push('x');
    let over_byte_limit = [stored("", &id, &empty_record)];
    assert!(matches!(
        classify_estate(&over_byte_limit, CATALOG),
        Err(EstateError::InputBytesExceeded { max }) if max == MAX_ESTATE_INPUT_BYTES
    ));
    Ok(())
}
