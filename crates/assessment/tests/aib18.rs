use inventory_assessment::evidence::edge::{NativeAuthorityEvidence, ScopeEvidence};
use inventory_assessment::finance::bill::{BillExport, reconcile_bill_exports};
use inventory_assessment::finance::cur_attribution::{
    Attribution, AttributionReport, attribute_reconciliation,
};
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::finance::shared_cost::{
    OwnershipAssignment, SharedCostClass, SharedCostError, SharedCostReport, classify_bill,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, NeighborhoodAssessmentIndex, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::ownership::u01::{ConfiguredStrategy, OwnershipPolicy};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::snapshot::s01::{
    SectionCodec, SectionDirectory, SectionFrame, SectionKind,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
};
use inventory_assessment::snapshot::s06;
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{
    EdgeSource, Observation, ResourceKey, ScopeOutcome, Tag, TagCoverage, TagObservation,
};
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use sha2::{Digest, Sha256};
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::EC2::Instance";
const ID: &str = "i-0123ABcd";
const EVIDENCE_KEY: &[&str] = &["assessment-aib18-reference"];

#[path = "../test_support/census.rs"]
mod census;

fn catalog() -> Result<RuntimeCatalog<'static>, Box<dyn Error>> {
    Ok(RuntimeCatalog::from_bytes(include_bytes!(
        "../../../catalog/aws-api.catalog"
    ))?)
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    Endpoint::new(ACCOUNT, REGION, KIND, id)
}

fn row<'a>(number: usize, id: &'a str, amount: &'a str) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number: number,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("210987654321"),
        usage_account: Some(ACCOUNT),
        region: Some(REGION),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:t3.micro"),
        bedrock_model: None,
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id: Some(id),
    }
}

fn observation(
    resource: &ResourceKey,
    coverage: TagCoverage,
    team: Option<&str>,
) -> Result<TagObservation, Box<dyn Error>> {
    let tags = team
        .map(|value| Tag::new("team-key:owner-team", value))
        .transpose()?
        .into_iter()
        .collect();
    Ok(TagObservation::new(resource.clone(), coverage, tags)?)
}

fn ownership_policy() -> Result<OwnershipPolicy, Box<dyn Error>> {
    let configured = [
        ("ExplicitOverride", 0),
        ("Directory", 1),
        ("Iac", 2),
        ("Tags", 3),
        ("Stack", 4),
        ("Application", 5),
        ("DedicatedAccount", 6),
        ("OptInNaming", 7),
    ]
    .map(|(strategy, priority)| ConfiguredStrategy {
        strategy: strategy.to_owned(),
        priority,
    });
    Ok(OwnershipPolicy::parse(&configured, "team-key:owner-team")?)
}

fn observation_record(id: &str) -> Result<inventory_core::record::Record, Box<dyn Error>> {
    let mut record = RecordBuilder::new(4096, 32, 10)?;
    record.begin_map(None)?;
    record.scalar(Some(KeyRef::Field(FieldId::new(101)?)), ValueRef::Text(id))?;
    record.end()?;
    Ok(record.finish()?)
}

