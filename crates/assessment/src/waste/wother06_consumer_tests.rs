use super::*;
use crate::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsProjectionError, encode_savings_csv, rows,
};
use crate::report::redaction::{RedactionPolicy, share_view};
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

fn bound_report<'a>(
    keys: &'a [ResourceKey],
    findings: &'a [&'a Finding],
    bindings: &'a [FindingResourceBinding<'a>],
) -> Result<
    (
        crate::evidence::view::AssessmentView<'a>,
        crate::report::redaction::ShareSafeReport<'a>,
    ),
    Box<dyn Error>,
> {
    let assessment = view_for(findings, keys, bindings)?;
    let safe_report = share_view(&assessment, &RedactionPolicy::new(&[], &[], &[]))?;
    Ok((assessment, safe_report))
}

fn assert_unpriced_rows(
    assessment: &crate::evidence::view::AssessmentView<'_>,
    safe_report: &crate::report::redaction::ShareSafeReport<'_>,
    inputs: &[crate::report::csv::savings::SavingsRecommendationInput<'_>],
    expected_ids: &[crate::evidence::fact::StableId],
) -> Result<(), Box<dyn Error>> {
    let projected: Vec<_> = rows(assessment, safe_report, inputs)?.collect();
    assert_eq!(projected.len(), expected_ids.len());
    for (row, expected_id) in projected.iter().zip(expected_ids) {
        assert_eq!(row.finding_id(), *expected_id);
        assert!(row.amount().is_none());
        assert_eq!(row.coverage(), "unknown");
        assert_eq!(row.currency().as_str(), "USD");
        assert_eq!(row.billing_period(), BillingPeriod::Monthly);
    }
    Ok(())
}

fn expected_csv(rows: usize) -> String {
    let mut csv = SAVINGS_CSV_HEADER.to_owned();
    for _ in 0..rows {
        csv.push_str("123456789012,,USD,monthly,unknown\r\n");
    }
    csv
}

fn publish_one(
    check: CheckId,
    subject: &[u8],
    evidence: &Evidence,
    finding: &Finding,
    key: &ResourceKey,
) -> Result<String, Box<dyn Error>> {
    let keys = [key.clone()];
    let findings = [finding];
    let bindings = [FindingResourceBinding::new(finding, key)];
    let (assessment, safe_report) = bound_report(&keys, &findings, &bindings)?;
    let recommendations = recommendation_for(&assessment, check, evidence, subject)?;
    Ok(encode_savings_csv(
        &assessment,
        &safe_report,
        &recommendations,
    )?)
}

fn assert_header_only(keys: &[ResourceKey]) -> Result<(), Box<dyn Error>> {
    let findings: [&Finding; 0] = [];
    let bindings: [FindingResourceBinding<'_>; 0] = [];
    let (assessment, safe_report) = bound_report(keys, &findings, &bindings)?;
    let recommendations: [crate::report::csv::savings::SavingsRecommendationInput<'_>; 0] = [];
    assert_eq!(
        encode_savings_csv(&assessment, &safe_report, &recommendations)?,
        SAVINGS_CSV_HEADER,
    );
    Ok(())
}

fn series_finding(
    check: CheckId,
    key: &ResourceKey,
    value: i64,
) -> Result<(Evidence, Finding), Box<dyn Error>> {
    let (provenance, observations, start) = proven_daily_series(check, key, value)?;
    let (evidence, source) = observation::evidence_from_daily_series(
        check,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    let subject = key.id.as_str().as_bytes();
    let finding =
        finding_for(check, subject, &evidence, source)?.ok_or("expected hygiene finding")?;
    Ok((evidence, finding))
}

fn assert_current_batch_deduplicates_or_rejects_conflict(
    check: CheckId,
    duplicate_count: usize,
) -> Result<(), Box<dyn Error>> {
    let key = match check {
        CheckId::UnusedMqBroker => broker_key()?,
        CheckId::IdleDocumentDbCluster => cluster_key()?,
    };
    let value = match check {
        CheckId::UnusedMqBroker => 0,
        CheckId::IdleDocumentDbCluster => 1,
    };
    let (provenance, observations, start) = proven_daily_series(check, &key, value)?;
    let (evidence, source) = observation::evidence_from_daily_series(
        check,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    let finding = finding_for(check, key.id.as_str().as_bytes(), &evidence, source)?
        .ok_or("expected current finding")?;
    let keys = [key];
    let findings = [&finding];
    let resource = keys.first().ok_or("resource key absent")?;
    let bindings = [FindingResourceBinding::new(&finding, resource)];
    let (view, safe_report) = bound_report(&keys, &findings, &bindings)?;
    let candidate = projection::CurrentObservation {
        check,
        provenance: &provenance,
        resource,
        period: PERIOD,
        window_start_ms: start,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        cleanup_blocked: false,
        observations: &observations,
    };
    let duplicates = vec![candidate; duplicate_count];
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &duplicates)?,
        expected_csv(1),
    );
    let conflict = projection::CurrentObservation {
        confidence_permille: 999,
        ..candidate
    };
    assert!(matches!(
        projection::encode_current_savings_csv(&view, &safe_report, &[candidate, conflict]),
        Err(projection::CurrentProjectionError::ConflictingObservation),
    ));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: RngSeed::Fixed(0xA1B0_0601),
        ..ProptestConfig::default()
    })]

    #[test]
    fn current_savings_batch_deduplicates_exact_inputs_and_rejects_conflicts(
        duplicate_count in 1_usize..=4,
    ) {
        for check in [CheckId::UnusedMqBroker, CheckId::IdleDocumentDbCluster] {
            assert_current_batch_deduplicates_or_rejects_conflict(check, duplicate_count)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
        }
    }
}

