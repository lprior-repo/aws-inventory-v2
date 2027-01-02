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
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    ScopeExplanation, ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::filter::{LifecycleState, ReportFilter, ResourceMetadata};
use inventory_assessment::report::filter_controls::{
    FilterControlsProjection, SelectionState, project_with_controls, render_report_html,
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};

fn resource(account: &str, region: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn scope(
    resource: &ResourceKey,
    service: &str,
    operation: &str,
) -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(
        resource.account.clone(),
        resource.region.clone(),
        ServiceId::parse(service)?,
        OperationId::parse(operation)?,
        Some(resource.clone()),
    )?)
}

fn finding(key: &ResourceKey, source: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let account_scope = format!("aws/{}", key.account.as_str());
    let context = EvidenceContext::known(Eligibility::Eligible, account_scope.as_bytes())?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 42 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"1",
            subject_key: key.id.as_str().as_bytes(),
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes([1; 32]),
            period: 7,
            envelope,
        },
    )?)
}

fn make_view<'a>(
    keys: &'a [ResourceKey; 2],
    findings: &'a [Finding; 2],
    scopes: &'a [ScopeKey; 2],
    source: &'a [u8],
    include_history: bool,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, source))
        .collect::<Vec<_>>();
    let outcomes = scopes
        .iter()
        .map(|scope| ScopeOutcomeEvidence::new(scope, ScopeOutcome::Complete, source))
        .collect::<Vec<_>>();
    let finding_refs = findings.each_ref();
    let links = keys.iter().map(|key| (key, source)).collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    let section = |observed_at_ms| SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &finding_refs,
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 2 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms,
    };
    builder.add_section(section(11))?;
    if include_history {
        builder.replace_section(section(12))?;
    }
    Ok(builder.finish())
}

fn with_fixture(
    callback: impl for<'view, 'data> FnOnce(
        &'view AssessmentView<'data>,
        &'data [ResourceMetadata<'data>; 2],
    ) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let keys = [
        resource("123456789012", "us-east-1", "i-first")?,
        resource("210987654321", "eu-west-1", "i-second")?,
    ];
    let source: &[u8] = b"inventory://air17";
    let findings = [finding(&keys[0], source)?, finding(&keys[1], source)?];
    let scopes = [
        scope(&keys[0], "ec2", "DescribeInstances")?,
        scope(&keys[1], "s3", "DescribeInstances")?,
    ];
    let ec2 = ServiceId::parse("ec2")?;
    let s3 = ServiceId::parse("s3")?;
    let active = LifecycleState::new("active")?;
    let retired = LifecycleState::new("retired")?;
    let metadata = [
        ResourceMetadata::new(&keys[0], Some(&ec2), Some(active)),
        ResourceMetadata::new(&keys[1], Some(&s3), Some(retired)),
    ];
    let view = make_view(&keys, &findings, &scopes, source, false)?;
    callback(&view, &metadata)
}

fn projected_resource_count<'view, 'data, 'selection>(
    result: &FilterControlsProjection<'view, 'data, 'selection>,
) -> Result<usize, Box<dyn Error>> {
    let report = result.report().ok_or("filtered report missing")?;
    let section = report
        .sections()
        .first()
        .ok_or("filtered section missing")?;
    Ok(section.resource_coverage().len())
}

#[test]
fn controls_derive_canonical_dimensions_from_view_and_metadata() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let controls = project_with_controls(view, ReportFilter::default(), metadata)?;
        assert_eq!(
            controls.controls().accounts(),
            &["123456789012", "210987654321"]
        );
        assert_eq!(controls.controls().regions(), &["eu-west-1", "us-east-1"]);
        assert_eq!(controls.controls().services(), &["ec2", "s3"]);
        assert_eq!(controls.controls().lifecycles(), &["active", "retired"]);
        assert_eq!(controls.controls().account(), SelectionState::Unfiltered);
        assert_eq!(controls.controls().region(), SelectionState::Unfiltered);
        assert_eq!(controls.controls().service(), SelectionState::Unfiltered);
        assert_eq!(controls.controls().lifecycle(), SelectionState::Unfiltered);
        assert_eq!(projected_resource_count(&controls)?, 2);
        Ok(())
    })
}

