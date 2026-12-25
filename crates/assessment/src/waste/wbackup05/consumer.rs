use crate::evidence::fact::{DedupOutcome, FactError, FindingLog};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::prices::p01::{Currency, DecimalScaled, PriceDate, Unit, UsageQuantity};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::quote::{
    ItemRateQuery, RateCandidate, price_item_tiered_quantity, resolve_item_rate,
};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_CSV_OUTPUT_BYTES, MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

use super::{
    Assessment, BackupEvidence, CheckId, Classification, EvidenceUnavailable, PriceUnit,
    ScopedMonthlyRate, assess, policy, priced_classification, priced_recommendation_for_amount,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPriceLookup<'a> {
    pub sku: &'a str,
    pub dimension_code: &'a str,
}

#[derive(Debug, thiserror::Error)]
pub enum BackupConsumerError {
    #[error("finding does not match the deployed Backup identity, scope, or policy")]
    FindingBinding,
    #[error("finding resource does not match its account-region log scope")]
    MixedScope,
    #[error(transparent)]
    Fact(#[from] FactError),
    #[error("duplicate Backup policy and recovery-point identity in batch")]
    DuplicateBinding,
    #[error("a priced Backup finding could not be projected through the current report")]
    ProjectionBinding,
    #[error("Backup pricing or report output exceeds configured bounds")]
    BoundExceeded,
    #[error(transparent)]
    Recommendation(#[from] super::RecommendationError),
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

#[derive(Debug)]
pub struct BackupBatchResult {
    pub assessments: Vec<Assessment>,
    pub savings_csv: String,
}

fn offer_matches_storage_class(
    dimensions: &[(String, String)],
    storage_class: super::BackupStorageClass,
) -> bool {
    let expected = match storage_class {
        super::BackupStorageClass::Warm => "Warm",
        super::BackupStorageClass::Cold => "Cold",
    };
    dimensions
        .iter()
        .any(|(key, value)| key.as_str() == "storagetype" && value.as_str() == expected)
        && dimensions
            .iter()
            .any(|(key, value)| key.as_str() == "operation" && value.as_str() == "Storage")
}

fn date_millis(date: PriceDate) -> Option<i64> {
    let date = time::Date::from_calendar_date(
        i32::from(date.year()),
        time::Month::try_from(date.month()).ok()?,
        date.day(),
    )
    .ok()?;
    let millis = date.midnight().assume_utc().unix_timestamp_nanos() / 1_000_000;
    i64::try_from(millis).ok()
}

struct ResolvedMonthlyPrice<'a> {
    rate: ScopedMonthlyRate<'a>,
    total_minor_units: i128,
}

fn resolve_monthly_rate<'a>(
    index: &'a PriceIndex,
    lookup: BackupPriceLookup<'_>,
    finding: FindingView<'_>,
    evidence: BackupEvidence<'a>,
) -> Option<ResolvedMonthlyPrice<'a>> {
    let scope = evidence.dependency_scope?;
    if scope.is_empty()
        || lookup.sku.is_empty()
        || lookup.dimension_code.is_empty()
        || index.region() != &finding.resource().region
    {
        return None;
    }
    let dimensions = [
        ("regionCode", finding.resource().region.as_str()),
        ("servicecode", "AWSBackup"),
        ("operation", "Storage"),
        (
            "storagetype",
            match evidence.storage_class? {
                super::BackupStorageClass::Warm => "Warm",
                super::BackupStorageClass::Cold => "Cold",
            },
        ),
    ];
    let candidates = [RateCandidate {
        sku: lookup.sku,
        dimension_code: lookup.dimension_code,
    }];
    let query = ItemRateQuery {
        partition: index.partition(),
        region: &finding.resource().region,
        service_code: "AWSBackup",
        dimensions: &dimensions,
        candidates: &candidates,
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at: PriceInstant::midnight(index.source_date()),
        tier: 0,
    };
    let resolved = resolve_item_rate(index, query).ok()?;
    let rate = resolved.rate();
    if rate.begin_range() != "0" {
        return None;
    }
    if !offer_matches_storage_class(resolved.offer().dimensions(), evidence.storage_class?)
        || resolved.candidate().dimension_code != rate.dimension_code()
        || rate.unit() != "GB-Mo"
        || rate.amount().currency() != Currency::USD
    {
        return None;
    }
    let unit_amount = rate.amount().scaled_units();
    let stored_gib = evidence.stored_gib?;