#[test]
fn savings_csv_projects_each_id_once_with_stable_evidence() -> Result<(), Box<dyn Error>> {
    let mq_key = broker_key()?;
    let docdb_key = cluster_key()?;
    let (mq_evidence, mq_finding) = series_finding(MQ, &mq_key, 0)?;
    let (docdb_evidence, docdb_finding) = series_finding(DOCDB, &docdb_key, 1)?;
    let keys = [mq_key, docdb_key];
    let findings = [&mq_finding, &docdb_finding];
    let resolved_mq_key = keys.first().ok_or("MQ resource key absent")?;
    let resolved_docdb_key = keys.get(1).ok_or("DocDB resource key absent")?;
    let bindings = [
        FindingResourceBinding::new(&mq_finding, resolved_mq_key),
        FindingResourceBinding::new(&docdb_finding, resolved_docdb_key),
    ];
    let (assessment, safe_report) = bound_report(&keys, &findings, &bindings)?;
    let mq_input = recommendation_for(&assessment, MQ, &mq_evidence, SUBJECT_MQ)?;
    let docdb_input = recommendation_for(&assessment, DOCDB, &docdb_evidence, SUBJECT_DOCDB)?;
    let inputs: Vec<_> = mq_input.into_iter().chain(docdb_input).collect();
    assert_eq!(inputs.len(), 2);
    assert!(inputs.iter().all(|input| input.amount().is_none()));
    let resolved_mq_input = inputs.first().ok_or("MQ recommendation absent")?;
    assert_eq!(resolved_mq_input.finding_id(), mq_finding.stable_id());
    assert_eq!(
        resolved_mq_input.evidence_reference(),
        mq_finding.selected_provenance().evidence_reference()
    );
    assert_eq!(resolved_mq_input.evidence_period(), mq_finding.period());
    assert_eq!(resolved_mq_input.billing_period(), BillingPeriod::Monthly);
    assert_eq!(resolved_mq_input.currency().as_str(), "USD");
    let resolved_docdb_input = inputs.get(1).ok_or("DocDB recommendation absent")?;
    assert_eq!(resolved_docdb_input.finding_id(), docdb_finding.stable_id());
    assert_eq!(
        resolved_docdb_input.evidence_reference(),
        docdb_finding.selected_provenance().evidence_reference()
    );
    assert_eq!(
        resolved_docdb_input.evidence_period(),
        docdb_finding.period()
    );
    assert_unpriced_rows(
        &assessment,
        &safe_report,
        &inputs,
        &[mq_finding.stable_id(), docdb_finding.stable_id()],
    )?;
    assert_eq!(
        encode_savings_csv(&assessment, &safe_report, &inputs)?,
        expected_csv(2),
    );
    Ok(())
}