#[test]
fn valid_filter_combination_without_rows_has_visible_empty_state() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let filter = ReportFilter::new(Some("123456789012"), Some("eu-west-1"), None, None)?;
        let projection = project_with_controls(view, filter, metadata)?;
        assert_eq!(
            projection.controls().account(),
            SelectionState::Selected("123456789012")
        );
        assert_eq!(
            projection.controls().region(),
            SelectionState::Selected("eu-west-1")
        );
        let report = projection.report().ok_or("filtered report missing")?;
        assert!(
            report
                .sections()
                .iter()
                .chain(report.historical_sections())
                .all(|section| {
                    section.resource_coverage().is_empty() && section.scope_outcomes().is_empty()
                })
        );
        let rendered = render_report_html(view, filter, metadata)?;
        let html = rendered.as_html();
        assert!(
            html.contains(
                "<p data-filter-result=\"empty\">No resource or scope rows to display.</p>"
            )
        );
        assert!(!html.contains("data-filter-result=\"unavailable\""));
        Ok(())
    })
}

#[test]
fn matching_lifecycle_does_not_imply_resource_observation() -> Result<(), Box<dyn Error>> {
    let seen = resource("123456789012", "us-east-1", "i-seen")?;
    let unseen = resource("123456789012", "us-east-1", "i-unseen")?;
    let source: &[u8] = b"inventory://air17";
    let coverage = [
        ResourceCoverageEvidence::new(&seen, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&unseen, Eligibility::Eligible, false, source),
    ];
    let links = [(&seen, source), (&unseen, source)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 15,
    })?;
    let view = builder.finish();
    let ec2 = ServiceId::parse("ec2")?;
    let active = LifecycleState::new("active")?;
    let metadata = [
        ResourceMetadata::new(&seen, Some(&ec2), Some(active)),
        ResourceMetadata::new(&unseen, Some(&ec2), Some(active)),
    ];
    let filter = ReportFilter::new(None, None, Some("ec2"), Some(active))?;
    let projection = project_with_controls(&view, filter, &metadata)?;
    assert_eq!(projected_resource_count(&projection)?, 2);
    let rendered = render_report_html(&view, filter, &metadata)?;
    let html = rendered.as_html();
    assert!(html.contains("i-seen (123456789012 / us-east-1) · Eligible · Observed</li>"));
    assert!(html.contains(
        "i-unseen (123456789012 / us-east-1) · Eligible · Not observed (deployment not confirmed)</li>"
    ));
    assert!(!html.contains("data-filter-uncertain=\"true\""));
    assert!(!html.contains("data-filter-result=\"empty\""));
    Ok(())
}

#[test]
fn accepted_filter_controls_reach_the_html_report() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let filter = ReportFilter::new(
            Some("123456789012"),
            Some("us-east-1"),
            Some("ec2"),
            Some(LifecycleState::new("active")?),
        )?;
        let projection = project_with_controls(view, filter, metadata)?;
        assert_eq!(
            projection.controls().account(),
            SelectionState::Selected("123456789012")
        );
        assert_eq!(
            projection.controls().region(),
            SelectionState::Selected("us-east-1")
        );
        assert_eq!(
            projection.controls().service(),
            SelectionState::Selected("ec2")
        );
        assert_eq!(
            projection.controls().lifecycle(),
            SelectionState::Selected("active")
        );
        assert_eq!(projected_resource_count(&projection)?, 1);
        let html = render_report_html(view, filter, metadata)?
            .as_html()
            .to_owned();
        assert!(!html.contains("data-filter-result=\"empty\""));
        assert!(html.contains("<h2>inventory</h2>"));
        assert!(html.contains(
            ">AWS::EC2::Instance · i-first (123456789012 / us-east-1) · Eligible · Observed</li>"
        ));
        assert!(html.contains("data-resource-account=\"123456789012\" data-resource-region=\"us-east-1\" data-resource-kind=\"AWS::EC2::Instance\" data-resource-id=\"i-first\""));
        assert!(!html.contains("data-resource-account=\"210987654321\""));
        assert!(html.contains("data-filter=\"account\" data-selection-state=\"selected\""));
        assert!(html.contains("data-filter=\"region\" data-selection-state=\"selected\""));
        assert!(html.contains("<option value=\"123456789012\" selected>123456789012</option>"));
        assert!(html.contains("<option value=\"us-east-1\" selected>us-east-1</option>"));
        assert!(html.contains("<option value=\"ec2\" selected>ec2</option>"));
        assert!(html.contains("<option value=\"active\" selected>active</option>"));
        assert!(html.contains("<form method=\"get\" data-report-filter-controls>"));
        assert!(html.contains("<button type=\"submit\">Apply filters</button>"));
        assert!(html.contains("<!doctype html><html lang=\"en\">"));
        assert!(html.ends_with("</body></html>"));
        Ok(())
    })
}

