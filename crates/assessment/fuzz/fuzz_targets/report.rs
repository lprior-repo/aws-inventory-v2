#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceContext, EvidenceReference, Finding,
    FindingLog, ObservationInput, ReasonCode,
};
use inventory_assessment::evidence::view::{
    ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, ScopeExplanation,
    ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::json::{AssessmentJson, CoverageState, decode, encode};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

const MAX_INPUT_BYTES: usize = 65_536;
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const RESOURCE_ID: &str = "i-0abc1234";
const SOURCE: &[u8] = b"inventory://report/fuzz";

fn fixture_resource() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("fixture account"),
        region: Region::parse("us-east-1").expect("fixture region"),
        kind: Kind::parse("AWS::EC2::Instance").expect("fixture kind"),
        id: ResourceId::parse(RESOURCE_ID).expect("fixture resource ID"),
    }
}

fn fixture_scope(resource: Option<ResourceKey>) -> ScopeKey {
    ScopeKey::new(
        AccountId::parse("123456789012").expect("fixture account"),
        Region::parse("us-east-1").expect("fixture region"),
        ServiceId::parse("ec2").expect("fixture service"),
        OperationId::parse("DescribeInstances").expect("fixture operation"),
        resource,
    )
    .expect("fixture scope")
}

fn fixture_finding() -> Finding {
    let mut log = FindingLog::new();
    log.record_observation(ObservationInput {
        rule_id: b"aws.ec2.cost",
        rule_version: b"2",
        subject_key: RESOURCE_ID.as_bytes(),
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes([17; 32]),
        period: 17,
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")
            .expect("fixture context"),
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    })
    .expect("fixture observation");
    *log.entries().first().expect("fixture finding")
}

