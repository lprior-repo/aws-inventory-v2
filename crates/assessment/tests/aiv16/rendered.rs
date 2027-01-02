use super::*;
use inventory_assessment::maps::path_report::{PathReportPublication, SelectedPathEndpoints};
use inventory_assessment::snapshot::s05::{ReferenceRelation, ReferenceScope};

#[test]
fn published_path_report_renders_partial_bound_and_recovery_exactly()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("target")?];
    let path_evidence = ["path-proof"];
    let omitted_evidence = ["omitted-proof"];
    let edges = [
        verified_edge(
            endpoint("source")?,
            endpoint("target")?,
            "depends-on",
            &path_evidence,
        )?,
        unverified_resolved_edge(
            endpoint("source")?,
            endpoint("omitted")?,
            "references",
            &omitted_evidence,
        )?,
    ];
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let selected = SelectedPathEndpoints::new(
        nodes.first().ok_or("report source is absent")?,
        nodes.get(1).ok_or("report target is absent")?,
    );
    let mut publication = PathReportPublication::default();
    publication.replace(&input, selected, PathLimits::DEFAULT)?;
    let partial = publication
        .rendered()
        .ok_or("partial report text was not published")?
        .to_owned();
    assert_eq!(
        partial.as_str(),
        "coverage=partial\nresult=paths\ncomplete=false\npaths=1\npath[0]\nnode[0]=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"source\"\nnode[1]=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"target\"\nedge[0]=relation:\"depends-on\" provenance:reviewed-rule status:verified-resolved evidence=[\"path-proof\"]\nunresolved=1\nunresolved[0]=reason:unverified-claim source=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"source\" prefix=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"source\" relation:\"references\" provenance:reviewed-rule status:unverified target=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"omitted\" evidence=[\"omitted-proof\"]\n"
    );
    assert!(
        publication
            .get()
            .is_some_and(|report| report.has_known_path())
    );

    let bounded = PathLimits::new(0, 500, MAX_PATH_EDGES, MAX_PATH_VISITS, MAX_PATH_RESULTS)?;
    publication.replace(&input, selected, bounded)?;
    assert_eq!(
        publication.rendered(),
        Some(
            "coverage=partial\nresult=truncated\nbound=depth\ncomplete=false\npaths=0\nunresolved=0\n"
        ),
    );

    let no_path = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    publication.replace(&no_path, selected, PathLimits::DEFAULT)?;
    let no_path_report = publication
        .get()
        .ok_or("no-path report was not published")?;
    assert!(matches!(
        no_path_report.result(),
        PathSearch::NoKnownPath { .. }
    ));
    assert!(no_path_report.paths().is_empty());
    assert_eq!(
        publication.rendered(),
        Some("coverage=complete\nresult=no-known-path\ncomplete=true\nunresolved=0\n")
    );

    let recovered = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[edges[0].clone()],
        evidence: &[],
    };
    publication.replace(&recovered, selected, PathLimits::DEFAULT)?;
    let recovered_text = publication
        .rendered()
        .ok_or("recovered report text was not published")?;
    assert!(
        recovered_text.starts_with("coverage=complete\nresult=paths\ncomplete=true\npaths=1\n")
    );
    assert!(recovered_text.contains("relation:\"depends-on\" provenance:reviewed-rule status:verified-resolved evidence=[\"path-proof\"]"));
    assert!(recovered_text.ends_with("unresolved=0\n"));
    assert!(publication.get().is_some_and(|report| report.is_complete()));
    assert_report_output_limit()?;
    assert_failed_retry_clears_report(&mut publication, selected, &recovered)?;
    assert!(publication.get().is_none());
    assert!(publication.rendered().is_none());
    publication.replace(&recovered, selected, PathLimits::DEFAULT)?;
    assert!(publication.get().is_some_and(|report| report.is_complete()));
    assert!(publication.rendered().is_some());
    Ok(())
}

#[test]
fn published_unknown_report_preserves_claim_statuses() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source")?, key("target")?];
    let selected = SelectedPathEndpoints::new(&nodes[0], &nodes[1]);
    let mut publication = PathReportPublication::default();
    let unresolved = [unresolved_edge(
        endpoint("source")?,
        "missing",
        "references",
        &["unresolved-proof"],
    )?];
    let unresolved_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &unresolved,
        evidence: &[],
    };
    publication.replace(&unresolved_input, selected, PathLimits::DEFAULT)?;
    assert_eq!(
        publication.rendered(),
        Some(
            "coverage=complete\nresult=unknown\ncomplete=false\nunresolved=1\nunresolved[0]=reason:unresolved-claim source=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"source\" prefix=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"source\" relation:\"references\" provenance:model status:unresolved target=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"missing\" evidence=[\"unresolved-proof\"]\n"
        ),
    );

    let unverified = [unverified_resolved_edge(
        endpoint("source")?,
        endpoint("target")?,
        "references",
        &["unverified-proof"],
    )?];
    let unverified_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &unverified,
        evidence: &[],
    };
    publication.replace(&unverified_input, selected, PathLimits::DEFAULT)?;
    assert_eq!(
        publication.rendered(),
        Some(
            "coverage=complete\nresult=unknown\ncomplete=false\nunresolved=1\nunresolved[0]=reason:unverified-claim source=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"source\" prefix=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"source\" relation:\"references\" provenance:reviewed-rule status:unverified target=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"target\" evidence=[\"unverified-proof\"]\n"
        ),
    );

    let ambiguous = [verified_ambiguous_edge_for_report()?];
    let ambiguous_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &ambiguous,
        evidence: &[],
    };
    publication.replace(&ambiguous_input, selected, PathLimits::DEFAULT)?;
    assert_eq!(
        publication.rendered(),
        Some(
            "coverage=complete\nresult=unknown\ncomplete=false\nunresolved=1\nunresolved[0]=reason:ambiguous-claim source=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"source\" prefix=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"source\" relation:\"references\" provenance:reviewed-rule status:verified-ambiguous target=\"123456789012\"/\"us-east-1\"/\"aws::ec2::instance\"/\"ambiguous-value\" evidence=[\"ambiguous-proof\"]\n"
        ),
    );
    assert!(
        publication.get().is_some_and(|report| matches!(
            report.result(),
            PathSearch::Unknown { .. }
        ) && !report.is_complete())
    );
    Ok(())
}