#[test]
fn account_filter_independently_selects_rendered_resources() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let filter = ReportFilter::new(Some("123456789012"), None, None, None)?;
        let rendered = render_report_html(view, filter, metadata)?;
        let html = rendered.as_html();
        assert!(rendered.has_narrowed_report());
        assert!(html.contains("data-filter=\"account\" data-selection-state=\"selected\""));
        assert!(html.contains("<option value=\"123456789012\" selected>123456789012</option>"));
        assert!(
            html.contains(
                "data-resource-account=\"123456789012\" data-resource-region=\"us-east-1\""
            )
        );
        assert!(!html.contains("data-resource-account=\"210987654321\""));
        Ok(())
    })
}

#[test]
fn region_filter_independently_selects_rendered_resources() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let filter = ReportFilter::new(None, Some("us-east-1"), None, None)?;
        let rendered = render_report_html(view, filter, metadata)?;
        let html = rendered.as_html();
        assert!(rendered.has_narrowed_report());
        assert!(html.contains("data-filter=\"region\" data-selection-state=\"selected\""));
        assert!(html.contains("<option value=\"us-east-1\" selected>us-east-1</option>"));
        assert!(
            html.contains(
                "data-resource-account=\"123456789012\" data-resource-region=\"us-east-1\""
            )
        );
        assert!(!html.contains("data-resource-region=\"eu-west-1\""));
        Ok(())
    })
}

#[test]
fn service_filter_independently_selects_rendered_resources() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let filter = ReportFilter::new(None, None, Some("s3"), None)?;
        let projection = project_with_controls(view, filter, metadata)?;
        assert_eq!(projected_resource_count(&projection)?, 1);
        let html = render_report_html(view, filter, metadata)?
            .as_html()
            .to_owned();
        assert!(html.contains("<option value=\"s3\" selected>s3</option>"));
        assert!(html.contains("data-resource-account=\"210987654321\""));
        assert!(!html.contains("data-resource-account=\"123456789012\""));
        Ok(())
    })
}

#[test]
fn lifecycle_filter_independently_selects_rendered_resources() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let filter = ReportFilter::new(None, None, None, Some(LifecycleState::new("retired")?))?;
        let projection = project_with_controls(view, filter, metadata)?;
        let report = projection.report().ok_or("lifecycle report missing")?;
        let section = report
            .sections()
            .first()
            .ok_or("lifecycle section missing")?;
        let scope = section
            .scope_outcomes()
            .first()
            .ok_or("lifecycle scope missing")?
            .scope();
        assert_eq!(scope.service().as_str(), "s3");
        assert_eq!(scope.operation().as_str(), "DescribeInstances");
        assert_eq!(
            scope.parent().map(|parent| parent.account.as_str()),
            Some("210987654321")
        );
        assert_eq!(projected_resource_count(&projection)?, 1);
        let html = render_report_html(view, filter, metadata)?
            .as_html()
            .to_owned();
        assert!(html.contains("<option value=\"retired\" selected>retired</option>"));
        assert!(html.contains(
            ">s3 · DescribeInstances (210987654321 / eu-west-1) · AWS::EC2::Instance i-second · Complete</li>"
        ));
        assert!(html.contains("data-resource-account=\"210987654321\""));
        assert!(!html.contains("data-resource-account=\"123456789012\""));
        Ok(())
    })
}