fn census_image(
    entries: &[EndpointEvidence<'_>],
    authority: &s06::AuthoritySnapshot<'_>,
) -> Result<(SectionDirectory, Vec<u8>), Box<dyn Error>> {
    let mut records = Vec::new();
    EndpointEvidenceSet::encode_records(
        entries,
        s06::RecordOutcome::Complete,
        &mut minicbor::Encoder::new(&mut records),
    )?;
    let authority_bytes = authority.encode()?;
    let mut file = vec![0; 256];
    let records_offset = file.len();
    file.extend_from_slice(&records);
    let records_frame = frame(
        SectionKind::Records,
        u32::try_from(entries.len())?,
        records_offset,
        &records,
    )?;
    let authority_offset = file.len();
    file.extend_from_slice(&authority_bytes);
    let authority_frame = frame(
        SectionKind::Authority,
        u32::try_from(authority.scopes.len())?,
        authority_offset,
        &authority_bytes,
    )?;
    let directory = SectionDirectory::build(
        (1_u8 << SectionKind::Records as u8) | (1_u8 << SectionKind::Authority as u8),
        vec![records_frame, authority_frame],
        u64::try_from(file.len())?,
    )?;
    let header = directory.encode()?;
    file.get_mut(..header.len())
        .ok_or("header exceeds fixture prefix")?
        .copy_from_slice(&header);
    Ok((directory, file))
}

fn frame(
    kind: SectionKind,
    count: u32,
    offset: usize,
    bytes: &[u8],
) -> Result<SectionFrame, Box<dyn Error>> {
    Ok(SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count,
        offset: u64::try_from(offset)?,
        length: u64::try_from(bytes.len())?,
        digest: Sha256::digest(bytes).into(),
    })
}

fn ownership_assignment<'line>(
    line: &inventory_assessment::finance::cur_attribution::AttributedContribution<'_, 'line, '_>,
    policy: &OwnershipPolicy,
    resource: &ResourceKey,
    coverage: TagCoverage,
    team: Option<&str>,
) -> Result<OwnershipAssignment<'line>, Box<dyn Error>> {
    let tags = observation(resource, coverage, team)?;
    let evidence = policy.team_tag(&tags);
    let assignment = OwnershipAssignment::for_attributed_line(line, &evidence)?;
    Ok(assignment)
}

fn assert_bucket(
    report: &SharedCostReport,
    class: SharedCostClass,
    units: i128,
) -> Result<(), Box<dyn Error>> {
    assert_bucket_in(report, Currency::USD, class, units)
}

fn assert_bucket_in(
    report: &SharedCostReport,
    currency: Currency,
    class: SharedCostClass,
    units: i128,
) -> Result<(), Box<dyn Error>> {
    let totals = report.totals(currency).ok_or("missing currency totals")?;
    let observed = match class {
        SharedCostClass::Shared => totals.shared(),
        SharedCostClass::Exclusive => totals.exclusive(),
        SharedCostClass::Unallocated => totals.unallocated(),
        SharedCostClass::Unknown => totals.unknown(),
    };
    assert_eq!(observed.scaled_units(), units);
    for other in [
        SharedCostClass::Shared,
        SharedCostClass::Exclusive,
        SharedCostClass::Unallocated,
        SharedCostClass::Unknown,
    ] {
        if other != class {
            let value = match other {
                SharedCostClass::Shared => totals.shared(),
                SharedCostClass::Exclusive => totals.exclusive(),
                SharedCostClass::Unallocated => totals.unallocated(),
                SharedCostClass::Unknown => totals.unknown(),
            };
            assert_eq!(value.scaled_units(), 0);
        }
    }
    Ok(())
}

fn assert_currencies(
    report: &SharedCostReport,
    expected: &[Currency],
) -> Result<(), Box<dyn Error>> {
    let shown: Vec<Currency> = report.currencies().iter().map(|t| t.currency()).collect();
    assert_eq!(shown, expected, "unexpected currency list");
    for (totals, expected_currency) in report.currencies().iter().zip(expected) {
        assert_eq!(totals.currency(), *expected_currency);
        let total = totals.total()?;
        assert_eq!(
            total.scaled_units(),
            totals.shared().scaled_units()
                + totals.exclusive().scaled_units()
                + totals.unallocated().scaled_units()
                + totals.unknown().scaled_units()
        );
        for bucket in [
            totals.shared(),
            totals.exclusive(),
            totals.unallocated(),
            totals.unknown(),
        ] {
            assert_eq!(bucket.currency(), *expected_currency);
        }
    }
    for currency in expected {
        if report.totals(*currency).is_none() {
            return Err("expected currency missing from report".into());
        }
    }
    Ok(())
}

