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
    FindingLog, ObservationInput, ReasonCode, ResourceScope,
};
use inventory_assessment::evidence::view::{
    FindingResourceBinding, MAX_FINDINGS, MAX_SCOPE_OUTCOMES, MAX_SECTION_ID_BYTES, MAX_SECTIONS,
    MAX_SOURCE_LINK_BYTES, MAX_SOURCE_LINKS, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, ScopeExplanation, ScopeOutcomeEvidence, SectionInput, SectionStatus,
    ViewBuilder, ViewError,
};
use inventory_assessment::report::json::{
    AssessmentJsonPublication, CoverageState, JsonError, decode, encode,
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};
use proptest::prelude::*;
use serde_json::value::RawValue;

fn finding(source: &[u8], subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    finding_with_context(
        source,
        subject,
        EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?,
        CoverageClass::Fresh,
        ReasonCode::None,
    )
}

fn partial_finding(source: &[u8], subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    finding_with_context(
        source,
        subject,
        EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?,
        CoverageClass::Partial,
        ReasonCode::PartialCoverage,
    )
}

fn known_zero_finding(source: &[u8], subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::KnownZero,
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: subject,
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([17; 32]),
            period: 17,
            envelope,
        },
    )?)
}

fn finding_with_context(
    source: &[u8],
    subject: &[u8],
    context: EvidenceContext,
    coverage: CoverageClass,
    reason: ReasonCode,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: if coverage == CoverageClass::NoCoverage {
            AmountBasis::Absent
        } else {
            AmountBasis::Gross {
                usd_micros: 125_000_000,
            }
        },
    })?;
    let evidence_reference = EvidenceReference::from_bytes([17; 32]);
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"2",
            subject_key: subject,
            evidence_source: source,
            evidence_reference,
            period: 17,
            envelope,
        },
    )?)
}

fn observation(source: &[u8], context: EvidenceContext) -> ObservationInput<'_> {
    ObservationInput {
        rule_id: b"aws.ec2.cost",
        rule_version: b"2",
        subject_key: b"i-0abc1234",
        evidence_source: source,
        evidence_reference: EvidenceReference::from_bytes([17; 32]),
        period: 17,
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    }
}

fn resource_key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    resource_key_in_region("us-east-1", id)
}

fn resource_key_in_region(region: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    resource_key_in_account_and_region("123456789012", region, id)
}

fn resource_key_in_account_and_region(
    account: &str,
    region: &str,
    id: &str,
) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn scope_key(
    region: &str,
    operation: &str,
    parent: Option<ResourceKey>,
) -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse(region)?,
        ServiceId::parse("ec2")?,
        OperationId::parse(operation)?,
        parent,
    )?)
}

fn json_for_finding(finding: &Finding, status: SectionStatus) -> Result<String, Box<dyn Error>> {
    let source = finding.evidence_source();
    let subject = std::str::from_utf8(finding.subject_key())?;
    let key = resource_key(subject)?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "json-consumer",
        status,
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
        source_links: &[(&key, source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(encode(&builder.finish())?)
}

#[test]
fn offline_json_publication_rejects_adverse_input_without_stale_success_and_recovers()
-> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let key = resource_key("i-0abc1234")?;
    let unknown_resources = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Unknown,
        false,
        source,
    )];
    let scope = scope_key("us-east-1", "DescribeInstances", Some(key.clone()))?;
    let partial_scope = [ScopeOutcomeEvidence::new(
        &scope,
        ScopeOutcome::Partial,
        source,
    )];
    let explanation = [ScopeExplanation::new(
        ScopeOutcome::Partial,
        &scope,
        source,
        b"scope remains partial",
    )];
    let partial = finding_with_context(
        source,
        b"i-0abc1234",
        EvidenceContext::known(Eligibility::Unknown, b"aws/account-a")?,
        CoverageClass::Partial,
        ReasonCode::PartialCoverage,
    )?;
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "unknown-coverage",
        status: SectionStatus::Partial,
        findings: &[&partial],
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        resource_coverage: &unknown_resources,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &partial_scope,
        source_links: &[(&key, source)],
        scope_explanations: &explanation,
        observed_at_ms: 7,
    })?;
    let view = builder.finish();
    let accepted_wire = encode(&view)?;
    let mut publication = AssessmentJsonPublication::new();
    publication.publish_view(&view)?;
    assert!(publication.published().is_some());
    assert!(publication.published_json().is_some());
    publication.republish(&accepted_wire)?;
    let accepted = publication
        .published()
        .ok_or("missing published assessment")?;
    let section = accepted
        .sections()
        .first()
        .ok_or("missing published section")?;
    assert_eq!(section["id"], "unknown-coverage");
    assert_eq!(section["status"], "partial");
    assert_eq!(section["coverage"]["unknown_resources"], 1);
    assert_eq!(section["coverage"]["partial_scopes"], 1);
    assert_eq!(section["findings"].as_array().map(Vec::len), Some(1));
    assert_eq!(section["findings"][0]["envelope"]["coverage"], "partial");
    assert_eq!(section["coverage"]["scopes"][0]["outcome"], "partial");
    assert!(!accepted.is_green());
    for field in ["eligible_resources", "default_resources", "expected_scopes"] {
        assert!(section["coverage"][field].is_null());
    }
    let canonical = publication
        .published_json()
        .ok_or("validated report was not published")?
        .to_owned();
    assert!(canonical.contains(r#""eligible_resources":null"#));
    assert!(canonical.starts_with(r#"{"coverage_state":"reported","historical_sections":[],"is_green":false,"schema_version":1,"sections":[{"coverage""#));

    let mut unsupported: serde_json::Value = serde_json::from_str(&accepted_wire)?;
    unsupported["schema_version"] = 2.into();
    assert!(matches!(
        publication.republish(&unsupported.to_string()),
        Err(JsonError::UnsupportedSchemaVersion { version: 2 }),
    ));
    assert!(publication.published().is_none());
    assert!(publication.published_json().is_none());
    assert!(matches!(
        publication.republish("{broken-json"),
        Err(JsonError::Serde(_)),
    ));
    assert!(publication.published().is_none());
    assert!(publication.published_json().is_none());

    publication.republish(&accepted_wire)?;
    assert_eq!(
        publication
            .published()
            .and_then(|report| report.sections().first())
            .map(|item_section| &item_section["coverage"]["unknown_resources"]),
        Some(&serde_json::json!(1)),
    );
    assert_eq!(publication.published_json(), Some(canonical.as_str()));
    Ok(())
}

#[test]
fn empty_view_republishes_with_explicit_empty_coverage() -> Result<(), Box<dyn Error>> {
    let empty = encode(&ViewBuilder::new().finish())?;
    let mut publication = AssessmentJsonPublication::new();
    let report = publication.republish(&empty)?;
    assert_eq!(report.coverage_state(), &CoverageState::Empty);
    assert!(report.sections().is_empty());
    assert!(report.historical_sections().is_empty());
    assert!(!report.is_green());
    let canonical = publication
        .published_json()
        .ok_or("empty report was not published")?;
    let decoded = decode(canonical)?;
    assert_eq!(decoded.coverage_state(), &CoverageState::Empty);
    assert!(decoded.sections().is_empty());
    assert!(!decoded.is_green());
    Ok(())
}

#[test]
fn json_decoder_rejects_context_mismatch_before_green_promotion() -> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let valid_green = json_for_finding(&finding(source, b"i-0abc1234")?, SectionStatus::Complete)?;
    assert!(decode(&valid_green)?.is_green());
    let partial = json_for_finding(
        &partial_finding(source, b"i-0abc1234")?,
        SectionStatus::Partial,
    )?;
    assert!(!decode(&partial)?.is_green());

    let mut adverse: serde_json::Value = serde_json::from_str(&partial)?;
    let section = &mut adverse["sections"][0];
    section["status"] = serde_json::json!("complete");
    section["is_green"] = serde_json::json!(true);
    section["coverage_complete"] = serde_json::json!(true);
    section["findings"][0]["envelope"]["coverage"] = serde_json::json!("fresh");
    section["findings"][0]["envelope"]["reason"] = serde_json::json!("none");
    section["findings"][0]["envelope"]["next_action"] = serde_json::json!("assess");
    section["findings"][0]["envelope"]["context"]["scope"]["id"] =
        serde_json::json!(b"aws/account-b".to_vec());
    section["findings"][0]["provenance"][0]["observation"]["coverage"] = serde_json::json!("fresh");
    section["findings"][0]["provenance"][0]["observation"]["reason"] = serde_json::json!("none");
    section["findings"][0]["provenance"][0]["observation"]["next_action"] =
        serde_json::json!("assess");
    adverse["is_green"] = serde_json::json!(true);
    assert_eq!(
        decode(&adverse.to_string()),
        Err(JsonError::InvalidField("provenance")),
    );
    let recovered = decode(&valid_green)?;
    assert!(recovered.is_green());
    assert_eq!(
        recovered.sections()[0]["findings"][0]["envelope"]["context"]["scope"]["id"],
        serde_json::json!(b"aws/account-a".to_vec()),
    );
    Ok(())
}

#[test]
fn json_decoder_derives_stale_action_and_rejects_forged_guidance() -> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let stale = finding_with_context(
        source,
        b"i-0abc1234",
        EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?,
        CoverageClass::Stale,
        ReasonCode::StaleWindow,
    )?;
    let valid = json_for_finding(&stale, SectionStatus::Partial)?;
    let decoded = decode(&valid)?;
    assert!(!decoded.is_green());
    assert_eq!(
        decoded.sections()[0]["findings"][0]["envelope"]["next_action"],
        "refresh",
    );

    let mut adverse: serde_json::Value = serde_json::from_str(&valid)?;
    adverse["sections"][0]["findings"][0]["envelope"]["next_action"] = serde_json::json!("assess");
    adverse["sections"][0]["findings"][0]["provenance"][0]["observation"]["next_action"] =
        serde_json::json!("assess");
    assert_eq!(
        decode(&adverse.to_string()),
        Err(JsonError::InvalidField("next_action")),
    );
    let recovered = decode(&valid)?;
    assert!(!recovered.is_green());
    assert_eq!(
        recovered.sections()[0]["findings"][0]["envelope"]["next_action"],
        "refresh",
    );

    let mut future_action: serde_json::Value = serde_json::from_str(&valid)?;
    future_action["sections"][0]["findings"][0]["envelope"]["next_action"] =
        serde_json::json!("future_action");
    future_action["sections"][0]["findings"][0]["provenance"][0]["observation"]["next_action"] =
        serde_json::json!("future_action");
    let decoded_future = decode(&future_action.to_string())?;
    assert_eq!(
        decoded_future.sections()[0]["findings"][0]["envelope"]["next_action"],
        "future_action",
    );

    future_action["sections"][0]["findings"][0]["envelope"]["coverage"] =
        serde_json::json!("future_coverage");
    future_action["sections"][0]["findings"][0]["provenance"][0]["observation"]["coverage"] =
        serde_json::json!("future_coverage");
    future_action["sections"][0]["findings"][0]["envelope"]["next_action"] =
        serde_json::json!("assess");
    future_action["sections"][0]["findings"][0]["provenance"][0]["observation"]["next_action"] =
        serde_json::json!("assess");
    assert_eq!(
        decode(&future_action.to_string()),
        Err(JsonError::InvalidField("next_action")),
    );
    future_action["sections"][0]["findings"][0]["envelope"]["reason"] =
        serde_json::json!("stale_window");
    future_action["sections"][0]["findings"][0]["provenance"][0]["observation"]["reason"] =
        serde_json::json!("stale_window");
    future_action["sections"][0]["findings"][0]["envelope"]["next_action"] =
        serde_json::json!("future_action");
    future_action["sections"][0]["findings"][0]["provenance"][0]["observation"]["next_action"] =
        serde_json::json!("future_action");
    let decoded_future_coverage = decode(&future_action.to_string())?;
    let roundtrip_future_coverage = decode(&decoded_future_coverage.clone().into_json_string()?)?;
    assert_eq!(
        roundtrip_future_coverage.sections()[0]["findings"][0]["envelope"]["coverage"],
        "future_coverage",
    );
    assert_eq!(
        roundtrip_future_coverage.sections()[0]["findings"][0]["envelope"]["next_action"],
        "future_action",
    );
    Ok(())
}

#[test]
fn json_consumer_rejects_unknown_green_coverage_duplicate_active_ids_and_recovers()
-> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let complete = json_for_finding(&finding(source, b"i-0abc1234")?, SectionStatus::Complete)?;
    let recovered_active = decode(&complete)?;
    assert!(recovered_active.is_green());
    let mut forged_coverage: serde_json::Value = serde_json::from_str(&complete)?;
    forged_coverage["coverage_state"] = serde_json::json!("future_partial");
    assert_eq!(
        decode(&forged_coverage.to_string()),
        Err(JsonError::InvalidField("is_green")),
    );
    assert_eq!(decode(&complete)?, recovered_active);

    let mut duplicate_active: serde_json::Value = serde_json::from_str(&complete)?;
    let section = duplicate_active["sections"][0].clone();
    duplicate_active["sections"]
        .as_array_mut()
        .ok_or("sections was not an array")?
        .push(section.clone());
    assert_eq!(
        decode(&duplicate_active.to_string()),
        Err(JsonError::InvalidField("id")),
    );
    assert_eq!(decode(&complete)?, recovered_active);

    let mut duplicate_history: serde_json::Value = serde_json::from_str(&complete)?;
    duplicate_history["historical_sections"] = serde_json::json!([section.clone()]);
    let decoded_history = decode(&duplicate_history.to_string())?;
    assert_eq!(decoded_history.historical_sections().len(), 1);
    assert_eq!(decoded_history.sections().len(), 1);
    assert!(decoded_history.is_green());

    duplicate_history["historical_sections"] = serde_json::json!([section.clone(), section]);
    let owned_decoded_history = decode(&duplicate_history.to_string())?;
    assert_eq!(owned_decoded_history.historical_sections().len(), 2);
    assert!(owned_decoded_history.is_green());

    let partial = json_for_finding(
        &partial_finding(source, b"i-0abc1234")?,
        SectionStatus::Partial,
    )?;
    let mut future_partial: serde_json::Value = serde_json::from_str(&partial)?;
    future_partial["coverage_state"] = serde_json::json!("future_partial");
    let decoded_partial = decode(&future_partial.to_string())?;
    assert!(!decoded_partial.is_green());
    assert_eq!(
        decoded_partial.coverage_state(),
        &inventory_assessment::report::json::CoverageState::Unknown("future_partial".to_owned()),
    );
    let roundtrip = decode(&decoded_partial.clone().into_json_string()?)?;
    assert!(!roundtrip.is_green());
    assert_eq!(roundtrip.coverage_state(), decoded_partial.coverage_state());

    assert!(decode(&complete)?.is_green());
    Ok(())
}