#[test]
fn unavailable_filter_does_not_broaden_and_next_render_recovers() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let valid_before = render_report_html(view, ReportFilter::default(), metadata)?;
        let valid_before_html = valid_before.as_html();
        assert!(valid_before.has_narrowed_report());
        assert!(valid_before_html.contains("data-resource-account=\"123456789012\""));
        assert!(valid_before_html.contains("data-resource-account=\"210987654321\""));

        let selected = "999999999999";
        let filter = ReportFilter::new(Some(selected), None, None, None)?;
        let projection = project_with_controls(view, filter, metadata)?;
        assert_eq!(
            projection.controls().account(),
            SelectionState::SelectedUnavailable(selected)
        );
        assert!(projection.report().is_none());
        let rendered = render_report_html(view, filter, metadata)?;
        assert_no_narrowed_report(&rendered);
        let html = rendered.as_html().to_owned();
        assert!(html.contains("data-selected-unavailable=\"999999999999\""));
        assert!(html.contains("<option value=\"999999999999\" selected>999999999999</option>"));
        assert!(html.contains("data-filter-result=\"unavailable\""));
        assert!(!html.contains("data-resource-account=\"123456789012\""));
        let recovered = project_with_controls(view, ReportFilter::default(), metadata)?;
        assert_eq!(recovered.controls().account(), SelectionState::Unfiltered);
        assert_eq!(projected_resource_count(&recovered)?, 2);
        let recovered_render = render_report_html(view, ReportFilter::default(), metadata)?;
        let recovered_html = recovered_render.as_html();
        assert!(recovered_render.has_narrowed_report());
        assert!(
            recovered_html.contains("data-filter=\"account\" data-selection-state=\"unfiltered\"")
        );
        assert!(recovered_html.contains("<main data-filtered-report=\"true\">"));
        assert!(recovered_html.contains("data-resource-account=\"123456789012\""));
        assert!(recovered_html.contains("data-resource-account=\"210987654321\""));
        assert!(recovered_html.contains("<form method=\"get\" data-report-filter-controls>"));
        Ok(())
    })
}

fn assert_unavailable_selection(html: &str, dimension: &str, value: &str) {
    assert!(html.contains(&format!(
        "data-filter=\"{dimension}\" data-selection-state=\"selected-unavailable\" data-selected-unavailable=\"{value}\""
    )));
    assert!(html.contains(&format!(
        "<option value=\"{value}\" selected>{value}</option>"
    )));
}

fn assert_no_narrowed_report(
    rendered: &inventory_assessment::report::filter_controls::HtmlFilterDrilldown,
) {
    let html = rendered.as_html();
    assert!(!rendered.has_narrowed_report());
    assert!(html.contains("data-filter-result=\"unavailable\""));
    assert!(!html.contains("<main data-filtered-report=\"true\">"));
    assert!(!html.contains("data-resource-account="));
}

#[test]
fn unavailable_region_is_retained_without_results() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let filter = ReportFilter::new(None, Some("ap-south-1"), None, None)?;
        let projection = project_with_controls(view, filter, metadata)?;
        assert_eq!(
            projection.controls().region(),
            SelectionState::SelectedUnavailable("ap-south-1")
        );
        assert!(projection.report().is_none());
        let rendered = render_report_html(view, filter, metadata)?;
        assert_unavailable_selection(rendered.as_html(), "region", "ap-south-1");
        assert_no_narrowed_report(&rendered);
        Ok(())
    })
}

#[test]
fn unavailable_service_is_retained_without_results() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let filter = ReportFilter::new(None, None, Some("lambda"), None)?;
        let projection = project_with_controls(view, filter, metadata)?;
        assert_eq!(
            projection.controls().service(),
            SelectionState::SelectedUnavailable("lambda")
        );
        assert!(projection.report().is_none());
        let rendered = render_report_html(view, filter, metadata)?;
        assert_unavailable_selection(rendered.as_html(), "service", "lambda");
        assert_no_narrowed_report(&rendered);
        Ok(())
    })
}