#[test]
fn production_batch_consumer_projects_current_ids_and_recovers() -> Result<(), Box<dyn Error>> {
    let mq_key = broker_key()?;
    let docdb_key = cluster_key()?;
    let (mq_provenance, mq_observations, mq_start) = proven_daily_series(MQ, &mq_key, 0)?;
    let (docdb_provenance, docdb_observations, docdb_start) =
        proven_daily_series(DOCDB, &docdb_key, 1)?;
    let (mq_evidence, mq_source) = observation::evidence_from_daily_series(
        MQ,
        &mq_provenance,
        mq_key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: mq_start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &mq_observations,
    )?;
    let (docdb_evidence, docdb_source) = observation::evidence_from_daily_series(
        DOCDB,
        &docdb_provenance,
        docdb_key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: docdb_start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &docdb_observations,
    )?;
    let mq_finding =
        finding_for(MQ, SUBJECT_MQ, &mq_evidence, mq_source)?.ok_or("MQ finding absent")?;
    let docdb_finding = finding_for(DOCDB, SUBJECT_DOCDB, &docdb_evidence, docdb_source)?
        .ok_or("DocDB finding absent")?;
    let keys = [mq_key, docdb_key];
    let findings = [&mq_finding, &docdb_finding];
    let bindings = [
        FindingResourceBinding::new(&mq_finding, keys.first().ok_or("MQ key absent")?),
        FindingResourceBinding::new(&docdb_finding, keys.get(1).ok_or("DocDB key absent")?),
    ];
    let (view, safe_report) = bound_report(&keys, &findings, &bindings)?;
    let mq_candidate = projection::CurrentObservation {
        check: MQ,
        provenance: &mq_provenance,
        resource: keys.first().ok_or("MQ key absent")?,
        period: PERIOD,
        window_start_ms: mq_start,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        cleanup_blocked: false,
        observations: &mq_observations,
    };
    let docdb_candidate = projection::CurrentObservation {
        check: DOCDB,
        provenance: &docdb_provenance,
        resource: keys.get(1).ok_or("DocDB key absent")?,
        period: PERIOD,
        window_start_ms: docdb_start,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        cleanup_blocked: false,
        observations: &docdb_observations,
    };
    let candidates = [mq_candidate, docdb_candidate, mq_candidate];
    let projected = projection::current_savings_inputs(&view, &candidates)?;
    assert_eq!(projected.len(), 2);
    let mq_input = projected
        .iter()
        .find(|input| input.finding_id() == mq_finding.stable_id())
        .ok_or("MQ recommendation absent from mixed batch")?;
    assert_eq!(mq_input.finding_id(), mq_finding.stable_id());
    assert_eq!(
        mq_input.evidence_reference(),
        mq_finding.selected_provenance().evidence_reference()
    );
    assert_eq!(
        projected
            .iter()
            .filter(|input| input.finding_id() == mq_finding.stable_id())
            .count(),
        1,
    );
    let docdb_input = projected
        .iter()
        .find(|input| input.finding_id() == docdb_finding.stable_id())
        .ok_or("DocDB recommendation absent from mixed batch")?;
    assert_eq!(docdb_input.finding_id(), docdb_finding.stable_id());
    assert_eq!(
        docdb_input.evidence_reference(),
        docdb_finding.selected_provenance().evidence_reference()
    );
    assert_eq!(
        projected
            .iter()
            .filter(|input| input.finding_id() == docdb_finding.stable_id())
            .count(),
        1,
    );
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &candidates)?,
        expected_csv(2),
    );
    let conflicting_candidate = projection::CurrentObservation {
        confidence_permille: 999,
        ..mq_candidate
    };
    assert!(matches!(
        projection::encode_current_savings_csv(
            &view,
            &safe_report,
            &[mq_candidate, conflicting_candidate],
        ),
        Err(projection::CurrentProjectionError::ConflictingObservation),
    ));
    let (_, active_observations, active_start) =
        proven_daily_series(MQ, keys.first().ok_or("MQ key absent")?, 1)?;
    let active_candidate = projection::CurrentObservation {
        observations: &active_observations,
        window_start_ms: active_start,
        ..mq_candidate
    };
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[active_candidate])?,
        SAVINGS_CSV_HEADER,
    );
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[mq_candidate])?,
        expected_csv(1),
    );
    Ok(())
}

