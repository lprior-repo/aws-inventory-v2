//! Current-only projection into the existing savings CSV consumer. Findings,
//! identities, provenance and periods are supplied by the live report; this
//! module does not synthesize report or AWS evidence.
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_CSV_OUTPUT_BYTES, MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER,
    SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

use super::{CheckId, Classification};

const MAX_AMOUNT_TEXT_BYTES: usize = crate::report::csv::savings::MAX_SAVINGS_AMOUNT_BYTES;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SavingsProjectionError {
    #[error("classification cannot be projected as savings: {0:?}")]
    NotPriced(Classification),
    #[error("savings amount cannot be represented")]
    AmountNotRepresentable,
    #[error("finding is not bound to the current assessment")]
    NotCurrentFinding,
    #[error("finding rule does not match the selected waste check")]
    FindingRuleMismatch,
    #[error("duplicate savings binding in batch")]
    DuplicateBinding,
    #[error("batch contains a row without a priced savings result")]
    BatchRowNotPriced,
    #[error("batch exceeds the savings recommendation limit")]
    TooManyRows,
    #[error("batch exceeds the savings CSV output limit")]
    OutputTooLarge,
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

fn amount_text(monthly_savings: i128) -> Result<String, SavingsProjectionError> {
    if monthly_savings <= 0 {
        return Err(SavingsProjectionError::AmountNotRepresentable);
    }
    let whole = monthly_savings / 1_000_000;
    let fraction = u64::try_from(monthly_savings % 1_000_000)
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut digits = 1usize;
    let mut rest = whole / 10;
    while rest > 0 {
        digits = digits
            .checked_add(1)
            .ok_or(SavingsProjectionError::AmountNotRepresentable)?;
        rest /= 10;
    }
    let capacity = digits
        .checked_add(7)
        .filter(|size| *size <= MAX_AMOUNT_TEXT_BYTES)
        .ok_or(SavingsProjectionError::AmountNotRepresentable)?;
    let mut text = String::new();
    text.try_reserve_exact(capacity)
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    use std::fmt::Write;
    write!(text, "{whole}.{fraction:06}")
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    Ok(text)
}

fn current_finding_ordinal(view: &AssessmentView<'_>, requested: FindingView<'_>) -> Option<u32> {
    let ordinal = view.findings().position(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
            && candidate.finding().period() == requested.finding().period()
            && candidate
                .finding()
                .selected_provenance()
                .evidence_reference()
                == requested
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
    })?;
    u32::try_from(ordinal).ok()
}

fn identity(check: CheckId, finding: FindingView<'_>) -> (CheckId, [u8; 32]) {
    (check, *finding.resource().digest().as_bytes())
}

fn project_one(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: super::WorkloadEvidence,
    rate: super::OnDemandRate,
    threshold: i128,
) -> Result<String, SavingsProjectionError> {
    let Some(report_local_id) = current_finding_ordinal(view, finding) else {
        return Err(SavingsProjectionError::NotCurrentFinding);
    };
    if finding.finding().rule_id() != check.finding_rule_id() {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    let classification = super::classify(check, evidence, rate, threshold);
    let Classification::Priced { monthly_savings } = classification else {
        return Err(SavingsProjectionError::NotPriced(classification));
    };
    let required_quantity_hours = match check {
        CheckId::OffHoursNonprodRuntime => evidence
            .observed_running_hours
            .zip(evidence.scheduled_window_hours)
            .and_then(|(running, scheduled)| running.checked_sub(scheduled)),
        CheckId::UnmatchedReservedInstance => evidence.observed_running_hours,
    };
    if evidence.deployed_resource_digest != Some(*finding.resource().digest().as_bytes()) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(super::NotAssessedReason::MissingDeployedIdentity),
        ));
    }
    if !rate.is_bound_to(
        check,
        finding,
        required_quantity_hours,
        evidence.instance_type_digest,
    ) {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(super::NotAssessedReason::MissingRateBinding),
        ));
    }
    if finding.resource().kind.as_str() != "AWS::EC2::Instance"
        || !safe_report.finding_matches(
            report_local_id,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        )
    {
        return Err(SavingsProjectionError::NotCurrentFinding);
    }
    let text = amount_text(monthly_savings)?;
    let recommendation = SavingsRecommendationInput::new(
        finding,
        Some(text.as_str()),
        "USD",
        BillingPeriod::Monthly,
    )
    .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    encode_savings_csv(view, safe_report, &[recommendation])
        .map_err(SavingsProjectionError::Projection)
}

