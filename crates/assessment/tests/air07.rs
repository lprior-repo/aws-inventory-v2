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

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::json::encode;
use inventory_assessment::report::redaction::{
    AppliedRedactions, PolicyError, RedactionCategory, RedactionError, RedactionPolicy, share_view,
    share_view_json, share_view_with_ownership,
};
use inventory_core::inventory::{AccountId, ResourceId, ResourceKey};
use proptest::prelude::*;

#[path = "../test_support/tests_mqr_support.rs"]
mod tests_mqr_support;
use tests_mqr_support::ec2_resource as resource;

fn finding(subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"1",
            subject_key: subject,
            evidence_source: b"contact-private@example.test",
            evidence_reference: EvidenceReference::from_bytes([7; 32]),
            period: 1,
            envelope: Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
                context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
                coverage_class: CoverageClass::Fresh,
                reason_code: ReasonCode::None,
                observed_at_ms: 1_735_689_600_000,
                confidence_permille: 900,
                amount_basis: AmountBasis::Gross { usd_micros: 125 },
            })?,
        },
    )?)
}

fn stale_finding(subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"1",
            subject_key: subject,
            evidence_source: b"contact-private@example.test",
            evidence_reference: EvidenceReference::from_bytes([7; 32]),
            period: 1,
            envelope: Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
                context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
                coverage_class: CoverageClass::Stale,
                reason_code: ReasonCode::StaleWindow,
                observed_at_ms: 1_735_689_600_000,
                confidence_permille: 900,
                amount_basis: AmountBasis::Gross { usd_micros: 125 },
            })?,
        },
    )?)
}

fn add_coverage_section<'a>(
    builder: &mut ViewBuilder<'a>,
    id: &'a str,
    coverage: &'a [ResourceCoverageEvidence<'a>],
) -> Result<(), Box<dyn Error>> {
    let count = u32::try_from(coverage.len())?;
    let sources = coverage
        .iter()
        .map(|row| (row.resource(), row.evidence_source()))
        .collect::<Vec<_>>();
    builder.add_section(SectionInput {
        id,
        status: if coverage.is_empty() {
            SectionStatus::Unavailable
        } else {
            SectionStatus::Partial
        },
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: count,
            observed: count,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &sources,
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    Ok(())
}
fn report<'a>(
    key: &'a ResourceKey,
    finding: &'a Finding,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        finding.evidence_source(),
    )];
    let sources = [
        (key, finding.evidence_source()),
        (key, b"source-contact@example.test".as_slice()),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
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
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &sources,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn redaction_policy<'a>(
    accounts: &'a [AccountId],
    resources: &'a [ResourceId],
    contacts: &'a [&'a str],
) -> RedactionPolicy<'a> {
    RedactionPolicy::new(accounts, resources, contacts)
}

fn empty_policy() -> RedactionPolicy<'static> {
    RedactionPolicy::new(&[], &[], &[])
}

fn byte_array(value: &serde_json::Value) -> Result<Vec<u8>, Box<dyn Error>> {
    value
        .as_array()
        .ok_or("expected encoded byte array")?
        .iter()
        .map(|item_value| {
            item_value
                .as_u64()
                .and_then(|byte| u8::try_from(byte).ok())
                .ok_or_else(|| "invalid encoded byte".into())
        })
        .collect()
}

fn assert_no_sensitive_values(
    root: &serde_json::Value,
    configured: &[&str],
) -> Result<(), Box<dyn Error>> {
    let mut pending = vec![root];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::String(text) => {
                for needle in configured {
                    assert!(!text.contains(needle));
                }
            }
            serde_json::Value::Array(items) => {
                if let Ok(bytes) = byte_array(value) {
                    for needle in configured {
                        assert!(
                            !bytes
                                .windows(needle.len())
                                .any(|window| window == needle.as_bytes())
                        );
                    }
                } else {
                    pending.extend(items);
                }
            }
            serde_json::Value::Object(fields) => pending.extend(fields.values()),
            serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {
            }
        }
    }
    Ok(())
}

