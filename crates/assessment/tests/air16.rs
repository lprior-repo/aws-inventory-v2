use std::error::Error;
use std::io::Read;
use std::path::Path;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    NextAction, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, ScopeExplanation, ScopeOutcomeEvidence, SectionInput, SectionStatus,
    ViewBuilder,
};
use inventory_assessment::report::action_plan::{
    ActionPlanReport, ActionScheduleInput, ActionUrgency,
};
use inventory_assessment::report::branding::{Branding, ContactDetails};
use inventory_assessment::report::compose::compose_report;
use inventory_assessment::report::filter::{LifecycleState, ReportFilter, ResourceMetadata};
use inventory_assessment::report::pdf::{
    MAX_PDF_BYTES, MAX_PDF_FIELD_BYTES, MAX_PDF_KEY_FINDINGS, PdfError, PdfLimits, publish_pdf,
    render_and_publish_pdf, render_pdf,
};
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::report::template::Template;
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};

const SOURCE: &[u8] = b"synthetic://air16/report";
const OUTPUT_FILE: &str = "air16-executive-report.pdf";

fn resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn finding(
    subject: &[u8],
    reference: u8,
    rule_id: &[u8],
    coverage: CoverageClass,
    reason: ReasonCode,
    basis: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(context, coverage, reason, 1_735_689_600_000, 900, basis)?;
    Ok(Finding::new(
        rule_id,
        b"1",
        subject,
        SOURCE,
        EvidenceReference::from_bytes([reference; 32]),
        u64::from(reference),
        envelope,
    )?)
}

fn add_section<'a>(
    builder: &mut ViewBuilder<'a>,
    id: &'a str,
    keys: &'a [ResourceKey],
    links: &[(&'a ResourceKey, &'a [u8])],
    coverage: &[ResourceCoverageEvidence<'a>],
    findings: &[&'a Finding],
    bindings: &[FindingResourceBinding<'a>],
    status: SectionStatus,
) -> Result<(), Box<dyn Error>> {
    let count = u32::try_from(keys.len())?;
    let expected_scopes = if status == SectionStatus::Complete {
        ScopeDenominator::Known { expected: 0 }
    } else {
        ScopeDenominator::Unknown
    };
    let input = SectionInput {
        id,
        status,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: count,
            observed: count,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: coverage,
        expected_scopes,
        scope_outcomes: &[],
        source_links: links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    };
    if bindings.is_empty() {
        builder.add_section(input)?;
    } else {
        builder.add_section_with_finding_resources(input, bindings)?;
    }
    Ok(())
}

fn scope_report_view<'a>(scope: &'a ScopeKey) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let outcomes = [ScopeOutcomeEvidence::new(
        scope,
        ScopeOutcome::Partial,
        SOURCE,
    )];
    let explanations = [ScopeExplanation::new(
        ScopeOutcome::Partial,
        scope,
        SOURCE,
        b"Some instances did not return health data",
    )];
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
        observed_at_ms: 1,
    })?;
    Ok(builder.finish())
}

fn findings_report_view<'a>(
    keys: &'a [ResourceKey],
    findings: &'a [Finding],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    if findings.len() > keys.len() {
        return Err("finding fixture requires a resource for every finding".into());
    }
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect::<Vec<_>>();
    let links = keys.iter().map(|key| (key, SOURCE)).collect::<Vec<_>>();
    let bindings = findings
        .iter()
        .zip(keys)
        .map(|(item, key)| FindingResourceBinding::new(item, key))
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    add_section(
        &mut builder,
        "findings",
        keys,
        &links,
        &coverage,
        &finding_refs,
        &bindings,
        SectionStatus::Partial,
    )?;
    Ok(builder.finish())
}