#[test]
fn unavailable_region_and_service_together_remain_unavailable() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let filter = ReportFilter::new(None, Some("ap-south-1"), Some("lambda"), None)?;
        let rendered = render_report_html(view, filter, metadata)?;
        assert_unavailable_selection(rendered.as_html(), "region", "ap-south-1");
        assert_unavailable_selection(rendered.as_html(), "service", "lambda");
        assert_no_narrowed_report(&rendered);
        Ok(())
    })
}

#[test]
fn selected_lifecycle_retains_resource_and_scope_with_unknown_metadata()
-> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let [known, unknown] = *metadata;
        let unknown_lifecycle = [
            known,
            ResourceMetadata::new(unknown.resource(), unknown.service(), None),
        ];
        let filter = ReportFilter::new(None, None, None, Some(LifecycleState::new("active")?))?;
        let rendered = render_report_html(view, filter, &unknown_lifecycle)?;
        let html = rendered.as_html();
        assert!(html.contains("<option value=\"active\" selected>active</option>"));
        assert!(!html.contains("<option value=\"retired\""));
        assert!(html.contains("data-resource-account=\"123456789012\""));
        assert!(html.contains("data-resource-account=\"210987654321\""));
        assert!(html.contains("data-scope-service=\"ec2\""));
        assert!(html.contains("data-scope-service=\"s3\""));
        assert!(rendered.has_narrowed_report());
        Ok(())
    })
}

#[test]
fn filtered_html_distinguishes_unknown_selected_metadata_from_known_matches()
-> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let [known, unknown] = *metadata;
        let missing_lifecycle = [
            known,
            ResourceMetadata::new(unknown.resource(), unknown.service(), None),
        ];
        let selected = ReportFilter::new(None, None, None, Some(LifecycleState::new("active")?))?;
        let uncertain = render_report_html(view, selected, &missing_lifecycle)?;
        assert!(
            uncertain
                .as_html()
                .contains("data-filter-uncertain=\"true\"")
        );
        let resolved_known = render_report_html(view, selected, metadata)?;
        assert!(!resolved_known.as_html().contains("data-filter-uncertain"));
        let unfiltered = render_report_html(view, ReportFilter::default(), &missing_lifecycle)?;
        assert!(!unfiltered.as_html().contains("data-filter-uncertain"));
        Ok(())
    })
}

#[test]
fn filtered_html_distinguishes_current_and_historical_sections() -> Result<(), Box<dyn Error>> {
    let keys = [
        resource("123456789012", "us-east-1", "i-first")?,
        resource("210987654321", "eu-west-1", "i-second")?,
    ];
    let source: &[u8] = b"inventory://air17-history";
    let findings = [finding(&keys[0], source)?, finding(&keys[1], source)?];
    let scopes = [
        scope(&keys[0], "ec2", "DescribeInstances")?,
        scope(&keys[1], "s3", "DescribeInstances")?,
    ];
    let view = make_view(&keys, &findings, &scopes, source, true)?;
    let projection = project_with_controls(&view, ReportFilter::default(), &[])?;
    let report = projection.report().ok_or("filtered report missing")?;
    assert_eq!(report.sections().len(), 1);
    assert_eq!(report.historical_sections().len(), 1);
    let rendered = render_report_html(&view, ReportFilter::default(), &[])?;
    let html = rendered.as_html();
    let current = html
        .find("<div data-report-current=\"true\"><h1>Current results</h1>")
        .ok_or("current results heading missing")?;
    let historical = html
        .find("<div data-report-history=\"true\"><h1>Historical results (not current)</h1>")
        .ok_or("historical results heading missing")?;
    assert!(current < historical);
    assert!(html[current..historical].contains("data-section=\"inventory\""));
    assert!(html[historical..].contains("data-section=\"inventory\""));
    Ok(())
}