fn assert_ownership_classes(
    identity: &ResourceKey,
    matched: &inventory_assessment::finance::cur_attribution::AttributedContribution<'_, '_, '_>,
    bill: &inventory_assessment::finance::bill::BillReconciliation<'_, '_>,
) -> Result<(), Box<dyn Error>> {
    let policy = ownership_policy()?;
    let shared = ownership_assignment(
        matched,
        &policy,
        identity,
        TagCoverage::Complete,
        Some("shared"),
    )?;
    let accepted = classify_bill(bill, &[shared])?;
    assert_bucket(&accepted, SharedCostClass::Shared, 50_000_000_000)?;
    let owner = ownership_assignment(
        matched,
        &policy,
        identity,
        TagCoverage::Complete,
        Some("team-blue"),
    )?;
    let rejected = classify_bill(bill, &[owner])?;
    assert_bucket(&rejected, SharedCostClass::Exclusive, 50_000_000_000)?;
    assert_ne!(accepted, rejected);
    let absent = ownership_assignment(matched, &policy, identity, TagCoverage::Complete, None)?;
    assert_bucket(
        &classify_bill(bill, &[absent])?,
        SharedCostClass::Unallocated,
        50_000_000_000,
    )?;
    let partial = ownership_assignment(
        matched,
        &policy,
        identity,
        TagCoverage::Partial,
        Some("team-blue"),
    )?;
    assert_bucket(
        &classify_bill(bill, &[partial])?,
        SharedCostClass::Unknown,
        50_000_000_000,
    )?;
    for conflicting in [[shared, owner], [owner, shared]] {
        assert_bucket(
            &classify_bill(bill, &conflicting)?,
            SharedCostClass::Unknown,
            50_000_000_000,
        )?;
    }

    let wrong_identities = [
        Endpoint::new(ACCOUNT, REGION, "aws::ec2::volume", ID)?.resource_key()?,
        Endpoint::new("123456789013", REGION, KIND, ID)?.resource_key()?,
        Endpoint::new(ACCOUNT, "us-west-2", KIND, ID)?.resource_key()?,
    ];
    for wrong_identity in &wrong_identities {
        let tags = observation(wrong_identity, TagCoverage::Complete, Some("team-blue"))?;
        let evidence = policy.team_tag(&tags);
        let rejected = OwnershipAssignment::for_attributed_line(matched, &evidence);
        assert!(matches!(
            rejected,
            Err(SharedCostError::OwnershipScopeMismatch)
        ));
    }
    Ok(())
}

fn row_in<'a>(number: usize, id: &'a str, amount: &'a str, currency: &'a str) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        currency: Some(currency),
        ..row(number, id, amount)
    }
}