#[test]
fn ownership_rows_stay_aligned_after_empty_and_multirow_sections() -> Result<(), Box<dyn Error>> {
    let prefix_a = resource("i-prefix-a")?;
    let prefix_b = resource("i-prefix-b")?;
    let inventory_a = resource("i-inventory-a")?;
    let inventory_b = resource("i-inventory-b")?;
    let prefix = [
        ResourceCoverageEvidence::new(&prefix_a, Eligibility::Eligible, true, b"source"),
        ResourceCoverageEvidence::new(&prefix_b, Eligibility::Eligible, true, b"source"),
    ];
    let inventory = [
        ResourceCoverageEvidence::new(&inventory_a, Eligibility::Eligible, true, b"source"),
        ResourceCoverageEvidence::new(&inventory_b, Eligibility::Eligible, true, b"source"),
    ];
    let mut builder = ViewBuilder::new();
    add_coverage_section(&mut builder, "0-empty", &[])?;
    add_coverage_section(&mut builder, "a-prefix", &prefix)?;
    add_coverage_section(&mut builder, "inventory", &inventory)?;
    let view = builder.finish();
    let bindings = [
        (&inventory_b, Some("team-b")),
        (&inventory_a, Some("team-a")),
    ];
    let safe = share_view_with_ownership(&view, &empty_policy(), &bindings)?;
    let rows = safe.resources().collect::<Vec<_>>();
    assert_eq!(rows.len(), 4);
    for row in rows {
        let owner = row
            .ownership_bindings()
            .next()
            .and_then(|binding| binding.owner());
        match row.section_id() {
            Some("a-prefix") => assert_eq!(owner, None),
            Some("inventory") => {
                let expected = match row.resource_id() {
                    Some("i-inventory-a") => Some("team-a"),
                    Some("i-inventory-b") => Some("team-b"),
                    _ => None,
                };
                assert_eq!(owner, expected);
            }
            _ => return Err("unexpected ownership row".into()),
        }
    }
    Ok(())
}

