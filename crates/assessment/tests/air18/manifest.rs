use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::redaction::{RedactionCategory, RedactionError, RedactionPolicy};
use inventory_assessment::report::share_manifest::{
    ShareRedactionManifest, ShareReport, share_report,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use serde_json::json;
use std::error::Error;

const ACCOUNT_TEXT: &str = "123456789012";
const RESOURCE_TEXT: &str = "i-private-instance-91";
const CONTACT_TEXT: &str = "privacy-contact-ada@example.invalid";
const SOURCE: &[u8] = b"aws/account";

fn finding(source: &[u8], subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    )?;
    Ok(Finding::new(
        b"aws.ec2.cost",
        b"2",
        subject,
        source,
        EvidenceReference::from_bytes([17; 32]),
        17,
        envelope,
    )?)
}

fn key(account: AccountId, resource: ResourceId) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: resource,
    })
}

fn populated_view<'a>(
    finding: &'a Finding,
    resource: &'a ResourceKey,
    source: &'a [u8],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "share-report",
        status: SectionStatus::Complete,
        findings: &[finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(resource, source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn share_for_mask(mask: u8) -> Result<ShareReport, Box<dyn Error>> {
    let account = AccountId::parse(ACCOUNT_TEXT)?;
    let resource = ResourceId::parse(RESOURCE_TEXT)?;
    let report_resource = key(account.clone(), resource.clone())?;
    let source = [
        account.as_str().as_bytes(),
        b":",
        resource.as_str().as_bytes(),
        b":",
        CONTACT_TEXT.as_bytes(),
    ]
    .concat();
    let finding = finding(&source, resource.as_str().as_bytes())?;
    let view = populated_view(&finding, &report_resource, &source)?;
    let accounts = if mask & 1 != 0 {
        vec![account]
    } else {
        Vec::new()
    };
    let resources = if mask & 2 != 0 {
        vec![resource]
    } else {
        Vec::new()
    };
    let contacts = if mask & 4 != 0 {
        vec![CONTACT_TEXT]
    } else {
        Vec::new()
    };
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    Ok(share_report(&view, &policy)?)
}

fn manifest_names(manifest: &ShareRedactionManifest) -> Vec<&'static str> {
    manifest
        .categories()
        .map(RedactionCategory::as_str)
        .collect()
}

fn contains_bytes_recursive(value: &serde_json::Value, expected: &[u8]) -> bool {
    match value {
        serde_json::Value::Array(values) if !expected.is_empty() => {
            values.windows(expected.len()).any(|window| {
                window
                    .iter()
                    .zip(expected)
                    .all(|(value, byte)| value.as_u64() == Some(u64::from(*byte)))
            }) || values
                .iter()
                .any(|value| contains_bytes_recursive(value, expected))
        }
        serde_json::Value::Array(values) => values
            .iter()
            .any(|value| contains_bytes_recursive(value, expected)),
        serde_json::Value::Object(values) => values
            .values()
            .any(|value| contains_bytes_recursive(value, expected)),
        serde_json::Value::String(value) => {
            !expected.is_empty()
                && value
                    .as_bytes()
                    .windows(expected.len())
                    .any(|window| window == expected)
        }
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {
            false
        }
    }
}
fn contains_key_recursive(value: &serde_json::Value, name: &str) -> bool {
    let mut pending = vec![value];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::Object(object) => {
                if object.contains_key(name) {
                    return true;
                }
                pending.extend(object.values());
            }
            serde_json::Value::Array(values) => pending.extend(values),
            serde_json::Value::Null
            | serde_json::Value::Bool(_)
            | serde_json::Value::Number(_)
            | serde_json::Value::String(_) => {}
        }
    }
    false
}

#[test]
fn real_share_boundary_lists_only_applied_account_and_resource_redactions()
-> Result<(), Box<dyn Error>> {
    let shared = share_for_mask(3)?;
    assert_eq!(
        manifest_names(shared.manifest()),
        vec!["account_identifier", "resource_identifier"]
    );
    assert_eq!(
        shared.manifest().to_json(),
        json!({"redactions": ["account_identifier", "resource_identifier"]})
    );
    let serialized = shared.manifest().to_json().to_string();
    let safe_view = shared.safe_view().to_string();
    for raw in [ACCOUNT_TEXT, RESOURCE_TEXT] {
        assert!(!serialized.contains(raw));
        assert!(!safe_view.contains(raw));
    }
    assert!(!contains_bytes_recursive(
        shared.safe_view(),
        ACCOUNT_TEXT.as_bytes()
    ));
    assert!(!contains_bytes_recursive(
        shared.safe_view(),
        RESOURCE_TEXT.as_bytes()
    ));
    assert!(!serialized.contains(CONTACT_TEXT));
    assert!(contains_bytes_recursive(
        shared.safe_view(),
        CONTACT_TEXT.as_bytes()
    ));
    let repeated = share_for_mask(3)?;
    assert_eq!(repeated.manifest(), shared.manifest());
    assert_eq!(repeated.safe_view(), shared.safe_view());
    Ok(())
}