#[test]
fn empty_view_is_explicitly_unfiltered_with_empty_options() -> Result<(), Box<dyn Error>> {
    let view = ViewBuilder::new().finish();
    let controls = project_with_controls(&view, ReportFilter::default(), &[])?;
    assert!(controls.controls().accounts().is_empty());
    assert!(controls.controls().regions().is_empty());
    assert!(controls.controls().services().is_empty());
    assert!(controls.controls().lifecycles().is_empty());
    assert_eq!(controls.controls().account(), SelectionState::Unfiltered);
    assert_eq!(controls.controls().region(), SelectionState::Unfiltered);
    assert_eq!(controls.controls().service(), SelectionState::Unfiltered);
    assert_eq!(controls.controls().lifecycle(), SelectionState::Unfiltered);
    assert!(
        controls
            .report()
            .ok_or("empty report missing")?
            .sections()
            .is_empty()
    );
    let html = render_report_html(&view, ReportFilter::default(), &[])?
        .as_html()
        .to_owned();
    assert!(html.starts_with("<!doctype html><html lang=\"en\">"));
    assert!(html.ends_with("</body></html>"));
    assert!(html.contains("data-filter=\"account\" data-selection-state=\"unfiltered\""));
    assert!(html.contains("data-filter=\"region\" data-selection-state=\"unfiltered\""));
    assert!(html.contains("data-filter=\"service\" data-selection-state=\"unfiltered\""));
    assert!(html.contains("data-filter=\"lifecycle\" data-selection-state=\"unfiltered\""));
    assert!(html.contains("<form method=\"get\" data-report-filter-controls>"));
    assert!(html.contains("<button type=\"submit\">Apply filters</button>"));
    assert!(html.contains("data-filter-result=\"empty\""));
    Ok(())
}

#[test]
fn absent_lifecycle_is_preserved_and_next_valid_call_recovers() -> Result<(), Box<dyn Error>> {
    with_fixture(|view, metadata| {
        let missing_lifecycle = LifecycleState::new("terminated")?;
        let unavailable = ReportFilter::new(None, None, None, Some(missing_lifecycle))?;
        let result = project_with_controls(view, unavailable, metadata)?;
        assert_eq!(
            result.controls().lifecycle(),
            SelectionState::SelectedUnavailable("terminated")
        );
        assert!(result.report().is_none());
        let unavailable_html = render_report_html(view, unavailable, metadata)?
            .as_html()
            .to_owned();
        assert!(unavailable_html.contains("data-selected-unavailable=\"terminated\""));
        assert_no_narrowed_report(&render_report_html(view, unavailable, metadata)?);

        let recovered = project_with_controls(view, ReportFilter::default(), metadata)?;
        assert_eq!(recovered.controls().lifecycles(), &["active", "retired"]);
        assert_eq!(projected_resource_count(&recovered)?, 2);
        Ok(())
    })
}

#[test]
fn filtered_html_distinguishes_all_supplied_scope_outcomes() -> Result<(), Box<dyn Error>> {
    let key = resource("123456789012", "us-east-1", "i-fixture")?;
    let scope = ScopeKey::new(
        key.account.clone(),
        key.region.clone(),
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        None,
    )?;
    let source: &[u8] = b"inventory://scope-fixture";
    for (outcome, label) in [
        (ScopeOutcome::Complete, "Complete"),
        (ScopeOutcome::Partial, "Partial"),
        (ScopeOutcome::Inaccessible, "Inaccessible"),
        (ScopeOutcome::Unsupported, "Unsupported"),
        (ScopeOutcome::Failed, "Failed"),
        (ScopeOutcome::Unobserved, "Unobserved (coverage unknown)"),
    ] {
        let outcomes = [ScopeOutcomeEvidence::new(&scope, outcome, source)];
        let explanations = if outcome == ScopeOutcome::Complete {
            Vec::new()
        } else {
            vec![ScopeExplanation::new(
                outcome,
                &scope,
                source,
                b"fixture incomplete",
            )]
        };
        let mut builder = ViewBuilder::new();
        builder.add_section(SectionInput {
            id: "inventory",
            status: SectionStatus::Partial,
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
            scope_outcomes: &outcomes,
            source_links: &[],
            scope_explanations: &explanations,
            observed_at_ms: 15,
        })?;
        let view = builder.finish();
        let rendered = render_report_html(&view, ReportFilter::default(), &[])?;
        assert!(rendered.as_html().contains(&format!(
            "ec2 · DescribeInstances (123456789012 / us-east-1) · {label}</li>"
        )));
    }
    Ok(())
}