#[test]
fn savings_csv_rejects_a_recommendation_from_another_report() -> Result<(), Box<dyn Error>> {
    let report_key = broker_key()?;
    let (report_evidence, report_finding) = series_finding(MQ, &report_key, 0)?;
    let report_findings = [&report_finding];
    let report_keys = [report_key.clone()];
    let report_key_ref = report_keys.first().ok_or("report key absent")?;
    let report_bindings = [FindingResourceBinding::new(&report_finding, report_key_ref)];
    let (_, report) = bound_report(&report_keys, &report_findings, &report_bindings)?;

    let foreign_key = resource_key("AWS::AmazonMQ::Broker", "b-wother06-foreign")?;
    let (foreign_evidence, foreign_finding) = series_finding(MQ, &foreign_key, 0)?;
    let foreign_keys = [foreign_key.clone()];
    let foreign_findings = [&foreign_finding];
    let foreign_key_ref = foreign_keys.first().ok_or("foreign key absent")?;
    let foreign_bindings = [FindingResourceBinding::new(
        &foreign_finding,
        foreign_key_ref,
    )];
    let (view, _) = bound_report(&foreign_keys, &foreign_findings, &foreign_bindings)?;
    let subject = foreign_key.id.as_str().as_bytes();
    let recommendations = recommendation_for(&view, MQ, &foreign_evidence, subject)?;
    assert!(matches!(
        encode_savings_csv(&view, &report, &recommendations),
        Err(SavingsProjectionError::UnboundEvidence),
    ));
    assert_eq!(
        classify(MQ, report_evidence),
        Classification::FindingUnpriced
    );
    Ok(())
}