fn assert_multi_currency_and_credits(
    identity: &ResourceKey,
    graph: &CanonicalGraph<'_>,
    index: &NeighborhoodAssessmentIndex<'_, '_, '_>,
    runtime_catalog: &RuntimeCatalog<'_>,
) -> Result<(), Box<dyn Error>> {
    let rows = [
        row(11, ID, "6.0000000000"),
        Cur2ExportRow {
            payer_account: Some("310987654321"),
            ..row_in(12, ID, "-2.5000000000", "EUR")
        },
        row_in(13, ID, "4.0000000000", "EUR"),
    ];
    let exports = [BillExport::new("aib18-multi-currency", &rows)];
    let bill = reconcile_bill_exports(&exports)?;
    let report = attribute_reconciliation(&bill, runtime_catalog, graph, index)?;
    assert_eq!(report.matched_count(), 3);
    let policy = ownership_policy()?;
    let mut assignments = Vec::new();
    for line in report.contributions() {
        let matched = match line.attribution() {
            Attribution::Matched(resource) if *resource == identity => line,
            _ => return Err("multi-currency line failed attribution".into()),
        };
        if line.source_row_number() != 12 {
            assignments.push(ownership_assignment(
                matched,
                &policy,
                identity,
                TagCoverage::Complete,
                Some("shared"),
            )?);
        }
    }
    let disputed_line = report
        .contributions()
        .iter()
        .find(|line| line.source_row_number() == 12)
        .ok_or("missing disputed contribution")?;
    let clean_line = report
        .contributions()
        .iter()
        .find(|line| line.source_row_number() == 13)
        .ok_or("missing clean contribution")?;
    assert_ne!(disputed_line.key().payer_account(), clean_line.key().payer_account());
    let clean = ownership_assignment(
        clean_line,
        &policy,
        identity,
        TagCoverage::Complete,
        Some("shared"),
    )?;
    let distinct_scope = ownership_assignment(
        disputed_line,
        &policy,
        identity,
        TagCoverage::Complete,
        Some("shared"),
    )?;
    assert_ne!(clean, distinct_scope, "clean and disputed scope evidence differ");
    assignments.push(distinct_scope);
    assignments.push(clean);
    let disputed = ownership_assignment(
        disputed_line,
        &policy,
        identity,
        TagCoverage::Partial,
        Some("team-blue"),
    )?;
    assert_ne!(clean, disputed, "clean and disputed scope evidence differ");
    let bill_report = classify_bill(&bill, &assignments)?;
    assert_currencies(&bill_report, &[Currency::EUR, Currency::USD])?;
    let usd = bill_report
        .totals(Currency::USD)
        .ok_or("missing USD totals")?;
    assert_eq!(usd.shared().scaled_units(), 60_000_000_000);
    assert_eq!(usd.total()?.scaled_units(), 60_000_000_000);
    let eur = bill_report
        .totals(Currency::EUR)
        .ok_or("missing EUR totals")?;
    assert_eq!(eur.shared().scaled_units(), 15_000_000_000);
    assert_eq!(eur.total()?.scaled_units(), 15_000_000_000);
    let mut mixed_assignments = assignments.clone();
    mixed_assignments.push(disputed);
    let mixed_report = classify_bill(&bill, &mixed_assignments)?;
    assert_currencies(&mixed_report, &[Currency::EUR, Currency::USD])?;
    let mixed_usd = mixed_report
        .totals(Currency::USD)
        .ok_or("missing USD totals")?;
    assert_eq!(mixed_usd.shared().scaled_units(), 60_000_000_000);
    let mixed_eur = mixed_report
        .totals(Currency::EUR)
        .ok_or("missing EUR totals")?;
    assert_eq!(mixed_eur.shared().scaled_units(), 40_000_000_000);
    assert_eq!(mixed_eur.unknown().scaled_units(), -25_000_000_000);
    assert_eq!(
        mixed_eur.total()?.scaled_units(),
        15_000_000_000,
        "EUR total stays the net of shared credit and disputed charge",
    );
    Ok(())
}