fn verified_ambiguous_edge_for_report()
-> Result<ReferenceOutcome<'static>, Box<dyn std::error::Error>> {
    let source = endpoint("source")?;
    let candidate = endpoint("candidate")?;
    let target_endpoint = endpoint("target")?;
    let target = Reference::new(
        &ReferenceScope::new(source.account(), source.region(), source.kind()),
        RelationTargetMode::SelectedFields,
        &[101],
        "ambiguous-value",
        &[source.kind()],
    )?;
    let ambiguous = ReferenceOutcome::ambiguous(
        source,
        &ReferenceRelation::new("references", EdgeSource::ReviewedRule),
        target.clone(),
        &[candidate, target_endpoint],
        &["ambiguous-proof"],
    )?;
    let source_record = reference_records::record_for_term(
        RelationTargetMode::SelectedFields,
        &[101],
        "source-is-not-a-candidate",
    )?;
    let source_observation = Observation::new(
        source.resource_key()?,
        source_record,
        &Exclusions::none(),
        None,
    )?;
    let observations = [
        source_observation,
        reference_records::observation_for_endpoint(candidate, &target)?,
        reference_records::observation_for_endpoint(target_endpoint, &target)?,
    ];
    let mut rows = observations
        .each_ref()
        .map(|observation| EndpointEvidence::new(observation, &[]));
    rows.sort_unstable_by_key(EndpointEvidence::endpoint);
    let authority = reference_records::authority_for(&rows)?;
    let (directory, file) = reference_records::committed_file(
        &rows,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let evidence = EndpointEvidenceSet::new(&rows, &directory, &file)?;
    Ok(ambiguous.revalidate(&evidence)?)
}

fn assert_report_output_limit() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("a-source")?, key("z-target")?];
    let relation = "a".repeat(128);
    let evidence: Vec<String> = (0..64)
        .map(|index| format!("evidence-{index:04}-{}", "x".repeat(112)))
        .collect();
    let evidence_refs: Vec<&str> = evidence.iter().map(String::as_str).collect();
    let target_ids: Vec<String> = (0..150)
        .map(|index| format!("unknown-{index:03}"))
        .collect();
    let mut edges = Vec::new();
    edges.try_reserve_exact(target_ids.len())?;
    for target_id in &target_ids {
        edges.push(unresolved_edge(
            endpoint("a-source")?,
            target_id,
            &relation,
            &evidence_refs,
        )?);
    }
    let input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &edges,
        evidence: &[],
    };
    let report = PathReportPublication::default();
    let mut publication = report;
    let error = publication.replace(
        &input,
        SelectedPathEndpoints::new(
            nodes.first().ok_or("report source is absent")?,
            nodes.get(1).ok_or("report target is absent")?,
        ),
        PathLimits::DEFAULT,
    );
    assert!(matches!(
        error,
        Err(
            inventory_assessment::maps::path_report::PathReportError::Render(
                inventory_assessment::maps::path_report::PathReportRenderError::OutputLimit {
                    limit: inventory_assessment::maps::path_report::MAX_PATH_REPORT_BYTES,
                    ..
                }
            )
        )
    ));
    assert!(publication.get().is_none());
    assert!(publication.rendered().is_none());
    Ok(())
}

fn assert_failed_retry_clears_report<'a>(
    publication: &mut PathReportPublication<'a>,
    selected: SelectedPathEndpoints<'_>,
    prior: &SnapshotEvidence<'a>,
) -> Result<(), Box<dyn std::error::Error>> {
    publication.replace(prior, selected, PathLimits::DEFAULT)?;
    assert!(publication.rendered().is_some());
    let invalid = SnapshotEvidence {
        coverage: SnapshotCoverage::Failed,
        nodes: prior.nodes,
        edges: prior.edges,
        evidence: prior.evidence,
    };
    assert!(
        publication
            .replace(&invalid, selected, PathLimits::DEFAULT)
            .is_err()
    );
    assert!(publication.get().is_none());
    assert!(publication.rendered().is_none());
    Ok(())
}
