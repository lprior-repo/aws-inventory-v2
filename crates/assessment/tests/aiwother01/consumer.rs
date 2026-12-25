use super::*;
use inventory_assessment::evidence::fact::{
    AmountBasis, DedupOutcome, Eligibility, EvidenceReference, FindingLog, ResourceScope,
};
use inventory_assessment::waste::wother01::{
    IDLE_CONFIDENCE_PERMILLE, IDLE_RULE_VERSION, IntakeError, IntakeOutcome, Observation,
    record_observation,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const ACCOUNT: &str = "123456789012";
const OTHER_ACCOUNT: &str = "999999999999";
const OTHER_REGION: &str = "us-west-2";
const PERIOD: u64 = 1_699_920;

fn resource(check: CheckId, account: &str, region: &str, id: &str) -> ResourceKey {
    let kind = match check {
        CheckId::IdleElastiCacheCluster => "AWS::ElastiCache::CacheCluster",
        CheckId::IdleRedshiftCluster => "AWS::Redshift::Cluster",
    };
    ResourceKey {
        account: AccountId::parse(account).expect("valid account"),
        region: Region::parse(region).expect("valid region"),
        kind: Kind::parse(kind).expect("valid kind"),
        id: ResourceId::parse(id).expect("valid resource id"),
    }
}

fn reference(byte: u8) -> EvidenceReference {
    EvidenceReference::from_bytes([byte; 32])
}

fn idle_cache() -> Classification {
    wother01::classify_cache(&cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]))
}

fn offer<'a>(
    check: CheckId,
    classification: &'a Classification,
    resource: &'a ResourceKey,
    byte: u8,
) -> Observation<'a> {
    Observation {
        check,
        classification,
        resource,
        evidence_reference: reference(byte),
        period: PERIOD,
        observed_at_ms: PERIOD + u64::from(byte),
    }
}