#[test]
fn share_projection_redacts_identifiers_preserving_counts_findings_and_coverage()
-> Result<(), Box<dyn Error>> {
    let key = resource("i-private-123")?;
    let finding = finding(b"i-private-123")?;
    let view = report(&key, &finding)?;
    let baseline = encode(&view)?;
    let original: serde_json::Value = serde_json::from_str(&baseline)?;
    assert!(
        original["sections"][0]["findings"][0]["subject_key"]
            .as_array()
            .is_some_and(
                |bytes| bytes.windows("i-private-123".len()).any(|window| window
                    .iter()
                    .zip(b"i-private-123")
                    .all(|(value, byte)| value.as_u64() == Some(u64::from(*byte))))
            )
    );
    assert!(
        original["sections"][0]["findings"][0]["evidence_source"]
            .as_array()
            .is_some_and(
                |bytes| bytes
                    .windows("contact-private@example.test".len())
                    .any(|window| window
                        .iter()
                        .zip(b"contact-private@example.test")
                        .all(|(value, byte)| value.as_u64() == Some(u64::from(*byte))))
            )
    );
    assert!(
        original["sections"][0]["source_links"]
            .as_array()
            .is_some_and(
                |links| links.get(1).is_some_and(|link| link["evidence_source"]
                    .as_array()
                    .is_some_and(
                        |bytes| bytes
                            .windows("source-contact@example.test".len())
                            .any(|window| window
                                .iter()
                                .zip(b"source-contact@example.test")
                                .all(|(value, byte)| value.as_u64() == Some(u64::from(*byte))))
                    ))
            )
    );
    let account = [AccountId::parse("123456789012")?];
    let resource_id = [ResourceId::parse("i-private-123")?];
    let contacts = [
        "contact-private@example.test",
        "source-contact@example.test",
    ];
    let policy = redaction_policy(&account, &resource_id, &contacts);
    let safe = share_view(&view, &policy)?;
    let (shared_json, shared_categories) = share_view_json(&view, &policy)?;
    assert_eq!(safe.json(), shared_json);
    assert_eq!(shared_categories.category_mask(), 7);
    let value = safe.safe_view();
    let safe_value: serde_json::Value = serde_json::from_str(&shared_json)?;
    assert_eq!(
        original["sections"][0]["coverage"]["resources"][0]["resource"]["account"],
        "123456789012"
    );
    assert_eq!(
        original["sections"][0]["coverage"]["resources"][0]["resource"]["id"],
        "i-private-123"
    );
    assert_eq!(
        original["sections"][0]["findings"][0]["resource"]["account"],
        "123456789012"
    );
    assert_eq!(
        original["sections"][0]["findings"][0]["resource"]["id"],
        "i-private-123"
    );
    let configured = [
        "123456789012",
        "i-private-123",
        "contact-private@example.test",
        "source-contact@example.test",
        "aws/123456789012",
    ];
    assert_no_sensitive_values(&safe_value, &configured)?;
    let original_bytes = [
        (
            &original["sections"][0]["findings"][0]["subject_key"],
            b"i-private-123".as_slice(),
        ),
        (
            &original["sections"][0]["findings"][0]["evidence_source"],
            b"contact-private@example.test".as_slice(),
        ),
        (
            &original["sections"][0]["source_links"][1]["evidence_source"],
            b"source-contact@example.test".as_slice(),
        ),
        (
            &original["sections"][0]["findings"][0]["envelope"]["context"]["scope"]["id"],
            b"aws/123456789012".as_slice(),
        ),
    ];
    for (encoded, needle) in original_bytes {
        assert!(
            byte_array(encoded)?
                .windows(needle.len())
                .any(|window| window == needle)
        );
    }
    let safe_bytes = [
        &safe_value["sections"][0]["findings"][0]["subject_key"],
        &safe_value["sections"][0]["findings"][0]["rule_id"],
        &safe_value["sections"][0]["findings"][0]["rule_version"],
        &safe_value["sections"][0]["findings"][0]["provenance"][0]["source"],
        &safe_value["sections"][0]["findings"][0]["envelope"]["context"]["scope"]["id"],
    ];
    for encoded in safe_bytes {
        let bytes = byte_array(encoded)?;
        for needle in configured {
            assert!(
                !bytes
                    .windows(needle.len())
                    .any(|window| window == needle.as_bytes())
            );
        }
    }
    assert_eq!(
        safe_value["sections"][0]["findings"][0]["evidence_source"],
        serde_json::json!({"state": "available"})
    );
    assert_eq!(
        safe_value["sections"][0]["source_links"][0]["evidence_source"],
        serde_json::json!({"state": "available"})
    );
    assert_eq!(
        value["sections"][0]["coverage"]["eligible_resources"]["eligible"],
        1
    );
    assert_eq!(
        value["sections"][0]["coverage"]["eligible_resources"]["observed"],
        1
    );
    assert_eq!(
        value["sections"][0]["findings"].as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(
        original["sections"][0]["findings"][0]["rank"],
        safe_value["sections"][0]["findings"][0]["rank"]
    );
    assert_eq!(
        original["sections"][0]["findings"][0]["rule_id"],
        safe_value["sections"][0]["findings"][0]["rule_id"]
    );
    assert_eq!(
        original["sections"][0]["findings"][0]["rule_version"],
        safe_value["sections"][0]["findings"][0]["rule_version"]
    );
    assert!(safe_value["sections"][0]["findings"][0]["stable_id"].is_null());
    assert!(
        safe_value["sections"][0]["findings"][0]["provenance"][0]["evidence_reference"].is_null()
    );
    let safe_finding = safe.findings().next().ok_or("missing redacted finding")?;
    let report_local_id = safe_finding
        .report_local_id()
        .ok_or("missing local ordinal")?;
    assert_eq!(
        safe_value["sections"][0]["findings"][0]["report_local_id"],
        report_local_id
    );
    assert_eq!(
        safe_value["sections"][0]["findings"][0]["provenance"][0]["report_local_id"],
        report_local_id
    );
    let source_finding = view.findings().next().ok_or("missing source finding")?;
    assert!(safe.finding_matches(
        report_local_id,
        source_finding.finding(),
        source_finding.resource(),
        source_finding.rank(),
    ));
    assert!(!safe.finding_matches(
        report_local_id.saturating_add(1),
        source_finding.finding(),
        source_finding.resource(),
        source_finding.rank(),
    ));
    assert!(!safe.finding_matches(
        report_local_id,
        source_finding.finding(),
        source_finding.resource(),
        source_finding.rank().saturating_add(1),
    ));
    let current_owner = "team-inventory";
    let current_bindings = [(&key, Some(current_owner))];
    let current_view = share_view_with_ownership(&view, &empty_policy(), &current_bindings)?;
    let current_row = current_view
        .inventory_resources()
        .next()
        .ok_or("missing public inventory row")?;
    assert_eq!(current_row.resource_id(), Some("i-private-123"));
    assert_eq!(
        current_row
            .ownership_bindings()
            .next()
            .and_then(|binding| binding.owner()),
        Some(current_owner)
    );
    assert_eq!(value["sections"][0]["coverage_complete"], false);
    assert_eq!(value["sections"][0]["status"], "partial");
    assert!(
        safe.applied_redactions()
            .includes(RedactionCategory::AccountIdentifier)
    );
    assert!(
        safe.applied_redactions()
            .includes(RedactionCategory::ResourceIdentifier)
    );
    assert!(
        safe.applied_redactions()
            .includes(RedactionCategory::ContactInformation)
    );
    let overlap_policy = redaction_policy(&account, &resource_id, &["345678"]);
    let overlap = share_view(&view, &overlap_policy)?;
    assert!(
        overlap
            .applied_redactions()
            .includes(RedactionCategory::AccountIdentifier)
    );
    assert!(
        overlap
            .applied_redactions()
            .includes(RedactionCategory::ContactInformation)
    );
    let mut next_overlap_policy = redaction_policy(&account, &resource_id, &["345678"]);
    next_overlap_policy = next_overlap_policy.with_cost_consent();
    let with_cost = share_view(&view, &next_overlap_policy)?;
    let resolved_safe_finding = with_cost.findings().next().ok_or("missing safe finding")?;
    assert_eq!(resolved_safe_finding.amount_basis(), Some("gross"));
    assert_eq!(resolved_safe_finding.amount_micros(), Some(125));
    assert_eq!(resolved_safe_finding.report_local_id(), Some(0));
    assert_eq!(resolved_safe_finding.rank(), Some(1));
    assert!(with_cost.safe_view()["sections"][0]["findings"][0]["stable_id"].is_null());
    let owner = "team-private@example.test";
    let owner_bindings = [(&key, Some(owner))];
    let owner_contacts = [owner];
    let owner_policy = redaction_policy(&account, &resource_id, &owner_contacts);
    let ownership = share_view_with_ownership(&view, &owner_policy, &owner_bindings)?;
    let owner_row = ownership
        .inventory_resources()
        .next()
        .ok_or("missing owner row")?;
    let owner_binding = owner_row
        .ownership_bindings()
        .next()
        .ok_or("missing safe owner binding")?;
    assert!(owner_binding.resolved());
    assert_eq!(owner_binding.owner(), None);
    assert!(!ownership.json().contains(owner));
    let unresolved_bindings = [(&key, None)];
    let unresolved = share_view_with_ownership(&view, &empty_policy(), &unresolved_bindings)?;
    let unresolved_row = unresolved
        .inventory_resources()
        .next()
        .ok_or("missing unresolved row")?;
    let unresolved_binding = unresolved_row
        .ownership_bindings()
        .next()
        .ok_or("missing unresolved binding")?;
    assert!(!unresolved_binding.resolved());
    assert_eq!(unresolved_binding.owner(), None);
    assert!(matches!(
        share_view_with_ownership(&view, &empty_policy(), &[]),
        Err(RedactionError::OwnerBindingMissing)
    ));
    let other_key = resource("i-other-999")?;
    let unmatched = [(&other_key, Some("safe-team"))];
    assert!(matches!(
        share_view_with_ownership(&view, &empty_policy(), &unmatched),
        Err(RedactionError::OwnerBindingUnmatched)
    ));
    let rows = safe.inventory_resources().collect::<Vec<_>>();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].section_status(), Some("partial"));
    assert_eq!(rows[0].coverage_status(), Some("incomplete"));
    assert!(rows[0].evidence_available());
    let first_section = safe.sections().next().ok_or("missing public section")?;
    assert_eq!(first_section.id(), Some("inventory"));
    Ok(())
}