fn complete_report_view<'a>(keys: &'a [ResourceKey]) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect::<Vec<_>>();
    let links = keys.iter().map(|key| (key, SOURCE)).collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    let count = u32::try_from(keys.len())?;
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Complete,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: count,
            observed: count,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn report_view<'a>(
    keys: &'a [ResourceKey],
    findings: &'a [Finding],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    if findings.len() > keys.len() {
        return Err("finding fixture requires a resource for every finding".into());
    }
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect::<Vec<_>>();
    let links = keys.iter().map(|key| (key, SOURCE)).collect::<Vec<_>>();
    let bindings = findings
        .iter()
        .enumerate()
        .map(|(index, item)| {
            keys.get(index)
                .map(|key| FindingResourceBinding::new(item, key))
                .ok_or("finding resource fixture missing")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    for id in ["executive", "inventory"] {
        add_section(&mut builder, id, keys, &links, &coverage, &[], &[], status)?;
    }
    add_section(
        &mut builder,
        "findings",
        keys,
        &links,
        &coverage,
        &finding_refs,
        &bindings,
        status,
    )?;
    Ok(builder.finish())
}

fn presentation<'view, 'data>(
    view: &'view AssessmentView<'data>,
    names: &[&str],
    filter: ReportFilter<'_>,
    metadata: &[ResourceMetadata<'data>],
    accounts: &[AccountId],
    private_resources: &[ResourceId],
) -> Result<inventory_assessment::report::compose::ReportPresentation, Box<dyn Error>> {
    let policy = RedactionPolicy::new(accounts, private_resources, &[]);
    let template = Template::parse(names)?;
    Ok(compose_report(view, &template, filter, metadata, &policy)?)
}

fn extract_text(bytes: &[u8]) -> Result<String, Box<dyn Error>> {
    Ok(pdf_extract::extract_text_from_mem(bytes)?)
}

fn published_pdf_bytes() -> Result<Vec<u8>, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/air16-artifacts")
        .join(OUTPUT_FILE);
    let mut file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn primary_data() -> Result<(Vec<ResourceKey>, Vec<Finding>), Box<dyn Error>> {
    let keys = vec![resource("i-private-01")?, resource("i-private-02")?];
    let findings = vec![
        finding(
            b"i-private-01",
            1,
            b"aws.ec2.health",
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Gross {
                usd_micros: 125_000,
            },
        )?,
        finding(
            b"i-private-02",
            2,
            b"aws.ec2.health",
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Uncertain { usd_micros: 50_000 },
        )?,
    ];
    Ok((keys, findings))
}

fn primary_report<'a>(
    keys: &'a [ResourceKey],
    findings: &'a [Finding],
) -> Result<
    (
        AssessmentView<'a>,
        inventory_assessment::report::compose::ReportPresentation,
        ActionPlanReport,
    ),
    Box<dyn Error>,
> {
    let view = report_view(keys, findings, SectionStatus::Partial)?;
    let metadata = keys
        .iter()
        .map(|key| ResourceMetadata::new(key, None, None))
        .collect::<Vec<_>>();
    let accounts = [AccountId::parse("123456789012")?];
    let private_resources = [
        ResourceId::parse("i-private-01")?,
        ResourceId::parse("i-private-02")?,
    ];
    let report = presentation(
        &view,
        &["executive", "inventory", "findings"],
        ReportFilter::new(Some("123456789012"), None, None, None)?,
        &metadata,
        &accounts,
        &private_resources,
    )?;
    let first_key = keys
        .first()
        .ok_or("primary report requires first resource")?;
    let second_key = keys
        .get(1)
        .ok_or("primary report requires second resource")?;
    let first_finding = findings
        .first()
        .ok_or("primary report requires first finding")?;
    let second_finding = findings
        .get(1)
        .ok_or("primary report requires second finding")?;
    let schedules = [
        ActionScheduleInput::new(
            first_finding.stable_id(),
            first_key,
            Some(ActionUrgency::Critical),
            Some(15),
        ),
        ActionScheduleInput::new(
            second_finding.stable_id(),
            second_key,
            Some(ActionUrgency::High),
            Some(50),
        ),
    ];
    let actions = ActionPlanReport::from_view(&view, &schedules)?;
    Ok((view, report, actions))
}

fn render_unbranded_pdf(
    view: &AssessmentView<'_>,
    presentation: &inventory_assessment::report::compose::ReportPresentation,
    actions: &ActionPlanReport,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let limits = PdfLimits::new(MAX_PDF_BYTES, 64, 16)?;
    let unbranded = Branding::new(
        false,
        Some("Hidden Org"),
        None,
        Some(ContactDetails::new(
            Some("Hidden Contact"),
            None,
            None,
            None,
        )),
    );
    let unbranded_pdf = render_publish_reopen_pdf_bytes(
        view,
        presentation,
        actions,
        &unbranded,
        "air16-unbranded.pdf",
    )?;
    let overlong = "x".repeat(MAX_PDF_FIELD_BYTES + 1);
    let invalid = Branding::new(true, Some(&overlong), None, None);
    assert_eq!(
        render_pdf(view, presentation, actions, &invalid, limits),
        Err(PdfError::FieldTooLong {
            field: "branding.organization"
        })
    );
    Ok(unbranded_pdf)
}

fn assert_primary_content(text: &str, unbranded_pdf: &[u8]) -> Result<(), Box<dyn Error>> {
    assert!(
        text.contains("Executive summary"),
        "production-rendered PDF text missing executive summary title"
    );
    for phrase in [
        "Coverage status: PARTIAL",
        "Coverage by selected section",
        "Expected scopes: unknown",
        "executive - partial",
        "inventory - partial",
        "findings - partial",
        "Finding 0 (rank 1)",
        "Finding 1 (rank 2)",
        "90-day action plan",
        "Organization: Northstar",
        "Email: avery@example.invalid",
    ] {
        assert!(text.contains(phrase), "PDF text missing {phrase:?}");
    }
    for action_line in [
        "Day 15 - Finding 0 - critical urgency - assess",
        "Day 50 - Finding 1 - high urgency - collect missing evidence",
    ] {
        assert!(
            text.lines().any(|line| line.trim() == action_line),
            "PDF scheduled action text differs from {action_line:?}"
        );
    }
    let unbranded_text = extract_text(unbranded_pdf)?;
    assert!(!unbranded_text.contains("Northstar"));
    assert!(!unbranded_text.contains("Hidden Org"));
    assert!(!unbranded_text.contains("Hidden Contact"));
    assert!(!text.contains("Coverage status: COMPLETE"));

    Ok(())
}

#[test]
fn multi_section_filtered_pdf_is_published_reopened_and_parsed() -> Result<(), Box<dyn Error>> {
    let (keys, findings) = primary_data()?;
    let (view, presentation, actions) = primary_report(&keys, &findings)?;
    let unbranded = render_unbranded_pdf(&view, &presentation, &actions)?;
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/air16-artifacts");
    std::fs::create_dir_all(&directory)?;
    let branding = Branding::new(
        true,
        Some("Northstar"),
        Some("logo-reference"),
        Some(ContactDetails::new(
            Some("Avery Chen"),
            Some("avery@example.invalid"),
            None,
            None,
        )),
    );
    let published = render_and_publish_pdf(
        &directory,
        OUTPUT_FILE,
        &view,
        &presentation,
        &actions,
        &branding,
        PdfLimits::new(MAX_PDF_BYTES, 64, 16)?,
    )?;
    if published.file_name() != OUTPUT_FILE {
        return Err("production PDF caller published an unexpected artifact name".into());
    }
    let mut production_file = published.open_file()?;
    let mut production_bytes = Vec::new();
    production_file.read_to_end(&mut production_bytes)?;
    let text = extract_text(&production_bytes)?;
    if text.is_empty() {
        return Err("production PDF artifact parsed without report text".into());
    }
    let surviving = published_pdf_bytes()?;
    if surviving != production_bytes {
        return Err("surviving published PDF differs from reopened bytes".into());
    }
    let visual_parse = extract_text(&surviving)?;
    if visual_parse != text {
        return Err("published PDF visual parse differs from reopened bytes".into());
    }
    let unprioritized = ActionPlanReport::from_view(&view, &[])?;
    let unprioritized_pdf = default_render(&view, &presentation, &unprioritized)?;
    let unprioritized_text = extract_text(&unprioritized_pdf)?;

    assert_primary_content(&text, &unbranded)?;
    assert!(unprioritized_text.contains("unscheduled - Finding 0 - unknown urgency - assess"));

    let wide_name = "W".repeat(72);
    let wide_branding = Branding::new(true, Some(&wide_name), None, None);
    let wide_pdf = render_and_publish_pdf(
        &directory,
        "wide-brand.pdf",
        &view,
        &presentation,
        &actions,
        &wide_branding,
        PdfLimits::new(MAX_PDF_BYTES, 64, 16)?,
    )?;
    let mut wide_file = wide_pdf.open_file()?;
    let mut wide_bytes = Vec::new();
    wide_file.read_to_end(&mut wide_bytes)?;
    let wide_text = extract_text(&wide_bytes)?;
    assert!(wide_text.contains(&format!(
        "Organization: {}\n{}",
        "W".repeat(47),
        "W".repeat(25)
    )));
    let wide_lowercase_name = "g".repeat(102);
    let wide_lowercase_branding = Branding::new(true, Some(&wide_lowercase_name), None, None);
    let wide_lowercase_pdf = render_and_publish_pdf(
        &directory,
        "wide-lowercase-brand.pdf",
        &view,
        &presentation,
        &actions,
        &wide_lowercase_branding,
        PdfLimits::new(MAX_PDF_BYTES, 64, 16)?,
    )?;
    let mut wide_lowercase_file = wide_lowercase_pdf.open_file()?;
    let mut wide_lowercase_bytes = Vec::new();
    wide_lowercase_file.read_to_end(&mut wide_lowercase_bytes)?;
    let wide_lowercase_text = extract_text(&wide_lowercase_bytes)?;
    assert!(wide_lowercase_text.contains(&format!(
        "Organization: {}\n{}",
        "g".repeat(80),
        "g".repeat(22)
    )));
    for private_value in [
        "Hidden Org",
        "Hidden Contact",
        "123456789012",
        "i-private-01",
        "125000",
        "50000",
    ] {
        assert!(
            !text.contains(private_value),
            "PDF leaked {private_value:?}"
        );
    }
    assert!(production_bytes.starts_with(b"%PDF-1.4"));
    assert!(production_bytes.len() <= MAX_PDF_BYTES);
    Ok(())
}

fn default_pdf(
    view: &AssessmentView<'_>,
    report: &inventory_assessment::report::compose::ReportPresentation,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let actions = ActionPlanReport::from_view(view, &[])?;
    default_render(view, report, &actions)
}

fn default_render(
    view: &AssessmentView<'_>,
    report: &inventory_assessment::report::compose::ReportPresentation,
    actions: &ActionPlanReport,
) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(render_pdf(
        view,
        report,
        actions,
        &Branding::default(),
        PdfLimits::default(),
    )?)
}