#[test]
fn manifest_and_safe_view_never_contain_configured_contact_values() -> Result<(), Box<dyn Error>> {
    let account = AccountId::parse(ACCOUNT_TEXT)?;
    let resource = ResourceId::parse(RESOURCE_TEXT)?;
    let report_resource = key(account.clone(), resource.clone())?;
    let contact_source = CONTACT_TEXT.as_bytes();
    let finding_source = CONTACT_TEXT.as_bytes();
    let finding = finding(finding_source, resource.as_str().as_bytes())?;
    let view = populated_view(&finding, &report_resource, contact_source)?;
    let accounts = [account];
    let resources = [resource];
    let contacts = [CONTACT_TEXT];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let shared = share_report(&view, &policy)?;
    assert_eq!(
        manifest_names(shared.manifest()),
        vec![
            "account_identifier",
            "resource_identifier",
            "contact_information"
        ]
    );
    let manifest = shared.manifest().to_json().to_string();
    let safe_view = shared.safe_view().to_string();
    for raw in [ACCOUNT_TEXT, RESOURCE_TEXT, CONTACT_TEXT] {
        assert!(!manifest.contains(raw));
        assert!(!safe_view.contains(raw));
    }
    assert!(!contains_bytes_recursive(
        shared.safe_view(),
        CONTACT_TEXT.as_bytes()
    ));
    Ok(())
}

#[test]
fn overlapping_account_and_contact_values_record_both_applied_categories()
-> Result<(), Box<dyn Error>> {
    let account_text = "123456789012";
    let contact_text = "345678";
    let account = AccountId::parse(account_text)?;
    let resource = ResourceId::parse(RESOURCE_TEXT)?;
    let report_resource = key(account.clone(), resource.clone())?;
    let source = [account_text.as_bytes(), b":", contact_text.as_bytes()].concat();
    let finding = finding(&source, resource.as_str().as_bytes())?;
    let view = populated_view(&finding, &report_resource, &source)?;
    let accounts = [account];
    let contacts = [contact_text];
    let policy = RedactionPolicy::new(&accounts, &[], &contacts);
    let shared = share_report(&view, &policy)?;
    assert_eq!(
        manifest_names(shared.manifest()),
        vec!["account_identifier", "contact_information"]
    );
    let serialized = shared.safe_view().to_string();
    assert!(!serialized.contains(account_text));
    assert!(!serialized.contains(contact_text));
    Ok(())
}

