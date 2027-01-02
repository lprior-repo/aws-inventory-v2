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

use inventory_assessment::evidence::estate::{
    EstateCounts, EstateDisposition, EstateError, EstateReason, MAX_ESTATE_INPUT_BYTES,
    MAX_ESTATE_ROWS, classify_estate, classify_estate_report,
};
use inventory_core::record::{FieldId, Key, MAX_RECORD_BYTES, Record, Value};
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
    if let Some(present_is_default) = is_default {
        fields.push(("IsDefault", Value::Bool(present_is_default)));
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
fn classifier_rejects_changed_or_incomplete_pass_inputs() -> TestResult {
    let catalog = inventory_core::catalog::Catalog::borrow(CATALOG)?;
    let observed_bytes = encode_map([("Name", Value::Text("before".to_owned()))])?;
    let changed_bytes = encode_map([("Name", Value::Text("after".to_owned()))])?;
    let observed = stored("AWS::Fictional::Resource", "resource-1", &observed_bytes);
    let changed = stored("AWS::Fictional::Resource", "resource-1", &changed_bytes);

    let mut changed_classifier =
        inventory_assessment::evidence::estate::EstateClassifier::default();
    changed_classifier.observe(observed, catalog)?;
    changed_classifier.verify_classification_input(observed)?;
    changed_classifier.finish_input_verification()?;
    assert!(matches!(
        changed_classifier.classify(changed, catalog),
        Err(EstateError::InputChanged)
    ));

    let mut incomplete_classifier =
        inventory_assessment::evidence::estate::EstateClassifier::default();
    incomplete_classifier.observe(observed, catalog)?;
    incomplete_classifier.verify_classification_input(observed)?;
    incomplete_classifier.verify_classification_input(observed)?;
    assert!(matches!(
        incomplete_classifier.finish_input_verification(),
        Err(EstateError::InputChanged)
    ));

    let mut duplicate_classifier =
        inventory_assessment::evidence::estate::EstateClassifier::default();
    duplicate_classifier.observe(observed, catalog)?;
    duplicate_classifier.observe(observed, catalog)?;
    duplicate_classifier.verify_classification_input(observed)?;
    duplicate_classifier.verify_classification_input(observed)?;
    assert!(matches!(
        duplicate_classifier.finish_input_verification(),
        Err(EstateError::InputChanged)
    ));
    Ok(())
}

#[test]
fn conflicting_vpc_defaults_are_ambiguous_in_either_observation_order_and_recover() -> TestResult {
    let default_vpc = vpc(Some(true), "vpc-conflict")?;
    let owner_vpc = vpc(Some(false), "vpc-conflict")?;
    let table = encode_map([
        ("VpcId", Value::Text("vpc-conflict".to_owned())),
        (
            "Associations",
            Value::List(vec![Value::Map(BTreeMap::from([(
                Key::Name("Main".to_owned()),
                Value::Bool(false),
            )]))]),
        ),
    ])?;
    let gateway = internet_gateway("vpc-conflict")?;
    let default_record = stored("AWS::EC2::VPC", "vpc-default-record", &default_vpc);
    let owner_record = stored("AWS::EC2::VPC", "vpc-owner-record", &owner_vpc);
    let route_table = stored("AWS::EC2::RouteTable", "route-table", &table);
    let internet_gateway = stored("AWS::EC2::InternetGateway", "gateway", &gateway);
    let default_first = [default_record, owner_record, route_table, internet_gateway];
    let owner_first = [owner_record, default_record, route_table, internet_gateway];
    let forward = classify_estate_report(&default_first, CATALOG)?;
    let reverse = classify_estate_report(&owner_first, CATALOG)?;
    for report in [&forward, &reverse] {
        assert_eq!(report.counts.unknown(), 4);
        assert_eq!(report.counts.deployed(), 0);
        assert_eq!(report.counts.excluded(), 0);
        for row in &report.records {
            assert_eq!(row.account, ACCOUNT);
            assert_eq!(row.region, REGION);
            assert_eq!(row.evidence.sources.len(), 2);
            assert_eq!(row.disposition, EstateDisposition::Unknown);
            assert_eq!(row.reason, EstateReason::AmbiguousVpcEvidence);
            assert!(row.evidence.ambiguous);
            assert_eq!(
                row.evidence.sources.get(0).map(|source| source.id.as_str()),
                Some("vpc-default-record")
            );
            assert_eq!(
                row.evidence.sources.get(1).map(|source| source.id.as_str()),
                Some("vpc-owner-record")
            );
        }
    }
    let recovered = [owner_record, route_table, internet_gateway];
    let recovered_report = classify_estate_report(&recovered, CATALOG)?;
    assert_eq!(recovered_report.counts.deployed(), 3);
    assert_eq!(
        recovered_report.records.first().map(|row| row.disposition),
        Some(EstateDisposition::Deployed)
    );
    assert!(
        recovered_report
            .records
            .iter()
            .filter(|row| row.kind != "AWS::EC2::VPC")
            .all(|row| {
                row.disposition == EstateDisposition::Deployed
                    && row.reason == EstateReason::OwnerCreated
            })
    );
    Ok(())
}

#[test]
fn incomplete_same_id_vpc_evidence_blocks_default_exclusion_without_poisoning_other_vpcs()
-> TestResult {
    let complete_default = vpc(Some(true), "vpc-shared")?;
    let partial = encode_map([("VpcId", Value::Text("vpc-shared".to_owned()))])?;
    let unrelated_default = vpc(Some(true), "vpc-independent")?;
    let shared_gateway = internet_gateway("vpc-shared")?;
    let independent_gateway = internet_gateway("vpc-independent")?;
    let rows = [
        stored("AWS::EC2::VPC", "vpc-complete", &complete_default),
        stored("AWS::EC2::VPC", "vpc-partial", &partial),
        stored("AWS::EC2::VPC", "vpc-independent", &unrelated_default),
        stored("AWS::EC2::InternetGateway", "igw-shared", &shared_gateway),
        stored(
            "AWS::EC2::InternetGateway",
            "igw-independent",
            &independent_gateway,
        ),
    ];

    let report = classify_estate_report(&rows, CATALOG)?;

    assert_eq!(report.counts.unknown(), 3);
    assert_eq!(report.counts.excluded(), 2);
    assert_eq!(report.counts.deployed(), 0);
    for record in report.records.iter().filter(|record| {
        record.id == "vpc-complete" || record.id == "vpc-partial" || record.id == "igw-shared"
    }) {
        assert_eq!(record.disposition, EstateDisposition::Unknown);
        assert_eq!(record.reason, EstateReason::IncompleteVpcEvidence);
        assert!(record.evidence.incomplete_vpc);
        assert!(
            record
                .evidence
                .sources
                .iter()
                .any(|source| source.id == "vpc-complete")
        );
        assert!(
            record
                .evidence
                .sources
                .iter()
                .any(|source| source.id == "vpc-partial")
        );
    }
    let independent_vpc = report
        .records
        .iter()
        .find(|record| record.id == "vpc-independent")
        .ok_or("missing independent VPC")?;
    let next_independent_gateway = report
        .records
        .iter()
        .find(|record| record.id == "igw-independent")
        .ok_or("missing independent gateway")?;
    assert_eq!(independent_vpc.disposition, EstateDisposition::Excluded);
    assert_eq!(independent_vpc.reason, EstateReason::DefaultVpc);
    assert_eq!(
        next_independent_gateway.disposition,
        EstateDisposition::Excluded
    );
    assert_eq!(next_independent_gateway.reason, EstateReason::DefaultVpc);
    assert!(
        next_independent_gateway
            .evidence
            .sources
            .iter()
            .any(|source| source.id == "vpc-independent")
    );

    let recovered_rows = [rows[0], rows[2], rows[3], rows[4]];
    let recovered = classify_estate_report(&recovered_rows, CATALOG)?;
    assert_eq!(recovered.counts.unknown(), 0);
    assert_eq!(recovered.counts.excluded(), 4);
    assert!(
        recovered
            .records
            .iter()
            .all(|record| record.disposition == EstateDisposition::Excluded)
    );
    Ok(())
}

#[test]
fn malformed_route_table_associations_are_unknown_but_unresolved_fields_are_unreadable()
-> TestResult {
    let owned_vpc = vpc(Some(false), "vpc-owned")?;
    let missing_main = encode_map([
        ("VpcId", Value::Text("vpc-owned".to_owned())),
        (
            "Associations",
            Value::List(vec![Value::Map(BTreeMap::new())]),
        ),
    ])?;
    let wrong_main = encode_map([
        ("VpcId", Value::Text("vpc-owned".to_owned())),
        (
            "Associations",
            Value::List(vec![Value::Map(BTreeMap::from([(
                Key::Name("Main".to_owned()),
                Value::Text("not a boolean".to_owned()),
            )]))]),
        ),
    ])?;
    let malformed_list = encode_map([
        ("VpcId", Value::Text("vpc-owned".to_owned())),
        ("Associations", Value::Text("not a list".to_owned())),
    ])?;
    let unresolved_associations = Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(65_534)?),
        Value::Bool(false),
    )]));
    let unresolved_main = encode_map([
        ("VpcId", Value::Text("vpc-owned".to_owned())),
        ("Associations", Value::List(vec![unresolved_associations])),
    ])?;
    let rows = [
        stored("AWS::EC2::VPC", "vpc-owned", &owned_vpc),
        stored("AWS::EC2::RouteTable", "missing-main", &missing_main),
        stored("AWS::EC2::RouteTable", "wrong-main", &wrong_main),
        stored("AWS::EC2::RouteTable", "malformed-list", &malformed_list),
        stored("AWS::EC2::RouteTable", "unresolved-main", &unresolved_main),
    ];

    let report = classify_estate_report(&rows, CATALOG)?;

    assert_eq!(report.counts.unknown(), 3);
    assert_eq!(report.counts.unreadable(), 1);
    let missing = report.records.get(1).ok_or("missing Main record")?;
    let wrong = report
        .records
        .get(2)
        .ok_or("missing wrong-typed Main record")?;
    let malformed = report.records.get(3).ok_or("missing Associations record")?;
    let unresolved = report
        .records
        .get(4)
        .ok_or("missing unresolved-field record")?;
    assert_eq!(missing.reason, EstateReason::IncompleteResource);
    assert_eq!(wrong.reason, EstateReason::IncompleteResource);
    assert_eq!(malformed.reason, EstateReason::IncompleteResource);
    assert_eq!(unresolved.reason, EstateReason::UnresolvedField);
    assert_eq!(missing.account, ACCOUNT);
    assert_eq!(missing.region, REGION);
    assert_eq!(malformed.account, ACCOUNT);
    assert_eq!(malformed.region, REGION);
    assert_eq!(unresolved.account, ACCOUNT);
    assert_eq!(unresolved.region, REGION);
    assert!(missing.evidence.owner_created_vpc);
    assert!(malformed.evidence.owner_created_vpc);
    assert!(unresolved.evidence.owner_created_vpc);
    assert_eq!(missing.evidence.sources.len(), 1);
    Ok(())
}