    if stored_gib < 0 || unit_amount < 0 {
        return None;
    }
    let scaled_quantity = stored_gib.checked_mul(10_000_000_000)?;
    let quantity =
        UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(scaled_quantity)).ok()?;
    let priced = price_item_tiered_quantity(index, query, quantity).ok()?;
    if !std::ptr::eq(priced.source(), index) || priced.priced().total().currency() != Currency::USD
    {
        return None;
    }
    let scaled_total = priced.priced().total().scaled_units();
    if scaled_total % 100_000_000 != 0 {
        return None;
    }
    if priced.priced().charges().len() == 1 {
        let unit_product = stored_gib.checked_mul(unit_amount)?;
        if !super::flux_core::single_charge_product_is_exact(unit_product) {
            return None;
        }
    }
    let total_minor_units = scaled_total / 100_000_000;
    let start = date_millis(rate.effective_interval().starts_on())?;
    let end = match rate.effective_interval().ends_before() {
        Some(date) => date_millis(date)?.checked_sub(1)?,
        None => i64::MAX,
    };
    Some(ResolvedMonthlyPrice {
        rate: ScopedMonthlyRate {
            scaled_usd_per_gigabyte_month: unit_amount,
            unit: PriceUnit::GigabyteMonth,
            fractional_digits: 2,
            currency: "USD",
            dependency_scope: scope,
            effective_from_ms: start,
            effective_through_ms: end,
            source: index.publication_timestamp(),
        },
        total_minor_units,
    })
}

fn source_matches_evidence(
    check: CheckId,
    evidence: BackupEvidence<'_>,
    resource: &inventory_core::inventory::ResourceKey,
    source: &[u8],
) -> bool {
    let Ok(scope) = std::str::from_utf8(source) else {
        return false;
    };
    if !scope.starts_with("aws/") {
        return false;
    }
    let resource_matches = |reference: Option<&str>, field: &str| {
        reference.is_none_or(|reference| {
            super::resource_evidence_reference_matches(
                Some(scope),
                Some(resource.id.as_str()),
                resource.kind.as_str(),
                field,
                Some(reference),
            )
        })
    };
    match check {
        CheckId::OrphanedClusterSnapshot => {
            resource_matches(
                evidence.measured_monthly_charge_ref,
                "measured-monthly-charge",
            ) && resource_matches(evidence.binding_quote_ref, "binding-quote")
                && resource_matches(evidence.cluster_inventory_ref, "cluster-inventory")
                && resource_matches(evidence.cluster_absence_ref, "cluster-absence")
        }
        CheckId::VaultLockExcludedCleanup => {
            resource_matches(evidence.vault_lock_mode_ref, "vault-lock-mode")
                && resource_matches(evidence.retention_expires_at_ref, "retention-expires-at")
        }
    }
}

pub(super) fn evidence_source_matches(
    check: CheckId,
    evidence: BackupEvidence<'_>,
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
    source: &[u8],
) -> bool {
    let Some(scope) = evidence.dependency_scope else {
        return false;
    };
    let expected_scope = format!("aws/{account}/{region}");
    if scope != expected_scope || source != expected_scope.as_bytes() {
        return false;
    }
    match check {
        CheckId::OrphanedClusterSnapshot => {
            evidence
                .measured_monthly_charge_ref
                .is_none_or(|reference| {
                    super::resource_evidence_reference_matches(
                        Some(scope),
                        Some(id),
                        kind,
                        "measured-monthly-charge",
                        Some(reference),
                    )
                })
                && evidence.binding_quote_ref.is_none_or(|reference| {
                    super::resource_evidence_reference_matches(
                        Some(scope),
                        Some(id),
                        kind,
                        "binding-quote",
                        Some(reference),
                    )
                })
                && evidence.cluster_inventory_ref.is_none_or(|reference| {
                    super::resource_evidence_reference_matches(
                        Some(scope),
                        Some(id),
                        kind,
                        "cluster-inventory",
                        Some(reference),
                    )
                })
                && evidence.cluster_absence_ref.is_none_or(|reference| {
                    super::resource_evidence_reference_matches(
                        Some(scope),
                        Some(id),
                        kind,
                        "cluster-absence",
                        Some(reference),
                    )
                })
        }
        CheckId::VaultLockExcludedCleanup => {
            evidence.vault_lock_mode_ref.is_none_or(|reference| {
                super::resource_evidence_reference_matches(
                    Some(scope),
                    Some(id),
                    kind,
                    "vault-lock-mode",
                    Some(reference),
                )
            }) && evidence.retention_expires_at_ref.is_none_or(|reference| {
                super::resource_evidence_reference_matches(
                    Some(scope),
                    Some(id),
                    kind,
                    "retention-expires-at",
                    Some(reference),
                )
            })
        }
    }
}

