use super::*;

use inventory_assessment::evidence::fact::{
    AmountBasis, DedupOutcome, Eligibility, FindingLog,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    SAVINGS_CSV_HEADER, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wother01::{
    IDLE_BILLING_PERIOD, IDLE_CURRENCY, IdleObservation, RecordError,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

type ConsumerResult = Result<(), Box<dyn std::error::Error>>;

const ACCOUNT: &str = "123456789012";
const SOURCE: &[u8] = b"wother01://metrics";
const OBSERVED: u64 = 1_702_512_000_000;
const PERIOD: u64 = 1_699_920_000_000;

fn idle_cache_classification() -> wother01::BoundClassification {
    wother01::classify_cache_bound(&cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]))
}

fn observation<'a>(
    check: CheckId,
    cluster_id: &'a str,
    account_id: &'a str,
    reference: u8,
) -> IdleObservation<'a> {
    IdleObservation {
        check,
        cluster_id,
        account_id,
        region_id: REGION,
        evidence_source: SOURCE,
        evidence_reference: [reference; 32],
        period: PERIOD,
        observed_at_ms: OBSERVED,
    }
}

fn recorded_for(log: &FindingLog, check: CheckId, cluster_id: &str) -> ConsumerResult {
    let entry = log
        .entries()
        .first()
        .ok_or("idle observation was not stored")?;
    assert_eq!(entry.rule_id(), check.as_str().as_bytes());
    assert_eq!(entry.subject_key(), cluster_id.as_bytes());
    assert_eq!(entry.period(), PERIOD);
    assert_eq!(entry.envelope().amount_basis(), AmountBasis::KnownZero);
    assert_eq!(entry.envelope().confidence_permille(), 900);
    Ok(())
}

fn recorded(log: &FindingLog) -> ConsumerResult {
    recorded_for(log, CheckId::IdleElastiCacheCluster, CACHE_ID)
}

fn assert_no_idle_savings(log: &FindingLog) {
    assert!(
        log.entries().iter().all(|entry| {
            entry.envelope().amount_basis() == AmountBasis::Absent
                && entry.envelope().context().eligibility() == Eligibility::Unknown
        }),
        "adverse evidence leaves no successful idle savings result",
    );
}

#[test]
fn idle_observation_is_bound_to_subject_period_and_known_scope() -> ConsumerResult {
    let classification = idle_cache_classification();
    let mut log = FindingLog::new();
    assert_eq!(
        wother01::record_idle_observation(
            &classification,
            observation(CheckId::IdleElastiCacheCluster, CACHE_ID, ACCOUNT, 7),
            &mut log,
        )?,
        DedupOutcome::Added,
    );
    recorded(&log)?;
    let entry = log.entries().first().ok_or("entry vanished")?;
    let scope = match entry.envelope().context().scope() {
        inventory_assessment::evidence::fact::ResourceScope::Known(id) => {
            id.as_bytes().to_vec()
        }
        inventory_assessment::evidence::fact::ResourceScope::Unknown => {
            return Err("scope should be known".into());
        }
    };
    assert_eq!(scope, b"aws/123456789012");
    assert_eq!(
        entry.envelope().context().eligibility(),
        inventory_assessment::evidence::fact::Eligibility::Eligible
    );
    Ok(())
}