#[test]
fn json_decoder_rejects_unconstructible_envelopes_at_both_evidence_boundaries()
-> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let complete = json_for_finding(&finding(source, b"i-0abc1234")?, SectionStatus::Complete)?;
    assert!(decode(&complete)?.is_green());
    let valid: serde_json::Value = serde_json::from_str(&complete)?;

    for provenance_boundary in [false, true] {
        let mut forged_timestamp = valid.clone();
        let envelope = if provenance_boundary {
            &mut forged_timestamp["sections"][0]["findings"][0]["provenance"][0]["observation"]
        } else {
            &mut forged_timestamp["sections"][0]["findings"][0]["envelope"]
        };
        envelope["observed_at_ms"] = serde_json::json!(u64::MAX);
        assert_eq!(
            decode(&forged_timestamp.to_string()),
            Err(JsonError::InvalidField("observed_at_ms")),
        );
        assert!(decode(&complete)?.is_green());
    }

    let unreadable_envelope =
        Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?,
            coverage_class: CoverageClass::Unreadable,
            reason_code: ReasonCode::SourceUnreadable,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 999,
            amount_basis: AmountBasis::Uncertain {
                usd_micros: 125_000_000,
            },
        })?;
    let unreadable = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: b"aws.ec2.cost",
        rule_version: b"2",
        subject_key: b"i-0abc1234",
        evidence_source: source,
        evidence_reference: EvidenceReference::from_bytes([17; 32]),
        period: 17,
        envelope: unreadable_envelope,
    })?;
    let unreadable_wire = json_for_finding(&unreadable, SectionStatus::Partial)?;
    let valid_unreadable: serde_json::Value = serde_json::from_str(&unreadable_wire)?;
    for provenance_boundary in [false, true] {
        let mut forged_confidence = valid_unreadable.clone();
        let envelope = if provenance_boundary {
            &mut forged_confidence["sections"][0]["findings"][0]["provenance"][0]["observation"]
        } else {
            &mut forged_confidence["sections"][0]["findings"][0]["envelope"]
        };
        envelope["confidence_permille"] = serde_json::json!(1000);
        assert_eq!(
            decode(&forged_confidence.to_string()),
            Err(JsonError::InvalidField("confidence_permille")),
        );
        assert!(!decode(&unreadable_wire)?.is_green());
    }
    assert!(decode(&complete)?.is_green());
    assert!(!decode(&unreadable_wire)?.is_green());
    Ok(())
}