fn finding_matches(check: CheckId, evidence: BackupEvidence<'_>, finding: FindingView<'_>) -> bool {
    let resource = finding.resource();
    if evidence.dependency_scope.is_some()
        && !source_matches_evidence(
            check,
            evidence,
            resource,
            finding.finding().evidence_source(),
        )
    {
        return false;
    }
    let subject_matches = finding.finding().subject_key() == resource.id.as_str().as_bytes();
    subject_matches
        && match check {
            CheckId::VaultLockExcludedCleanup => {
                resource.kind.as_str() == "AWS::Backup::RecoveryPoint"
            }
            CheckId::OrphanedClusterSnapshot => {
                resource.kind.as_str() == "AWS::RDS::DBClusterSnapshot"
            }
        }
        && match check {
            CheckId::OrphanedClusterSnapshot => match evidence.recovery_point_id {
                Some(id) => !id.is_empty() && resource.id.as_str().as_bytes() == id.as_bytes(),
                None => false,
            },
            CheckId::VaultLockExcludedCleanup => true,
        }
        && evidence.kind == Some(check.eligible_kind())
        && !finding.finding().evidence_source().is_empty()
        && finding.finding().rule_id() == check.as_str().as_bytes()
        && match evidence.dependency_scope {
            Some(scope) => !scope.is_empty(),
            None => true,
        }
        && match check {
            CheckId::VaultLockExcludedCleanup => true,
            CheckId::OrphanedClusterSnapshot => match evidence.dependency_scope {
                None => true,
                Some(_) => evidence_source_matches(
                    check,
                    evidence,
                    resource.account.as_str(),
                    resource.region.as_str(),
                    resource.kind.as_str(),
                    resource.id.as_str(),
                    finding.finding().evidence_source(),
                ),
            },
        }
}

#[cfg(test)]
mod offer_tests {
    use super::offer_matches_storage_class;
    use crate::waste::wbackup05::BackupStorageClass;

    #[test]
    fn selected_backup_offer_must_bind_exact_storage_tier_and_storage_operation() {
        assert!(offer_matches_storage_class(
            &[
                ("storagetype".into(), "Warm".into()),
                ("operation".into(), "Storage".into())
            ],
            BackupStorageClass::Warm,
        ));
        assert!(offer_matches_storage_class(
            &[
                ("storagetype".into(), "Cold".into()),
                ("operation".into(), "Storage".into())
            ],
            BackupStorageClass::Cold,
        ));
        assert!(!offer_matches_storage_class(
            &[
                ("storagetype".into(), "Cold".into()),
                ("operation".into(), "Storage".into())
            ],
            BackupStorageClass::Warm,
        ));
        assert!(!offer_matches_storage_class(
            &[
                ("storagetype".into(), "AWSBackup-DataTransfer".into()),
                ("operation".into(), "Storage".into())
            ],
            BackupStorageClass::Warm,
        ));
        assert!(!offer_matches_storage_class(
            &[
                ("storagetype".into(), "Warm".into()),
                ("operation".into(), "DataTransfer".into())
            ],
            BackupStorageClass::Warm,
        ));
    }
}

fn record_scoped_findings(rows: &[BackupBatchRow<'_, '_>]) -> Result<(), BackupConsumerError> {
    let mut findings = FindingLog::new();
    let mut orphan_scope: Option<(
        &inventory_core::inventory::AccountId,
        &inventory_core::inventory::Region,
    )> = None;
    for (check, finding, _, _, _, _) in rows {
        let resource = finding.resource();
        if *check == CheckId::OrphanedClusterSnapshot {
            match orphan_scope {
                Some((account, region)) => {
                    if account != &resource.account || region != &resource.region {
                        return Err(BackupConsumerError::MixedScope);
                    }
                }
                None => orphan_scope = Some((&resource.account, &resource.region)),
            }
        }
        match findings.record(finding.finding())? {
            DedupOutcome::Added | DedupOutcome::Replaced { .. } => {}
            DedupOutcome::Duplicate { .. } => return Err(BackupConsumerError::DuplicateBinding),
        }
    }
    Ok(())
}