#[test]
fn invalid_policies_are_rejected_after_valid_success_without_stale_result()
-> Result<(), Box<dyn Error>> {
    let key = resource("i-private-123")?;
    let finding = finding(b"i-private-123")?;
    let view = report(&key, &finding)?;
    let accounts = [AccountId::parse("123456789012")?];
    let no_resources = [];
    let no_contacts = [];
    let policy = redaction_policy(&accounts, &no_resources, &no_contacts).with_cost_consent();
    let (valid_json, valid_categories) = share_view_json(&view, &policy)?;
    let valid_value: serde_json::Value = serde_json::from_str(&valid_json)?;
    assert_eq!(
        valid_value["sections"][0]["coverage"]["eligible_resources"]["observed"],
        1
    );
    assert_eq!(
        valid_value["sections"][0]["coverage"]["resources"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        valid_value["sections"][0]["findings"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        valid_value["sections"][0]["findings"][0]["envelope"]["amount_basis"]["state"],
        "gross"
    );
    assert_eq!(valid_value["sections"][0]["coverage_complete"], false);
    assert_eq!(valid_categories.category_mask(), 1);
    let coverage_result = share_view_json(&view, &policy.without_coverage());
    assert!(matches!(
        coverage_result,
        Err(RedactionError::InvalidPolicy(
            PolicyError::CoverageRemovalForbidden
        ))
    ));
    let (recovered_json, recovered_categories) = share_view_json(&view, &policy)?;
    assert_eq!(recovered_json, valid_json);
    assert_eq!(recovered_categories, valid_categories);
    assert!(recovered_json.contains("\"coverage_complete\":false"));
    let severity_result = share_view_json(&view, &policy.without_finding_severity());
    assert!(matches!(
        severity_result,
        Err(RedactionError::InvalidPolicy(
            PolicyError::FindingSeverityRemovalForbidden
        ))
    ));
    assert!(valid_json.contains("\"findings\":[{"));
    Ok(())
}

#[test]
fn repeated_exact_source_occurrences_cannot_alias_local_ordinals() -> Result<(), Box<dyn Error>> {
    let key = resource("i-private-123")?;
    let finding = finding(b"i-private-123")?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        finding.evidence_source(),
    )];
    let source_links = [(&key, finding.evidence_source())];
    let findings = [&finding];
    let input = |id| SectionInput {
        id,
        status: SectionStatus::Partial,
        findings: &findings,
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
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    };
    let mut builder = ViewBuilder::new();
    builder.add_section(input("inventory"))?;
    builder.add_section(input("retired"))?;
    let view = builder.finish();
    let accounts = [AccountId::parse("123456789012")?];
    let safe = share_view(&view, &redaction_policy(&accounts, &[], &[]))?;
    let source = view.findings().next().ok_or("missing source finding")?;
    assert_eq!(safe.findings().count(), 2);
    assert_eq!(
        safe.findings().next().and_then(|row| row.report_local_id()),
        Some(0)
    );
    assert!(!safe.finding_matches(0, source.finding(), source.resource(), source.rank()));
    assert!(!safe.finding_matches(1, source.finding(), source.resource(), source.rank()));
    Ok(())
}