fn encoded_fixture(partial: bool) -> String {
    let key = fixture_resource();
    let finding = fixture_finding();
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let source_links = [(&key, SOURCE)];
    let scope = fixture_scope(Some(key.clone()));
    let (status, outcome, denominator, explanation) = if partial {
        (
            SectionStatus::Partial,
            ScopeOutcome::Unobserved,
            ScopeDenominator::Unknown,
            Some(ScopeExplanation::new(
                ScopeOutcome::Unobserved,
                &scope,
                SOURCE,
                b"scope was not observed",
            )),
        )
    } else {
        (
            SectionStatus::Complete,
            ScopeOutcome::Complete,
            ScopeDenominator::Known { expected: 1 },
            None,
        )
    };
    let outcomes = [ScopeOutcomeEvidence::new(&scope, outcome, SOURCE)];
    let explanations: Vec<_> = explanation.into_iter().collect();
    let mut builder = ViewBuilder::new();
    builder
        .add_section(SectionInput {
            id: if partial {
                "partial-seed"
            } else {
                "complete-seed"
            },
            status,
            findings: &[&finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: denominator,
            scope_outcomes: &outcomes,
            source_links: &source_links,
            scope_explanations: &explanations,
            observed_at_ms: OBSERVED_AT_MS,
        })
        .expect("fixture section");
    encode(&builder.finish()).expect("fixture report")
}

fn assert_decoded_report(report: &AssessmentJson) {
    if report.is_green() {
        assert_eq!(report.coverage_state(), &CoverageState::Reported);
        assert!(!report.sections().is_empty());
        assert_ne!(
            report.extensions().get("has_rejected_sections"),
            Some(&Value::Bool(true))
        );
        assert!(
            report
                .sections()
                .iter()
                .all(|section| { section.get("is_green").and_then(Value::as_bool) == Some(true) })
        );
    }
    report
        .sections()
        .iter()
        .chain(report.historical_sections())
        .for_each(assert_section_consistency);
}

fn assert_section_consistency(section: &Value) {
    let coverage = section
        .get("coverage")
        .expect("validated section has coverage");
    let resources = coverage
        .get("resources")
        .and_then(Value::as_array)
        .expect("validated coverage has resources");
    let scopes = coverage
        .get("scopes")
        .and_then(Value::as_array)
        .expect("validated coverage has scopes");
    let resources_complete = assert_resource_denominators(coverage, resources);
    let scopes_complete = assert_scope_denominators(coverage, scopes);
    let coverage_complete =
        resources_complete && scopes_complete && count_unknown_resources(resources) == 0;
    assert_eq!(
        section.get("coverage_complete").and_then(Value::as_bool),
        Some(coverage_complete),
    );
    let green = section.get("is_green").and_then(Value::as_bool);
    let complete_status = section.get("status").and_then(Value::as_str) == Some("complete");
    assert_eq!(green, Some(complete_status));
    if green == Some(true) {
        assert!(coverage_complete);
        assert!(
            scopes
                .iter()
                .all(|scope| { scope.get("outcome").and_then(Value::as_str) == Some("complete") })
        );
        let findings = section
            .get("findings")
            .and_then(Value::as_array)
            .expect("validated section has findings");
        assert!(findings.iter().all(finding_evidence_complete));
        assert!(!resources.is_empty() || !scopes.is_empty() || !findings.is_empty());
    }
}

fn finding_evidence_complete(finding: &Value) -> bool {
    let Some(envelope) = finding.get("envelope") else {
        return false;
    };
    let Some(context) = envelope.get("context") else {
        return false;
    };
    let amount_state = envelope
        .get("amount_basis")
        .and_then(|amount| amount.get("state"))
        .and_then(Value::as_str);
    envelope.get("coverage").and_then(Value::as_str) == Some("fresh")
        && envelope.get("reason").and_then(Value::as_str) == Some("none")
        && matches!(amount_state, Some("known_zero" | "gross"))
        && context.get("eligibility").and_then(Value::as_str) == Some("eligible")
        && context
            .get("scope")
            .and_then(|scope| scope.get("state"))
            .and_then(Value::as_str)
            == Some("known")
}

fn assert_resource_denominators(coverage: &Value, resources: &[Value]) -> bool {
    assert_eq!(
        coverage.get("unknown_resources").and_then(Value::as_u64),
        Some(count_unknown_resources(resources)),
    );
    let mut complete = true;
    for (denominator, eligibility) in [
        ("eligible_resources", "eligible"),
        ("default_resources", "default_resource"),
    ] {
        let value = coverage
            .get(denominator)
            .expect("validated coverage has denominators");
        if value.get("state").and_then(Value::as_str) != Some("known") {
            complete = false;
            continue;
        }
        let claimed = value.get("eligible").and_then(Value::as_u64);
        let observed = value.get("observed").and_then(Value::as_u64);
        let row_count = count_resources(resources, eligibility, false);
        let observed_count = count_resources(resources, eligibility, true);
        assert_eq!(claimed, Some(row_count));
        assert_eq!(observed, Some(observed_count));
        complete &= claimed == observed;
    }
    complete
}

fn count_resources(resources: &[Value], eligibility: &str, observed_only: bool) -> u64 {
    u64::try_from(
        resources
            .iter()
            .filter(|resource| {
                resource.get("eligibility").and_then(Value::as_str) == Some(eligibility)
                    && (!observed_only
                        || resource.get("observed").and_then(Value::as_bool) == Some(true))
            })
            .count(),
    )
    .expect("bounded row count")
}

fn count_unknown_resources(resources: &[Value]) -> u64 {
    u64::try_from(
        resources
            .iter()
            .filter(|resource| {
                !matches!(
                    resource.get("eligibility").and_then(Value::as_str),
                    Some("eligible" | "default_resource")
                )
            })
            .count(),
    )
    .expect("bounded row count")
}

fn assert_scope_denominators(coverage: &Value, scopes: &[Value]) -> bool {
    let known = coverage
        .get("expected_scopes")
        .and_then(|value| value.get("state"))
        .and_then(Value::as_str)
        == Some("known");
    let expected = coverage
        .get("expected_scopes")
        .and_then(|value| value.get("expected"))
        .and_then(Value::as_u64);
    if let Some(expected) = expected {
        assert_eq!(u64::try_from(scopes.len()).ok(), Some(expected));
    }
    for (field, outcomes) in [
        ("complete_scopes", &["complete"][..]),
        ("partial_scopes", &["partial"][..]),
        (
            "unavailable_scopes",
            &["inaccessible", "unsupported", "failed"][..],
        ),
    ] {
        assert_eq!(
            coverage.get(field).and_then(Value::as_u64),
            Some(count_scopes(scopes, outcomes))
        );
    }
    assert_eq!(
        coverage.get("unknown_scopes").and_then(Value::as_u64),
        Some(count_unknown_scopes(scopes)),
    );
    known
        && expected == Some(count_scopes(scopes, &["complete"]))
        && count_unknown_scopes(scopes) == 0
}

fn count_scopes(scopes: &[Value], outcomes: &[&str]) -> u64 {
    u64::try_from(
        scopes
            .iter()
            .filter(|scope| {
                scope
                    .get("outcome")
                    .and_then(Value::as_str)
                    .is_some_and(|outcome| outcomes.contains(&outcome))
            })
            .count(),
    )
    .expect("bounded scope count")
}

fn count_unknown_scopes(scopes: &[Value]) -> u64 {
    u64::try_from(
        scopes
            .iter()
            .filter(|scope| {
                !matches!(
                    scope.get("outcome").and_then(Value::as_str),
                    Some("complete" | "partial" | "inaccessible" | "unsupported" | "failed")
                )
            })
            .count(),
    )
    .expect("bounded scope count")
}

fn assert_raw_extensions_match(left: &AssessmentJson, right: &AssessmentJson) {
    assert_eq!(left.raw_extensions().count(), right.raw_extensions().count());
    assert_eq!(
        left.raw_extension_numbers().count(),
        right.raw_extension_numbers().count(),
    );
    for (key, raw) in left.raw_extensions() {
        let Some(roundtrip_raw) = right.raw_extension(key) else {
            assert!(false, "roundtrip extension is missing");
            return;
        };
        let Ok(left_value) = serde_json::from_str::<Value>(raw.get()) else {
            assert!(false, "source raw extension must remain valid JSON");
            return;
        };
        let Ok(right_value) = serde_json::from_str::<Value>(roundtrip_raw.get()) else {
            assert!(false, "roundtrip raw extension must remain valid JSON");
            return;
        };
        assert_eq!(left_value, right_value);
    }
    for (path, lexeme) in left.raw_extension_numbers() {
        assert_eq!(right.raw_extension_number(path), Some(lexeme));
    }
}

fn assert_reports_match(left: &AssessmentJson, right: &AssessmentJson) {
    assert_eq!(left.coverage_state(), right.coverage_state());
    assert_eq!(left.is_green(), right.is_green());
    assert_eq!(left.sections(), right.sections());
    assert_eq!(left.historical_sections(), right.historical_sections());
    assert_eq!(left.extensions(), right.extensions());
    assert_raw_extensions_match(left, right);
}

fn exercise(input: &[u8]) {
    if input.len() > MAX_INPUT_BYTES {
        return;
    }
    let Ok(text) = std::str::from_utf8(input) else {
        return;
    };
    let Ok(report) = decode(text) else {
        return;
    };
    assert_decoded_report(&report);
    let Ok(canonical) = report.clone().into_json_string() else {
        assert!(false, "decoded report must serialize");
        return;
    };
    let Ok(roundtrip) = decode(&canonical) else {
        assert!(false, "serialized decoded report must decode");
        return;
    };
    assert_decoded_report(&roundtrip);
    assert_reports_match(&report, &roundtrip);
    let mut publication = inventory_assessment::report::json::AssessmentJsonPublication::new();
    let published = publication.republish(text);
    assert_eq!(published.ok(), Some(&report));
    let Some(publication_wire) = publication.published_json() else {
        assert!(false, "successful publication must expose canonical JSON");
        return;
    };
    assert_eq!(publication_wire, canonical);
    let Ok(publication_roundtrip) = decode(publication_wire) else {
        assert!(false, "published canonical report must decode");
        return;
    };
    let Some(published) = publication.published() else {
        assert!(false, "successful publication must retain decoded report");
        return;
    };
    assert_reports_match(published, &publication_roundtrip);
    if report.is_green() {
        assert!(!report.sections().is_empty());
        assert!(report.sections().iter().all(|section| {
            section.get("coverage_complete").and_then(Value::as_bool) == Some(true)
                && section.get("is_green").and_then(Value::as_bool) == Some(true)
        }));
    }
}

fn seed() {
    exercise(encoded_fixture(false).as_bytes());
    exercise(encoded_fixture(true).as_bytes());
    exercise(
        br#"{"schema_version":1,"coverage_state":"empty","is_green":false,"sections":[],"historical_sections":[],"future":{"decimal":0.123456789012345678901234567890123456789,"large":18446744073709551617,"exponent":2.5000e-06}}"#,
    );
}

fuzz_target!(init: { seed(); }, |input: &[u8]| {
    exercise(input);
});