#[test]
fn json_decoder_rejects_forged_finding_priority_and_tie_break_order() -> Result<(), Box<dyn Error>>
{
    let source = b"cur://aws/123456789012/2026-12";
    let priority_wire = {
        let fresh = finding(source, b"i-0abc1234")?;
        let partial = partial_finding(source, b"i-0def5678")?;
        let first_key = resource_key("i-0abc1234")?;
        let second_key = resource_key("i-0def5678")?;
        let coverage = [
            ResourceCoverageEvidence::new(&first_key, Eligibility::Eligible, true, source),
            ResourceCoverageEvidence::new(&second_key, Eligibility::Eligible, true, source),
        ];
        let links = [
            (&first_key, source.as_slice()),
            (&second_key, source.as_slice()),
        ];
        let mut builder = ViewBuilder::new();
        builder.add_section(SectionInput {
            id: "priority",
            status: SectionStatus::Partial,
            findings: &[&fresh, &partial],
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        })?;
        encode(&builder.finish())?
    };
    let accepted_priority = decode(&priority_wire)?;
    assert_eq!(
        accepted_priority.sections()[0]["findings"][0]["subject_key"],
        serde_json::json!(b"i-0abc1234".to_vec()),
    );
    let mut forged_priority: serde_json::Value = serde_json::from_str(&priority_wire)?;
    let findings = forged_priority["sections"][0]["findings"]
        .as_array_mut()
        .ok_or("findings was not an array")?;
    findings.swap(0, 1);
    findings[0]["rank"] = serde_json::json!(1);
    findings[1]["rank"] = serde_json::json!(2);
    assert_eq!(
        decode(&forged_priority.to_string()),
        Err(JsonError::InvalidField("findings")),
    );
    assert_eq!(
        decode(&priority_wire)?.sections()[0]["findings"][0]["subject_key"],
        serde_json::json!(b"i-0abc1234".to_vec()),
    );
    assert!(!decode(&priority_wire)?.is_green());

    let tie_wire = {
        let first = finding(source, b"i-0abc1234")?;
        let second = finding(source, b"i-0def5678")?;
        let first_key = resource_key("i-0abc1234")?;
        let second_key = resource_key("i-0def5678")?;
        let coverage = [
            ResourceCoverageEvidence::new(&first_key, Eligibility::Eligible, true, source),
            ResourceCoverageEvidence::new(&second_key, Eligibility::Eligible, true, source),
        ];
        let links = [
            (&first_key, source.as_slice()),
            (&second_key, source.as_slice()),
        ];
        let mut builder = ViewBuilder::new();
        builder.add_section(SectionInput {
            id: "tie-break",
            status: SectionStatus::Partial,
            findings: &[&second, &first],
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        })?;
        encode(&builder.finish())?
    };
    let accepted_tie_order = decode(&tie_wire)?;
    assert_eq!(
        accepted_tie_order.sections()[0]["findings"][0]["subject_key"],
        serde_json::json!(b"i-0abc1234".to_vec()),
    );
    let mut forged_tie_order: serde_json::Value = serde_json::from_str(&tie_wire)?;
    let next_findings = forged_tie_order["sections"][0]["findings"]
        .as_array_mut()
        .ok_or("findings was not an array")?;
    next_findings.swap(0, 1);
    next_findings[0]["rank"] = serde_json::json!(1);
    next_findings[1]["rank"] = serde_json::json!(2);
    assert_eq!(
        decode(&forged_tie_order.to_string()),
        Err(JsonError::InvalidField("findings")),
    );
    assert_eq!(
        decode(&tie_wire)?.sections()[0]["findings"][0]["subject_key"],
        serde_json::json!(b"i-0abc1234".to_vec()),
    );
    assert!(!decode(&tie_wire)?.is_green());

    let extension_wire = {
        let first = finding(source, b"i-0abc1234")?;
        let key = resource_key("i-0abc1234")?;
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            source,
        )];
        let mut builder = ViewBuilder::new();
        builder.add_section(SectionInput {
            id: "extensions",
            status: SectionStatus::Partial,
            findings: &[&first, &first],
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
            source_links: &[(&key, source)],
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        })?;
        encode(&builder.finish())?
    };
    let accepted_extension = decode(&extension_wire)?;
    assert_eq!(
        accepted_extension.sections()[0]["findings"]
            .as_array()
            .map(Vec::len),
        Some(2),
    );
    let extension_pair = |first: &str, second: &str| {
        let first_wire = extension_wire.replacen(
            r#""period":17"#,
            &format!(r#""future":{first},"period":17"#),
            1,
        );
        first_wire
            .rsplit_once(r#""period":17"#)
            .map(|(prefix, suffix)| format!(r#"{prefix}"future":{second},"period":17{suffix}"#))
    };
    let precise_a = r#"{"nested":["same",1],"precise":0.123456789012345678901234567890123456789}"#;
    let precise_b = r#"{"nested":["same",1],"precise":0.123456789012345678901234567890123456790}"#;
    let canonical_extension =
        extension_pair(precise_a, precise_b).ok_or("missing second finding period")?;
    let mut extension_publication = AssessmentJsonPublication::new();
    assert!(
        extension_publication
            .republish(&canonical_extension)
            .is_ok()
    );
    assert!(extension_publication.published_json().is_some_and(|wire| {
        wire.contains(r#""precise":0.123456789012345678901234567890123456789"#)
            && wire.contains(r#""precise":0.123456789012345678901234567890123456790"#)
    }));
    let reversed_extension =
        extension_pair(precise_b, precise_a).ok_or("missing second finding period")?;
    assert_eq!(
        extension_publication
            .republish(&reversed_extension)
            .map(|_| ()),
        Err(JsonError::InvalidField("findings")),
    );
    assert!(extension_publication.published().is_none());
    assert!(extension_publication.published_json().is_none());
    assert!(
        extension_publication
            .republish(&canonical_extension)
            .is_ok()
    );
    assert!(decode(&extension_wire)?.sections()[0]["findings"].is_array());
    Ok(())
}

#[test]
fn complete_section_roundtrips_findings_coverage_sources_and_timestamp()
-> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let accepted = finding(source, b"i-0abc1234")?;
    let accepted_envelope = accepted.envelope();
    let partial = partial_finding(source, b"i-0abc1234")?;
    let key = resource_key("i-0abc1234")?;
    let partial_coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let scope = scope_key("us-east-1", "DescribeInstances", Some(key.clone()))?;
    let mut partial_builder = ViewBuilder::new();
    partial_builder.add_section(SectionInput {
        id: "partial-green",
        status: SectionStatus::Partial,
        findings: &[&partial],
        resource_coverage: &partial_coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &[ScopeOutcomeEvidence::new(
            &scope,
            ScopeOutcome::Complete,
            source,
        )],
        source_links: &[(&key, source)],
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    let partial_view = partial_builder.finish();
    let partial_section = partial_view
        .section("partial-green")
        .ok_or("missing partial section")?;
    assert_eq!(partial_section.status(), SectionStatus::Partial);
    assert!(!partial_section.is_green());
    let mut builder = ViewBuilder::new();
    assert_eq!(
        builder.add_section_with_finding_resources(
            SectionInput {
                id: "partial-green",
                status: SectionStatus::Complete,
                findings: &[&partial],
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &partial_coverage,
                expected_scopes: ScopeDenominator::Known { expected: 1 },
                scope_outcomes: &[ScopeOutcomeEvidence::new(
                    &scope,
                    ScopeOutcome::Complete,
                    source
                )],
                source_links: &[(&key, source)],
                scope_explanations: &[],
                observed_at_ms: 1,
            },
            &[FindingResourceBinding::new(&partial, &key)],
        ),
        Err(ViewError::InvalidStatus)
    );
    assert_eq!(accepted_envelope.coverage_class(), CoverageClass::Fresh);
    let evidence_source = b"cur://aws/123456789012/2026-12";
    let known_zero = known_zero_finding(evidence_source, b"i-0abc1234")?;
    let known_zero_key = resource_key("i-0abc1234")?;
    let known_zero_coverage = [ResourceCoverageEvidence::new(
        &known_zero_key,
        Eligibility::Eligible,
        true,
        evidence_source,
    )];
    let mut known_zero_builder = ViewBuilder::new();
    known_zero_builder.add_section_with_finding_resources(
        SectionInput {
            id: "known-zero",
            status: SectionStatus::Complete,
            findings: &[&known_zero],
            resource_coverage: &known_zero_coverage,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &[(&known_zero_key, evidence_source)],
            scope_explanations: &[],
            observed_at_ms: 1,
        },
        &[FindingResourceBinding::new(&known_zero, &known_zero_key)],
    )?;
    let known_zero_view = known_zero_builder.finish();
    assert!(
        known_zero_view
            .section("known-zero")
            .is_some_and(|section| section.is_green())
    );
    let known_zero_wire = encode(&known_zero_view)?;
    let known_zero_value: serde_json::Value = serde_json::from_str(&known_zero_wire)?;
    assert_eq!(
        known_zero_value["sections"][0]["findings"][0]["envelope"]["amount_basis"],
        serde_json::json!({"state": "known_zero"}),
    );
    let decoded_known_zero = decode(&known_zero_wire)?;
    assert!(decoded_known_zero.is_green());
    assert_eq!(
        decoded_known_zero.sections()[0]["findings"][0]["envelope"]["amount_basis"],
        serde_json::json!({"state": "known_zero"}),
    );

    let absent = finding_with_context(
        evidence_source,
        b"i-0abc1234",
        EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?,
        CoverageClass::NoCoverage,
        ReasonCode::FieldAbsent,
    )?;
    let absent_key = resource_key("i-0abc1234")?;
    let absent_coverage = [ResourceCoverageEvidence::new(
        &absent_key,
        Eligibility::Eligible,
        true,
        evidence_source,
    )];
    let mut absent_builder = ViewBuilder::new();
    absent_builder.add_section_with_finding_resources(
        SectionInput {
            id: "absent-amount",
            status: SectionStatus::Unavailable,
            findings: &[&absent],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &absent_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &[(&absent_key, evidence_source)],
            scope_explanations: &[],
            observed_at_ms: 1,
        },
        &[FindingResourceBinding::new(&absent, &absent_key)],
    )?;
    let absent_view = absent_builder.finish();
    let absent_wire = encode(&absent_view)?;
    let absent_value: serde_json::Value = serde_json::from_str(&absent_wire)?;
    assert_eq!(
        absent_value["sections"][0]["findings"][0]["envelope"]["amount_basis"],
        serde_json::json!({"state": "absent"}),
    );
    let decoded_absent = decode(&absent_wire)?;
    assert!(!decoded_absent.is_green());
    assert_eq!(
        decoded_absent.sections()[0]["findings"][0]["envelope"]["amount_basis"],
        serde_json::json!({"state": "absent"}),
    );
    assert_ne!(
        decoded_absent.sections()[0]["findings"][0]["envelope"]["amount_basis"],
        decoded_known_zero.sections()[0]["findings"][0]["envelope"]["amount_basis"],
    );

    let finding = finding(evidence_source, b"i-0abc1234")?;
    let resolved_key = resource_key("i-0abc1234")?;
    let scope_copy = scope_key("us-east-1", "DescribeInstances", Some(resolved_key.clone()))?;
    let complete_scope = [ScopeOutcomeEvidence::new(
        &scope_copy,
        ScopeOutcome::Complete,
        evidence_source,
    )];
    let coverage_keys = [
        resolved_key.clone(),
        resource_key("i-0def5678")?,
        resource_key("i-01234567")?,
        resource_key("i-89abcdef")?,
        resource_key("i-0fedcba9")?,
        resource_key("i-07654321")?,
    ];
    let resource_coverage = [
        ResourceCoverageEvidence::new(
            &coverage_keys[0],
            Eligibility::Eligible,
            true,
            evidence_source,
        ),
        ResourceCoverageEvidence::new(
            &coverage_keys[1],
            Eligibility::Eligible,
            true,
            evidence_source,
        ),
        ResourceCoverageEvidence::new(
            &coverage_keys[2],
            Eligibility::Eligible,
            true,
            evidence_source,
        ),
        ResourceCoverageEvidence::new(
            &coverage_keys[3],
            Eligibility::Eligible,
            true,
            evidence_source,
        ),
        ResourceCoverageEvidence::new(
            &coverage_keys[4],
            Eligibility::DefaultResource,
            true,
            evidence_source,
        ),
        ResourceCoverageEvidence::new(
            &coverage_keys[5],
            Eligibility::DefaultResource,
            true,
            evidence_source,
        ),
    ];
    let coverage_links = coverage_keys
        .each_ref()
        .map(|item_key| (item_key, evidence_source.as_slice()));
    let mut first_builder = ViewBuilder::new();
    first_builder.add_section_with_finding_resources(
        SectionInput {
            id: "cost",
            status: SectionStatus::Complete,
            findings: &[&finding],
            resource_coverage: &resource_coverage,
            eligible_resources: ResourceDenominator::Known {
                eligible: 4,
                observed: 4,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &[ScopeOutcomeEvidence::new(
                &scope_copy,
                ScopeOutcome::Complete,
                finding.evidence_source(),
            )],
            source_links: &coverage_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        },
        &[FindingResourceBinding::new(&finding, &resolved_key)],
    )?;
    let first = first_builder.finish();
    let mut repeat_builder = ViewBuilder::new();
    repeat_builder.add_section_with_finding_resources(
        SectionInput {
            id: "cost",
            status: SectionStatus::Complete,
            findings: &[&finding],
            resource_coverage: &resource_coverage,
            eligible_resources: ResourceDenominator::Known {
                eligible: 4,
                observed: 4,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &[ScopeOutcomeEvidence::new(
                &scope_copy,
                ScopeOutcome::Complete,
                finding.evidence_source(),
            )],
            source_links: &coverage_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        },
        &[FindingResourceBinding::new(&finding, &resolved_key)],
    )?;
    let repeated = repeat_builder.finish();

    assert_eq!(first, repeated);
    assert!(first.is_green());
    let section = first.section("cost").ok_or("missing section")?;
    assert_eq!(section.scope_outcomes(), complete_scope);
    assert_eq!(section.status(), SectionStatus::Complete);
    assert!(section.coverage_complete());
    assert_eq!(
        section.eligible_resources(),
        ResourceDenominator::Known {
            eligible: 4,
            observed: 4
        }
    );
    assert_eq!(section.observed_resources(), Some(4));
    assert_eq!(
        section.resource_coverage(),
        [2, 5, 0, 1, 4, 3].map(|i| resource_coverage[i])
    );
    assert_eq!(
        section.default_resources(),
        ResourceDenominator::Known {
            eligible: 2,
            observed: 2
        }
    );
    assert_eq!(section.observed_default_resources(), Some(2));
    assert_eq!(
        section.expected_scopes(),
        ScopeDenominator::Known { expected: 1 }
    );
    assert_eq!(section.complete_scopes(), 1);
    assert_eq!(section.partial_scopes(), 0);
    assert_eq!(section.unavailable_scopes(), 0);
    assert_eq!(section.unknown_scopes(), 0);
    assert_eq!(section.scope_outcomes()[0].scope(), &scope_copy);
    assert_eq!(section.observed_at_ms(), 1_735_689_600_000);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(section.findings()[0].rank(), 1);
    assert_eq!(section.findings()[0].finding().subject_key(), b"i-0abc1234");
    assert_eq!(section.findings()[0].resource(), &resolved_key);
    assert_eq!(
        section.findings()[0].finding().envelope().amount_basis(),
        finding.envelope().amount_basis()
    );
    assert_eq!(section.source_links().len(), 6);
    for (link, coverage) in section
        .source_links()
        .iter()
        .zip(section.resource_coverage())
    {
        assert_eq!(link.resource(), coverage.resource());
        assert_eq!(link.evidence_source(), evidence_source);
    }
    assert_eq!(first.findings().count(), 1);
    Ok(())
}

#[test]
fn partial_finding_with_complete_counts_remains_red() -> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let partial = partial_finding(source, b"i-0abc1234")?;
    let key = resource_key("i-0abc1234")?;
    let scope = scope_key("us-east-1", "DescribeInstances", Some(key.clone()))?;
    let resource_coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "partial-evidence",
        status: SectionStatus::Partial,
        findings: &[&partial],
        resource_coverage: &resource_coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &[ScopeOutcomeEvidence::new(
            &scope,
            ScopeOutcome::Complete,
            source,
        )],
        source_links: &[(&key, source)],
        scope_explanations: &[],
        observed_at_ms: 5,
    })?;
    let view = builder.finish();
    let section = view
        .section("partial-evidence")
        .ok_or("missing partial evidence")?;
    assert_eq!(section.status(), SectionStatus::Partial);
    assert!(!section.is_green());
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        section.findings()[0].finding().envelope().coverage_class(),
        CoverageClass::Partial
    );
    Ok(())
}

#[test]
fn replacing_finding_with_same_id_in_another_account_is_rejected() -> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let finding = finding_with_context(
        source,
        b"i-0abc1234",
        EvidenceContext::known(Eligibility::Eligible, b"aws/210987654321")?,
        CoverageClass::Fresh,
        ReasonCode::None,
    )?;
    let finding_resource =
        resource_key_in_account_and_region("210987654321", "us-east-1", "i-0abc1234")?;
    let other_account_resource =
        resource_key_in_account_and_region("123456789012", "us-east-1", "i-0abc1234")?;
    assert_ne!(finding_resource.account, other_account_resource.account);
    assert_eq!(finding_resource.region, other_account_resource.region);
    assert_eq!(finding_resource.kind, other_account_resource.kind);
    assert_eq!(finding_resource.id, other_account_resource.id);
    let coverage = [
        ResourceCoverageEvidence::new(&finding_resource, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&other_account_resource, Eligibility::Eligible, true, source),
    ];
    let links = [
        (&finding_resource, source.as_slice()),
        (&other_account_resource, source.as_slice()),
    ];
    let findings = [&finding];
    let input = || SectionInput {
        id: "account-bound",
        status: SectionStatus::Complete,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1,
    };
    let mut invalid_builder = ViewBuilder::new();
    assert_eq!(
        invalid_builder.add_section_with_finding_resources(
            input(),
            &[FindingResourceBinding::new(
                &finding,
                &other_account_resource
            )],
        ),
        Err(ViewError::FindingWithoutEvidence)
    );
    assert!(invalid_builder.finish().sections().is_empty());

    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        input(),
        &[FindingResourceBinding::new(&finding, &finding_resource)],
    )?;
    assert!(
        builder
            .section("account-bound")
            .is_some_and(|section| section.is_green())
    );

    assert_eq!(
        builder.replace_section_with_finding_resources(
            input(),
            &[FindingResourceBinding::new(
                &finding,
                &other_account_resource
            )],
        ),
        Err(ViewError::FindingWithoutEvidence)
    );
    let view = builder.finish();
    assert!(view.section("account-bound").is_none());
    assert!(!view.is_green());
    assert_eq!(view.historical_sections().len(), 1);
    assert_eq!(
        view.historical_sections()[0].status(),
        SectionStatus::Unavailable
    );
    assert!(!view.historical_sections()[0].is_green());
    Ok(())
}

#[test]
fn findings_roundtrip_full_resource_keys_across_account_collisions() -> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let subject = b"i-0abc1234";
    let first_finding = finding_with_context(
        source,
        subject,
        EvidenceContext::known(Eligibility::Eligible, b"aws/210987654321")?,
        CoverageClass::Fresh,
        ReasonCode::None,
    )?;
    let second_finding = finding_with_context(
        source,
        subject,
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
    )?;
    let first_resource =
        resource_key_in_account_and_region("210987654321", "us-east-1", "i-0abc1234")?;
    let second_resource =
        resource_key_in_account_and_region("123456789012", "us-east-1", "i-0abc1234")?;
    assert_ne!(first_resource.account, second_resource.account);
    assert_eq!(first_resource.region, second_resource.region);
    assert_eq!(first_resource.kind, second_resource.kind);
    assert_eq!(first_resource.id, second_resource.id);
    let coverage = [
        ResourceCoverageEvidence::new(&first_resource, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&second_resource, Eligibility::Eligible, true, source),
    ];
    let links = [
        (&first_resource, source.as_slice()),
        (&second_resource, source.as_slice()),
    ];
    let findings = [&first_finding, &second_finding];
    let bindings = [
        FindingResourceBinding::new(&first_finding, &first_resource),
        FindingResourceBinding::new(&second_finding, &second_resource),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "account-bound",
            status: SectionStatus::Complete,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 1,
        },
        &bindings,
    )?;
    let view = builder.finish();
    assert!(view.is_green());

    let wire = encode(&view)?;
    let report = decode(&wire)?;
    assert!(report.is_green());
    let section = report
        .sections()
        .first()
        .ok_or("missing roundtripped section")?;
    assert_eq!(section["findings"].as_array().map(Vec::len), Some(2));
    let mut resources: Vec<_> = section["findings"]
        .as_array()
        .ok_or("missing findings")?
        .iter()
        .map(|finding| finding["resource"].clone())
        .collect();
    resources.sort_by(|left, right| left["account"].as_str().cmp(&right["account"].as_str()));
    let mut expected_resources = vec![
        serde_json::json!({
            "account": first_resource.account.as_str(),
            "region": first_resource.region.as_str(),
            "kind": first_resource.kind.as_str(),
            "id": first_resource.id.as_str(),
        }),
        serde_json::json!({
            "account": second_resource.account.as_str(),
            "region": second_resource.region.as_str(),
            "kind": second_resource.kind.as_str(),
            "id": second_resource.id.as_str(),
        }),
    ];
    expected_resources
        .sort_by(|left, right| left["account"].as_str().cmp(&right["account"].as_str()));
    assert_eq!(resources, expected_resources);
    assert_eq!(report.clone().into_json_string()?, wire);

    let roundtripped_findings = section["findings"].as_array().ok_or("missing findings")?;
    for finding in roundtripped_findings {
        let account = finding
            .get("resource")
            .and_then(|resource| resource.get("account"))
            .and_then(serde_json::Value::as_str)
            .ok_or("missing finding resource account")?;
        let scope_id = finding
            .get("envelope")
            .and_then(|envelope| envelope.get("context"))
            .and_then(|context| context.get("scope"))
            .and_then(|scope| scope.get("id"))
            .and_then(serde_json::Value::as_array)
            .ok_or("missing finding scope id")?;
        let account_scope = format!("aws/{account}");
        assert_eq!(scope_id.len(), account_scope.len());
        assert!(
            scope_id
                .iter()
                .zip(account_scope.as_bytes())
                .all(|(byte, expected)| byte.as_u64() == Some(u64::from(*expected)))
        );
        let amount_basis = finding
            .get("envelope")
            .and_then(|envelope| envelope.get("amount_basis"))
            .ok_or("missing finding amount basis")?;
        assert_eq!(
            amount_basis
                .get("state")
                .and_then(serde_json::Value::as_str),
            Some("gross")
        );
        assert_eq!(
            amount_basis
                .get("usd_micros")
                .and_then(serde_json::Value::as_u64),
            Some(125_000_000)
        );
    }

    let mut swapped = serde_json::from_str::<serde_json::Value>(&wire)?;
    let next_findings = swapped["sections"][0]["findings"]
        .as_array_mut()
        .ok_or("missing findings")?;
    let next_first_resource = next_findings
        .first()
        .and_then(|finding| finding.get("resource"))
        .cloned()
        .ok_or("missing first finding resource")?;
    let next_second_resource = next_findings
        .get(1)
        .and_then(|finding| finding.get("resource"))
        .cloned()
        .ok_or("missing second finding resource")?;
    next_findings
        .get_mut(0)
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("first finding is not an object")?
        .insert("resource".to_owned(), next_second_resource);
    next_findings
        .get_mut(1)
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("second finding is not an object")?
        .insert("resource".to_owned(), next_first_resource);
    assert_eq!(
        decode(&swapped.to_string()),
        Err(JsonError::InvalidField("findings"))
    );

    let mut ambiguous = serde_json::from_str::<serde_json::Value>(&wire)?;
    for finding in ambiguous["sections"][0]["findings"]
        .as_array_mut()
        .ok_or("missing findings")?
    {
        finding
            .as_object_mut()
            .ok_or("finding is not an object")?
            .remove("resource");
    }
    ambiguous["sections"][0]["status"] = "partial".into();
    ambiguous["sections"][0]["is_green"] = false.into();
    ambiguous["is_green"] = false.into();
    assert_eq!(
        decode(&ambiguous.to_string()),
        Err(JsonError::InvalidField("findings"))
    );
    Ok(())
}