#[test]
fn findings_that_differ_only_in_coverage_keep_their_own_local_ids() -> Result<(), Box<dyn Error>> {
    let key = resource("i-private-123")?;
    let fresh = finding(b"i-private-123")?;
    let stale = stale_finding(b"i-private-123")?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        fresh.evidence_source(),
    )];
    let source_links = [(&key, fresh.evidence_source())];
    let mut builder = ViewBuilder::new();
    for (id, findings) in [("inventory", &[&fresh]), ("retired", &[&stale])] {
        builder.add_section(SectionInput {
            id,
            status: SectionStatus::Partial,
            findings,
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
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        })?;
    }
    let view = builder.finish();
    let accounts = [AccountId::parse("123456789012")?];
    let safe = share_view(&view, &redaction_policy(&accounts, &[], &[]))?;
    let sources: Vec<_> = view.findings().collect();
    assert_eq!(
        sources
            .iter()
            .map(|source| source.rank())
            .collect::<Vec<_>>(),
        [1, 1]
    );
    for (local_id, source) in (0_u32..).zip(&sources) {
        assert!(safe.finding_matches(local_id, source.finding(), source.resource(), source.rank()));
    }
    Ok(())
}

#[test]
fn empty_identifier_policy_preserves_projection_and_cost_needs_consent()
-> Result<(), Box<dyn Error>> {
    let key = resource("i-private-123")?;
    let finding = finding(b"i-private-123")?;
    let view = report(&key, &finding)?;
    let private = encode(&view)?;
    let resolved_private: serde_json::Value = serde_json::from_str(&private)?;
    let empty = redaction_policy(&[], &[], &[]);
    let safe = share_view(&view, &empty.with_cost_consent())?;
    assert!(safe.cost_consent());
    let safe_value: serde_json::Value = serde_json::from_str(safe.json())?;
    assert_eq!(safe_value, resolved_private);
    let safe_finding = safe
        .findings()
        .next()
        .ok_or("missing empty-policy finding")?;
    assert_eq!(safe_finding.report_local_id(), None);
    let source_finding = view.findings().next().ok_or("missing source finding")?;
    assert!(safe.finding_matches(
        0,
        source_finding.finding(),
        source_finding.resource(),
        source_finding.rank(),
    ));
    assert_eq!(safe.applied_redactions(), AppliedRedactions::default());
    let without_consent = share_view(&view, &empty)?;
    assert!(!without_consent.json().contains("\"amount_basis\""));
    assert!(!without_consent.json().contains("\"usd_micros\""));
    Ok(())
}