fn missing_signal_publication() -> Result<String, Box<dyn Error>> {
    let key = broker_key()?;
    let (provenance, observations, start) = proven_daily_series(MQ, &key, 0)?;
    let (mut evidence, source) = observation::evidence_from_daily_series(
        MQ,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    evidence.max_value = None;
    assert_eq!(
        classify(MQ, evidence),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    let finding = projection::not_assessed_finding(MQ, SUBJECT_MQ, &evidence, source)?
        .ok_or("missing-signal finding absent")?;
    let keys = [key];
    let findings = [&finding];
    let key_ref = keys.first().ok_or("resource key absent")?;
    let bindings = [FindingResourceBinding::new(&finding, key_ref)];
    let (assessment, safe_report) = bound_report(&keys, &findings, &bindings)?;
    let none: [crate::report::csv::savings::SavingsRecommendationInput<'_>; 0] = [];
    Ok(encode_savings_csv(&assessment, &safe_report, &none)?)
}

#[test]
fn missing_signal_publishes_no_savings_after_valid_report() -> Result<(), Box<dyn Error>> {
    let (_, _, _, valid_csv) = accepted_mq_publication()?;
    assert_eq!(missing_signal_publication()?, SAVINGS_CSV_HEADER);
    assert_eq!(recovered_mq_publication()?, valid_csv);
    Ok(())
}

fn unknown_scope_publication() -> Result<String, Box<dyn Error>> {
    let key = broker_key()?;
    let (mut provenance, observations, start) = proven_daily_series(MQ, &key, 0)?;
    provenance.scope = ResourceScope::Unknown {
        explanation: "dependency scope unavailable".to_owned(),
        evidence_id: "response/wother06-scope".to_owned(),
    };
    provenance.eligibility = ResourceEligibility::Unknown {
        explanation: "dependency scope unavailable".to_owned(),
        evidence_id: "response/wother06-scope".to_owned(),
    };
    let (evidence, source) = observation::evidence_from_daily_series(
        MQ,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    assert_eq!(
        classify(MQ, evidence),
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
    let finding = projection::not_assessed_finding(MQ, SUBJECT_MQ, &evidence, source)?
        .ok_or("missing-scope finding absent")?;
    let keys = [key];
    let findings = [&finding];
    let key_ref = keys.first().ok_or("resource key absent")?;
    let bindings = [FindingResourceBinding::new(&finding, key_ref)];
    let (assessment, safe_report) = bound_report(&keys, &findings, &bindings)?;
    let no_inputs: [crate::report::csv::savings::SavingsRecommendationInput<'_>; 0] = [];
    Ok(encode_savings_csv(&assessment, &safe_report, &no_inputs)?)
}

#[test]
fn unknown_scope_rejects_publication_then_recovers() -> Result<(), Box<dyn Error>> {
    let (_, _, _, accepted_csv) = accepted_mq_publication()?;
    assert_eq!(unknown_scope_publication()?, SAVINGS_CSV_HEADER);
    assert_eq!(recovered_mq_publication()?, accepted_csv);
    Ok(())
}

#[test]
fn docdb_fractional_active_observation_is_rejected_then_valid_result_recovers()
-> Result<(), Box<dyn Error>> {
    let key = cluster_key()?;
    let (provenance, observations, start) = proven_daily_series(DOCDB, &key, 1)?;
    let mut active_observations = observations.clone();
    for observation in &mut active_observations {
        observation.value_milli = 1001;
    }
    let (evidence, source) = observation::evidence_from_daily_series(
        DOCDB,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    let finding =
        finding_for(DOCDB, SUBJECT_DOCDB, &evidence, source)?.ok_or("DocDB finding absent")?;
    let keys = [key];
    let findings = [&finding];
    let resource = keys.first().ok_or("DocDB key absent")?;
    let bindings = [FindingResourceBinding::new(&finding, resource)];
    let (view, safe_report) = bound_report(&keys, &findings, &bindings)?;
    let candidate = projection::CurrentObservation {
        check: DOCDB,
        provenance: &provenance,
        resource,
        period: PERIOD,
        window_start_ms: start,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        cleanup_blocked: false,
        observations: &observations,
    };
    let active_candidate = projection::CurrentObservation {
        observations: &active_observations,
        ..candidate
    };
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[candidate])?,
        expected_csv(1),
    );
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[active_candidate])?,
        SAVINGS_CSV_HEADER,
    );
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[candidate])?,
        expected_csv(1),
    );
    Ok(())
}

#[test]
fn docdb_unknown_scope_has_no_consumable_savings_then_recovers() -> Result<(), Box<dyn Error>> {
    let key = cluster_key()?;
    let (provenance, observations, start) = proven_daily_series(DOCDB, &key, 1)?;
    let (evidence, source) = observation::evidence_from_daily_series(
        DOCDB,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    let finding = finding_for(DOCDB, SUBJECT_DOCDB, &evidence, source)?
        .ok_or("DocDB fixture finding absent")?;
    let keys = [key.clone()];
    let findings = [&finding];
    let key_ref = keys.first().ok_or("DocDB resource key absent")?;
    let bindings = [FindingResourceBinding::new(&finding, key_ref)];
    let (view, safe_report) = bound_report(&keys, &findings, &bindings)?;
    let candidate = projection::CurrentObservation {
        check: DOCDB,
        provenance: &provenance,
        resource: key_ref,
        period: PERIOD,
        window_start_ms: start,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        cleanup_blocked: false,
        observations: &observations,
    };
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[candidate])?,
        expected_csv(1),
    );

    let mut unknown_provenance = provenance.clone();
    unknown_provenance.scope = ResourceScope::Unknown {
        explanation: "dependency scope unavailable".to_owned(),
        evidence_id: "response/wother06-docdb-scope".to_owned(),
    };
    unknown_provenance.eligibility = ResourceEligibility::Unknown {
        explanation: "dependency scope unavailable".to_owned(),
        evidence_id: "response/wother06-docdb-scope".to_owned(),
    };
    let (unknown, _) = observation::evidence_from_daily_series(
        DOCDB,
        &unknown_provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    assert_eq!(
        classify(DOCDB, unknown),
        Classification::NotAssessed(NotAssessedReason::MissingScope),
    );
    let unknown_candidate = projection::CurrentObservation {
        provenance: &unknown_provenance,
        ..candidate
    };
    assert!(projection::current_savings_inputs(&view, &[unknown_candidate])?.is_empty());
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[unknown_candidate])?,
        SAVINGS_CSV_HEADER,
    );
    assert!(matches!(
        projection::encode_current_savings_csv(
            &view,
            &safe_report,
            &[candidate, unknown_candidate]
        ),
        Err(projection::CurrentProjectionError::ConflictingObservation),
    ));
    let (active_provenance, active_observations, active_start) =
        proven_daily_series(DOCDB, &key, 2)?;
    let active_candidate = projection::CurrentObservation {
        provenance: &active_provenance,
        observations: &active_observations,
        window_start_ms: active_start,
        ..candidate
    };
    assert!(matches!(
        projection::encode_current_savings_csv(&view, &safe_report, &[candidate, active_candidate],),
        Err(projection::CurrentProjectionError::ConflictingObservation),
    ));
    assert!(matches!(
        projection::encode_current_savings_csv(&view, &safe_report, &[active_candidate, candidate],),
        Err(projection::CurrentProjectionError::ConflictingObservation),
    ));
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[candidate])?,
        expected_csv(1),
    );

    let (recovered_evidence, recovered_finding) = series_finding(DOCDB, &key, 1)?;
    assert_eq!(
        classify(DOCDB, recovered_evidence),
        Classification::FindingUnpriced
    );
    assert_eq!(
        publish_one(
            DOCDB,
            SUBJECT_DOCDB,
            &recovered_evidence,
            &recovered_finding,
            &key
        )?,
        expected_csv(1),
    );
    Ok(())
}