#[test]
fn non_idle_mismatched_and_invalid_account_observations_fail_closed() -> ConsumerResult {
    let mut log = FindingLog::new();
    let idle = idle_cache_classification();
    let valid = observation(CheckId::IdleElastiCacheCluster, CACHE_ID, ACCOUNT, 7);
    assert_eq!(
        wother01::record_idle_observation(&idle, valid.clone(), &mut log)?,
        DedupOutcome::Added,
    );
    let rejected = wother01::classify_cache_bound(&{
        let mut input = cache(vec![
            node(CACHE_NODE_A, &zeros_count()),
            node(CACHE_NODE_B, &zeros_count()),
        ]);
        input.engine = CloudEngine::Memcached;
        input
    });
    assert_eq!(
        wother01::record_idle_observation(
            &rejected,
            IdleObservation {
                observed_at_ms: OBSERVED + 1,
                ..observation(CheckId::IdleElastiCacheCluster, CACHE_ID, ACCOUNT, 7)
            },
            &mut log,
        ),
        Err(RecordError::NotIdle),
    );
    assert_no_idle_savings(&log);
    let mut identity_log = FindingLog::new();
    assert_eq!(
        wother01::record_idle_observation(&idle, valid, &mut identity_log)?,
        DedupOutcome::Added,
    );
    assert_eq!(
        wother01::record_idle_observation(
            &idle_cache_classification(),
            observation(CheckId::IdleRedshiftCluster, CACHE_ID, ACCOUNT, 7),
            &mut identity_log,
        ),
        Err(RecordError::CheckMismatch),
    );
    assert_eq!(
        wother01::record_idle_observation(
            &idle,
            observation(CheckId::IdleElastiCacheCluster, "cache-other", ACCOUNT, 7),
            &mut identity_log,
        ),
        Err(RecordError::ResourceMismatch),
    );
    assert_eq!(
        wother01::record_idle_observation(
            &idle,
            observation(CheckId::IdleElastiCacheCluster, CACHE_ID, "12345", 7),
            &mut identity_log,
        ),
        Err(RecordError::InvalidAccount),
    );
    assert_eq!(
        identity_log.len(),
        1,
        "cross-resource and identity failures leave the prior success untouched",
    );
    recorded(&identity_log)?;
    Ok(())
}

#[test]
fn replayed_idle_observations_dedup_and_replacement_tracks_the_newer_clock() -> ConsumerResult {
    let cases = [
        (
            CheckId::IdleElastiCacheCluster,
            CACHE_ID,
            idle_cache_classification(),
        ),
        (
            CheckId::IdleRedshiftCluster,
            REDSHIFT_ID,
            wother01::classify_redshift_bound(&redshift()),
        ),
    ];
    for (check, cluster_id, classification) in cases {
        let mut log = FindingLog::new();
        let first = observation(check, cluster_id, ACCOUNT, 7);
        assert_eq!(
            wother01::record_idle_observation(&classification, first.clone(), &mut log)?,
            DedupOutcome::Added,
        );
        let observation_key = log.entries().first().ok_or("entry")?.observation_key();
        assert_eq!(
            wother01::record_idle_observation(&classification, first.clone(), &mut log)?,
            DedupOutcome::Duplicate { observation_key },
        );
        assert_eq!(log.len(), 1, "duplicate does not grow the log for {check:?}");
        let newer = IdleObservation {
            observed_at_ms: OBSERVED + 1,
            ..first
        };
        assert_eq!(
            wother01::record_idle_observation(&classification, newer, &mut log)?,
            DedupOutcome::Replaced { observation_key },
        );
        recorded_for(&log, check, cluster_id)?;
        let entry = log.entries().first().ok_or("entry vanished")?;
        let [selected, newer_source] = entry.provenance() else {
            return Err("expected original and newer provenance".into());
        };
        assert_eq!(
            entry.envelope().observed_at_ms(),
            OBSERVED,
            "an equivalent newer observation retains the selected envelope for {check:?}",
        );
        assert_eq!(selected.observation().observed_at_ms(), OBSERVED);
        assert_eq!(
            newer_source.observation().observed_at_ms(),
            OBSERVED + 1,
            "replacement retains the newer clock as provenance for {check:?}",
        );
    }
    Ok(())
}

fn resource_key(
    check: CheckId,
    cluster_id: &str,
) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse(REGION)?,
        kind: Kind::parse(check.kind_str())?,
        id: ResourceId::parse(cluster_id)?,
    })
}

fn view_for<'a>(
    finding: &'a inventory_assessment::evidence::fact::Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        inventory_assessment::evidence::fact::Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "other-waste",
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
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(key, SOURCE)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED,
    })?;
    Ok(builder.finish())
}

fn safe_report(
    view: &AssessmentView<'_>,
) -> Result<
    inventory_assessment::report::redaction::ShareSafeReport,
    Box<dyn std::error::Error>,
> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    Ok(share_view(
        view,
        &RedactionPolicy::new(&accounts, &resources, &contacts),
    )?)
}