#[test]
fn unavailable_after_complete_never_reuses_green_publication() -> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let finding = finding(source, b"i-0abc1234")?;
    let absent_finding = finding_with_context(
        source,
        b"i-0abc1234",
        EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?,
        CoverageClass::NoCoverage,
        ReasonCode::FieldAbsent,
    )?;
    let key = resource_key("i-0abc1234")?;
    let coverage_keys = [
        key.clone(),
        resource_key("i-0def5678")?,
        resource_key("i-01234567")?,
        resource_key("i-89abcdef")?,
        resource_key("i-0fedcba9")?,
        resource_key("i-07654321")?,
    ];
    let resource_coverage = [
        ResourceCoverageEvidence::new(&coverage_keys[0], Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&coverage_keys[1], Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&coverage_keys[2], Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&coverage_keys[3], Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(
            &coverage_keys[4],
            Eligibility::DefaultResource,
            true,
            source,
        ),
        ResourceCoverageEvidence::new(
            &coverage_keys[5],
            Eligibility::DefaultResource,
            true,
            source,
        ),
    ];
    let coverage_links = coverage_keys
        .each_ref()
        .map(|next_key| (next_key, source.as_slice()));
    let absent_coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let inaccessible_scope = scope_key("us-east-1", "DescribeInstances", None)?;
    let inaccessible = [ScopeOutcomeEvidence::new(
        &inaccessible_scope,
        ScopeOutcome::Inaccessible,
        b"inventory://scope",
    )];
    let inaccessible_explanation = [ScopeExplanation::new(
        ScopeOutcome::Inaccessible,
        &inaccessible_scope,
        b"inventory://scope",
        b"inventory access denied",
    )];
    let mut unavailable_builder = ViewBuilder::new();
    unavailable_builder.add_section(SectionInput {
        id: "inaccessible",
        status: SectionStatus::Unavailable,
        findings: &[],
        resource_coverage: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &inaccessible,
        source_links: &[],
        scope_explanations: &inaccessible_explanation,
        observed_at_ms: 1,
    })?;
    let unavailable_section = unavailable_builder.finish();
    let inner_unavailable_section = unavailable_section
        .section("inaccessible")
        .ok_or("missing unavailable scope")?;
    assert_eq!(inner_unavailable_section.unavailable_scopes(), 1);
    assert_eq!(inner_unavailable_section.unknown_scopes(), 0);
    assert_eq!(
        inner_unavailable_section
            .unavailable_scope_explanations()
            .count(),
        1
    );
    assert_eq!(
        inner_unavailable_section
            .unknown_scope_explanations()
            .count(),
        0
    );
    let missing_scope = scope_key("us-east-1", "DescribeInstances", None)?;
    let mut scope_without_resource = ViewBuilder::new();
    let missing_outcome = [ScopeOutcomeEvidence::new(
        &missing_scope,
        ScopeOutcome::Unobserved,
        b"inventory://scope",
    )];
    let status_only_key = resource_key("i-statusonly")?;
    let status_only_coverage = [ResourceCoverageEvidence::new(
        &status_only_key,
        Eligibility::Unknown,
        false,
        b"inventory://status-only",
    )];
    let mut status_only = ViewBuilder::new();
    status_only.add_section(SectionInput {
        id: "status-only",
        status: SectionStatus::Unavailable,
        findings: &[],
        resource_coverage: &status_only_coverage,
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(&status_only_key, b"inventory://status-only")],
        scope_explanations: &[],
        observed_at_ms: 0,
    })?;
    let status_only_view = status_only.finish();
    let status_only_section = status_only_view
        .section("status-only")
        .ok_or("missing unavailable section")?;
    assert_eq!(status_only_section.status(), SectionStatus::Unavailable);
    assert!(!status_only_section.coverage_complete());
    assert!(!status_only_section.is_green());

    let missing_explanation = [ScopeExplanation::new(
        ScopeOutcome::Unobserved,
        &missing_scope,
        b"inventory://scope",
        b"scope has not been queried",
    )];
    let missing_resource = resource_key("i-0abc1234")?;
    let missing_coverage = [ResourceCoverageEvidence::new(
        &missing_resource,
        Eligibility::Unknown,
        false,
        b"inventory://scope",
    )];
    scope_without_resource.add_section(SectionInput {
        id: "scope-gap",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        resource_coverage: &missing_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &missing_outcome,
        source_links: &[(&missing_resource, b"inventory://scope")],
        scope_explanations: &missing_explanation,
        observed_at_ms: 1,
    })?;
    let gap_view = scope_without_resource.finish();
    let gap = gap_view
        .section("scope-gap")
        .ok_or("scope gap disappeared")?;
    assert_eq!(gap.unknown_scopes(), 1);
    assert_eq!(gap.scope_explanations()[0].scope(), &missing_scope);
    assert_eq!(
        gap.scope_explanations()[0].evidence_source(),
        b"inventory://scope"
    );
    assert_eq!(
        gap.scope_explanations()[0].explanation(),
        b"scope has not been queried"
    );
    assert!(!gap.is_green());
    let successful_scope = scope_key("us-east-1", "DescribeInstances", Some(key.clone()))?;
    let complete_scope = [ScopeOutcomeEvidence::new(
        &successful_scope,
        ScopeOutcome::Complete,
        source,
    )];
    let mut absent_builder = ViewBuilder::new();
    assert_eq!(
        absent_builder.add_section(SectionInput {
            id: "absent-estimate",
            status: SectionStatus::Complete,
            findings: &[&absent_finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &absent_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &complete_scope,
            source_links: &[(&key, source)],
            scope_explanations: &[],
            observed_at_ms: 1,
        }),
        Err(ViewError::InvalidStatus)
    );
    let next_inaccessible_scope = [ScopeOutcomeEvidence::new(
        &successful_scope,
        ScopeOutcome::Inaccessible,
        source,
    )];
    let mut accepted_builder = ViewBuilder::new();
    accepted_builder.add_section(SectionInput {
        id: "cost",
        status: SectionStatus::Complete,
        findings: &[&finding],
        resource_coverage: &resource_coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 4,
            observed: 4,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &[ScopeOutcomeEvidence::new(
            &successful_scope,
            ScopeOutcome::Complete,
            finding.evidence_source(),
        )],
        source_links: &coverage_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let mut next = accepted_builder;
    let published = next
        .section("cost")
        .cloned()
        .ok_or("complete section was not published")?;
    assert!(published.is_green());
    assert!(
        next.replace_section(SectionInput {
            id: "cost",
            status: SectionStatus::Complete,
            findings: &[&finding],
            resource_coverage: &resource_coverage,
            eligible_resources: ResourceDenominator::Known {
                eligible: 4,
                observed: 4,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &complete_scope,
            source_links: &coverage_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        })
        .is_ok()
    );
    assert_eq!(next.section("cost"), Some(&published));
    let partial = partial_finding(source, b"i-0abc1234")?;
    assert_eq!(
        next.replace_section(SectionInput {
            id: "cost",
            status: SectionStatus::Complete,
            findings: &[&partial],
            resource_coverage: &resource_coverage,
            eligible_resources: ResourceDenominator::Known {
                eligible: 4,
                observed: 4,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &complete_scope,
            source_links: &coverage_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_001,
        }),
        Err(ViewError::InvalidStatus)
    );
    assert!(next.section("cost").is_none());
    next.add_section(SectionInput {
        id: "cost",
        status: SectionStatus::Complete,
        findings: &[&finding],
        resource_coverage: &resource_coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 4,
            observed: 4,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &complete_scope,
        source_links: &coverage_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_002,
    })?;
    let repaired = next
        .section("cost")
        .ok_or("complete repair was not published")?;
    assert!(repaired.is_green());
    assert_eq!(repaired.observed_at_ms(), 1_735_689_600_002);
    let repaired_wire = encode(&next.finish())?;
    let repaired_report = decode(&repaired_wire)?;
    assert!(repaired_report.is_green());
    assert_eq!(repaired_report.sections().len(), 1);
    let current = repaired_report
        .sections()
        .first()
        .ok_or("missing repaired section")?;
    assert_eq!(current["id"], "cost");
    assert_eq!(current["status"], "complete");
    assert_eq!(current["is_green"], true);
    assert_eq!(current["observed_at_ms"], 1_735_689_600_002_u64);
    assert_eq!(current["findings"].as_array().map(Vec::len), Some(1));
    assert_eq!(repaired_report.clone().into_json_string()?, repaired_wire);

    let mut next_next = ViewBuilder::new();
    next_next.add_section(SectionInput {
        id: "cost",
        status: SectionStatus::Complete,
        findings: &[&finding],
        resource_coverage: &resource_coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 4,
            observed: 4,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &complete_scope,
        source_links: &coverage_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_002,
    })?;
    let recovered = next_next
        .section("cost")
        .ok_or("complete recovery was not published")?;
    assert!(recovered.is_green());
    assert_eq!(recovered.observed_at_ms(), 1_735_689_600_002);
    next_next.replace_section(SectionInput {
        id: "cost",
        status: SectionStatus::Unavailable,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &absent_coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &next_inaccessible_scope,
        source_links: &[(&key, source)],
        scope_explanations: &[ScopeExplanation::new(
            ScopeOutcome::Inaccessible,
            &successful_scope,
            source,
            b"inventory access denied",
        )],
        observed_at_ms: 1_735_689_600_001,
    })?;
    assert!(
        next_next
            .section("cost")
            .is_some_and(|section| !section.is_green())
    );
    let rejected = next_next.finish();
    assert!(!rejected.is_green());
    let section = rejected.section("cost").ok_or("missing adverse section")?;
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert!(!section.is_green());
    assert_eq!(
        section.eligible_resources(),
        ResourceDenominator::Known {
            eligible: 1,
            observed: 1
        }
    );
    assert_eq!(section.expected_scopes(), ScopeDenominator::Unknown);
    assert_eq!(section.unknown_scopes(), 0);
    assert_eq!(section.unavailable_scopes(), 1);
    assert_eq!(
        section.scope_explanations()[0].outcome(),
        ScopeOutcome::Inaccessible
    );
    assert_eq!(section.scope_explanations().len(), 1);
    assert_eq!(section.unavailable_scope_explanations().count(), 1);
    assert_eq!(section.unknown_scope_explanations().count(), 0);
    assert_eq!(
        section.scope_explanations()[0].explanation(),
        b"inventory access denied"
    );
    assert_eq!(section.observed_at_ms(), 1_735_689_600_001);
    assert!(section.findings().is_empty());

    let mut unavailable_with_complete_counts = ViewBuilder::new();
    unavailable_with_complete_counts.add_section(SectionInput {
        id: "cost",
        status: SectionStatus::Unavailable,
        findings: &[&finding],
        resource_coverage: &resource_coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 4,
            observed: 4,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &complete_scope,
        source_links: &coverage_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_002,
    })?;
    let unavailable_view = unavailable_with_complete_counts.finish();
    let next_unavailable_section = unavailable_view
        .section("cost")
        .ok_or("missing unavailable section with complete counts")?;
    assert_eq!(
        next_unavailable_section.status(),
        SectionStatus::Unavailable
    );
    assert!(next_unavailable_section.coverage_complete());
    assert!(!next_unavailable_section.is_green());
    Ok(())
}

#[test]
fn empty_deployment_does_not_close_unobserved_scope_gap() -> Result<(), Box<dyn Error>> {
    let source = b"inventory://aws/123456789012/us-east-1/ec2";
    let resource = resource_key("i-0abc1234")?;
    let resource_coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Unknown,
        false,
        source,
    )];
    let unknown_scope = scope_key("us-east-1", "DescribeInstances", None)?;
    let unobserved = [ScopeOutcomeEvidence::new(
        &unknown_scope,
        ScopeOutcome::Unobserved,
        source,
    )];
    let mut builder = ViewBuilder::new();
    let links = [(&resource, source.as_slice())];
    assert_eq!(
        builder.add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Complete,
            findings: &[],
            eligible_resources: ResourceDenominator::Unknown,
            default_resources: ResourceDenominator::Unknown,
            resource_coverage: &resource_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &unobserved,
            source_links: &links,
            scope_explanations: &[ScopeExplanation::new(
                ScopeOutcome::Unobserved,
                &unknown_scope,
                source,
                b"scope has not been queried",
            )],
            observed_at_ms: 1,
        }),
        Err(ViewError::InvalidStatus)
    );

    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        resource_coverage: &resource_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &unobserved,
        source_links: &links,
        scope_explanations: &[ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &unknown_scope,
            source,
            b"scope has not been queried",
        )],
        observed_at_ms: 1,
    })?;
    let view = builder.finish();
    let section = view.section("inventory").ok_or("missing section")?;
    assert!(!section.coverage_complete());
    assert!(!section.is_green());
    assert_eq!(section.eligible_resources(), ResourceDenominator::Unknown);
    assert_eq!(section.observed_resources(), None);
    assert_eq!(section.unknown_scopes(), 1);
    assert_eq!(section.unavailable_scopes(), 0);
    assert_eq!(section.scope_explanations().len(), 1);
    assert_eq!(section.scope_explanations()[0].scope(), &unknown_scope);
    assert_eq!(section.scope_explanations()[0].evidence_source(), source);
    assert_eq!(section.partial_scopes(), 0);
    Ok(())
}

#[test]
fn uncollected_resource_population_round_trips_without_known_zero() -> Result<(), Box<dyn Error>> {
    let source = b"inventory://aws/123456789012/us-east-1/ec2";
    let scope = scope_key("us-east-1", "DescribeInstances", None)?;
    let unobserved = [ScopeOutcomeEvidence::new(
        &scope,
        ScopeOutcome::Unobserved,
        source,
    )];
    let explanations = [ScopeExplanation::new(
        ScopeOutcome::Unobserved,
        &scope,
        source,
        b"scope has not been queried",
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        resource_coverage: &[],
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &unobserved,
        source_links: &[],
        scope_explanations: &explanations,
        observed_at_ms: 1,
    })?;
    let wire = encode(&builder.finish())?;
    let decoded = decode(&wire)?;
    let coverage = &decoded.sections()[0]["coverage"];
    assert!(coverage["eligible_resources"].is_null());
    assert!(coverage["default_resources"].is_null());
    assert_eq!(coverage["unknown_resources"], 0);
    assert_eq!(coverage["unknown_scopes"], 1);
    assert!(!decoded.is_green());
    assert_eq!(decoded.sections()[0]["coverage_complete"], false);

    let original: serde_json::Value = serde_json::from_str(&wire)?;
    let mut mixed = original.clone();
    mixed["sections"][0]["coverage"]["default_resources"] =
        serde_json::json!({"state": "known", "eligible": 0, "observed": 0});
    assert_eq!(
        decode(&mixed.to_string()),
        Err(JsonError::InvalidField("eligible_resources"))
    );
    let mut no_unobserved = original;
    let coverage_ref = &mut no_unobserved["sections"][0]["coverage"];
    coverage_ref["scopes"] = serde_json::json!([]);
    coverage_ref["explanations"] = serde_json::json!([]);
    coverage_ref["expected_scopes"] = serde_json::json!({"state": "known", "expected": 0});
    coverage_ref["unknown_scopes"] = serde_json::json!(0);
    assert_eq!(
        decode(&no_unobserved.to_string()),
        Err(JsonError::InvalidField("eligible_resources"))
    );
    Ok(())
}