#[test]
fn text_that_already_holds_the_marker_is_still_redacted() -> Result<(), Box<dyn Error>> {
    let key = resource("i-private-123")?;
    let finding = finding(b"i-private-123")?;
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "[redacted] account 123456789012",
        status: SectionStatus::Partial,
        findings: &[&finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &[ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            finding.evidence_source(),
        )],
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(&key, finding.evidence_source())],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let view = builder.finish();
    let accounts = [AccountId::parse("123456789012")?];
    let safe = share_view(&view, &redaction_policy(&accounts, &[], &[]))?;
    let value: serde_json::Value = serde_json::from_str(safe.json())?;
    assert_eq!(value["sections"][0]["id"], "[redacted] account [redacted]");
    assert_no_sensitive_values(&value, &["123456789012"])
}

#[test]
fn configured_identifier_colliding_with_coverage_code_preserves_observations()
-> Result<(), Box<dyn Error>> {
    let key = resource("stale")?;
    let finding = stale_finding(b"stale")?;
    let view = report(&key, &finding)?;
    let coverage_code = [ResourceId::parse("stale")?];
    let policy = redaction_policy(&[], &coverage_code, &[]);
    let safe = share_view(&view, &policy)?;
    let value: serde_json::Value = serde_json::from_str(safe.json())?;
    let finding_ref = &value["sections"][0]["findings"][0];
    assert_eq!(finding_ref["envelope"]["coverage"], "stale");
    assert_eq!(
        finding_ref["provenance"][0]["observation"]["coverage"],
        "stale"
    );
    assert_eq!(finding_ref["resource"]["id"], "[redacted]");
    assert!(
        safe.applied_redactions()
            .includes(RedactionCategory::ResourceIdentifier)
    );
    Ok(())
}
#[test]
fn sharing_never_promotes_unverified_evidence() -> Result<(), Box<dyn Error>> {
    let key = resource("i-private-123")?;
    let finding = stale_finding(b"i-private-123")?;
    let view = report(&key, &finding)?;
    let accounts = [AccountId::parse("123456789012")?];
    let resource_ids = [ResourceId::parse("i-private-123")?];
    let contacts = ["contact-private@example.test"];
    let policy = redaction_policy(&accounts, &resource_ids, &contacts);
    let (shared, _) = share_view_json(&view, &policy)?;
    let resolved_shared: serde_json::Value = serde_json::from_str(&shared)?;
    assert_eq!(resolved_shared["is_green"], false);
    assert_eq!(resolved_shared["sections"][0]["coverage_complete"], false);
    assert_eq!(
        resolved_shared["sections"][0]["findings"][0]["envelope"]["coverage"],
        "stale"
    );
    assert_eq!(
        resolved_shared["sections"][0]["findings"][0]["envelope"]["next_action"],
        "refresh"
    );
    Ok(())
}

proptest! {
    #[test]
    fn configured_resource_identifiers_never_escape(suffix in "[a-z0-9-]{1,20}") {
        let result = (|| -> Result<bool, Box<dyn Error>> {
            let identifier = format!("i-{suffix}");
            let key = resource(&identifier)?;
            let finding = finding(identifier.as_bytes())?;
            let view = report(&key, &finding)?;
            let resource_id = [ResourceId::parse(&identifier)?];
            let safe = share_view(&view, &redaction_policy(&[], &resource_id, &[]))?;
            Ok(!safe.json().contains(&identifier))
        })();
        prop_assert!(matches!(result, Ok(true)));
    }
}