fn project_idle_savings_csv(
    log: &FindingLog,
    check: CheckId,
    cluster_id: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    if log.len() != 1 {
        return Err("expected exactly one idle finding".into());
    }
    let finding = log.entries().first().ok_or("idle finding missing")?;
    let key = resource_key(check, cluster_id)?;
    let view = view_for(finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view)?;
    Ok(wother01::encode_idle_savings_csv(&view, &safe, finding_view)?)
}

fn record_and_project_idle_savings_csv(
    log: &mut FindingLog,
    classification: &wother01::BoundClassification,
    observation: IdleObservation<'_>,
) -> Result<String, Box<dyn std::error::Error>> {
    let check = observation.check;
    let cluster_id = observation.cluster_id;
    wother01::record_idle_observation(classification, observation, log)?;
    project_idle_savings_csv(log, check, cluster_id)
}

fn idle_savings_csv(
    check: CheckId,
    cluster_id: &str,
    classification: &wother01::BoundClassification,
    reference: u8,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut log = FindingLog::new();
    record_and_project_idle_savings_csv(
        &mut log,
        classification,
        observation(check, cluster_id, ACCOUNT, reference),
    )
}

#[test]
fn idle_finding_projects_current_only_unpriced_savings() -> ConsumerResult {
    let classification = idle_cache_classification();
    let csv = idle_savings_csv(
        CheckId::IdleElastiCacheCluster,
        CACHE_ID,
        &classification,
        7,
    )?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}{ACCOUNT},,USD,monthly,unknown\r\n"),
        "no amount is invented: coverage stays unknown with an empty amount cell",
    );
    assert!(!csv.contains(",0,"), "zero savings must never be rendered");
    Ok(())
}

#[test]
fn redshift_idle_finding_reaches_consuming_savings_boundary_unpriced() -> ConsumerResult {
    let classification = wother01::classify_redshift_bound(&redshift());
    let csv = idle_savings_csv(
        CheckId::IdleRedshiftCluster,
        REDSHIFT_ID,
        &classification,
        11,
    )?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}{ACCOUNT},,USD,monthly,unknown\r\n"),
    );

    let mut log = FindingLog::new();
    let bound_classification = wother01::classify_redshift_bound(&redshift());
    assert_eq!(
        wother01::record_idle_observation(
            &bound_classification,
            observation(CheckId::IdleRedshiftCluster, REDSHIFT_ID, ACCOUNT, 11),
            &mut log,
        )?,
        DedupOutcome::Added,
    );
    let finding = log.entries().first().ok_or("redshift finding missing")?;
    let key = resource_key(CheckId::IdleRedshiftCluster, REDSHIFT_ID)?;
    let view = view_for(finding, &key)?;
    assert_eq!(
        wother01::idle_savings_recommendation(
            view.findings().next().ok_or("redshift view empty")?,
            Some("12.34"),
        ),
        Err(wother01::IdleRecommendationError::PricedIdleFinding),
    );
    recorded_for(&log, CheckId::IdleRedshiftCluster, REDSHIFT_ID)
}

#[test]
fn recommendation_from_another_evidence_reference_is_unbound() -> ConsumerResult {
    let classification = idle_cache_classification();
    let mut original_log = FindingLog::new();
    let mut foreign_log = FindingLog::new();
    let original_observation =
        observation(CheckId::IdleElastiCacheCluster, CACHE_ID, ACCOUNT, 7);
    let foreign_observation = IdleObservation {
        observed_at_ms: OBSERVED + 1,
        ..observation(CheckId::IdleElastiCacheCluster, CACHE_ID, ACCOUNT, 9)
    };
    wother01::record_idle_observation(
        &classification,
        original_observation,
        &mut original_log,
    )?;
    wother01::record_idle_observation(&classification, foreign_observation, &mut foreign_log)?;
    let original = original_log
        .entries()
        .first()
        .ok_or("original finding missing")?;
    let foreign = foreign_log
        .entries()
        .first()
        .ok_or("foreign finding missing")?;
    assert_eq!(original.stable_id(), foreign.stable_id());
    assert_ne!(
        original.selected_provenance().evidence_reference(),
        foreign.selected_provenance().evidence_reference(),
    );
    let key = resource_key(CheckId::IdleElastiCacheCluster, CACHE_ID)?;
    let original_view = view_for(original, &key)?;
    let foreign_view = view_for(foreign, &key)?;
    let foreign_finding = foreign_view.findings().next().ok_or("foreign view empty")?;
    let foreign_recommendation = SavingsRecommendationInput::new(
        foreign_finding,
        None,
        IDLE_CURRENCY,
        IDLE_BILLING_PERIOD,
    )?;
    let safe_original = safe_report(&original_view)?;
    assert_eq!(
        encode_savings_csv(&original_view, &safe_original, &[foreign_recommendation]),
        Err(SavingsProjectionError::UnboundEvidence),
    );
    Ok(())
}