#[test]
fn route_table_unresolved_association_field_is_unreadable() -> TestResult {
    let owned_vpc = vpc(Some(false), "vpc-owned")?;
    let association = Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(65_534)?),
        Value::Bool(false),
    )]));
    let table = encode_map([
        ("VpcId", Value::Text("vpc-owned".to_owned())),
        ("Associations", Value::List(vec![association])),
    ])?;
    let rows = [
        stored("AWS::EC2::VPC", "vpc-owned", &owned_vpc),
        stored("AWS::EC2::RouteTable", "route-table", &table),
    ];

    let report = classify_estate_report(&rows, CATALOG)?;

    assert_eq!(report.counts.unreadable(), 1);
    assert_eq!(report.counts.deployed(), 1);
    let route_table = report
        .records
        .get(1)
        .ok_or("missing route table classification")?;
    assert_eq!(route_table.disposition, EstateDisposition::Unreadable);
    assert_eq!(route_table.reason, EstateReason::UnresolvedField);
    assert!(route_table.evidence.unresolved_field);
    assert_eq!(route_table.account, ACCOUNT);
    assert_eq!(route_table.region, REGION);
    assert_eq!(route_table.evidence.sources.len(), 1);
    assert!(route_table.evidence.owner_created_vpc);
    Ok(())
}
#[test]
fn missing_context_evidence_stays_unknown_and_complete_default_context_is_excluded() -> TestResult {
    let gateway = internet_gateway("vpc-default")?;
    let without_context = [stored("AWS::EC2::InternetGateway", "igw-default", &gateway)];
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

    assert_eq!(
        counts(result),
        (policy_ids.len() + 1, 2, 0, policy_ids.len() - 1, 0)
    );
    Ok(())
}