type BackupBatchRow<'data, 'price> = (
    CheckId,
    FindingView<'data>,
    BackupEvidence<'data>,
    Option<(&'price PriceIndex, BackupPriceLookup<'price>)>,
    i128,
    i128,
);

fn current_finding(view: &AssessmentView<'_>, requested: FindingView<'_>) -> bool {
    view.findings().any(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
    })
}

pub fn assess_current_batch<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    rows: &[BackupBatchRow<'data, '_>],
) -> Result<BackupBatchResult, BackupConsumerError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(BackupConsumerError::BoundExceeded);
    }
    record_scoped_findings(rows)?;
    let mut seen: Vec<(CheckId, &inventory_core::inventory::ResourceKey)> = Vec::new();
    let mut assessments = Vec::new();
    let mut savings_csv = String::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| BackupConsumerError::BoundExceeded)?;
    assessments
        .try_reserve_exact(rows.len())
        .map_err(|_| BackupConsumerError::BoundExceeded)?;
    savings_csv
        .try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| BackupConsumerError::BoundExceeded)?;
    savings_csv.push_str(SAVINGS_CSV_HEADER);

    for (check, finding, evidence, price, threshold, lookback_days) in rows {
        if *lookback_days != policy(*check).lookback_days
            || !current_finding(view, *finding)
            || !finding_matches(*check, *evidence, *finding)
        {
            return Err(BackupConsumerError::FindingBinding);
        }
        let resource = finding.resource();
        if seen
            .iter()
            .any(|(seen_check, seen_resource)| *seen_check == *check && *seen_resource == resource)
        {
            return Err(BackupConsumerError::DuplicateBinding);
        }
        seen.try_reserve(1)
            .map_err(|_| BackupConsumerError::BoundExceeded)?;
        seen.push((*check, resource));

        let mut current_evidence = *evidence;
        let resolved_price = price
            .and_then(|(index, lookup)| resolve_monthly_rate(index, lookup, *finding, *evidence));
        current_evidence.rate = resolved_price.as_ref().map(|resolved| resolved.rate);
        let mut assessment = assess(current_evidence, *threshold, policy(*check).lookback_days);
        assessment.resource = Some(resource.clone());
        let finding_result = assessment
            .findings
            .iter_mut()
            .find(|result| result.check_id == check.as_str())
            .ok_or(BackupConsumerError::BoundExceeded)?;
        if *check == CheckId::VaultLockExcludedCleanup
            && (evidence.recovery_point_id != Some(resource.id.as_str())
                || !evidence_source_matches(
                    *check,
                    *evidence,
                    resource.account.as_str(),
                    resource.region.as_str(),
                    resource.kind.as_str(),
                    resource.id.as_str(),
                    finding.finding().evidence_source(),
                ))
        {
            finding_result.outcome =
                Classification::NotAssessed(EvidenceUnavailable::ProtectionStateUnknown);
            finding_result.recovery_point_id = None;
            finding_result.unpriced_reason =
                super::unpriced_reason(*check, finding_result.outcome);
        }
        let outcome = finding_result.outcome;

        if priced_classification(outcome).is_some() {
            let rate = current_evidence
                .rate
                .ok_or(BackupConsumerError::BoundExceeded)?;
            let mut amount = String::new();
            let amount_to_publish = match resolved_price.as_ref() {
                Some(resolved) => resolved.total_minor_units,
                None => return Err(BackupConsumerError::BoundExceeded),
            };
            let recommendation = priced_recommendation_for_amount(
                *check,
                current_evidence,
                *finding,
                rate.currency,
                BillingPeriod::Monthly,
                amount_to_publish,
                &mut amount,
            )?
            .ok_or(BackupConsumerError::ProjectionBinding)?;
            let document = encode_savings_csv(view, safe_report, &[recommendation])?;
            let body = document
                .strip_prefix(SAVINGS_CSV_HEADER)
                .ok_or(BackupConsumerError::ProjectionBinding)?;
            let next_len = savings_csv
                .len()
                .checked_add(body.len())
                .filter(|len| *len <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
                .ok_or(BackupConsumerError::BoundExceeded)?;
            savings_csv
                .try_reserve(next_len.saturating_sub(savings_csv.len()))
                .map_err(|_| BackupConsumerError::BoundExceeded)?;
            savings_csv.push_str(body);
        }
        assessments.push(assessment);
    }
    Ok(BackupBatchResult {
        assessments,
        savings_csv,
    })
}