#[test]
fn stable_id_is_stable_across_evidence_references() -> ConsumerResult {
    let classification = idle_cache_classification();
    let mut log_seven = FindingLog::new();
    let mut log_nine = FindingLog::new();
    for (reference, log) in [(7_u8, &mut log_seven), (9_u8, &mut log_nine)] {
        wother01::record_idle_observation(
            &classification,
            observation(CheckId::IdleElastiCacheCluster, CACHE_ID, ACCOUNT, reference),
            log,
        )?;
    }
    let with_seven = log_seven.entries().first().ok_or("entry")?;
    let with_nine = log_nine.entries().first().ok_or("entry")?;
    assert_eq!(
        with_seven.stable_id(),
        with_nine.stable_id(),
        "evidence references select provenance without changing subject identity",
    );
    assert_ne!(
        with_seven.evidence_reference(),
        with_nine.evidence_reference(),
    );
    Ok(())
}

#[test]
fn idle_savings_boundary_rejects_non_idle_and_unknown_facts() -> ConsumerResult {
    let classification = idle_cache_classification();
    let mut log = FindingLog::new();
    wother01::record_idle_observation(
        &classification,
        observation(CheckId::IdleElastiCacheCluster, CACHE_ID, ACCOUNT, 7),
        &mut log,
    )?;
    let finding = log.entries().first().ok_or("finding missing")?;
    let key = resource_key(CheckId::IdleElastiCacheCluster, CACHE_ID)?;
    let view = view_for(finding, &key)?;
    let safe = safe_report(&view)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    assert_eq!(
        wother01::idle_savings_recommendation(finding_view, Some("12.34")),
        Err(wother01::IdleRecommendationError::PricedIdleFinding),
    );
    let recommendation = wother01::idle_savings_recommendation(finding_view, None)?;
    assert_eq!(recommendation.amount(), None);
    assert_eq!(recommendation.currency().as_str(), IDLE_CURRENCY);
    assert_eq!(recommendation.billing_period(), IDLE_BILLING_PERIOD);
    assert!(wother01::encode_idle_savings_csv(&view, &safe, finding_view)?.ends_with(
        ",monthly,unknown\r\n"
    ));

    let mut adverse_input = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    adverse_input.nodes[1].processed_commands.samples.pop();
    let adverse = wother01::classify_cache_bound(&adverse_input);
    let mut adverse_log = FindingLog::new();
    assert_eq!(
        wother01::record_idle_observation(
            &adverse,
            observation(CheckId::IdleElastiCacheCluster, CACHE_ID, ACCOUNT, 8),
            &mut adverse_log,
        ),
        Err(RecordError::NotIdle),
    );
    assert_no_idle_savings(&adverse_log);
    let unknown = adverse_log.entries().first().ok_or("unknown fact missing")?;
    let unknown_key = resource_key(CheckId::IdleElastiCacheCluster, CACHE_ID)?;
    let unknown_view = view_for(unknown, &unknown_key)?;
    assert_eq!(
        wother01::idle_savings_recommendation(
            unknown_view.findings().next().ok_or("unknown view empty")?,
            None,
        ),
        Err(wother01::IdleRecommendationError::NotIdleFinding),
    );
    Ok(())
}

#[test]
fn savings_projection_is_stable_across_replays() -> ConsumerResult {
    let classification = idle_cache_classification();
    let first = idle_savings_csv(
        CheckId::IdleElastiCacheCluster,
        CACHE_ID,
        &classification,
        7,
    )?;
    let second = idle_savings_csv(
        CheckId::IdleElastiCacheCluster,
        CACHE_ID,
        &classification,
        7,
    )?;
    assert_eq!(first, second, "same evidence projects the same csv");
    assert!(first.ends_with(",monthly,unknown\r\n"));
    assert!(first.starts_with(SAVINGS_CSV_HEADER));
    Ok(())
}

