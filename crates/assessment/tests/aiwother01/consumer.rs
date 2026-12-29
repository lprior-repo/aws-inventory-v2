use super::*;
use inventory_assessment::evidence::fact::{
    AmountBasis, DedupOutcome, Eligibility, FindingLog, ResourceScope,
};
use inventory_assessment::waste::wother01::{
    BoundClassification, IDLE_CONFIDENCE_PERMILLE, IDLE_RULE_VERSION, IdleObservation, RecordError,
    classify_cache_bound, classify_redshift_bound, record_idle_observation,
};

const ACCOUNT: &str = "123456789012";
const OTHER_ACCOUNT: &str = "999999999999";
const OTHER_REGION: &str = "us-west-2";
const WINDOW_END_MS: u64 = 1_702_512_000_000;

fn idle_cache() -> BoundClassification {
    classify_cache_bound(&cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]))
}

fn offer<'a>(
    check: CheckId,
    classification: &'a BoundClassification,
    account: &'a str,
    region: &'a str,
    cluster: &'a str,
    byte: u8,
) -> IdleObservation<'a> {
    IdleObservation {
        check,
        cluster_id: cluster,
        account_id: account,
        region_id: region,
        evidence_source: b"cloudwatch",
        evidence_reference: [byte; 32],
        period: classification.period().unwrap_or(START as u64),
        observed_at_ms: WINDOW_END_MS + u64::from(byte),
    }
}

#[test]
fn idle_cache_classification_binds_one_scoped_finding() {
    let classification = idle_cache();
    let mut log = FindingLog::new();
    let outcome = record_idle_observation(
        &classification,
        offer(
            CheckId::IdleElastiCacheCluster,
            &classification,
            ACCOUNT,
            REGION,
            CACHE_ID,
            1,
        ),
        &mut log,
    )
    .expect("idle observation records");
    assert_eq!(outcome, DedupOutcome::Added);
    assert_eq!(log.len(), 1);
    let entry = log.entries().first().expect("finding recorded");
    assert_eq!(
        entry.rule_id(),
        CheckId::IdleElastiCacheCluster.as_str().as_bytes()
    );
    assert_eq!(entry.rule_version(), IDLE_RULE_VERSION);
    assert_eq!(entry.subject_key(), CACHE_ID.as_bytes());
    assert_eq!(entry.period(), START as u64);
    assert_eq!(entry.envelope().amount_basis(), AmountBasis::KnownZero);
    assert_eq!(
        entry.envelope().confidence_permille(),
        IDLE_CONFIDENCE_PERMILLE
    );
    assert_eq!(
        entry.selected_context().eligibility(),
        Eligibility::Eligible
    );
    match entry.selected_context().scope() {
        ResourceScope::Known(scope) => {
            assert_eq!(scope.as_bytes(), format!("aws/{ACCOUNT}").as_bytes())
        }
        ResourceScope::Unknown => panic!("idle finding must carry a known scope"),
    }
}

#[test]
fn distinct_resources_in_one_account_region_share_a_log() {
    let first = idle_cache();
    let mut second_input = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    second_input.cluster_id = "cache-b".to_owned();
    for node in &mut second_input.nodes {
        node.processed_commands.owner_cluster_id = "cache-b".to_owned();
    }
    let second = classify_cache_bound(&second_input);
    let mut log = FindingLog::new();
    record_idle_observation(
        &first,
        offer(
            CheckId::IdleElastiCacheCluster,
            &first,
            ACCOUNT,
            REGION,
            CACHE_ID,
            14,
        ),
        &mut log,
    )
    .expect("first cluster records");
    let outcome = record_idle_observation(
        &second,
        offer(
            CheckId::IdleElastiCacheCluster,
            &second,
            ACCOUNT,
            REGION,
            "cache-b",
            15,
        ),
        &mut log,
    )
    .expect("second cluster in the same account and region records");
    assert_eq!(outcome, DedupOutcome::Added);
    assert_eq!(log.len(), 2);
}