fn render_publish_reopen_pdf_bytes(
    view: &AssessmentView<'_>,
    report: &inventory_assessment::report::compose::ReportPresentation,
    actions: &ActionPlanReport,
    branding: &Branding<'_>,
    file_name: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let published = render_and_publish_pdf(
        directory.path(),
        file_name,
        view,
        report,
        actions,
        branding,
        PdfLimits::default(),
    )?;
    let mut file = published.open_file()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn empty_selection_pdf(
    view: &AssessmentView<'_>,
    metadata: &[ResourceMetadata<'_>],
    accounts: &[AccountId],
    resources: &[ResourceId],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let report = presentation(
        view,
        &[],
        ReportFilter::default(),
        metadata,
        accounts,
        resources,
    )?;
    default_pdf(view, &report)
}

fn empty_filter_pdf(
    view: &AssessmentView<'_>,
    metadata: &[ResourceMetadata<'_>],
    accounts: &[AccountId],
    resources: &[ResourceId],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let filter = ReportFilter::new(Some("210987654321"), None, None, None)?;
    let report = presentation(view, &["inventory"], filter, metadata, accounts, resources)?;
    let actions = ActionPlanReport::from_view(view, &[])?;
    render_publish_reopen_pdf_bytes(
        view,
        &report,
        &actions,
        &Branding::default(),
        "air16-filtered.pdf",
    )
}

fn scope_report_pdf(scope: &ScopeKey) -> Result<Vec<u8>, Box<dyn Error>> {
    let view = scope_report_view(scope)?;
    let resources = [];
    let report = presentation(
        &view,
        &["inventory"],
        ReportFilter::default(),
        &[],
        &[],
        &resources,
    )?;
    default_pdf(&view, &report)
}

fn rejected_unselected_section_pdf(
    key: &ResourceKey,
    metadata: &[ResourceMetadata<'_>],
    accounts: &[AccountId],
    resources: &[ResourceId],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let evidence = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(key, SOURCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Complete,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &evidence,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    builder.add_section(SectionInput {
        id: "findings",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &evidence,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    let rejected = builder.replace_section(SectionInput {
        id: "findings",
        status: SectionStatus::Complete,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &evidence,
        expected_scopes: ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 2,
    });
    assert!(rejected.is_err());
    let view = builder.finish();
    let report = presentation(
        &view,
        &["inventory"],
        ReportFilter::default(),
        metadata,
        accounts,
        resources,
    )?;
    let actions = ActionPlanReport::from_view(&view, &[])?;
    render_publish_reopen_pdf_bytes(
        &view,
        &report,
        &actions,
        &Branding::default(),
        "air16-rejected.pdf",
    )
}

fn assert_scope_explanation_is_preserved() -> Result<(), Box<dyn Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let service = ServiceId::parse("ec2")?;
    let operation = OperationId::parse("DescribeInstances")?;
    let scope = ScopeKey::new(account, region, service, operation, None)?;
    let scope_pdf = scope_report_pdf(&scope)?;
    let scope_text = extract_text(&scope_pdf)?;
    assert!(scope_text.contains("Scope ec2/DescribeInstances: Partial"));
    assert!(scope_text.contains("Some instances did not return health data"));
    Ok(())
}

#[test]
fn renderer_rejects_stale_presentation_and_publishes_coherent_recovery()
-> Result<(), Box<dyn Error>> {
    let keys = [resource("i-stale-view")?];
    let Some(key) = keys.first() else {
        return Err("stale-view fixture requires a resource".into());
    };
    let populated_view = report_view(&keys, &[], SectionStatus::Complete)?;
    let metadata = [ResourceMetadata::new(key, None, None)];
    let accounts = [AccountId::parse("123456789012")?];
    let resources = [ResourceId::parse("i-stale-view")?];
    let stale_report = presentation(
        &populated_view,
        &["inventory"],
        ReportFilter::default(),
        &metadata,
        &accounts,
        &resources,
    )?;
    let stale_actions = ActionPlanReport::from_view(&populated_view, &[])?;
    let empty_view = ViewBuilder::new().finish();
    let empty_actions = ActionPlanReport::from_view(&empty_view, &[])?;
    let directory = tempfile::tempdir()?;
    let stale_result = render_and_publish_pdf(
        directory.path(),
        "stale.pdf",
        &empty_view,
        &stale_report,
        &stale_actions,
        &Branding::default(),
        PdfLimits::default(),
    );
    assert!(matches!(
        stale_result,
        Err(inventory_assessment::report::pdf::PdfPublicationError::Pdf(
            PdfError::ViewPresentationMismatch
        ))
    ));
    assert!(std::fs::read_dir(directory.path())?.next().is_none());

    let fresh_populated_view = report_view(&keys, &[], SectionStatus::Complete)?;
    assert_eq!(populated_view, fresh_populated_view);
    let fresh_actions = ActionPlanReport::from_view(&fresh_populated_view, &[])?;
    let cross_view_result = render_pdf(
        &fresh_populated_view,
        &stale_report,
        &fresh_actions,
        &Branding::default(),
        PdfLimits::default(),
    );
    assert!(matches!(
        cross_view_result,
        Err(PdfError::ViewPresentationMismatch)
    ));

    let fresh_report = presentation(
        &empty_view,
        &[],
        ReportFilter::default(),
        &[],
        &accounts,
        &[],
    )?;
    let published = render_and_publish_pdf(
        directory.path(),
        "recovered.pdf",
        &empty_view,
        &fresh_report,
        &empty_actions,
        &Branding::default(),
        PdfLimits::default(),
    )?;
    let mut file = published.open_file()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = extract_text(&bytes)?;
    assert!(text.contains("Coverage status: NO DATA - no assessment data available"));
    assert!(text.contains("No assessment data available."));
    Ok(())
}

#[test]
fn report_status_distinguishes_empty_selection_empty_filter_and_rejected_input()
-> Result<(), Box<dyn Error>> {
    let keys = [resource("i-partial")?];
    let Some(key) = keys.first() else {
        return Err("status fixture requires a resource".into());
    };
    let view = report_view(&keys, &[], SectionStatus::Partial)?;
    let metadata = [ResourceMetadata::new(key, None, None)];
    let accounts = [AccountId::parse("123456789012")?];
    let resources = [ResourceId::parse("i-partial")?];
    let empty = extract_text(&empty_selection_pdf(
        &view, &metadata, &accounts, &resources,
    )?)?;
    let no_data_view = ViewBuilder::new().finish();
    let no_data_report = presentation(
        &no_data_view,
        &[],
        ReportFilter::default(),
        &[],
        &accounts,
        &[],
    )?;
    let no_data_actions = ActionPlanReport::from_view(&no_data_view, &[])?;
    let no_data_directory = tempfile::tempdir()?;
    let no_data_published = render_and_publish_pdf(
        no_data_directory.path(),
        "empty-assessment.pdf",
        &no_data_view,
        &no_data_report,
        &no_data_actions,
        &Branding::default(),
        PdfLimits::default(),
    )?;
    let mut no_data_file = no_data_published.open_file()?;
    let mut no_data_bytes = Vec::new();
    no_data_file.read_to_end(&mut no_data_bytes)?;
    let no_data_text = extract_text(&no_data_bytes)?;
    let filtered = extract_text(&empty_filter_pdf(&view, &metadata, &accounts, &resources)?)?;
    let failed = extract_text(&rejected_unselected_section_pdf(
        key, &metadata, &accounts, &resources,
    )?)?;
    let unavailable_view = report_view(&keys, &[], SectionStatus::Unavailable)?;
    let unavailable_template = Template::parse(&["inventory"])?;
    let unavailable_report = compose_report(
        &unavailable_view,
        &unavailable_template,
        ReportFilter::default(),
        &metadata,
        &RedactionPolicy::new(&accounts, &resources, &[]),
    )?;
    let unavailable_actions = ActionPlanReport::from_view(&unavailable_view, &[])?;
    let unavailable_bytes = render_publish_reopen_pdf_bytes(
        &unavailable_view,
        &unavailable_report,
        &unavailable_actions,
        &Branding::default(),
        "air16-unavailable.pdf",
    )?;
    let unavailable_text = extract_text(&unavailable_bytes)?;
    assert!(unavailable_text.contains("FAILED - unavailable or rejected section evidence"));
    assert!(unavailable_text.contains("inventory - unavailable"));
    assert!(!unavailable_text.contains("Coverage status: COMPLETE"));

    assert!(no_data_text.contains("Coverage status: NO DATA - no assessment data available"));
    assert!(no_data_text.contains("Coverage by selected section"));
    assert!(no_data_text.contains("No assessment data available."));
    assert!(!no_data_text.contains("no selected report sections"));
    assert!(empty.contains("EMPTY - no selected report sections"));
    assert!(!empty.contains("NO DATA - no assessment data available"));
    assert!(filtered.contains("Coverage status: PARTIAL"));
    assert!(!filtered.contains("Coverage status: COMPLETE"));
    assert!(filtered.contains("Filtered result: empty (zero rows)"));
    assert!(filtered.contains("Eligible resources: 1 observed of 1 eligible"));
    assert!(failed.contains("FAILED - unavailable or rejected section evidence"));
    assert!(!failed.contains("Coverage status: COMPLETE"));

    assert_complete_report_statuses()?;
    assert_scope_explanation_is_preserved()?;
    Ok(())
}

fn assert_complete_report_statuses() -> Result<(), Box<dyn Error>> {
    let keys = [resource("i-complete")?];
    let view = complete_report_view(&keys)?;
    let key = keys.first().ok_or("complete fixture requires a resource")?;
    let service = ServiceId::parse("ec2")?;
    let metadata = [ResourceMetadata::new(
        key,
        Some(&service),
        Some(LifecycleState::new("active")?),
    )];
    let accounts = [AccountId::parse("123456789012")?];
    let resources = [ResourceId::parse("i-complete")?];
    let report = presentation(
        &view,
        &["inventory"],
        ReportFilter::default(),
        &metadata,
        &accounts,
        &resources,
    )?;
    let complete_text = extract_text(&default_pdf(&view, &report)?)?;
    let rejected_unselected = extract_text(&rejected_unselected_section_pdf(
        key, &metadata, &accounts, &resources,
    )?)?;
    let filtered = extract_text(&empty_filter_pdf(&view, &metadata, &accounts, &resources)?)?;

    assert!(complete_text.contains("COMPLETE - all selected sections complete"));
    assert!(rejected_unselected.contains("FAILED - unavailable or rejected section evidence"));
    assert!(filtered.contains("EMPTY - filtered report contains zero rows"));
    Ok(())
}

#[test]
fn pdf_omits_excess_findings_explicitly_and_enforces_page_bounds() -> Result<(), Box<dyn Error>> {
    let ids = (0..20)
        .map(|index| resource(&format!("i-test-{index:02}")))
        .collect::<Result<Vec<_>, _>>()?;
    let long_rule = vec![b'a'; 256];
    let findings = ids
        .iter()
        .enumerate()
        .map(|(index, key)| {
            let reference = u8::try_from(index + 1)?;
            finding(
                key.id.as_str().as_bytes(),
                reference,
                &long_rule,
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross { usd_micros: 100 },
            )
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    let view = findings_report_view(&ids, &findings)?;
    let metadata = ids
        .iter()
        .map(|key| ResourceMetadata::new(key, None, None))
        .collect::<Vec<_>>();
    let presentation = presentation(
        &view,
        &["findings"],
        ReportFilter::default(),
        &metadata,
        &[],
        &[],
    )?;
    let actions = ActionPlanReport::from_view(&view, &[])?;
    let one_page = PdfLimits::new(MAX_PDF_BYTES, 1, 16)?;
    assert_eq!(
        render_pdf(
            &view,
            &presentation,
            &actions,
            &Branding::default(),
            one_page
        ),
        Err(PdfError::TooManyPages)
    );
    let four_pages = PdfLimits::new(MAX_PDF_BYTES, 4, 16)?;
    let bytes = render_pdf(
        &view,
        &presentation,
        &actions,
        &Branding::default(),
        four_pages,
    )?;
    let text = extract_text(&bytes)?;
    assert!(text.contains("Showing 16 of 20 findings; 4 omitted"));
    assert!(text.contains("i-test-00"));
    assert!(text.contains(&"a".repeat(56)));
    let directory = tempfile::tempdir()?;
    let rejected = render_and_publish_pdf(
        directory.path(),
        "recovered.pdf",
        &view,
        &presentation,
        &actions,
        &Branding::default(),
        one_page,
    );
    assert!(matches!(
        rejected,
        Err(inventory_assessment::report::pdf::PdfPublicationError::Pdf(
            PdfError::TooManyPages
        ))
    ));
    assert!(!directory.path().join("recovered.pdf").exists());
    let published = render_and_publish_pdf(
        directory.path(),
        "recovered.pdf",
        &view,
        &presentation,
        &actions,
        &Branding::default(),
        four_pages,
    )?;
    let mut file = published.open_file()?;
    let mut reopened = Vec::new();
    file.read_to_end(&mut reopened)?;
    if !extract_text(&reopened)?.contains("Showing 16 of 20 findings; 4 omitted") {
        return Err("recovered PDF did not preserve its bounded findings content".into());
    }
    assert!(
        bytes
            .windows(16)
            .any(|window| window == b"/Count 2 /Kids [")
            || bytes
                .windows(16)
                .any(|window| window == b"/Count 3 /Kids [")
            || bytes
                .windows(16)
                .any(|window| window == b"/Count 4 /Kids [")
    );
    assert!(bytes.len() <= MAX_PDF_BYTES);
    Ok(())
}

#[test]
fn pdf_publication_rejects_unrendered_bytes_without_creating_output() -> Result<(), Box<dyn Error>>
{
    let directory = tempfile::tempdir()?;
    let result = publish_pdf(directory.path(), OUTPUT_FILE, b"not a PDF");
    assert!(matches!(
        result,
        Err(inventory_assessment::report::pdf::PdfPublicationError::Pdf(
            PdfError::InvalidDocument
        ))
    ));
    assert!(!directory.path().join(OUTPUT_FILE).exists());
    let malformed = b"%PDF-1.4\n%%EOF\n";
    assert!(matches!(
        publish_pdf(directory.path(), "malformed.pdf", malformed),
        Err(inventory_assessment::report::pdf::PdfPublicationError::Pdf(
            PdfError::InvalidDocument
        ))
    ));
    assert!(!directory.path().join("malformed.pdf").exists());
    let forged_object = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n1 0 obj\ntruncated\ntrailer\n<< /Size 2 /Root 1 0 R >>\nstartxref\n32\n%%EOF\n";
    assert!(matches!(
        publish_pdf(directory.path(), "forged.pdf", forged_object),
        Err(inventory_assessment::report::pdf::PdfPublicationError::Pdf(
            PdfError::InvalidDocument
        ))
    ));
    assert!(!directory.path().join("forged.pdf").exists());
    let (keys, findings) = primary_data()?;
    let (view, presentation, actions) = primary_report(&keys, &findings)?;
    let mut unterminated = default_render(&view, &presentation, &actions)?;
    let end_object = unterminated
        .windows(b"\nendobj\n".len())
        .position(|window| window == b"\nendobj\n")
        .ok_or("rendered PDF has no object terminator")?;
    let end_object_end = end_object
        .checked_add(b"\nendobj\n".len())
        .ok_or("object terminator address overflow")?;
    let terminator = unterminated
        .get_mut(end_object..end_object_end)
        .ok_or("rendered PDF object terminator is truncated")?;
    terminator.copy_from_slice(b"\nxxxxxx\n");
    assert!(matches!(
        publish_pdf(directory.path(), "unterminated.pdf", &unterminated),
        Err(inventory_assessment::report::pdf::PdfPublicationError::Pdf(
            PdfError::InvalidDocument
        ))
    ));
    assert!(!directory.path().join("unterminated.pdf").exists());
    let mut corrupt = default_render(&view, &presentation, &actions)?;
    let startxref = corrupt
        .windows(b"startxref\n".len())
        .rposition(|window| window == b"startxref\n")
        .ok_or("rendered PDF has no startxref marker")?;
    let offset = startxref
        .checked_add(b"startxref\n".len())
        .ok_or("startxref address overflow")?;
    let byte = corrupt
        .get_mut(offset)
        .ok_or("rendered PDF has no startxref address")?;
    *byte = b'X';
    assert!(matches!(
        publish_pdf(directory.path(), "corrupt.pdf", &corrupt),
        Err(inventory_assessment::report::pdf::PdfPublicationError::Pdf(
            PdfError::InvalidDocument
        ))
    ));
    assert!(!directory.path().join("corrupt.pdf").exists());
    let oversized = vec![b'x'; MAX_PDF_BYTES + 1];
    assert!(matches!(
        publish_pdf(directory.path(), "oversized.pdf", &oversized),
        Err(inventory_assessment::report::pdf::PdfPublicationError::Pdf(
            PdfError::TooManyBytes
        ))
    ));
    assert!(!directory.path().join("oversized.pdf").exists());
    Ok(())
}

#[test]
fn pdf_limits_reject_unsupported_page_and_field_counts() {
    assert_eq!(
        PdfLimits::new(1024, 65, 1).err(),
        Some(PdfError::InvalidLimits)
    );
    assert_eq!(
        PdfLimits::new(1024, 1, MAX_PDF_KEY_FINDINGS + 1).err(),
        Some(PdfError::InvalidLimits)
    );
}

#[test]
fn appendix_pages_follow_the_body_and_count_against_the_page_limit() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::report::pdf::{ReportAppendix, render_pdf_with_appendix};
    let keys = vec![resource("i-appendix-0")?, resource("i-appendix-1")?];
    let view = complete_report_view(&keys)?;
    let report = presentation(
        &view,
        &["inventory"],
        ReportFilter::default(),
        &[],
        &[],
        &[],
    )?;
    let actions = ActionPlanReport::from_view(&view, &[])?;
    let plain = render_pdf(
        &view,
        &report,
        &actions,
        &Branding::default(),
        PdfLimits::default(),
    )?;
    let empty = render_pdf_with_appendix(
        &view,
        &report,
        &actions,
        &Branding::default(),
        PdfLimits::default(),
        &ReportAppendix::default(),
    )?;
    assert_eq!(plain, empty, "an empty appendix changes nothing");
    let mut appendix = ReportAppendix::default();
    appendix.push_section(
        "Estate",
        vec![
            "deployed 2".to_owned(),
            String::new(),
            "excluded 0".to_owned(),
        ],
    );
    let bytes = render_pdf_with_appendix(
        &view,
        &report,
        &actions,
        &Branding::default(),
        PdfLimits::default(),
        &appendix,
    )?;
    let text = extract_text(&bytes)?;
    let body = text.find("i-appendix-1").ok_or("body missing")?;
    let heading = text.find("Estate").ok_or("appendix heading missing")?;
    assert!(body < heading, "the appendix follows the body: {text}");
    assert!(text.contains("deployed 2") && text.contains("excluded 0"));
    let mut long = ReportAppendix::default();
    long.push_section("Queries", vec!["row".to_owned(); 64 * 48]);
    let refused = render_pdf_with_appendix(
        &view,
        &report,
        &actions,
        &Branding::default(),
        PdfLimits::default(),
        &long,
    );
    assert!(
        matches!(refused, Err(PdfError::TooManyPages)),
        "{refused:?}"
    );
    let mut wide = ReportAppendix::default();
    wide.push_section("Source", vec!["x".repeat(12 * 1024 + 1)]);
    let refused = render_pdf_with_appendix(
        &view,
        &report,
        &actions,
        &Branding::default(),
        PdfLimits::default(),
        &wide,
    );
    assert!(
        matches!(refused, Err(PdfError::FieldTooLong { .. })),
        "{refused:?}"
    );
    Ok(())
}

#[test]
fn json_extension_refuses_known_root_keys_and_round_trips() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::report::json::{JsonError, decode, encode_with_extension};
    let keys = vec![resource("i-json-0")?];
    let view = complete_report_view(&keys)?;
    for key in [
        "schema_version",
        "coverage_state",
        "is_green",
        "sections",
        "historical_sections",
        "has_rejected_sections",
        "finance_attribution",
        "compute_finance_attribution",
    ] {
        let refused = encode_with_extension(&view, Some((key, serde_json::json!(1))));
        assert!(
            matches!(refused, Err(JsonError::InvalidField("extensions"))),
            "{key}: {refused:?}"
        );
    }
    let value = serde_json::json!({"estate": {"deployed": 1}});
    let text = encode_with_extension(&view, Some(("client_report", value.clone())))?;
    let decoded = decode(&text)?;
    assert_eq!(decoded.extensions().get("client_report"), Some(&value));
    Ok(())
}