#[test]
fn merged_conflicting_finding_context_cannot_complete_a_section() -> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let first_context = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let conflicting_context = EvidenceContext::known(Eligibility::Eligible, b"aws/account-b")?;
    let mut log = FindingLog::new();
    log.record_observation(observation(source, first_context))?;
    log.record_observation(observation(b"cur://aws/other", conflicting_context))?;
    let merged = log.entries().first().ok_or("merged finding disappeared")?;
    assert_eq!(merged.envelope().context().scope(), ResourceScope::Unknown);
    assert!(matches!(
        merged.selected_context().scope(),
        ResourceScope::Known(_)
    ));

    let key = resource_key("i-0abc1234")?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let scope = scope_key("us-east-1", "DescribeInstances", None)?;
    let outcomes = [ScopeOutcomeEvidence::new(
        &scope,
        ScopeOutcome::Complete,
        source,
    )];
    let links = [(&key, source.as_slice())];
    let mut partial_builder = ViewBuilder::new();
    partial_builder.add_section(SectionInput {
        id: "merged-context",
        status: SectionStatus::Partial,
        findings: &[merged],
        resource_coverage: &coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let partial_view = partial_builder.finish();
    let partial_section = partial_view
        .section("merged-context")
        .ok_or("merged partial finding was not projected")?;
    assert!(!partial_section.is_green());
    assert_eq!(
        partial_section.findings()[0]
            .finding()
            .envelope()
            .context()
            .scope(),
        ResourceScope::Unknown
    );

    let mut complete_builder = ViewBuilder::new();
    assert_eq!(
        complete_builder.add_section(SectionInput {
            id: "merged-context",
            status: SectionStatus::Complete,
            findings: &[merged],
            resource_coverage: &coverage,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &outcomes,
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        }),
        Err(ViewError::InvalidStatus)
    );
    assert!(complete_builder.finish().sections().is_empty());

    let mut consistent_log = FindingLog::new();
    consistent_log.record_observation(observation(source, first_context))?;
    consistent_log.record_observation(observation(b"cur://aws/second", first_context))?;
    let consistent = consistent_log
        .entries()
        .first()
        .ok_or("consistent finding disappeared")?;
    let mut consistent_builder = ViewBuilder::new();
    consistent_builder.add_section(SectionInput {
        id: "consistent-context",
        status: SectionStatus::Complete,
        findings: &[consistent],
        resource_coverage: &coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    assert!(consistent_builder.finish().is_green());
    Ok(())
}

#[test]
fn section_order_and_ranked_findings_are_deterministic() -> Result<(), Box<dyn Error>> {
    let low_rank = finding(b"cur://z", b"i-0abc1234")?;
    let high_rank_envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?,
        coverage_class: CoverageClass::Partial,
        reason_code: ReasonCode::PartialCoverage,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 800,
        amount_basis: AmountBasis::Incremental {
            usd_micros: 50_000_000,
        },
    })?;
    let high_rank = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: b"aws.ec2.cost",
        rule_version: b"2",
        subject_key: b"i-0def5678",
        evidence_source: b"cur://a",
        evidence_reference: EvidenceReference::from_bytes([18; 32]),
        period: 17,
        envelope: high_rank_envelope,
    })?;
    let first_key = resource_key("i-0abc1234")?;
    let second_key = resource_key("i-0def5678")?;
    let resource_coverage = [
        ResourceCoverageEvidence::new(&first_key, Eligibility::Eligible, true, b"cur://z"),
        ResourceCoverageEvidence::new(&second_key, Eligibility::Eligible, true, b"cur://a"),
    ];
    let incomplete_scope = scope_key("us-east-1", "DescribeInstances", None)?;
    let scope_outcomes = [ScopeOutcomeEvidence::new(
        &incomplete_scope,
        ScopeOutcome::Unobserved,
        b"cur://a",
    )];
    let mut builder = ViewBuilder::new();
    let zeta_links = [
        (&first_key, b"cur://z".as_slice()),
        (&second_key, b"cur://a".as_slice()),
    ];
    builder.add_section(SectionInput {
        id: "zeta",
        status: SectionStatus::Partial,
        findings: &[&high_rank, &low_rank],
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &resource_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &scope_outcomes,
        source_links: &zeta_links,
        scope_explanations: &[ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &incomplete_scope,
            b"cur://a",
            b"inventory scope not yet scanned",
        )],
        observed_at_ms: 2,
    })?;
    builder.add_section(SectionInput {
        id: "alpha",
        status: SectionStatus::Unavailable,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &[],
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[],
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    let view = builder.finish();
    assert_eq!(view.sections()[0].id(), "alpha");
    let ranked_wire = encode(&view)?;
    let mut duplicate_rank: serde_json::Value = serde_json::from_str(&ranked_wire)?;
    duplicate_rank["sections"][1]["findings"][1]["rank"] = 1.into();
    assert_eq!(
        decode(&duplicate_rank.to_string()),
        Err(JsonError::InvalidField("rank"))
    );
    assert!(decode(&ranked_wire).is_ok());
    assert_eq!(view.sections()[1].id(), "zeta");
    let ranked: Vec<_> = view
        .section("zeta")
        .ok_or("missing ranked section")?
        .findings()
        .iter()
        .map(|finding| (finding.rank(), finding.finding().subject_key()))
        .collect();
    assert_eq!(
        ranked,
        [(1, b"i-0abc1234".as_slice()), (2, b"i-0def5678".as_slice())]
    );
    let links = view
        .section("zeta")
        .ok_or("missing linked section")?
        .source_links();
    assert_eq!(links.len(), 2);
    assert!(links.windows(2).all(|pair| {
        pair[0]
            .evidence_source()
            .cmp(pair[1].evidence_source())
            .then_with(|| pair[0].resource().cmp(pair[1].resource()))
            != std::cmp::Ordering::Greater
    }));

    let reversed_links = [
        (&second_key, b"cur://a".as_slice()),
        (&first_key, b"cur://z".as_slice()),
    ];
    let mut reversed = ViewBuilder::new();
    reversed.add_section(SectionInput {
        id: "alpha",
        status: SectionStatus::Unavailable,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &[],
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[],
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    reversed.add_section(SectionInput {
        id: "zeta",
        status: SectionStatus::Partial,
        findings: &[&low_rank, &high_rank],
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &resource_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &scope_outcomes,
        source_links: &reversed_links,
        scope_explanations: &[ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &incomplete_scope,
            b"cur://a",
            b"inventory scope not yet scanned",
        )],
        observed_at_ms: 2,
    })?;
    assert_eq!(view, reversed.finish());
    Ok(())
}

#[test]
fn absent_or_oversized_source_links_and_missing_finding_links_are_rejected()
-> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let finding = finding(source, b"i-0abc1234")?;
    let key = resource_key("i-0abc1234")?;
    let mut missing = ViewBuilder::new();
    assert_eq!(
        missing.add_section(SectionInput {
            id: "missing",
            status: SectionStatus::Partial,
            findings: &[&finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms: 1,
        }),
        Err(ViewError::FindingWithoutEvidence)
    );

    let oversized = vec![b'x'; MAX_SOURCE_LINK_BYTES + 1];
    let mut invalid_source = ViewBuilder::new();
    assert_eq!(
        invalid_source.add_section(SectionInput {
            id: "oversized",
            status: SectionStatus::Unavailable,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &[(&key, oversized.as_slice())],
            scope_explanations: &[],
            observed_at_ms: 1,
        }),
        Err(ViewError::InvalidSourceLink)
    );

    let mut empty_source = ViewBuilder::new();
    assert_eq!(
        empty_source.add_section(SectionInput {
            id: "empty",
            status: SectionStatus::Unavailable,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &[(&key, b"")],
            scope_explanations: &[],
            observed_at_ms: 1,
        }),
        Err(ViewError::InvalidSourceLink)
    );

    let mut bounded = ViewBuilder::new();
    let too_many_links = vec![(&key, source.as_slice()); MAX_SOURCE_LINKS + 1];
    assert_eq!(
        bounded.add_section(SectionInput {
            id: "links",
            status: SectionStatus::Unavailable,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &too_many_links,
            scope_explanations: &[],
            observed_at_ms: 1,
        }),
        Err(ViewError::TooManySourceLinks)
    );
    Ok(())
}

#[test]
fn oversized_json_is_rejected_before_full_serialization() -> Result<(), Box<dyn Error>> {
    let ids = (0..1024)
        .map(|index| format!("{index:04}-{}", "\"".repeat(4091)))
        .collect::<Vec<_>>();
    let keys = ids
        .iter()
        .map(|id| resource_key(id))
        .collect::<Result<Vec<_>, _>>()?;
    let source = b"cur://aws/account-a/large";
    let resource_coverage: Vec<_> = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, false, source))
        .collect();
    let source_links: Vec<_> = keys.iter().map(|key| (key, source.as_slice())).collect();
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "large",
        status: SectionStatus::Unavailable,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: u32::try_from(keys.len())?,
            observed: 0,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &resource_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;

    assert_eq!(
        encode(&builder.finish()),
        Err(JsonError::InvalidField("json_bytes"))
    );
    Ok(())
}

#[test]
fn exact_source_finding_and_scope_limits_are_accepted() -> Result<(), Box<dyn Error>> {
    let key = resource_key("i-0abc1234")?;
    let source = vec![b'x'; MAX_SOURCE_LINK_BYTES];
    let finding = finding(&source, b"i-0abc1234")?;
    let findings = vec![&finding; MAX_FINDINGS];
    let mut finding_builder = ViewBuilder::new();
    finding_builder.add_section(SectionInput {
        id: "findings",
        status: SectionStatus::Complete,
        findings: &findings,
        resource_coverage: &[ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            &source,
        )],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(&key, &source)],
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    let findings_view = finding_builder.finish();
    assert_eq!(findings_view.findings().count(), MAX_FINDINGS);

    let scopes: Vec<_> = (0..MAX_SCOPE_OUTCOMES)
        .map(|index| {
            let branch = format!("scope-{index}");
            scope_key("us-east-1", "DescribeInstances", None)
                .and_then(|scope| scope.with_branch(branch).map_err(Into::into))
        })
        .collect::<Result<_, Box<dyn Error>>>()?;
    let outcomes: Vec<_> = scopes
        .iter()
        .map(|scope| ScopeOutcomeEvidence::new(scope, ScopeOutcome::Unobserved, &source))
        .collect();
    let explanations: Vec<_> = scopes
        .iter()
        .map(|scope| {
            ScopeExplanation::new(ScopeOutcome::Unobserved, scope, &source, b"not yet scanned")
        })
        .collect();
    let scope_links: Vec<_> = outcomes
        .iter()
        .filter_map(|outcome| {
            outcome
                .scope()
                .parent()
                .map(|parent| (parent, source.as_slice()))
        })
        .collect();
    let mut scope_builder = ViewBuilder::new();
    scope_builder.add_section(SectionInput {
        id: "scopes",
        status: SectionStatus::Unavailable,
        findings: &[],
        resource_coverage: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        expected_scopes: ScopeDenominator::Known {
            expected: u32::try_from(MAX_SCOPE_OUTCOMES)?,
        },
        scope_outcomes: &outcomes,
        source_links: &scope_links,
        scope_explanations: &explanations,
        observed_at_ms: 1,
    })?;
    let scope_view = scope_builder.finish();
    let section = scope_view
        .section("scopes")
        .ok_or("missing bounded scope section")?;
    assert_eq!(section.unknown_scopes(), u32::try_from(MAX_SCOPE_OUTCOMES)?);
    assert!(!section.coverage_complete());
    assert!(!section.is_green());
    Ok(())
}

#[test]
fn replacing_an_absent_section_is_rejected_without_publishing() -> Result<(), Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    assert_eq!(
        builder.replace_section(SectionInput {
            id: "missing",
            status: SectionStatus::Unavailable,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms: 9,
        }),
        Err(ViewError::SectionNotFound)
    );
    assert!(builder.finish().sections().is_empty());
    Ok(())
}

#[test]
fn rejected_replacement_does_not_leave_a_false_green_assessment() -> Result<(), Box<dyn Error>> {
    let source = b"inventory://assessment";
    let scope = scope_key("us-east-1", "DescribeInstances", None)?;
    let complete = [ScopeOutcomeEvidence::new(
        &scope,
        ScopeOutcome::Complete,
        source,
    )];
    let mut builder = ViewBuilder::new();
    for (id, observed_at_ms) in [("inventory", 1), ("cost", 2)] {
        builder.add_section(SectionInput {
            id,
            status: SectionStatus::Complete,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &complete,
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms,
        })?;
    }

    assert!(
        builder
            .section("inventory")
            .is_some_and(|section| section.is_green())
    );
    assert!(
        builder
            .section("cost")
            .is_some_and(|section| section.is_green())
    );
    let unobserved = [ScopeOutcomeEvidence::new(
        &scope,
        ScopeOutcome::Unobserved,
        source,
    )];
    let explanation = [ScopeExplanation::new(
        ScopeOutcome::Unobserved,
        &scope,
        source,
        b"scope has not been queried",
    )];
    assert_eq!(
        builder.replace_section(SectionInput {
            id: "cost",
            status: SectionStatus::Complete,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &unobserved,
            source_links: &[],
            scope_explanations: &explanation,
            observed_at_ms: 3,
        }),
        Err(ViewError::InvalidStatus)
    );

    let view = builder.finish();
    assert!(!view.is_green());
    assert_eq!(view.sections().len(), 1);
    assert!(
        view.section("inventory")
            .is_some_and(|section| section.is_green())
    );
    assert!(view.section("cost").is_none());

    let wire = encode(&view)?;
    let report = decode(&wire)?;
    assert!(!report.is_green());
    let mut forged: serde_json::Value = serde_json::from_str(&wire)?;
    forged["is_green"] = true.into();
    assert_eq!(
        decode(&forged.to_string()),
        Err(JsonError::InvalidField("is_green"))
    );
    assert_eq!(report.sections().len(), 1);
    assert_eq!(report.sections()[0]["id"], "inventory");
    assert_eq!(report.sections()[0]["is_green"], true);
    assert_eq!(report.historical_sections().len(), 1);
    assert_eq!(report.historical_sections()[0]["id"], "cost");
    assert_eq!(report.historical_sections()[0]["status"], "unavailable");
    assert_eq!(report.historical_sections()[0]["is_green"], false);
    Ok(())
}

#[test]
fn default_only_denominators_are_disjoint_from_eligible_resources() -> Result<(), Box<dyn Error>> {
    let source = b"inventory://defaults-only";
    let key = resource_key("i-default01")?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::DefaultResource,
        true,
        source,
    )];
    let scope = scope_key("us-east-1", "DescribeInstances", Some(key.clone()))?;
    let outcomes = [ScopeOutcomeEvidence::new(
        &scope,
        ScopeOutcome::Complete,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "defaults",
        status: SectionStatus::Complete,
        findings: &[],
        resource_coverage: &coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &outcomes,
        source_links: &[(&key, source)],
        scope_explanations: &[],
        observed_at_ms: 7,
    })?;
    let view = builder.finish();
    let section = view
        .section("defaults")
        .ok_or("missing default-only section")?;
    assert!(section.is_green());
    assert!(section.coverage_complete());
    assert_eq!(section.observed_resources(), Some(0));
    assert_eq!(section.observed_default_resources(), Some(1));
    Ok(())
}

#[test]
fn complete_status_rejects_fresh_findings_with_unknown_scope_or_eligibility()
-> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let key = resource_key("i-0abc1234")?;
    let cases = [
        (
            "unknown-scope",
            EvidenceContext::unknown_scope(Eligibility::Eligible),
            ReasonCode::None,
        ),
        (
            "unknown-eligibility",
            EvidenceContext::known(Eligibility::Unknown, b"aws/account-a")?,
            ReasonCode::None,
        ),
        (
            "unresolved-reason",
            EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?,
            ReasonCode::RuleVersionMismatch,
        ),
    ];
    for (id, context, reason) in cases {
        let finding =
            finding_with_context(source, b"i-0abc1234", context, CoverageClass::Fresh, reason)?;
        let eligibility = context.eligibility();
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            eligibility,
            true,
            source,
        )];
        let (eligible_resources, default_resources) = match eligibility {
            Eligibility::Eligible => (
                ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
            ),
            Eligibility::DefaultResource => (
                ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
            ),
            Eligibility::Unknown => (ResourceDenominator::Unknown, ResourceDenominator::Unknown),
        };
        let mut builder = ViewBuilder::new();
        assert_eq!(
            builder.add_section(SectionInput {
                id,
                status: SectionStatus::Complete,
                findings: &[&finding],
                eligible_resources,
                default_resources,
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &[(&key, source)],
                scope_explanations: &[],
                observed_at_ms: 8,
            }),
            Err(ViewError::InvalidStatus)
        );
        assert!(builder.finish().sections().is_empty());
    }
    Ok(())
}