#[test]
fn idle_cache_classification_binds_one_scoped_finding() {
    let classification = idle_cache();
    let key = resource(CheckId::IdleElastiCacheCluster, ACCOUNT, REGION, CACHE_ID);
    let mut log = FindingLog::new();
    let outcome = record_observation(
        &mut log,
        offer(CheckId::IdleElastiCacheCluster, &classification, &key, 1),
    )
    .expect("idle observation records");
    assert_eq!(outcome, IntakeOutcome::Published(DedupOutcome::Added));
    assert_eq!(log.len(), 1);
    let entry = log.entries().first().expect("finding recorded");
    assert_eq!(
        entry.rule_id(),
        CheckId::IdleElastiCacheCluster.as_str().as_bytes()
    );
    assert_eq!(entry.rule_version(), IDLE_RULE_VERSION);
    assert_eq!(entry.subject_key(), CACHE_ID.as_bytes());
    assert_eq!(entry.period(), PERIOD);
    assert_eq!(
        entry.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(
        entry.envelope().confidence_permille(),
        IDLE_CONFIDENCE_PERMILLE
    );
    assert_eq!(
        entry.selected_context().eligibility(),
        Eligibility::Eligible
    );
    match entry.selected_context().scope() {
        ResourceScope::Known(scope) => assert_eq!(
            scope.as_bytes(),
            format!("aws/{ACCOUNT}/{REGION}").as_bytes()
        ),
        ResourceScope::Unknown => panic!("idle finding must carry a known scope"),
    }
}

#[test]
fn distinct_resources_in_one_account_region_share_a_log() {
    let classification = idle_cache();
    let first = resource(CheckId::IdleElastiCacheCluster, ACCOUNT, REGION, CACHE_ID);
    let second = resource(CheckId::IdleElastiCacheCluster, ACCOUNT, REGION, "cache-b");
    let mut log = FindingLog::new();
    record_observation(
        &mut log,
        offer(CheckId::IdleElastiCacheCluster, &classification, &first, 14),
    )
    .expect("first cluster records");
    let outcome = record_observation(
        &mut log,
        offer(
            CheckId::IdleElastiCacheCluster,
            &classification,
            &second,
            15,
        ),
    )
    .expect("second cluster in the same account and region records");
    assert_eq!(outcome, IntakeOutcome::Published(DedupOutcome::Added));
    assert_eq!(log.len(), 2);
}

#[test]
fn idle_redshift_classification_binds_its_own_check() {
    let classification = wother01::classify_redshift(&redshift());
    let key = resource(CheckId::IdleRedshiftCluster, ACCOUNT, REGION, REDSHIFT_ID);
    let mut log = FindingLog::new();
    record_observation(
        &mut log,
        offer(CheckId::IdleRedshiftCluster, &classification, &key, 2),
    )
    .expect("idle redshift records");
    assert_eq!(log.len(), 1);
    let entry = log.entries().first().expect("finding recorded");
    assert_eq!(
        entry.rule_id(),
        CheckId::IdleRedshiftCluster.as_str().as_bytes()
    );
    assert_eq!(entry.subject_key(), REDSHIFT_ID.as_bytes());
}

#[test]
fn near_miss_and_insufficient_evidence_record_no_finding() {
    let key = resource(CheckId::IdleElastiCacheCluster, ACCOUNT, REGION, CACHE_ID);
    let mut log = FindingLog::new();

    let mut commands = zeros_count();
    commands[3] = 1;
    let active = wother01::classify_cache(&cache(vec![
        node(CACHE_NODE_A, &commands),
        node(CACHE_NODE_B, &zeros_count()),
    ]));
    assert_eq!(
        record_observation(
            &mut log,
            offer(CheckId::IdleElastiCacheCluster, &active, &key, 3)
        )
        .expect("near miss accepted"),
        IntakeOutcome::NoFinding
    );

    let mut missing_history = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    missing_history.nodes[0].processed_commands.samples.clear();
    let not_assessed = wother01::classify_cache(&missing_history);
    assert_eq!(
        record_observation(
            &mut log,
            offer(CheckId::IdleElastiCacheCluster, &not_assessed, &key, 4)
        )
        .expect("insufficient evidence accepted"),
        IntakeOutcome::NotAssessed(NotAssessedReason::EmptySeries)
    );

    let standby = wother01::classify_cache(&CacheInput {
        standby: Some(true),
        ..cache(vec![
            node(CACHE_NODE_A, &zeros_count()),
            node(CACHE_NODE_B, &zeros_count()),
        ])
    });
    assert_eq!(
        record_observation(
            &mut log,
            offer(CheckId::IdleElastiCacheCluster, &standby, &key, 5)
        )
        .expect("ineligible observation accepted"),
        IntakeOutcome::NotEligible(IneligibleReason::Standby)
    );

    assert!(log.is_empty());
}

#[test]
fn wrong_kind_and_cross_check_classifications_fail_closed() {
    let classification = idle_cache();
    let redshift_key = resource(CheckId::IdleRedshiftCluster, ACCOUNT, REGION, REDSHIFT_ID);
    let mut log = FindingLog::new();
    assert_eq!(
        record_observation(
            &mut log,
            offer(
                CheckId::IdleElastiCacheCluster,
                &classification,
                &redshift_key,
                6
            )
        )
        .expect_err("cache check cannot bind a redshift resource"),
        IntakeError::SubjectKindMismatch
    );
    assert_eq!(
        record_observation(
            &mut log,
            offer(
                CheckId::IdleRedshiftCluster,
                &classification,
                &redshift_key,
                7
            )
        )
        .expect_err("redshift check cannot bind a cache classification"),
        IntakeError::ClassificationMismatch
    );
    assert!(log.is_empty());
}

#[test]
fn same_resource_id_cannot_cross_account_or_region_scope_in_one_log() {
    let classification = idle_cache();
    let primary_key = resource(CheckId::IdleElastiCacheCluster, ACCOUNT, REGION, CACHE_ID);
    let other_account_key = resource(
        CheckId::IdleElastiCacheCluster,
        OTHER_ACCOUNT,
        REGION,
        CACHE_ID,
    );
    let other_region_key = resource(
        CheckId::IdleElastiCacheCluster,
        ACCOUNT,
        OTHER_REGION,
        CACHE_ID,
    );
    let mut log = FindingLog::new();
    record_observation(
        &mut log,
        offer(
            CheckId::IdleElastiCacheCluster,
            &classification,
            &primary_key,
            8,
        ),
    )
    .expect("primary observation records");
    let recorded = log.entries().first().expect("finding recorded");
    let recorded_id = recorded.stable_id();

    assert_eq!(
        record_observation(
            &mut log,
            offer(
                CheckId::IdleElastiCacheCluster,
                &classification,
                &other_account_key,
                9
            )
        )
        .expect_err("one finding log is one account/region scope"),
        IntakeError::MixedScope
    );
    assert_eq!(
        record_observation(
            &mut log,
            offer(
                CheckId::IdleElastiCacheCluster,
                &classification,
                &other_region_key,
                10
            )
        )
        .expect_err("one finding log is one account/region scope"),
        IntakeError::MixedScope
    );
    assert_eq!(log.len(), 1);
    assert_eq!(
        log.entries().first().expect("finding retained").stable_id(),
        recorded_id
    );
}

#[test]
fn replay_of_equal_idle_observation_deduplicates() {
    let classification = idle_cache();
    let key = resource(CheckId::IdleElastiCacheCluster, ACCOUNT, REGION, CACHE_ID);
    let mut log = FindingLog::new();
    record_observation(
        &mut log,
        offer(CheckId::IdleElastiCacheCluster, &classification, &key, 11),
    )
    .expect("first observation records");
    let first_id = log.entries().first().expect("finding recorded").stable_id();
    let replay = record_observation(
        &mut log,
        offer(CheckId::IdleElastiCacheCluster, &classification, &key, 11),
    )
    .expect("replay accepted");
    assert!(matches!(
        replay,
        IntakeOutcome::Published(DedupOutcome::Duplicate { .. })
    ));
    assert_eq!(log.len(), 1);
    assert_eq!(
        log.entries().first().expect("finding retained").stable_id(),
        first_id
    );
}

#[test]
fn newer_observation_with_new_reference_records_provenance_without_duplicating() {
    let classification = idle_cache();
    let key = resource(CheckId::IdleElastiCacheCluster, ACCOUNT, REGION, CACHE_ID);
    let mut log = FindingLog::new();
    record_observation(
        &mut log,
        offer(CheckId::IdleElastiCacheCluster, &classification, &key, 12),
    )
    .expect("first observation records");
    let later = Observation {
        observed_at_ms: PERIOD + 100,
        evidence_reference: reference(13),
        ..offer(CheckId::IdleElastiCacheCluster, &classification, &key, 12)
    };
    let outcome = record_observation(&mut log, later).expect("newer observation accepted");
    assert!(matches!(
        outcome,
        IntakeOutcome::Published(DedupOutcome::Replaced { .. })
    ));
    assert_eq!(log.len(), 1);
    let entry = log.entries().first().expect("finding retained");
    assert_eq!(entry.provenance().len(), 2);
    assert_eq!(entry.envelope().observed_at_ms(), PERIOD + 12);
}