fn assert_conflict_then_recompute(
    identity: &ResourceKey,
    graph: &CanonicalGraph<'_>,
    index: &NeighborhoodAssessmentIndex<'_, '_, '_>,
    runtime_catalog: &RuntimeCatalog<'_>,
) -> Result<(), Box<dyn Error>> {
    let rows = [row(14, ID, "5.0000000000"), row(15, ID, "3.0000000000")];
    let exports = [BillExport::new("aib18-recompute", &rows)];
    let bill = reconcile_bill_exports(&exports)?;
    let report = attribute_reconciliation(&bill, runtime_catalog, graph, index)?;
    assert_eq!(report.matched_count(), 2);
    let policy = ownership_policy()?;
    let mut assignments = Vec::new();
    for line in report.contributions() {
        let matched = match line.attribution() {
            Attribution::Matched(resource) if *resource == identity => line,
            _ => return Err("recompute line failed attribution".into()),
        };
        assignments.push(ownership_assignment(
            matched,
            &policy,
            identity,
            TagCoverage::Complete,
            Some("shared"),
        )?);
    }
    let accepted = classify_bill(&bill, &assignments)?;
    assert_bucket(&accepted, SharedCostClass::Shared, 80_000_000_000)?;
    let first_line = report
        .contributions()
        .first()
        .ok_or("missing contribution")?;
    let disputed = ownership_assignment(
        first_line,
        &policy,
        identity,
        TagCoverage::Complete,
        Some("team-blue"),
    )?;
    let mut contested_assignments: Vec<OwnershipAssignment> = Vec::new();
    contested_assignments.push(assignments.first().copied().ok_or("missing assignment")?);
    contested_assignments.push(disputed);
    let contested = classify_bill(&bill, &contested_assignments)?;
    assert_bucket(&contested, SharedCostClass::Unknown, 80_000_000_000)?;
    let recomputed = classify_bill(&bill, &assignments)?;
    assert_eq!(recomputed, accepted);
    assert_ne!(recomputed, contested);
    assert_bucket(&recomputed, SharedCostClass::Shared, 80_000_000_000)?;
    Ok(())
}

fn assert_unresolved_and_recovery(
    graph: &CanonicalGraph<'_>,
    index: &NeighborhoodAssessmentIndex<'_, '_, '_>,
    runtime_catalog: &RuntimeCatalog<'_>,
) -> Result<(), Box<dyn Error>> {
    assert_unmatched_line(graph, index, runtime_catalog)?;
    assert_recovered_line(graph, index, runtime_catalog)
}

fn assert_unmatched_line(
    graph: &CanonicalGraph<'_>,
    index: &NeighborhoodAssessmentIndex<'_, '_, '_>,
    runtime_catalog: &RuntimeCatalog<'_>,
) -> Result<(), Box<dyn Error>> {
    let rows = [row(2, "i-other", "5.0000000000")];
    let exports = [BillExport::new("aib18-unmatched", &rows)];
    let bill = reconcile_bill_exports(&exports)?;
    let report = attribute_reconciliation(&bill, runtime_catalog, graph, index)?;
    assert_eq!(report.matched_count(), 0);
    let unresolved = report
        .contributions()
        .first()
        .ok_or("missing unresolved line")?;
    assert!(matches!(
        unresolved.attribution(),
        Attribution::Unresolved(_)
    ));
    let policy = ownership_policy()?;
    let owner = Endpoint::new(ACCOUNT, REGION, KIND, "i-other")?.resource_key()?;
    let owner_tags = observation(&owner, TagCoverage::Complete, Some("team-blue"))?;
    let owner_evidence = policy.team_tag(&owner_tags);
    assert!(matches!(
        OwnershipAssignment::for_attributed_line(unresolved, &owner_evidence),
        Err(SharedCostError::OwnershipScopeMismatch)
    ));
    assert_bucket(
        &classify_bill(&bill, &[])?,
        SharedCostClass::Unallocated,
        50_000_000_000,
    )
}

fn assert_recovered_line(
    graph: &CanonicalGraph<'_>,
    index: &NeighborhoodAssessmentIndex<'_, '_, '_>,
    runtime_catalog: &RuntimeCatalog<'_>,
) -> Result<(), Box<dyn Error>> {
    let rows = [row(3, ID, "2.0000000000")];
    let exports = [BillExport::new("aib18-recovered", &rows)];
    let bill = reconcile_bill_exports(&exports)?;
    let report = attribute_reconciliation(&bill, runtime_catalog, graph, index)?;
    assert_eq!(report.matched_count(), 1);
    let line = report
        .contributions()
        .first()
        .ok_or("missing recovered line")?;
    let identity = match line.attribution() {
        Attribution::Matched(resource) => *resource,
        Attribution::Unresolved(_) => return Err("recovery remained unresolved".into()),
    };
    let policy = ownership_policy()?;
    let shared = ownership_assignment(
        line,
        &policy,
        identity,
        TagCoverage::Complete,
        Some("shared"),
    )?;
    assert_bucket(
        &classify_bill(&bill, &[shared])?,
        SharedCostClass::Shared,
        20_000_000_000,
    )
}