#[test]
fn zero_scope_denominator_rejects_outcomes_and_two_unknown_scopes_stay_open()
-> Result<(), Box<dyn Error>> {
    let source = b"inventory://scope-denominators";
    let first_scope = scope_key("us-east-1", "DescribeInstances", None)?;
    let second_scope = scope_key("us-east-1", "ListInstances", None)?;
    let one_scope = [ScopeOutcomeEvidence::new(
        &first_scope,
        ScopeOutcome::Unobserved,
        source,
    )];
    let one_explanation = [ScopeExplanation::new(
        ScopeOutcome::Unobserved,
        &first_scope,
        source,
        b"not queried",
    )];
    let mut zero_with_outcome = ViewBuilder::new();
    assert_eq!(
        zero_with_outcome.add_section(SectionInput {
            id: "zero-with-outcome",
            status: SectionStatus::Partial,
            findings: &[],
            resource_coverage: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &one_scope,
            source_links: &[],
            scope_explanations: &one_explanation,
            observed_at_ms: 1,
        }),
        Err(ViewError::InvalidDenominator)
    );
    assert!(zero_with_outcome.finish().sections().is_empty());

    let outcomes = [
        one_scope[0],
        ScopeOutcomeEvidence::new(&second_scope, ScopeOutcome::Unobserved, source),
    ];
    let first_resource = resource_key("i-0abc1234")?;
    let second_resource = resource_key("i-0def5678")?;
    let links = [
        (&first_resource, source.as_slice()),
        (&second_resource, source.as_slice()),
    ];
    let explanations = [
        one_explanation[0],
        ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &second_scope,
            source,
            b"not queried",
        ),
    ];
    let unknown_coverage = [
        ResourceCoverageEvidence::new(&first_resource, Eligibility::Unknown, false, source),
        ResourceCoverageEvidence::new(&second_resource, Eligibility::Unknown, false, source),
    ];
    let mut two_unknown = ViewBuilder::new();
    two_unknown.add_section(SectionInput {
        id: "two-unknown",
        status: SectionStatus::Partial,
        findings: &[],
        resource_coverage: &unknown_coverage,
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        expected_scopes: ScopeDenominator::Known { expected: 2 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &explanations,
        observed_at_ms: 2,
    })?;
    let view = two_unknown.finish();
    let section = view
        .section("two-unknown")
        .ok_or("two unknown scopes were not projected")?;
    assert_eq!(
        section.expected_scopes(),
        ScopeDenominator::Known { expected: 2 }
    );
    assert_eq!(section.unknown_scopes(), 2);
    assert_eq!(section.scope_explanations().len(), 2);
    assert!(!section.coverage_complete());
    assert!(!section.is_green());
    Ok(())
}

#[test]
fn scope_outcome_and_denominator_limits_are_explicit() -> Result<(), Box<dyn Error>> {
    let scope = scope_key("us-east-1", "DescribeInstances", None)?;
    let too_many =
        vec![
            ScopeOutcomeEvidence::new(&scope, ScopeOutcome::Unobserved, b"inventory://source");
            MAX_SCOPE_OUTCOMES + 1
        ];
    let mut builder = ViewBuilder::new();
    assert_eq!(
        builder.add_section(SectionInput {
            id: "too-many",
            status: SectionStatus::Unavailable,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &too_many,
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms: 1,
        }),
        Err(ViewError::TooManyScopeOutcomes)
    );

    let mut mismatch = ViewBuilder::new();
    assert_eq!(
        mismatch.add_section(SectionInput {
            id: "mismatch",
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Unknown,
            default_resources: ResourceDenominator::Unknown,
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &[],
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms: 1,
        }),
        Err(ViewError::InvalidDenominator)
    );
    Ok(())
}

#[test]
fn scope_outcome_counts_cover_disjoint_quality_categories() -> Result<(), Box<dyn Error>> {
    let source = b"inventory://scope-outcomes";
    let scopes = [
        scope_key("us-east-1", "DescribeInstances", None)?,
        scope_key("us-east-1", "ListInstances", None)?,
        scope_key("us-east-1", "DescribeImages", None)?,
        scope_key("us-east-1", "DescribeVolumes", None)?,
        scope_key("us-east-1", "DescribeSnapshots", None)?,
        scope_key("us-east-1", "DescribeAddresses", None)?,
    ];
    let outcomes = [
        ScopeOutcomeEvidence::new(&scopes[0], ScopeOutcome::Complete, source),
        ScopeOutcomeEvidence::new(&scopes[1], ScopeOutcome::Partial, source),
        ScopeOutcomeEvidence::new(&scopes[2], ScopeOutcome::Inaccessible, source),
        ScopeOutcomeEvidence::new(&scopes[3], ScopeOutcome::Unsupported, source),
        ScopeOutcomeEvidence::new(&scopes[4], ScopeOutcome::Failed, source),
        ScopeOutcomeEvidence::new(&scopes[5], ScopeOutcome::Unobserved, source),
    ];
    let scope_resource = resource_key("i-01234567")?;
    let scope_coverage = [ResourceCoverageEvidence::new(
        &scope_resource,
        Eligibility::Unknown,
        false,
        source,
    )];
    let scope_source_links = [(&scope_resource, source.as_slice())];
    let explanations = [
        ScopeExplanation::new(
            ScopeOutcome::Partial,
            &scopes[1],
            source,
            b"scope was partially queried",
        ),
        ScopeExplanation::new(
            ScopeOutcome::Inaccessible,
            &scopes[2],
            source,
            b"access denied",
        ),
        ScopeExplanation::new(
            ScopeOutcome::Unsupported,
            &scopes[3],
            source,
            b"operation is unsupported",
        ),
        ScopeExplanation::new(
            ScopeOutcome::Failed,
            &scopes[4],
            source,
            b"operation failed",
        ),
        ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &scopes[5],
            source,
            b"scope has not been queried",
        ),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "scope-outcomes",
        status: SectionStatus::Unavailable,
        findings: &[],
        resource_coverage: &scope_coverage,
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        expected_scopes: ScopeDenominator::Known { expected: 6 },
        scope_outcomes: &outcomes,
        source_links: &scope_source_links,
        scope_explanations: &explanations,
        observed_at_ms: 1,
    })?;
    let view = builder.finish();
    let section = view
        .section("scope-outcomes")
        .ok_or("missing scope outcomes")?;
    assert_eq!(section.complete_scopes(), 1);
    assert_eq!(section.partial_scopes(), 1);
    assert_eq!(section.unavailable_scopes(), 3);
    assert_eq!(section.unknown_scopes(), 1);
    assert_eq!(section.scope_explanations().len(), 5);
    assert_eq!(section.partial_scope_explanations().count(), 1);
    assert_eq!(section.unavailable_scope_explanations().count(), 3);
    assert_eq!(section.unknown_scope_explanations().count(), 1);
    assert!(!section.coverage_complete());
    assert!(!section.is_green());
    Ok(())
}

#[test]
fn defaults_are_disjoint_from_eligible_resources() -> Result<(), Box<dyn Error>> {
    let source = b"inventory://defaults";
    let default_key = resource_key("i-default01")?;
    let coverage = [ResourceCoverageEvidence::new(
        &default_key,
        Eligibility::DefaultResource,
        true,
        source,
    )];
    let scope = scope_key("us-east-1", "DescribeInstances", Some(default_key.clone()))?;
    let finding = finding_with_context(
        source,
        b"i-default01",
        EvidenceContext::known(Eligibility::DefaultResource, b"aws/account-a")?,
        CoverageClass::Fresh,
        ReasonCode::None,
    )?;
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "defaults",
        status: SectionStatus::Partial,
        findings: &[&finding],
        resource_coverage: &coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &[ScopeOutcomeEvidence::new(
            &scope,
            ScopeOutcome::Complete,
            source,
        )],
        source_links: &[(&default_key, source)],
        scope_explanations: &[],
        observed_at_ms: 7,
    })?;
    let view = builder.finish();
    let section = view
        .section("defaults")
        .ok_or("missing default-only section")?;
    assert!(!section.is_green());
    assert_eq!(
        section.eligible_resources(),
        ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        }
    );
    assert_eq!(
        section.default_resources(),
        ResourceDenominator::Known {
            eligible: 1,
            observed: 1
        }
    );
    Ok(())
}

#[test]
fn scope_explanations_roundtrip_and_are_bound_to_incomplete_outcomes_and_sources()
-> Result<(), Box<dyn Error>> {
    let first_source = b"inventory://aws/123456789012/us-east-1/ec2";
    let second_source = b"inventory://aws/123456789012/us-west-2/ec2";
    let first_key = resource_key("i-0abc1234")?;
    let second_key = resource_key("i-0def5678")?;
    let first_scope = scope_key("us-east-1", "DescribeInstances", Some(first_key.clone()))?;
    let second_scope = scope_key("us-west-2", "DescribeInstances", Some(second_key.clone()))?;
    let no_resource_scope = scope_key("us-west-2", "ListInstances", None)?;
    let outcomes = [
        ScopeOutcomeEvidence::new(&first_scope, ScopeOutcome::Unobserved, first_source),
        ScopeOutcomeEvidence::new(&second_scope, ScopeOutcome::Inaccessible, second_source),
        ScopeOutcomeEvidence::new(&no_resource_scope, ScopeOutcome::Unobserved, second_source),
    ];
    let explanations = [
        ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &first_scope,
            first_source,
            b"inventory scope has not been queried",
        ),
        ScopeExplanation::new(
            ScopeOutcome::Inaccessible,
            &second_scope,
            second_source,
            b"DescribeInstances denied by policy",
        ),
        ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &no_resource_scope,
            second_source,
            b"ListInstances has not been queried",
        ),
    ];
    let links = [
        (&second_key, second_source.as_slice()),
        (&first_key, first_source.as_slice()),
    ];
    let resource_coverage = [
        ResourceCoverageEvidence::new(&first_key, Eligibility::Unknown, false, first_source),
        ResourceCoverageEvidence::new(&second_key, Eligibility::Unknown, false, second_source),
    ];
    let wrong_source_key = resource_key("i-0def5678")?;
    let swapped_link = [(&wrong_source_key, b"cur://z".as_slice())];
    let wrong_finding = finding(b"cur://z", b"i-0abc1234")?;
    let wrong_coverage = [ResourceCoverageEvidence::new(
        &wrong_source_key,
        Eligibility::Eligible,
        true,
        b"cur://z",
    )];
    let mut wrong_finding_link = ViewBuilder::new();
    assert_eq!(
        wrong_finding_link.add_section(SectionInput {
            id: "swapped",
            status: SectionStatus::Partial,
            findings: &[&wrong_finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &wrong_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &swapped_link,
            scope_explanations: &[],
            observed_at_ms: 2,
        }),
        Err(ViewError::FindingWithoutEvidence)
    );
    let mut builder = ViewBuilder::new();
    let same_id_other_region = resource_key_in_region("us-west-2", "i-0abc1234")?;
    let ambiguous_links = [
        (&first_key, b"cur://z".as_slice()),
        (&same_id_other_region, b"cur://z".as_slice()),
    ];
    let ambiguous_coverage = [
        ResourceCoverageEvidence::new(&first_key, Eligibility::Eligible, true, b"cur://z"),
        ResourceCoverageEvidence::new(
            &same_id_other_region,
            Eligibility::Eligible,
            true,
            b"cur://z",
        ),
    ];
    let mut ambiguous_finding_link = ViewBuilder::new();
    assert_eq!(
        ambiguous_finding_link.add_section(SectionInput {
            id: "ambiguous",
            status: SectionStatus::Partial,
            findings: &[&wrong_finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &ambiguous_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &ambiguous_links,
            scope_explanations: &[],
            observed_at_ms: 2,
        }),
        Err(ViewError::FindingWithoutEvidence)
    );
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        resource_coverage: &resource_coverage,
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        expected_scopes: ScopeDenominator::Known { expected: 3 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &explanations,
        observed_at_ms: 42,
    })?;
    let view = builder.finish();
    let section = view
        .section("inventory")
        .ok_or("missing inventory section")?;
    assert_eq!(section.scope_explanations().len(), 3);
    assert_eq!(
        section.scope_explanations()[0].outcome(),
        ScopeOutcome::Inaccessible
    );
    assert_eq!(section.scope_explanations()[0].scope(), &second_scope);
    assert_eq!(
        section.scope_explanations()[0].evidence_source(),
        second_source
    );
    assert_eq!(
        section.scope_explanations()[0].explanation(),
        b"DescribeInstances denied by policy"
    );
    assert_eq!(
        section.scope_explanations()[1].outcome(),
        ScopeOutcome::Unobserved
    );
    assert_eq!(section.scope_explanations()[1].scope(), &first_scope);
    assert_eq!(
        section.scope_explanations()[1].evidence_source(),
        first_source
    );
    assert_eq!(
        section.scope_explanations()[1].explanation(),
        b"inventory scope has not been queried"
    );
    assert_eq!(section.scope_explanations()[2].scope(), &no_resource_scope);
    assert_eq!(
        section.scope_explanations()[2].evidence_source(),
        second_source
    );
    assert_eq!(
        section.scope_explanations()[2].explanation(),
        b"ListInstances has not been queried"
    );
    assert_eq!(section.unavailable_scopes(), 1);
    assert_eq!(section.unknown_scopes(), 2);
    assert_eq!(section.scope_explanations().len(), 3);
    assert_eq!(section.unavailable_scope_explanations().count(), 1);
    assert_eq!(section.unknown_scope_explanations().count(), 2);
    assert_eq!(section.partial_scope_explanations().count(), 0);
    assert!(!section.coverage_complete());
    assert!(!section.is_green());

    let mut omitted = ViewBuilder::new();
    assert_eq!(
        omitted.add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Unknown,
            default_resources: ResourceDenominator::Unknown,
            resource_coverage: &resource_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 3 },
            scope_outcomes: &outcomes,
            source_links: &links,
            scope_explanations: &explanations[..1],
            observed_at_ms: 42,
        }),
        Err(ViewError::ScopeExplanationCountMismatch)
    );

    let wrong_outcome = [
        ScopeExplanation::new(
            ScopeOutcome::Failed,
            &first_scope,
            first_source,
            b"failure explanation",
        ),
        explanations[1],
        explanations[2],
    ];
    let mut mismatch = ViewBuilder::new();
    assert_eq!(
        mismatch.add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Unknown,
            default_resources: ResourceDenominator::Unknown,
            resource_coverage: &resource_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 3 },
            scope_outcomes: &outcomes,
            source_links: &links,
            scope_explanations: &wrong_outcome,
            observed_at_ms: 42,
        }),
        Err(ViewError::ScopeExplanationCountMismatch)
    );
    assert!(mismatch.finish().sections().is_empty());

    let mut repeated_scope = ViewBuilder::new();
    let duplicate_scope_explanations = [
        explanations[0],
        ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &first_scope,
            first_source,
            b"duplicate scope explanation",
        ),
        explanations[1],
    ];
    assert_eq!(
        repeated_scope.add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Unknown,
            default_resources: ResourceDenominator::Unknown,
            resource_coverage: &resource_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 3 },
            scope_outcomes: &outcomes,
            source_links: &links,
            scope_explanations: &duplicate_scope_explanations,
            observed_at_ms: 42,
        }),
        Err(ViewError::ScopeExplanationCountMismatch)
    );
    assert!(repeated_scope.finish().sections().is_empty());

    let duplicate_scope_outcomes = [outcomes[0], outcomes[0]];
    let mut duplicate_scopes = ViewBuilder::new();
    assert_eq!(
        duplicate_scopes.add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[],
            resource_coverage: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            expected_scopes: ScopeDenominator::Known { expected: 2 },
            scope_outcomes: &duplicate_scope_outcomes,
            source_links: &links,
            scope_explanations: &duplicate_scope_explanations[..2],
            observed_at_ms: 42,
        }),
        Err(ViewError::InvalidDenominator)
    );

    let unlinked_source = b"inventory://unlinked";
    let mut misattributed_scope = ViewBuilder::new();
    let unlinked_outcomes = [
        ScopeOutcomeEvidence::new(&first_scope, ScopeOutcome::Unobserved, unlinked_source),
        outcomes[1],
        outcomes[2],
    ];
    let unlinked_coverage = [
        ResourceCoverageEvidence::new(&first_key, Eligibility::Unknown, false, first_source),
        ResourceCoverageEvidence::new(&second_key, Eligibility::Unknown, false, second_source),
    ];
    let unlinked_explanations = [
        ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &first_scope,
            unlinked_source,
            b"scope explanation",
        ),
        explanations[1],
        explanations[2],
    ];
    assert_eq!(
        misattributed_scope.add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Unknown,
            default_resources: ResourceDenominator::Unknown,
            resource_coverage: &unlinked_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 3 },
            scope_outcomes: &unlinked_outcomes,
            source_links: &links,
            scope_explanations: &unlinked_explanations,
            observed_at_ms: 42,
        }),
        Err(ViewError::ScopeEvidenceWithoutLink)
    );
    assert!(misattributed_scope.finish().sections().is_empty());

    let next_unlinked_outcomes = [
        ScopeOutcomeEvidence::new(&first_scope, ScopeOutcome::Unobserved, unlinked_source),
        outcomes[1],
    ];
    let next_unlinked_explanations = [
        ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &first_scope,
            unlinked_source,
            b"scope explanation",
        ),
        explanations[1],
    ];
    let mut missing_link = ViewBuilder::new();
    assert_eq!(
        missing_link.add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Unknown,
            default_resources: ResourceDenominator::Unknown,
            resource_coverage: &unlinked_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 2 },
            scope_outcomes: &next_unlinked_outcomes,
            source_links: &[(&first_key, first_source), (&second_key, second_source)],
            scope_explanations: &next_unlinked_explanations[..2],
            observed_at_ms: 42,
        }),
        Err(ViewError::ScopeEvidenceWithoutLink)
    );
    assert!(missing_link.finish().sections().is_empty());

    let wrong_scope = scope_key("us-east-1", "ListInstances", None)?;
    let wrong_key = [
        ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &wrong_scope,
            second_source,
            b"scope explanation points at the wrong scope",
        ),
        explanations[1],
        explanations[0],
    ];
    let mut dangling = ViewBuilder::new();
    assert_eq!(
        dangling.add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
            findings: &[],
            eligible_resources: ResourceDenominator::Unknown,
            default_resources: ResourceDenominator::Unknown,
            resource_coverage: &resource_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 3 },
            scope_outcomes: &outcomes,
            source_links: &links,
            scope_explanations: &wrong_key,
            observed_at_ms: 42,
        }),
        Err(ViewError::ScopeExplanationCountMismatch)
    );
    assert!(dangling.finish().sections().is_empty());
    Ok(())
}