#[test]
fn actual_json_emission_matches_every_redaction_mask() -> Result<(), Box<dyn Error>> {
    for mask in 0_u8..8 {
        let shared = share_for_mask(mask)?;
        let expected = [
            (mask & 1 != 0).then_some("account_identifier"),
            (mask & 2 != 0).then_some("resource_identifier"),
            (mask & 4 != 0).then_some("contact_information"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        assert_eq!(manifest_names(shared.manifest()), expected);
        assert_eq!(shared.manifest().to_json(), json!({"redactions": expected}),);
    }
    Ok(())
}

#[test]
fn empty_real_share_boundary_has_explicit_empty_redaction_list() -> Result<(), Box<dyn Error>> {
    let view = ViewBuilder::new().finish();
    let policy = RedactionPolicy::new(&[], &[], &[]);
    let shared = share_report(&view, &policy)?;
    assert!(shared.manifest().is_empty());
    assert_eq!(shared.manifest().to_json(), json!({"redactions": []}));
    assert!(shared.safe_view().is_object());
    Ok(())
}

#[test]
fn rejected_policy_after_success_does_not_return_a_stale_manifest() -> Result<(), Box<dyn Error>> {
    let accepted = share_for_mask(3)?;
    assert_eq!(manifest_names(accepted.manifest()).len(), 2);
    let accepted_parts = accepted.clone().into_parts();
    assert_eq!(manifest_names(&accepted_parts.1).len(), 2);

    let account = AccountId::parse(ACCOUNT_TEXT)?;
    let resource = ResourceId::parse(RESOURCE_TEXT)?;
    let report_resource = key(account, resource.clone())?;
    let finding = finding(SOURCE, resource.as_str().as_bytes())?;
    let view = populated_view(&finding, &report_resource, SOURCE)?;
    let coverage_policy = RedactionPolicy::new(&[], &[], &[]).without_coverage();
    let coverage_result = share_report(&view, &coverage_policy);
    assert!(matches!(
        &coverage_result,
        Err(RedactionError::InvalidPolicy(_))
    ));
    let severity_policy = RedactionPolicy::new(&[], &[], &[]).without_finding_severity();
    let severity_result = share_report(&view, &severity_policy);
    assert!(matches!(
        &severity_result,
        Err(RedactionError::InvalidPolicy(_))
    ));
    assert_eq!(manifest_names(accepted.manifest()).len(), 2);
    let recovered = share_for_mask(0)?;
    assert!(recovered.manifest().is_empty());
    assert_eq!(recovered.manifest().to_json(), json!({"redactions": []}));
    assert_eq!(manifest_names(accepted.manifest()).len(), 2);
    Ok(())
}

#[test]
fn cost_requires_its_own_explicit_consent() -> Result<(), Box<dyn Error>> {
    let account = AccountId::parse(ACCOUNT_TEXT)?;
    let resource = ResourceId::parse(RESOURCE_TEXT)?;
    let report_resource = key(account.clone(), resource.clone())?;
    let finding = finding(SOURCE, resource.as_str().as_bytes())?;
    let view = populated_view(&finding, &report_resource, SOURCE)?;
    let denied = share_report(
        &view,
        &RedactionPolicy::new(&[account.clone()], &[resource.clone()], &[]),
    )?;
    let allowed_accounts = [account];
    let allowed_resources = [resource];
    let allowed_policy =
        RedactionPolicy::new(&allowed_accounts, &allowed_resources, &[]).with_cost_consent();
    let allowed = share_report(&view, &allowed_policy)?;
    let denied_json = denied.safe_view();
    let allowed_json = allowed.safe_view();
    assert!(!contains_key_recursive(&denied_json, "usd_micros"));
    assert!(!contains_key_recursive(&denied_json, "amount_basis"));
    assert!(contains_key_recursive(&allowed_json, "usd_micros"));
    assert!(contains_key_recursive(&allowed_json, "amount_basis"));
    assert_eq!(denied.manifest(), allowed.manifest());
    Ok(())
}

proptest! {
    #[test]
    fn actual_boundary_manifest_matches_every_applied_category(mask in 0u8..8) {
        let shared = match share_for_mask(mask) {
            Ok(shared) => shared,
            Err(error) => return Err(TestCaseError::fail(format!("fixed valid share view rejected: {error}"))),
        };
        let expected = [
            (mask & 1 != 0).then_some("account_identifier"),
            (mask & 2 != 0).then_some("resource_identifier"),
            (mask & 4 != 0).then_some("contact_information"),
        ].into_iter().flatten().collect::<Vec<_>>();
        prop_assert_eq!(manifest_names(shared.manifest()), expected);
        prop_assert_eq!(shared.manifest().is_empty(), mask == 0);
        let manifest = shared.manifest().to_json().to_string();
        let applied_account = mask & 1 != 0;
        let applied_resource = mask & 2 != 0;
        let applied_contact = mask & 4 != 0;
        let contact_text = CONTACT_TEXT.as_bytes();
        prop_assert!(!manifest.contains(ACCOUNT_TEXT));
        prop_assert!(!manifest.contains(RESOURCE_TEXT));
        prop_assert!(!manifest.contains(CONTACT_TEXT));
        prop_assert_eq!(contains_bytes_recursive(shared.safe_view(), contact_text), !applied_contact);
        prop_assert_eq!(contains_bytes_recursive(shared.safe_view(), ACCOUNT_TEXT.as_bytes()), !applied_account);
        prop_assert_eq!(contains_bytes_recursive(shared.safe_view(), RESOURCE_TEXT.as_bytes()), !applied_resource);
        prop_assert_eq!(shared.manifest().includes(RedactionCategory::ContactInformation), applied_contact);
    }
}