fn accepted_mq_publication() -> Result<(ResourceKey, Evidence, Finding, String), Box<dyn Error>> {
    let key = broker_key()?;
    let (evidence, finding) = series_finding(MQ, &key, 0)?;
    let csv = publish_one(MQ, SUBJECT_MQ, &evidence, &finding, &key)?;
    Ok((key, evidence, finding, csv))
}

fn rejected_mq_publication() -> Result<ResourceKey, Box<dyn Error>> {
    let key = broker_key()?;
    let (provenance, observations, start) = proven_daily_series(MQ, &key, 1)?;
    let (evidence, source) = observation::evidence_from_daily_series(
        MQ,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    assert_eq!(classify(MQ, evidence), Classification::NotEligible);
    assert!(finding_for(MQ, SUBJECT_MQ, &evidence, source)?.is_none());
    assert_header_only(std::slice::from_ref(&key))?;
    Ok(key)
}

fn recovered_mq_publication() -> Result<String, Box<dyn Error>> {
    let key = broker_key()?;
    let (evidence, finding) = series_finding(MQ, &key, 0)?;
    publish_one(MQ, SUBJECT_MQ, &evidence, &finding, &key)
}

#[test]
fn savings_csv_valid_rejected_recovered() -> Result<(), Box<dyn Error>> {
    let (key, _, finding, csv) = accepted_mq_publication()?;
    assert_eq!(csv, expected_csv(1));
    assert_eq!(finding.envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(
        finding.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(finding.envelope().reason_code(), ReasonCode::FieldAbsent);
    let rejected_key = rejected_mq_publication()?;
    assert_eq!(key, rejected_key);
    assert_eq!(recovered_mq_publication()?, csv);
    Ok(())
}

#[test]
fn protected_resource_keeps_unpriced_report_but_blocks_cleanup_guidance()
-> Result<(), Box<dyn Error>> {
    let (key, mut evidence, finding, _) = accepted_mq_publication()?;
    evidence.protected = true;
    assert_eq!(super::cleanup_guidance(MQ, &evidence), None);
    assert_eq!(
        publish_one(MQ, SUBJECT_MQ, &evidence, &finding, &key)?,
        expected_csv(1),
    );
    Ok(())
}

#[test]
fn duplicate_finding_publishes_one_savings_row() -> Result<(), Box<dyn Error>> {
    let (key, evidence, finding, _) = accepted_mq_publication()?;
    let duplicated = [&finding, &finding];
    let accepted = projection::ingest_findings(&duplicated)?;
    assert_eq!(accepted.len(), 1);
    let accepted_finding = accepted.first().ok_or("deduplicated finding absent")?;
    assert_eq!(
        accepted_finding.observation_key(),
        finding.observation_key()
    );
    assert_eq!(
        publish_one(MQ, SUBJECT_MQ, &evidence, accepted_finding, &key)?,
        expected_csv(1),
    );
    Ok(())
}

#[test]
fn missing_interval_publishes_no_savings_row() -> Result<(), Box<dyn Error>> {
    let key = cluster_key()?;
    let (provenance, mut observations, start) = proven_daily_series(DOCDB, &key, 1)?;
    observations.pop();
    let (evidence, source) = observation::evidence_from_daily_series(
        DOCDB,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    assert_eq!(
        classify(DOCDB, evidence),
        Classification::NotAssessed(NotAssessedReason::MissingInterval)
    );
    assert!(finding_for(DOCDB, SUBJECT_DOCDB, &evidence, source.clone())?.is_none());
    let finding = projection::not_assessed_finding(DOCDB, SUBJECT_DOCDB, &evidence, source)?
        .ok_or("missing interval finding absent")?;
    let keys = [key.clone()];
    let findings = [&finding];
    let key_ref = keys.first().ok_or("resource key absent")?;
    let bindings = [FindingResourceBinding::new(&finding, key_ref)];
    let (assessment, safe_report) = bound_report(&keys, &findings, &bindings)?;
    let none: [crate::report::csv::savings::SavingsRecommendationInput<'_>; 0] = [];
    assert_eq!(
        encode_savings_csv(&assessment, &safe_report, &none)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn docdb_missing_interval_after_success_rejects_then_recovers() -> Result<(), Box<dyn Error>> {
    let key = cluster_key()?;
    let (provenance, observations, start) = proven_daily_series(DOCDB, &key, 1)?;
    let (evidence, source) = observation::evidence_from_daily_series(
        DOCDB,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    let finding =
        finding_for(DOCDB, SUBJECT_DOCDB, &evidence, source)?.ok_or("DocDB finding absent")?;
    let keys = [key.clone()];
    let findings = [&finding];
    let key_ref = keys.first().ok_or("DocDB key absent")?;
    let bindings = [FindingResourceBinding::new(&finding, key_ref)];
    let (view, safe_report) = bound_report(&keys, &findings, &bindings)?;
    let candidate = projection::CurrentObservation {
        check: DOCDB,
        provenance: &provenance,
        resource: key_ref,
        period: PERIOD,
        window_start_ms: start,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        cleanup_blocked: false,
        observations: &observations,
    };
    let partial_observations = observations.get(..29).ok_or("short DocDB fixture")?;
    let missing_interval = projection::CurrentObservation {
        observations: partial_observations,
        ..candidate
    };
    let (missing_evidence, _) = observation::evidence_from_daily_series(
        DOCDB,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        partial_observations,
    )?;
    assert_eq!(
        classify(DOCDB, missing_evidence),
        Classification::NotAssessed(NotAssessedReason::MissingInterval),
    );
    let (recovered_provenance, recovered_observations, recovered_start) =
        proven_daily_series(DOCDB, &key, 1)?;
    let recovered_period = PERIOD.checked_add(1).ok_or("period overflow")?;
    let (recovered_evidence, recovered_source) = observation::evidence_from_daily_series(
        DOCDB,
        &recovered_provenance,
        key.clone(),
        observation::ObservationWindow {
            period: recovered_period,
            window_start_ms: recovered_start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &recovered_observations,
    )?;
    let recovered_finding =
        finding_for(DOCDB, SUBJECT_DOCDB, &recovered_evidence, recovered_source)?
            .ok_or("recovered DocDB finding absent")?;
    let recovered_findings = [&recovered_finding];
    let recovered_bindings = [FindingResourceBinding::new(&recovered_finding, key_ref)];
    let (recovered_view, recovered_safe_report) =
        bound_report(&keys, &recovered_findings, &recovered_bindings)?;
    let recovered = projection::CurrentObservation {
        provenance: &recovered_provenance,
        observations: &recovered_observations,
        period: recovered_period,
        window_start_ms: recovered_start,
        ..candidate
    };
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[candidate])?,
        expected_csv(1),
    );
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[missing_interval])?,
        SAVINGS_CSV_HEADER,
    );
    assert!(matches!(
        projection::encode_current_savings_csv(&view, &safe_report, &[candidate, missing_interval],),
        Err(projection::CurrentProjectionError::ConflictingObservation),
    ));
    assert_eq!(
        projection::encode_current_savings_csv(&view, &safe_report, &[candidate])?,
        expected_csv(1),
    );
    assert_eq!(
        projection::encode_current_savings_csv(
            &recovered_view,
            &recovered_safe_report,
            &[recovered],
        )?,
        expected_csv(1),
    );
    Ok(())
}