#[test]
fn role_policy_identity_mismatch_is_not_counted_as_deployed_and_invalid_values_are_unreadable()
-> TestResult {
    let role = encode_map([
        ("RoleName", Value::Text("owner-role".to_owned())),
        ("Path", Value::Text("/".to_owned())),
    ])?;
    let valid_id = "10:owner-role|6:inline";
    let policy = encode_map([("$", Value::Text("inline".to_owned()))])?;
    let exact_counterexample = "10:owner-role|5:other";
    let inconsistent_id = "10:owner-role|6:other";
    let missing_name_id = "10:owner-role|7:missing";
    let malformed_value_id = "10:owner-role|9:malformed";
    let empty_value_id = "10:owner-role|5:empty";
    let missing_name = encode_map([])?;
    let malformed_value = encode_map([("$", Value::Bool(true))])?;
    let empty_value = encode_map([("$", Value::Text(String::new()))])?;
    let rows = [
        stored("AWS::IAM::Role", "owner-role", &role),
        stored("AWS::IAM::RolePolicy", valid_id, &policy),
        stored("AWS::IAM::RolePolicy", exact_counterexample, &policy),
        stored("AWS::IAM::RolePolicy", inconsistent_id, &policy),
        stored("AWS::IAM::RolePolicy", missing_name_id, &missing_name),
        stored("AWS::IAM::RolePolicy", malformed_value_id, &malformed_value),
        stored("AWS::IAM::RolePolicy", empty_value_id, &empty_value),
    ];

    let result = classify_estate_report(&rows, CATALOG)?;

    assert_eq!(counts(result.counts), (7, 2, 0, 2, 3));
    let mismatch = result
        .records
        .get(2)
        .ok_or("missing policy name mismatch")?;
    assert_eq!(mismatch.account, ACCOUNT);
    assert_eq!(mismatch.region, REGION);
    assert_eq!(mismatch.disposition, EstateDisposition::Unknown);
    assert_eq!(mismatch.reason, EstateReason::IdentityMismatch);
    assert!(!mismatch.evidence.missing);
    assert_eq!(mismatch.evidence.sources.len(), 1);
    assert_eq!(
        mismatch
            .evidence
            .sources
            .first()
            .map(|source| source.id.as_str()),
        Some("owner-role")
    );
    let recovered = encode_map([("$", Value::Text("other".to_owned()))])?;
    let recovered_rows = [
        stored("AWS::IAM::Role", "owner-role", &role),
        stored("AWS::IAM::RolePolicy", exact_counterexample, &recovered),
    ];
    let resolved_recovered = classify_estate_report(&recovered_rows, CATALOG)?;
    assert_eq!(counts(resolved_recovered.counts), (2, 2, 0, 0, 0));

    let missing_role_policy = encode_map([("$", Value::Text("other".to_owned()))])?;
    let missing_role = classify_estate_report(
        &[stored(
            "AWS::IAM::RolePolicy",
            "10:absent-role|5:other",
            &missing_role_policy,
        )],
        CATALOG,
    )?;
    assert_eq!(counts(missing_role.counts), (1, 0, 0, 1, 0));
    let next_policy = missing_role
        .records
        .first()
        .ok_or("missing role policy classification")?;
    assert_eq!(next_policy.reason, EstateReason::MissingRoleEvidence);
    assert!(next_policy.evidence.missing);
    assert!(next_policy.evidence.sources.is_empty());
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
    let ids: Vec<String> = (0..MAX_ESTATE_ROWS)
        .map(|index| format!("resource-{index}"))
        .collect();
    let at_row_limit: Vec<Stored<'_>> = ids
        .iter()
        .map(|id| stored("AWS::Fictional::Resource", id, &empty_record))
        .collect();
    let result = classify_estate(&at_row_limit, CATALOG)?;
    assert_eq!(counts(result), (MAX_ESTATE_ROWS, 0, 0, MAX_ESTATE_ROWS, 0));

    let over_row_limit = at_row_limit
        .iter()
        .copied()
        .chain(at_row_limit.first().copied())
        .collect::<Vec<_>>();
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

#[test]
fn lambda_version_and_alias_need_a_live_parent_function_row() -> TestResult {
    let version = encode_map([
        ("FunctionName", Value::Text("fn-one".to_owned())),
        ("Version", Value::Text("1".to_owned())),
    ])?;
    let function = encode_map([(
        "FunctionName",
        Value::Text("fn-one".to_owned()),
    )])?;
    let with_parent = classify_estate_report(
        &[
            stored("AWS::Lambda::Version", "fn-one:1", &version),
            stored("AWS::Lambda::Function", "fn-one", &function),
        ],
        CATALOG,
    )?;
    assert_eq!(with_parent.counts.deployed(), 2);
    assert!(with_parent
        .records
        .iter()
        .all(|record| record.disposition == EstateDisposition::Deployed));

    let without_parent = classify_estate_report(
        &[stored("AWS::Lambda::Version", "fn-one:1", &version)],
        CATALOG,
    )?;
    assert_eq!(without_parent.counts.deployed(), 0);
    assert_eq!(without_parent.counts.unknown(), 1);
    let record = without_parent
        .records
        .first()
        .ok_or("missing version record")?;
    assert_eq!(record.disposition, EstateDisposition::Unknown);
    assert_eq!(record.reason, EstateReason::MissingFunctionEvidence);

    let alias_arn = "arn:aws:lambda:us-east-1:000000000000:function:fn-one:live";
    let alias = encode_map([
        ("AliasArn", Value::Text(alias_arn.to_owned())),
        ("Name", Value::Text("live".to_owned())),
    ])?;
    let alias_without_parent = classify_estate_report(
        &[stored("AWS::Lambda::Alias", alias_arn, &alias)],
        CATALOG,
    )?;
    assert_eq!(alias_without_parent.counts.deployed(), 0);
    let alias_record = alias_without_parent
        .records
        .first()
        .ok_or("missing alias record")?;
    assert_eq!(alias_record.disposition, EstateDisposition::Unknown);
    assert_eq!(alias_record.reason, EstateReason::MissingFunctionEvidence);

    let alias_with_parent = classify_estate_report(
        &[
            stored("AWS::Lambda::Alias", alias_arn, &alias),
            stored("AWS::Lambda::Function", "fn-one", &function),
        ],
        CATALOG,
    )?;
    assert_eq!(alias_with_parent.counts.deployed(), 2);
    Ok(())
}