#[test]
fn invalid_identifiers_duplicate_sections_and_denominator_overcounts_are_rejected()
-> Result<(), Box<dyn Error>> {
    let empty_id = "";
    let oversized_id = "s".repeat(MAX_SECTION_ID_BYTES + 1);
    for (id, expected_error) in [
        (empty_id, ViewError::InvalidSectionId),
        (oversized_id.as_str(), ViewError::InvalidSectionId),
    ] {
        let mut builder = ViewBuilder::new();
        assert_eq!(
            builder.add_section(SectionInput {
                id,
                status: SectionStatus::Unavailable,
                findings: &[],
                eligible_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &[],
                expected_scopes: ScopeDenominator::Unknown,
                scope_outcomes: &[],
                source_links: &[],
                scope_explanations: &[],
                observed_at_ms: 1,
            }),
            Err(expected_error)
        );
    }

    let mut duplicate = ViewBuilder::new();
    duplicate.add_section(SectionInput {
        id: "duplicate",
        status: SectionStatus::Unavailable,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &[],
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &[],
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    assert_eq!(
        duplicate.add_section(SectionInput {
            id: "duplicate",
            status: SectionStatus::Unavailable,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms: 2,
        }),
        Err(ViewError::DuplicateSection)
    );

    let source = b"inventory://denominator-overcounts";
    let eligible_key = resource_key("i-eligible01")?;
    let default_key = resource_key("i-default01")?;
    let resource_coverage = [
        ResourceCoverageEvidence::new(&eligible_key, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&default_key, Eligibility::DefaultResource, true, source),
    ];
    let source_links = [
        (&eligible_key, source.as_slice()),
        (&default_key, source.as_slice()),
    ];
    for (eligible_resources, default_resources) in [
        (
            ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
        ),
        (
            ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
        ),
        (
            ResourceDenominator::Known {
                eligible: 1,
                observed: 2,
            },
            ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
        ),
        (
            ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            ResourceDenominator::Known {
                eligible: 1,
                observed: 2,
            },
        ),
    ] {
        let mut builder = ViewBuilder::new();
        assert_eq!(
            builder.add_section(SectionInput {
                id: "invalid-denominator",
                status: SectionStatus::Partial,
                findings: &[],
                eligible_resources,
                default_resources,
                resource_coverage: &resource_coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms: 1,
            }),
            Err(ViewError::InvalidDenominator)
        );
        assert!(builder.finish().sections().is_empty());
    }

    let mut section_limited = ViewBuilder::new();
    let section_ids: Vec<_> = (0..MAX_SECTIONS)
        .map(|index| format!("section-{index}"))
        .collect();
    for id in &section_ids {
        section_limited.add_section(SectionInput {
            id,
            status: SectionStatus::Unavailable,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms: 1,
        })?;
    }
    assert_eq!(
        section_limited.add_section(SectionInput {
            id: "one-too-many",
            status: SectionStatus::Unavailable,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &[],
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &[],
            scope_explanations: &[],
            observed_at_ms: 1,
        }),
        Err(ViewError::TooManySections)
    );
    assert_eq!(section_limited.finish().sections().len(), MAX_SECTIONS);
    Ok(())
}

#[test]
fn json_boundary_rejects_green_claims_inconsistent_with_evidence_and_status()
-> Result<(), Box<dyn Error>> {
    let source = b"cur://aws/123456789012/2026-12";
    let key = resource_key("i-0abc1234")?;
    let complete_finding = finding(source, b"i-0abc1234")?;
    let complete_coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut complete_builder = ViewBuilder::new();
    complete_builder.add_section(SectionInput {
        id: "complete",
        status: SectionStatus::Complete,
        findings: &[&complete_finding],
        resource_coverage: &complete_coverage,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(&key, source)],
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;

    let complete_wire = encode(&complete_builder.finish())?;
    let accepted = decode(&complete_wire)?;
    assert!(accepted.is_green());
    assert_eq!(accepted.into_json_string()?, complete_wire);
    let complete_value: serde_json::Value = serde_json::from_str(&complete_wire)?;
    assert_eq!(complete_value["sections"][0]["status"], "complete");
    assert_eq!(complete_value["sections"][0]["is_green"], true);
    assert_eq!(complete_value["sections"][0]["findings"][0]["rank"], 1);
    assert_eq!(complete_value["sections"][0]["observed_at_ms"], 1);
    assert_eq!(
        complete_value["sections"][0]["source_links"][0]["evidence_source"],
        serde_json::json!(source)
    );

    let mut tampered_stable_id = complete_value.clone();
    let first_id_byte = tampered_stable_id["sections"][0]["findings"][0]["stable_id"][0]
        .as_u64()
        .ok_or("missing stable ID byte")?;
    tampered_stable_id["sections"][0]["findings"][0]["stable_id"][0] =
        serde_json::json!((first_id_byte + 1) % 256);
    assert_eq!(
        decode(&tampered_stable_id.to_string()),
        Err(JsonError::InvalidField("stable_id"))
    );
    let mut tampered_rank = complete_value.clone();
    tampered_rank["sections"][0]["findings"][0]["rank"] = 0.into();
    assert_eq!(
        decode(&tampered_rank.to_string()),
        Err(JsonError::InvalidField("rank"))
    );
    let mut tampered_subject = complete_value.clone();
    tampered_subject["sections"][0]["findings"][0]["subject_key"] = serde_json::json!(
        b"i-0def5678"
            .iter()
            .copied()
            .map(u64::from)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        decode(&tampered_subject.to_string()),
        Err(JsonError::InvalidField("stable_id"))
    );
    assert!(decode(&complete_wire)?.is_green());

    let partial_scope = scope_key("us-east-1", "DescribeInstances", None)?;

    for status in ["partial", "unavailable"] {
        let mut forged_status = complete_value.clone();
        forged_status["sections"][0]["status"] = status.into();
        assert_eq!(
            decode(&forged_status.to_string()),
            Err(JsonError::InvalidField("is_green"))
        );
    }
    let failed_scope = scope_key("us-east-1", "ListInstances", None)?;
    let unknown_scope = scope_key("us-east-1", "DescribeImages", None)?;
    let outcomes = [
        ScopeOutcomeEvidence::new(&partial_scope, ScopeOutcome::Partial, source),
        ScopeOutcomeEvidence::new(&failed_scope, ScopeOutcome::Failed, source),
        ScopeOutcomeEvidence::new(&unknown_scope, ScopeOutcome::Unobserved, source),
    ];
    let explanations = [
        ScopeExplanation::new(
            ScopeOutcome::Partial,
            &partial_scope,
            source,
            b"scope was partially collected",
        ),
        ScopeExplanation::new(
            ScopeOutcome::Failed,
            &failed_scope,
            source,
            b"scope query failed",
        ),
        ScopeExplanation::new(
            ScopeOutcome::Unobserved,
            &unknown_scope,
            source,
            b"scope has not been queried",
        ),
    ];
    let unknown_coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Unknown,
        false,
        source,
    )];
    let mut unavailable_builder = ViewBuilder::new();
    unavailable_builder.add_section(SectionInput {
        id: "incomplete",
        status: SectionStatus::Unavailable,
        findings: &[],
        resource_coverage: &unknown_coverage,
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        expected_scopes: ScopeDenominator::Known { expected: 3 },
        scope_outcomes: &outcomes,
        source_links: &[(&key, source)],
        scope_explanations: &explanations,
        observed_at_ms: 2,
    })?;

    let unavailable_wire = encode(&unavailable_builder.finish())?;
    let unavailable = decode(&unavailable_wire)?;
    assert!(!unavailable.is_green());
    let unavailable_section = unavailable
        .sections()
        .first()
        .ok_or("missing unavailable section")?;
    assert_eq!(unavailable_section["status"], "unavailable");
    assert_eq!(unavailable_section["coverage"]["unknown_resources"], 1);
    assert_eq!(unavailable_section["coverage"]["partial_scopes"], 1);
    assert_eq!(unavailable_section["coverage"]["unavailable_scopes"], 1);
    assert_eq!(unavailable_section["coverage"]["unknown_scopes"], 1);

    let mut forged_green: serde_json::Value = serde_json::from_str(&unavailable_wire)?;
    forged_green["sections"][0]["status"] = "complete".into();
    forged_green["is_green"] = true.into();
    forged_green["sections"][0]["is_green"] = true.into();
    assert_eq!(
        decode(&forged_green.to_string()),
        Err(JsonError::InvalidField("is_green"))
    );
    Ok(())
}

#[test]
fn publication_preserves_arbitrary_precision_extension_numbers_and_quoted_digits()
-> Result<(), Box<dyn Error>> {
    let input = r#"{"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[],"future":{"decimal":0.123456789012345678901234567890123456789, "nested":[{"big":18446744073709551617},2.5000e-06], "numeric_text":"18446744073709551617 and 0.12345678901234567890"},"escaped\u004bey":{"value":-9.876543210987654321e-20}}"#;
    let decoded = decode(input)?;
    let future = decoded
        .extensions()
        .get("future")
        .ok_or("future extension missing")?;
    assert_eq!(future["decimal"], serde_json::Value::Null);
    assert_eq!(
        decoded.raw_extension("future").map(RawValue::get),
        Some(
            r#"{"decimal":0.123456789012345678901234567890123456789, "nested":[{"big":18446744073709551617},2.5000e-06], "numeric_text":"18446744073709551617 and 0.12345678901234567890"}"#
        ),
    );
    assert_eq!(decoded.raw_extensions().count(), 2);
    let mut lexemes: Vec<&str> = decoded
        .raw_extension_numbers()
        .map(|(_, lexeme)| lexeme)
        .collect();
    lexemes.sort_unstable();
    assert_eq!(
        lexemes,
        [
            "-9.876543210987654321e-20",
            "0.123456789012345678901234567890123456789",
            "18446744073709551617",
            "2.5000e-06",
        ],
    );
    assert_eq!(
        decoded.raw_extension_number(&[
            inventory_assessment::report::json::JsonPathSegment::Key("future".to_owned()),
            inventory_assessment::report::json::JsonPathSegment::Key("nested".to_owned()),
            inventory_assessment::report::json::JsonPathSegment::Index(0),
            inventory_assessment::report::json::JsonPathSegment::Key("big".to_owned()),
        ]),
        Some("18446744073709551617"),
    );
    assert!(
        decoded
            .raw_extension_number(&[inventory_assessment::report::json::JsonPathSegment::Key(
                "schema_version".to_owned()
            ),])
            .is_none()
    );

    let roundtrip = decoded.clone().into_json_string()?;
    assert!(roundtrip.contains(r#""decimal":0.123456789012345678901234567890123456789"#));
    assert!(roundtrip.contains(r#""decimal":0.123456789012345678901234567890123456789,"nested"#));
    assert!(roundtrip.contains(r#""big":18446744073709551617"#));
    assert!(roundtrip.contains(r#""nested":[{"big":18446744073709551617},2.5000e-06]"#));
    assert!(roundtrip.contains(r#""escapedKey":{"value":-9.876543210987654321e-20}"#));
    assert!(
        roundtrip.contains(r#""numeric_text":"18446744073709551617 and 0.12345678901234567890""#)
    );

    let mut publication = AssessmentJsonPublication::new();
    publication.republish(&roundtrip)?;
    assert_eq!(publication.published_json(), Some(roundtrip.as_str()));
    let republished = publication.published().ok_or("missing published report")?;
    let mut republished_lexemes: Vec<&str> = republished
        .raw_extension_numbers()
        .map(|(_, lexeme)| lexeme)
        .collect();
    republished_lexemes.sort_unstable();
    assert_eq!(republished_lexemes, lexemes);

    let decimal_schema_version = r#"{"schema_version":1.0,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[]}"#;
    assert_eq!(
        decode(decimal_schema_version),
        Err(JsonError::InvalidSchemaVersion),
    );
    let wrong_known_type = r#"{"schema_version":1,"coverage_state":"empty","is_green":0,"sections":[],"historical_sections":[]}"#;
    assert_eq!(
        decode(wrong_known_type),
        Err(JsonError::InvalidField("is_green")),
    );
    let known_number = r#"{"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[],"extension":{"exact":18446744073709551617}}"#;
    let decoded_known_number = decode(known_number)?;
    assert_eq!(decoded_known_number.raw_extension_numbers().count(), 1);
    assert!(decoded_known_number.extensions().get("extension").is_some());
    assert!(
        decoded_known_number
            .into_json_string()?
            .contains("18446744073709551617")
    );
    Ok(())
}

#[test]
fn publication_obeys_json_nesting_boundary_and_recovers() {
    let prefix = r#"{"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[],"future":{"nested":"#;
    let mut at_limit = format!("{prefix}{}0{}", "[".repeat(125), "]".repeat(125));
    at_limit.push_str("}}");
    let mut over_limit = format!("{prefix}{}0{}", "[".repeat(126), "]".repeat(126));
    over_limit.push_str("}}");
    let mut publication = AssessmentJsonPublication::new();
    let accepted = publication.republish(&at_limit);
    assert!(
        accepted.is_ok(),
        "boundary input rejected: {accepted:?}; input: {at_limit}",
    );
    assert!(publication.published_json().is_some());
    assert!(matches!(
        publication.republish(&over_limit),
        Err(JsonError::Serde(_)),
    ));
    assert!(publication.published().is_none());
    assert!(publication.published_json().is_none());
    assert!(publication.republish(&at_limit).is_ok());
}

#[test]
fn publication_rejects_reserved_number_object_without_stale_success() {
    let valid = r#"{"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[]}"#;
    let reserved_single = r#"{"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[],"future":{"$serde_json::private::Number":"18446744073709551617"}}"#;
    let reserved_nested_multi = r#"{"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[],"future":{"ordinary":1,"$serde_json::private::Number":"18446744073709551617"}}"#;
    let mut publication = AssessmentJsonPublication::new();
    assert!(publication.republish(valid).is_ok());
    for reserved in [reserved_single, reserved_nested_multi] {
        assert!(matches!(
            publication.republish(reserved),
            Err(JsonError::Serde(_)),
        ));
        assert!(publication.published().is_none());
        assert!(publication.published_json().is_none());
        assert!(publication.republish(valid).is_ok());
    }
}

#[test]
fn publication_canonicalizes_nested_keys_and_unknowns_independently_of_input_order()
-> Result<(), Box<dyn Error>> {
    let inputs = [
        r#"{"future":{"z":1,"a":2,"decimal":0.123456789012345678901234567890123456789,"exponent":2.5000e-06,"large":18446744073709551617},"sections":[],"is_green":false,"schema_version":1,"coverage_state":"empty","historical_sections":[]}"#,
        r#"{ "historical_sections" : [ ], "coverage_state" : "empty", "schema_version" : 1, "is_green" : false, "sections" : [ ], "future" : { "large" : 18446744073709551617, "exponent" : 2.5000e-06, "a" : 2, "decimal" : 0.123456789012345678901234567890123456789, "z" : 1 } }"#,
    ];
    let expected = r#"{"coverage_state":"empty","future":{"a":2,"decimal":0.123456789012345678901234567890123456789,"exponent":2.5000e-06,"large":18446744073709551617,"z":1},"historical_sections":[],"is_green":false,"schema_version":1,"sections":[]}"#;
    let raw_future_values = [
        r#"{"z":1,"a":2,"decimal":0.123456789012345678901234567890123456789,"exponent":2.5000e-06,"large":18446744073709551617}"#,
        r#"{ "large" : 18446744073709551617, "exponent" : 2.5000e-06, "a" : 2, "decimal" : 0.123456789012345678901234567890123456789, "z" : 1 }"#,
    ];
    let mut publication = AssessmentJsonPublication::new();
    for (input, expected_raw) in inputs.into_iter().zip(raw_future_values) {
        assert!(publication.republish(input).is_ok());
        assert_eq!(publication.published_json(), Some(expected));
        assert_eq!(
            publication
                .published()
                .map(|report| report.coverage_state()),
            Some(&CoverageState::Empty)
        );
        let report = publication.published().ok_or("publication missing")?;
        let future = report
            .extensions()
            .get("future")
            .ok_or("future extension missing")?;
        assert_eq!(future["a"], 2);
        assert_eq!(
            report.raw_extension("future").map(RawValue::get),
            Some(expected_raw)
        );
        assert_eq!(
            report.raw_extension_number(&[
                inventory_assessment::report::json::JsonPathSegment::Key("future".to_owned()),
                inventory_assessment::report::json::JsonPathSegment::Key("decimal".to_owned()),
            ]),
            Some("0.123456789012345678901234567890123456789")
        );
        assert_eq!(
            report.raw_extension_number(&[
                inventory_assessment::report::json::JsonPathSegment::Key("future".to_owned()),
                inventory_assessment::report::json::JsonPathSegment::Key("exponent".to_owned()),
            ]),
            Some("2.5000e-06")
        );
        assert_eq!(
            report.raw_extension_number(&[
                inventory_assessment::report::json::JsonPathSegment::Key("future".to_owned()),
                inventory_assessment::report::json::JsonPathSegment::Key("large".to_owned()),
            ]),
            Some("18446744073709551617")
        );
    }
    Ok(())
}

proptest! {
    #[test]
    fn publication_preserves_arbitrary_precision_extensions(
        integer in 18_446_744_073_709_551_616u128..=u128::MAX,
        fractional_digits in any::<u64>(),
    ) {
        let fraction = format!("{fractional_digits:020}");
        let decimal = format!("0.{fraction}");
        let input = format!(
            r#"{{"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[],"future":{{"integer":{integer},"decimal":{decimal},"quoted":"{integer}.{fraction}"}}}}"#,
        );
        let mut publication = AssessmentJsonPublication::new();
        prop_assert!(publication.republish(&input).is_ok());
        let output = publication.published_json().unwrap_or("");
        prop_assert!(output.contains(&integer.to_string()));
        prop_assert!(output.contains(&decimal));
        let report = publication
            .published()
            .ok_or_else(|| TestCaseError::fail("publication missing"))?;
        let expected_integer = integer.to_string();
        let expected_quoted = format!("{integer}.{fraction}");
        prop_assert_eq!(
            report.raw_extension_number(&[
                inventory_assessment::report::json::JsonPathSegment::Key("future".to_owned()),
                inventory_assessment::report::json::JsonPathSegment::Key("integer".to_owned()),
            ]),
            Some(expected_integer.as_str()),
        );
        prop_assert_eq!(
            report.raw_extension_number(&[
                inventory_assessment::report::json::JsonPathSegment::Key("future".to_owned()),
                inventory_assessment::report::json::JsonPathSegment::Key("decimal".to_owned()),
            ]),
            Some(decimal.as_str()),
        );
        let inner_expected_quoted = format!(r#""quoted":"{expected_quoted}""#);
        prop_assert!(
            report
                .raw_extension("future")
                .is_some_and(|raw| raw.get().contains(&inner_expected_quoted)),
        );
    }
}

proptest! {
    #[test]
    fn publication_accepts_only_supported_schema_versions_after_success(version in any::<u64>()) {
        let accepted = r#"{"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[]}"#;
        let candidate = format!(
            r#"{{"schema_version":{version},"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[]}}"#
        );
        let mut publication = AssessmentJsonPublication::new();
        prop_assert!(publication.republish(accepted).is_ok());
        let result = publication.republish(&candidate);
        if version == 1 {
            prop_assert!(result.is_ok());
            prop_assert_eq!(publication.published().map(|report| report.schema_version()), Some(1));
            prop_assert_eq!(publication.published_json().and_then(|wire| serde_json::from_str::<serde_json::Value>(wire).ok()).and_then(|wire| wire["schema_version"].as_u64()), Some(1));
        } else {
            let rejects_version = match result {
                Err(JsonError::UnsupportedSchemaVersion { version: rejected }) => rejected == version,
                _ => false,
            };
            prop_assert!(rejects_version);
            prop_assert!(publication.published().is_none());
            prop_assert!(publication.published_json().is_none());
        }
    }
}

proptest! {
    #[test]
    fn accepted_complete_section_roundtrips_then_adverse_section_is_not_green(
        repetitions in 1usize..=8,
        observed_at_ms in any::<u64>(),
    ) {
        let sources = [b"cur://aws/account-a/2026-12".as_slice(), b"cur://aws/account-b/2026-12".as_slice()];
        let fixture_error = |error: Box<dyn Error>| TestCaseError::fail(error.to_string());
        let keys = [
            resource_key("i-01234567").map_err(fixture_error)?,
            resource_key("i-89abcdef").map_err(fixture_error)?,
        ];
        let successful_scope = scope_key(
            "us-east-1",
            "DescribeInstances",
            Some(keys[0].clone()),
        ).map_err(fixture_error)?;
        let complete_scope = [ScopeOutcomeEvidence::new(
            &successful_scope,
            ScopeOutcome::Complete,
            sources[0],
        )];
        let findings = [
            finding(sources[0], b"i-01234567").map_err(fixture_error)?,
            finding(sources[1], b"i-89abcdef").map_err(fixture_error)?,
        ];
        let selected = repetitions.saturating_sub(1) % findings.len();
        let selected_findings = [&findings[0], &findings[1]];
        let selected_slice = if selected == 0 { &selected_findings[..1] } else { &selected_findings[..] };
        let links = [(&keys[0], sources[0]), (&keys[1], sources[1])];
    let resource_coverage = [
        ResourceCoverageEvidence::new(&keys[0], Eligibility::Eligible, true, sources[0]),
        ResourceCoverageEvidence::new(&keys[1], Eligibility::Eligible, true, sources[1]),
    ];
    let adverse_link = (&keys[0], sources[0]);
        let mut accepted_builder = ViewBuilder::new();
        let accepted_result = accepted_builder.add_section(SectionInput {
            id: "findings",
            status: SectionStatus::Complete,
            findings: selected_slice,
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &resource_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &complete_scope,
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms,
        });
        prop_assert!(accepted_result.is_ok());
        let accepted = accepted_builder
            .section("findings")
            .cloned()
            .ok_or_else(|| TestCaseError::fail("complete section disappeared"))?;
        prop_assert!(accepted.is_green());
        prop_assert_eq!(accepted.findings().len(), selected + 1);
        prop_assert_eq!(accepted.observed_at_ms(), observed_at_ms);
        prop_assert_eq!(accepted.source_links().len(), 2);
        prop_assert_eq!(accepted.findings()[0].rank(), 1);
        prop_assert_eq!(accepted.findings()[0].amount_basis(), AmountBasis::Gross { usd_micros: 125_000_000 });
        prop_assert_eq!(accepted.findings()[0].coverage_class(), CoverageClass::Fresh);
        prop_assert_eq!(accepted.findings()[0].finding().subject_key(), selected_slice[0].subject_key());
        prop_assert_eq!(
            accepted.findings()[0].finding().subject_key(),
            b"i-01234567"
        );
        if selected == 1 {
            prop_assert_eq!(accepted.findings()[1].rank(), 2);
            prop_assert_eq!(
                accepted.findings()[1].finding().subject_key(),
                b"i-89abcdef"
            );
        }
        let replacement = accepted_builder.replace_section(SectionInput {
            id: "findings",
            status: SectionStatus::Complete,
            findings: selected_slice,
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &resource_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &complete_scope,
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms,
        });
        prop_assert!(replacement.is_ok());
        prop_assert_eq!(accepted_builder.section("findings"), Some(&accepted));

        let adverse_coverage = [ResourceCoverageEvidence::new(
            &keys[0],
            Eligibility::Unknown,
            false,
            sources[0],
        )];
        accepted_builder.replace_section(SectionInput {
            id: "findings",
            status: SectionStatus::Unavailable,
            findings: &[],
            eligible_resources: ResourceDenominator::Unknown,
            default_resources: ResourceDenominator::Unknown,
            resource_coverage: &adverse_coverage,
            expected_scopes: ScopeDenominator::Known { expected: 1 },
            scope_outcomes: &[ScopeOutcomeEvidence::new(
                &successful_scope,
                ScopeOutcome::Inaccessible,
                sources[0],
            )],
            source_links: &[adverse_link],
            scope_explanations: &[ScopeExplanation::new(
                ScopeOutcome::Inaccessible,
                &successful_scope,
                sources[0],
                b"inventory access denied",
            )],
            observed_at_ms: observed_at_ms.saturating_add(1),
        }).map_err(|error| TestCaseError::fail(format!("adverse section rejected: {error:?}")))?;
        let adverse = accepted_builder.finish();
        prop_assert!(!adverse.is_green());
        let adverse_section = adverse.section("findings").ok_or_else(|| TestCaseError::fail("adverse section disappeared"))?;
        prop_assert_eq!(adverse_section.status(), SectionStatus::Unavailable);
        prop_assert!(!adverse_section.is_green());
        prop_assert_eq!(adverse_section.unavailable_scopes(), 1);
        prop_assert_eq!(adverse_section.unknown_scopes(), 0);
    }
}