fn assert_signed_shared_reversal(
    identity: &ResourceKey,
    graph: &CanonicalGraph<'_>,
    index: &NeighborhoodAssessmentIndex<'_, '_, '_>,
    runtime_catalog: &RuntimeCatalog<'_>,
) -> Result<(), Box<dyn Error>> {
    let rows = [row(4, ID, "-1.0000000000")];
    let exports = [BillExport::new("aib18-shared-reversal", &rows)];
    let bill = reconcile_bill_exports(&exports)?;
    let report = attribute_reconciliation(&bill, runtime_catalog, graph, index)?;
    let matched = report
        .contributions()
        .first()
        .ok_or("missing reversal line")?;
    let policy = ownership_policy()?;
    let shared = ownership_assignment(
        matched,
        &policy,
        identity,
        TagCoverage::Complete,
        Some("shared"),
    )?;
    assert_bucket(
        &classify_bill(&bill, &[shared])?,
        SharedCostClass::Shared,
        -10_000_000_000,
    )
}

fn exercise_finance_boundary(
    identity: &ResourceKey,
    graph: &CanonicalGraph<'_>,
    index: &NeighborhoodAssessmentIndex<'_, '_, '_>,
    runtime_catalog: &RuntimeCatalog<'_>,
) -> Result<(), Box<dyn Error>> {
    let rows = [row(1, ID, "5.0000000000")];
    let exports = [BillExport::new("aib18-matched", &rows)];
    let bill = reconcile_bill_exports(&exports)?;
    let report: AttributionReport<'_, '_, '_> =
        attribute_reconciliation(&bill, runtime_catalog, graph, index)?;
    assert_eq!(report.matched_count(), 1);
    let matched = report
        .contributions()
        .first()
        .ok_or("missing matched line")?;
    assert!(
        matches!(matched.attribution(), Attribution::Matched(resource) if *resource == identity)
    );
    assert_ownership_classes(identity, matched, &bill)?;
    assert_multi_currency_and_credits(identity, graph, index, runtime_catalog)?;
    assert_conflict_then_recompute(identity, graph, index, runtime_catalog)?;
    assert_signed_shared_reversal(identity, graph, index, runtime_catalog)?;
    assert_unresolved_and_recovery(graph, index, runtime_catalog)
}

#[test]
fn attributed_and_unresolved_lines_are_classified_only_with_their_actual_resource_identity()
-> Result<(), Box<dyn Error>> {
    let target = endpoint(ID)?;
    let identity = target.resource_key()?;
    let observed = Observation::new(
        identity.clone(),
        observation_record(ID)?,
        &Exclusions::none(),
        None,
    )?;
    let entries = [EndpointEvidence::new(&observed, &[])];
    let authority = census::complete(1, 1);
    authority.validate()?;
    let (directory, file) = census_image(&entries, &authority)?;
    let census = EndpointEvidenceSet::new(&entries, &directory, &file)?;
    let native = NativeAuthorityEvidence::new(&census)?;
    let reference = ReferenceOutcome::resolved_with_evidence(
        target,
        "attached-to",
        EdgeSource::ReviewedRule,
        Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::SelectedFields,
            &[101],
            ID,
            &[KIND],
        )?,
        target,
        &census,
        EVIDENCE_KEY,
    )?;
    let references = [reference];
    let nodes = [identity.clone()];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &references,
        evidence: &[],
    })?;
    let scope_outcomes = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(target, 1, &scope_outcomes, &references[0])?
        .with_native_authority(&native, 0)?;
    let scopes = [scope];
    let index = graph.neighborhood_index(&scopes)?;
    exercise_finance_boundary(&identity, &graph, &index, &catalog()?)
}