#[test]
fn adverse_observation_after_success_does_not_leave_stale_idle_finding() -> ConsumerResult {
    let mut active_commands = zeros_count();
    active_commands[0] = 1;
    let cache_active = cache(vec![
        node(CACHE_NODE_A, &active_commands),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    let mut cache_missing = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    cache_missing.nodes[1].processed_commands.samples.pop();
    let mut active_cpu = [0; 30];
    active_cpu[0] = 1;
    let mut redshift_active = redshift();
    redshift_active.cpu = redshift_cpu(&active_cpu);
    let mut redshift_missing = redshift();
    redshift_missing.connections.samples.pop();

    let cases = [
        (
            CheckId::IdleElastiCacheCluster,
            CACHE_ID,
            idle_cache_classification(),
            wother01::classify_cache_bound(&cache_missing),
        ),
        (
            CheckId::IdleElastiCacheCluster,
            CACHE_ID,
            idle_cache_classification(),
            wother01::classify_cache_bound(&cache_active),
        ),
        (
            CheckId::IdleRedshiftCluster,
            REDSHIFT_ID,
            wother01::classify_redshift_bound(&redshift()),
            wother01::classify_redshift_bound(&redshift_missing),
        ),
        (
            CheckId::IdleRedshiftCluster,
            REDSHIFT_ID,
            wother01::classify_redshift_bound(&redshift()),
            wother01::classify_redshift_bound(&redshift_active),
        ),
    ];
    for (check, cluster_id, accepted_classification, rejected_classification) in cases {
        let mut log = FindingLog::new();
        let accepted = record_and_project_idle_savings_csv(
            &mut log,
            &accepted_classification,
            observation(check, cluster_id, ACCOUNT, 7),
        )?;
        assert_eq!(
            accepted,
            format!("{SAVINGS_CSV_HEADER}{ACCOUNT},,USD,monthly,unknown\r\n"),
        );
        recorded_for(&log, check, cluster_id)?;

        let adverse = IdleObservation {
            observed_at_ms: OBSERVED + 1,
            ..observation(check, cluster_id, ACCOUNT, 7)
        };
        let error = record_and_project_idle_savings_csv(
            &mut log,
            &rejected_classification,
            adverse,
        )
        .expect_err("adverse observation must not publish a savings CSV");
        assert_eq!(
            error.downcast_ref::<RecordError>(),
            Some(&RecordError::NotIdle)
        );
        assert_no_idle_savings(&log);
        assert_eq!(
            log.len(),
            1,
            "no partial additional publication for {check:?}"
        );
        let entry = log.entries().first().ok_or("unknown finding missing")?;
        assert_eq!(entry.rule_id(), check.as_str().as_bytes());
        assert_eq!(entry.subject_key(), cluster_id.as_bytes());
        assert_eq!(entry.envelope().observed_at_ms(), OBSERVED + 1);

        let recovered = record_and_project_idle_savings_csv(
            &mut log,
            &accepted_classification,
            IdleObservation {
                observed_at_ms: OBSERVED + 2,
                ..observation(check, cluster_id, ACCOUNT, 7)
            },
        )?;
        assert_eq!(
            recovered,
            format!("{SAVINGS_CSV_HEADER}{ACCOUNT},,USD,monthly,unknown\r\n"),
            "a later valid observation recovers only the same idle subject for {check:?}",
        );
        assert_eq!(log.len(), 1);
        let recovered_finding = log.entries().first().ok_or("recovered finding missing")?;
        assert_eq!(recovered_finding.rule_id(), check.as_str().as_bytes());
        assert_eq!(recovered_finding.subject_key(), cluster_id.as_bytes());
        assert_eq!(recovered_finding.envelope().amount_basis(), AmountBasis::KnownZero);
    }
    Ok(())
}

#[test]
fn incomplete_telemetry_window_cannot_publish_idle_evidence() -> ConsumerResult {
    let mut input = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    input.lookback_days = 29;
    let classification = wother01::classify_cache_bound(&input);
    assert_eq!(classification.window_end_ms(), None);
    let mut log = FindingLog::new();
    assert_eq!(
        wother01::record_idle_observation(
            &classification,
            observation(CheckId::IdleElastiCacheCluster, CACHE_ID, ACCOUNT, 7),
            &mut log,
        ),
        Err(RecordError::InvalidWindow),
    );
    assert!(log.is_empty(), "incomplete telemetry cannot publish known zero");
    Ok(())
}

#[test]
fn account_and_window_are_bound_to_each_classification() -> ConsumerResult {
    let cases = [
        (
            CheckId::IdleElastiCacheCluster,
            CACHE_ID,
            idle_cache_classification(),
        ),
        (
            CheckId::IdleRedshiftCluster,
            REDSHIFT_ID,
            wother01::classify_redshift_bound(&redshift()),
        ),
    ];
    for (check, cluster_id, classification) in cases {
        let mut log = FindingLog::new();
        assert_eq!(classification.account_id(), ACCOUNT);
        assert_eq!(classification.region_id(), REGION);
        assert_eq!(classification.period(), Some(PERIOD));
        assert_eq!(classification.window_end_ms(), Some(OBSERVED));
        let accepted = observation(check, cluster_id, ACCOUNT, 7);
        assert_eq!(
            wother01::record_idle_observation(&classification, accepted.clone(), &mut log)?,
            DedupOutcome::Added,
        );
        recorded_for(&log, check, cluster_id)?;

        let foreign_account = IdleObservation {
            account_id: "210987654321",
            observed_at_ms: OBSERVED + 1,
            ..accepted.clone()
        };
        assert_eq!(
            wother01::record_idle_observation(&classification, foreign_account, &mut log),
            Err(RecordError::AccountMismatch),
        );
        let foreign_region = IdleObservation {
            region_id: "us-west-2",
            observed_at_ms: OBSERVED + 1,
            ..accepted.clone()
        };
        assert_eq!(
            wother01::record_idle_observation(&classification, foreign_region, &mut log),
            Err(RecordError::RegionMismatch),
        );
        let invalid_region = IdleObservation {
            region_id: "bad region",
            observed_at_ms: OBSERVED + 1,
            ..accepted.clone()
        };
        assert_eq!(
            wother01::record_idle_observation(&classification, invalid_region, &mut log),
            Err(RecordError::InvalidRegion),
        );
        let foreign_period = IdleObservation {
            period: PERIOD - 1,
            observed_at_ms: OBSERVED + 1,
            ..accepted.clone()
        };
        assert_eq!(
            wother01::record_idle_observation(&classification, foreign_period, &mut log),
            Err(RecordError::PeriodMismatch),
        );
        let stale = IdleObservation {
            observed_at_ms: OBSERVED - 1,
            ..accepted.clone()
        };
        assert_eq!(
            wother01::record_idle_observation(&classification, stale, &mut log),
            Err(RecordError::StaleObservation),
        );
        assert_eq!(log.len(), 1, "foreign observations cannot replace {check:?}");
        let mut invalid_account = accepted.clone();
        invalid_account.account_id = "invalid";
        assert_eq!(
            wother01::record_idle_observation(&classification, invalid_account, &mut log),
            Err(RecordError::InvalidAccount),
        );
        let invalid_check = IdleObservation {
            check: CheckId::IdleRedshiftCluster,
            observed_at_ms: OBSERVED + 1,
            ..accepted.clone()
        };
        assert_eq!(
            wother01::record_idle_observation(&classification, invalid_check, &mut log),
            Err(RecordError::CheckMismatch),
        );
        recorded_for(&log, check, cluster_id)?;
        assert_eq!(
            log.entries().first().ok_or("entry missing")?.envelope().observed_at_ms(),
            OBSERVED,
        );
        let observation_key = log.entries().first().ok_or("entry missing")?.observation_key();
        assert_eq!(
            wother01::record_idle_observation(&classification, accepted, &mut log)?,
            DedupOutcome::Duplicate { observation_key },
            "matching account and completed-window evidence remains usable after rejected input for {check:?}",
        );
        assert_eq!(log.len(), 1);
    }
    Ok(())
}