#[test]
fn idle_redshift_classification_binds_its_own_check() {
    let classification = classify_redshift_bound(&redshift());
    let mut log = FindingLog::new();
    record_idle_observation(
        &classification,
        offer(
            CheckId::IdleRedshiftCluster,
            &classification,
            ACCOUNT,
            REGION,
            REDSHIFT_ID,
            2,
        ),
        &mut log,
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
    let mut log = FindingLog::new();

    let mut commands = zeros_count();
    commands[3] = 1;
    let active = classify_cache_bound(&cache(vec![
        node(CACHE_NODE_A, &commands),
        node(CACHE_NODE_B, &zeros_count()),
    ]));
    assert_eq!(
        record_idle_observation(
            &active,
            offer(
                CheckId::IdleElastiCacheCluster,
                &active,
                ACCOUNT,
                REGION,
                CACHE_ID,
                3,
            ),
            &mut log,
        )
        .expect_err("near miss is not idle"),
        RecordError::NotIdle
    );

    let mut missing_history = cache(vec![
        node(CACHE_NODE_A, &zeros_count()),
        node(CACHE_NODE_B, &zeros_count()),
    ]);
    missing_history.nodes[0].processed_commands.samples.clear();
    let not_assessed = classify_cache_bound(&missing_history);
    assert_eq!(
        record_idle_observation(
            &not_assessed,
            offer(
                CheckId::IdleElastiCacheCluster,
                &not_assessed,
                ACCOUNT,
                REGION,
                CACHE_ID,
                4,
            ),
            &mut log,
        )
        .expect_err("insufficient evidence is not idle"),
        RecordError::NotIdle
    );

    let protected = classify_cache_bound(&CacheInput {
        protected: true,
        ..cache(vec![
            node(CACHE_NODE_A, &zeros_count()),
            node(CACHE_NODE_B, &zeros_count()),
        ])
    });
    assert_eq!(
        protected.classification(),
        &Classification::NotEligible {
            check: CheckId::IdleElastiCacheCluster,
            reason: IneligibleReason::Protected,
        }
    );
    assert_eq!(
        record_idle_observation(
            &protected,
            offer(
                CheckId::IdleElastiCacheCluster,
                &protected,
                ACCOUNT,
                REGION,
                CACHE_ID,
                5,
            ),
            &mut log,
        )
        .expect_err("ineligible observation is not idle"),
        RecordError::NotIdle
    );
}

#[test]
fn wrong_kind_and_cross_check_classifications_fail_closed() {
    let classification = idle_cache();
    let mut log = FindingLog::new();
    assert_eq!(
        record_idle_observation(
            &classification,
            offer(
                CheckId::IdleElastiCacheCluster,
                &classification,
                ACCOUNT,
                REGION,
                REDSHIFT_ID,
                6,
            ),
            &mut log,
        )
        .expect_err("cache classification cannot bind another cluster"),
        RecordError::ResourceMismatch
    );
    assert_eq!(
        record_idle_observation(
            &classification,
            offer(
                CheckId::IdleRedshiftCluster,
                &classification,
                ACCOUNT,
                REGION,
                CACHE_ID,
                7,
            ),
            &mut log,
        )
        .expect_err("redshift check cannot bind a cache classification"),
        RecordError::CheckMismatch
    );
    assert!(log.is_empty());
}

#[test]
fn same_resource_id_cannot_cross_account_or_region_scope_in_one_log() {
    let classification = idle_cache();
    let mut log = FindingLog::new();
    record_idle_observation(
        &classification,
        offer(
            CheckId::IdleElastiCacheCluster,
            &classification,
            ACCOUNT,
            REGION,
            CACHE_ID,
            8,
        ),
        &mut log,
    )
    .expect("primary observation records");
    let recorded_id = log.entries().first().expect("finding recorded").stable_id();

    assert_eq!(
        record_idle_observation(
            &classification,
            offer(
                CheckId::IdleElastiCacheCluster,
                &classification,
                OTHER_ACCOUNT,
                REGION,
                CACHE_ID,
                9,
            ),
            &mut log,
        )
        .expect_err("observation account must match the telemetry binding"),
        RecordError::AccountMismatch
    );
    assert_eq!(
        record_idle_observation(
            &classification,
            offer(
                CheckId::IdleElastiCacheCluster,
                &classification,
                ACCOUNT,
                OTHER_REGION,
                CACHE_ID,
                10,
            ),
            &mut log,
        )
        .expect_err("observation region must match the telemetry binding"),
        RecordError::RegionMismatch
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
    let mut log = FindingLog::new();
    record_idle_observation(
        &classification,
        offer(
            CheckId::IdleElastiCacheCluster,
            &classification,
            ACCOUNT,
            REGION,
            CACHE_ID,
            11,
        ),
        &mut log,
    )
    .expect("first observation records");
    let first_id = log.entries().first().expect("finding recorded").stable_id();
    let replay = record_idle_observation(
        &classification,
        offer(
            CheckId::IdleElastiCacheCluster,
            &classification,
            ACCOUNT,
            REGION,
            CACHE_ID,
            11,
        ),
        &mut log,
    )
    .expect("replay accepted");
    assert!(matches!(replay, DedupOutcome::Duplicate { .. }));
    assert_eq!(log.len(), 1);
    assert_eq!(
        log.entries().first().expect("finding retained").stable_id(),
        first_id
    );
}

#[test]
fn newer_observation_with_new_reference_records_provenance_without_duplicating() {
    let classification = idle_cache();
    let mut log = FindingLog::new();
    record_idle_observation(
        &classification,
        offer(
            CheckId::IdleElastiCacheCluster,
            &classification,
            ACCOUNT,
            REGION,
            CACHE_ID,
            12,
        ),
        &mut log,
    )
    .expect("first observation records");
    let later = IdleObservation {
        observed_at_ms: WINDOW_END_MS + 100,
        evidence_reference: [13; 32],
        ..offer(
            CheckId::IdleElastiCacheCluster,
            &classification,
            ACCOUNT,
            REGION,
            CACHE_ID,
            12,
        )
    };
    let outcome = record_idle_observation(&classification, later, &mut log)
        .expect("newer observation accepted");
    assert!(matches!(outcome, DedupOutcome::Replaced { .. }));
    assert_eq!(log.len(), 1);
    let entry = log.entries().first().expect("finding retained");
    assert_eq!(entry.provenance().len(), 2);
}