/// Project a batch from the same live report. Only exact current finding
/// bindings are eligible; duplicate (check, deployed resource) bindings fail
/// closed, while distinct check IDs remain isolated.
pub fn project_savings_batch(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[(
        CheckId,
        FindingView<'_>,
        super::WorkloadEvidence,
        super::OnDemandRate,
        i128,
    )],
) -> Result<String, SavingsProjectionError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRows);
    }
    let mut seen: Vec<(CheckId, [u8; 32])> = Vec::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut csv = String::new();
    csv.try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for (check, finding, evidence, rate, threshold) in rows {
        if current_finding_ordinal(view, *finding).is_none() {
            return Err(SavingsProjectionError::NotCurrentFinding);
        }
        let binding = identity(*check, *finding);
        if seen.contains(&binding) {
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        seen.try_reserve(1)
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        let document = project_one(
            *check,
            view,
            safe_report,
            *finding,
            *evidence,
            *rate,
            *threshold,
        )
        .map_err(|_| SavingsProjectionError::BatchRowNotPriced)?;
        let body = document
            .strip_prefix(SAVINGS_CSV_HEADER)
            .ok_or(SavingsProjectionError::NotCurrentFinding)?;
        let next_len = csv
            .len()
            .checked_add(body.len())
            .filter(|length| *length <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        let additional = next_len
            .checked_sub(csv.len())
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        csv.try_reserve(additional)
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        csv.push_str(body);
        seen.push(binding);
    }
    Ok(csv)
}

/// Current-only single-row projection. The check ID is an explicit binding
/// input so callers cannot accidentally reuse a finding for another policy.
pub fn project_savings_row(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: super::WorkloadEvidence,
    rate: super::OnDemandRate,
    threshold: i128,
) -> Result<String, SavingsProjectionError> {
    project_one(check, view, safe_report, finding, evidence, rate, threshold)
}

#[cfg(test)]
pub(crate) mod consumer_tests {
    use std::error::Error;

    use super::{SavingsProjectionError, project_savings_batch, project_savings_row};
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    };
    use crate::evidence::view::{
        AssessmentView, FindingView, ResourceCoverageEvidence, ResourceDenominator,
        ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
    };
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    use super::super::{
        CheckId, Classification, NotAssessedReason, OnDemandRate, WorkloadClass, WorkloadEvidence,
    };

    fn with_live_report<T>(
        cost_consent: bool,
        redact_account: bool,
        check: CheckId,
        evidence_id: u8,
        run: impl FnOnce(
            &AssessmentView<'_>,
            &ShareSafeReport<'_>,
            FindingView<'_>,
        ) -> Result<T, Box<dyn Error>>,
    ) -> Result<T, Box<dyn Error>> {
        let account = AccountId::parse("123456789012")?;
        let key = ResourceKey {
            account: account.clone(),
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::EC2::Instance")?,
            id: ResourceId::parse("i-0abc1234")?,
        };
        let source = b"cloudwatch://lookback";
        let findings = [
            fixture_finding(CheckId::OffHoursNonprodRuntime, evidence_id, 11)?,
            fixture_finding(CheckId::UnmatchedReservedInstance, evidence_id ^ 0x80, 12)?,
        ];
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            source,
        )];
        let finding_refs = [&findings[0], &findings[1]];
        let mut builder = ViewBuilder::new();
        let source_links = [(&key, source.as_slice())];
        builder.add_section(SectionInput {
            id: "savings",
            status: SectionStatus::Partial,
            findings: &finding_refs,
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
        let view = builder.finish();
        let accounts = if redact_account {
            vec![account.clone()]
        } else {
            Vec::new()
        };
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
        let policy = if cost_consent {
            policy.with_cost_consent()
        } else {
            policy
        };
        let safe = share_view(&view, &policy)?;
        let view_finding = view
            .findings()
            .find(|finding| finding.finding().rule_id() == check.finding_rule_id())
            .ok_or("missing view finding")?;
        run(&view, &safe, view_finding)
    }

    fn fixture_finding(
        check: CheckId,
        evidence_id: u8,
        period: u64,
    ) -> Result<Finding, Box<dyn Error>> {
        let envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
            1000,
            AmountBasis::Gross { usd_micros: 1 },
        )?;
        Ok(Finding::new(
            check.finding_rule_id(),
            b"2",
            b"i-0abc1234",
            b"cloudwatch://lookback",
            EvidenceReference::from_bytes([evidence_id; 32]),
            period,
            envelope,
        )?)
    }

    fn deployed_digest() -> [u8; 32] {
        let key = ResourceKey {
            account: AccountId::parse("123456789012").expect("test fixture account"),
            region: Region::parse("us-east-1").expect("test fixture region"),
            kind: Kind::parse("AWS::EC2::Instance").expect("test fixture kind"),
            id: ResourceId::parse("i-0abc1234").expect("test fixture ID"),
        };
        *key.digest().as_bytes()
    }

    fn bound_rate(
        finding: FindingView<'_>,
        usage_hours: i128,
    ) -> Result<OnDemandRate, Box<dyn Error>> {
        use crate::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
        use crate::prices::p02::{PriceInstant, ingest_offer_file};
        use crate::prices::p04::{
            EC2_FAMILY, Ec2Query, LicenseModel, OperatingSystem, Platform, Tenancy, price_ec2_hours,
        };
        use inventory_fleet_core::Partition;

        const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2024-12-01T00:00:00Z","products":{"SKU":{"sku":"SKU","productFamily":"Compute Instance","attributes":{"servicecode":"AmazonEC2","instanceType":"m5.large","operatingSystem":"Linux","platform":"NA","regionCode":"us-east-1","tenancy":"Shared","licenseModel":"No License required"}}},"terms":{"OnDemand":{"SKU":{"SKU.TERM":{"sku":"SKU","offerTermCode":"TERM","effectiveDate":"2024-01-01","termAttributes":{},"priceDimensions":{"SKU.TERM.HOURLY":{"rateCode":"SKU.TERM.HOURLY","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.234567"}}}}}}}}"#;
        let region = Region::parse("us-east-1")?;
        let index = ingest_offer_file(Partition::Aws, region.clone(), OFFER)?;
        let hours = UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(
                usage_hours
                    .checked_mul(10_000_000_000)
                    .ok_or("hour overflow")?,
            ),
        )?;
        let query = Ec2Query {
            partition: Partition::Aws,
            family: EC2_FAMILY,
            instance_type: "m5.large",
            platform: Platform::Linux,
            region: &region,
            operating_system: OperatingSystem::Linux,
            tenancy: Tenancy::Shared,
            license_model: LicenseModel::NoLicenseRequired,
            hours,
            currency: Currency::USD,
            at: PriceInstant::parse("2024-12-01T00:00:00Z")?,
        };
        let price = price_ec2_hours(&index, query)?;
        Ok(OnDemandRate::from_ec2_quote(
            price,
            finding,
            "m5.large",
            usage_hours,
        )?)
    }

    fn off_hours_evidence(running: i128, lookback: Option<i128>, window: i128) -> WorkloadEvidence {
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(running),
            lookback_hours: lookback,
            scheduled_window_hours: Some(window),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some(*blake3::hash(b"m5.large").as_bytes()),
            on_demand_line_observed: false,
            deployed_resource_digest: Some(deployed_digest()),
        }
    }

    fn unmatched_evidence(
        reservation_scope: Option<u64>,
        uncovered_scope: Option<u64>,
        line: bool,
    ) -> WorkloadEvidence {
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: Some(1),
            lookback_hours: Some(744),
            scheduled_window_hours: None,
            reservation_scope,
            uncovered_scope,
            instance_type_digest: Some(*blake3::hash(b"m5.large").as_bytes()),
            on_demand_line_observed: line,
            deployed_resource_digest: Some(deployed_digest()),
        }
    }

    pub fn live_report_projection_and_evidence_recovery() -> Result<(), Box<dyn Error>> {
        with_live_report(
            true,
            false,
            CheckId::OffHoursNonprodRuntime,
            17,
            |view, safe, finding| {
                let evidence = off_hours_evidence(161, Some(744), 160);
                let rate = bound_rate(finding, 1)?;
                let priced = project_savings_row(
                    CheckId::OffHoursNonprodRuntime,
                    view,
                    safe,
                    finding,
                    evidence,
                    rate,
                    1_000_000,
                )?;
                assert!(priced.contains("1.234567,USD,monthly,"));
                let invalid = project_savings_row(
                    CheckId::OffHoursNonprodRuntime,
                    view,
                    safe,
                    finding,
                    off_hours_evidence(161, None, 160),
                    rate,
                    1_000_000,
                );
                assert!(matches!(
                    invalid,
                    Err(SavingsProjectionError::NotPriced(
                        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
                    ))
                ));
                let recovered = project_savings_row(
                    CheckId::OffHoursNonprodRuntime,
                    view,
                    safe,
                    finding,
                    evidence,
                    rate,
                    1_000_000,
                )?;
                assert_eq!(recovered, priced);
                Ok(())
            },
        )
    }

    pub fn unpriced_and_stale_findings_are_rejected() -> Result<(), Box<dyn Error>> {
        with_live_report(
            true,
            false,
            CheckId::UnmatchedReservedInstance,
            17,
            |view, safe, finding| {
                assert!(matches!(
                    project_savings_row(
                        CheckId::UnmatchedReservedInstance,
                        view,
                        safe,
                        finding,
                        unmatched_evidence(None, None, true),
                        OnDemandRate::unbound(Some(21_880_000)),
                        1_000_000,
                    ),
                    Err(SavingsProjectionError::NotPriced(_))
                ));
                let stale_result = with_live_report(
                    true,
                    false,
                    CheckId::OffHoursNonprodRuntime,
                    18,
                    |_, _, stale| {
                        Ok(project_savings_row(
                            CheckId::OffHoursNonprodRuntime,
                            view,
                            safe,
                            stale,
                            off_hours_evidence(161, Some(744), 160),
                            OnDemandRate::unbound(Some(12_345_670_000)),
                            1_000_000,
                        ))
                    },
                )?;
                assert!(matches!(
                    stale_result,
                    Err(SavingsProjectionError::NotCurrentFinding)
                ));
                Ok(())
            },
        )
    }

    pub fn redaction_and_cost_consent_are_retained() -> Result<(), Box<dyn Error>> {
        let withheld = with_live_report(
            false,
            true,
            CheckId::OffHoursNonprodRuntime,
            17,
            |view, safe, finding| -> Result<String, Box<dyn Error>> {
                Ok(project_savings_row(
                    CheckId::OffHoursNonprodRuntime,
                    view,
                    safe,
                    finding,
                    off_hours_evidence(161, Some(744), 160),
                    bound_rate(finding, 1)?,
                    1_000_000,
                )?)
            },
        )?;
        assert!(withheld.contains(",,USD,monthly,"));
        let consented = with_live_report(
            true,
            false,
            CheckId::OffHoursNonprodRuntime,
            17,
            |view, safe, finding| -> Result<String, Box<dyn Error>> {
                Ok(project_savings_row(
                    CheckId::OffHoursNonprodRuntime,
                    view,
                    safe,
                    finding,
                    off_hours_evidence(161, Some(744), 160),
                    bound_rate(finding, 1)?,
                    1_000_000,
                )?)
            },
        )?;
        assert!(consented.contains("123456789012,1.234567,USD,monthly,"));
        Ok(())
    }

    pub fn foreign_finding_is_rejected() -> Result<(), Box<dyn Error>> {
        with_live_report(
            true,
            false,
            CheckId::OffHoursNonprodRuntime,
            17,
            |view, safe, _finding| {
                with_live_report(
                    true,
                    false,
                    CheckId::OffHoursNonprodRuntime,
                    18,
                    |_, _, foreign| {
                        assert!(matches!(
                            project_savings_row(
                                CheckId::OffHoursNonprodRuntime,
                                view,
                                safe,
                                foreign,
                                off_hours_evidence(161, Some(744), 160),
                                OnDemandRate::unbound(Some(12_345_670_000)),
                                1_000_000,
                            ),
                            Err(SavingsProjectionError::NotCurrentFinding)
                        ));
                        Ok(())
                    },
                )
            },
        )
    }

    pub fn duplicate_binding_fails_but_distinct_check_projects() -> Result<(), Box<dyn Error>> {
        with_live_report(
            true,
            false,
            CheckId::OffHoursNonprodRuntime,
            17,
            |view, safe, finding| {
                let row = (
                    CheckId::OffHoursNonprodRuntime,
                    finding,
                    off_hours_evidence(161, Some(744), 160),
                    bound_rate(finding, 1)?,
                    1_000_000,
                );
                assert!(matches!(
                    project_savings_batch(view, safe, &[row, row]),
                    Err(SavingsProjectionError::DuplicateBinding)
                ));
                let unmatched = view
                    .findings()
                    .find(|candidate| {
                        candidate.finding().rule_id()
                            == CheckId::UnmatchedReservedInstance.finding_rule_id()
                    })
                    .ok_or("missing unmatched finding")?;
                let distinct = (
                    CheckId::UnmatchedReservedInstance,
                    unmatched,
                    unmatched_evidence(Some(7), Some(7), true),
                    bound_rate(unmatched, 1)?,
                    1,
                );
                let batch = project_savings_batch(view, safe, &[row, distinct])?;
                assert!(matches!(
                    project_savings_batch(
                        view,
                        safe,
                        &[(
                            CheckId::OffHoursNonprodRuntime,
                            finding,
                            off_hours_evidence(161, Some(744), 160),
                            OnDemandRate::unbound(Some(12_345_670_000)),
                            1_000_000,
                        )],
                    ),
                    Err(SavingsProjectionError::BatchRowNotPriced)
                ));
                assert_eq!(batch.matches("\r\n").count(), 3);
                assert!(batch.contains("1.234567,USD,monthly,"));
                assert_eq!(batch.matches("1.234567,USD,monthly,").count(), 2);
                Ok(())
            },
        )
    }
}
