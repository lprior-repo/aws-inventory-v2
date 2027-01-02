use super::*;
use inventory_assessment::evidence::view::ViewBuilder;
use inventory_assessment::ops::calendar::CalendarDate;
use inventory_assessment::ops::rds_exposure::{
    RdsCostReport, RdsExposureStatus, RdsExposureUnknownReason, assess_rds_cost_report,
};
use inventory_assessment::report::json::encode_with_rds_support;

macro_rules! check {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(format!("assertion failed: {}", stringify!($condition)).into());
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(format!(
                "assertion failed: `(left == right)`\n left: `{:?}`\nright: `{:?}`",
                left, right
            )
            .into());
        }
    }};
}

macro_rules! check_ne {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left == right {
            return Err(format!("assertion failed: `(left != right)`\n both: `{:?}`", left).into());
        }
    }};
}

fn json_path<'a>(value: &'a serde_json::Value, path: &[&str]) -> Option<&'a serde_json::Value> {
    path.iter().try_fold(value, |current, key| match current {
        serde_json::Value::Array(items) => {
            key.parse::<usize>().ok().and_then(|index| items.get(index))
        }
        _ => current.get(*key),
    })
}

fn json_array_at<'a>(
    value: &'a serde_json::Value,
    path: &[&str],
    index: usize,
) -> Option<&'a serde_json::Value> {
    json_path(value, path)?.as_array()?.get(index)
}

fn assert_json_string(value: &serde_json::Value, path: &[&str], expected: &str) {
    std::assert_eq!(
        json_path(value, path).and_then(serde_json::Value::as_str),
        Some(expected)
    );
}

fn major_fee_lifecycle_with_minor_upgrade(
    minor_version: &'static str,
) -> Result<[RdsMilestone; 5], Box<dyn std::error::Error>> {
    let [standard, extended] = lifecycle_for_version(
        "5.7",
        "2024-02-29",
        "2029-06-30",
        "calendar:mysql57-standard",
        "calendar:mysql57-extended",
    )?;
    let minor_standard = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: minor_version,
        kind: MilestoneKind::StandardSupportEnd,
        date: "2026-02-28",
        source_id: "calendar:mysql5744-standard",
    })
    .map_err(|error| format!("minor standard support row admission failed: {error:?}"))?;
    let minor_support_end = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: minor_version,
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2027-12-30",
        source_id: "calendar:minor-support-end",
    })
    .map_err(|error| format!("minor extended support row admission failed: {error:?}"))?;
    let minor_upgrade = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: minor_version,
        kind: MilestoneKind::Deprecation,
        date: "2027-12-31",
        source_id: "calendar:minor-upgrade",
    })
    .map_err(|error| format!("minor deprecation row admission failed: {error:?}"))?;
    if minor_upgrade.kind() != MilestoneKind::Deprecation
        || minor_upgrade.source_id() != "calendar:minor-upgrade"
    {
        return Err("minor deprecation row lost its kind or provenance".into());
    }
    Ok([
        standard,
        extended,
        minor_standard,
        minor_support_end,
        minor_upgrade,
    ])
}

fn public_report<'input, 'data: 'input>(
    fixture: &Fixture<'data>,
    deployed: &'input RdsDeployment<'input>,
    enrollment: SupportEnrollment<'input>,
    lifecycle: &'input [RdsMilestone],
    segments: &'input [SupportUsageSegment<'input>],
    usage_window: SupportUsageWindow,
    as_of: CalendarDate,
) -> Result<RdsCostReport<'input>, Box<dyn std::error::Error>> {
    Ok(assess_rds_cost_report(
        deployed,
        ExtendedSupportRequest {
            deployment: deployed,
            lifecycle,
            enrollment,
            tier_windows: fixture.windows,
            usage_window,
            segments,
            index: fixture.index,
        },
        as_of,
        1095,
        inventory_core::inventory::ScopeOutcome::Complete,
    )?)
}

#[test]
fn minor_upgrade_date_does_not_cut_off_major_extended_support_fees()
-> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let version = EngineVersion::parse("mysql", "5.7.44-RDS.20261202")?;
        let deployment = deployment_ref(
            fixture.deployment.resource(),
            fixture.deployment.engine(),
            &version,
        )
        .map_err(|error| format!("invalid fixture deployment: {error:?}"))?;
        let lifecycle = major_fee_lifecycle_with_minor_upgrade("5.7.44-RDS.20261202")?;
        let usage_start = instant("2029-06-30T23:00:00Z")?;
        let end = instant(SUPPORT_EXCLUSIVE_END)?;
        let third_window = fixture.windows.get(1).ok_or("missing third tier")?;
        let segments = [SupportUsageSegment::new(
            &deployment,
            usage_start,
            end,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("1")?,
                tier_window: third_window,
                source_id: "usage:fee-horizon",
            },
        )?];
        let enrollment =
            SupportEnrollment::new(&deployment, EnrollmentState::Enrolled, "support:minor-db")?;
        let result = assess_extended_support(ExtendedSupportRequest {
            deployment: &deployment,
            lifecycle: &lifecycle,
            enrollment,
            tier_windows: fixture.windows,
            usage_window: SupportUsageWindow::new(usage_start, end)?,
            segments: &segments,
            index: fixture.index,
        })?;
        let ExtendedSupportAssessment::Charged(cost) = result else {
            return Err(
                "expected major-version extended-support charge through fee horizon".into(),
            );
        };
        check_eq!(cost.total(), Money::new(2_000_000_000, Currency::USD));
        let charge = cost
            .charges()
            .first()
            .ok_or("missing minor-deployment charge")?;
        check_eq!(
            charge.lifecycle_source_ids,
            ["calendar:mysql57-standard", "calendar:mysql57-extended"]
        );
        check_eq!((charge.sku, charge.end), (THIRD_SKU, end));
        check_eq!(end, instant("2029-07-01T00:00:00Z")?);
        Ok(())
    })
}

#[test]
fn public_cost_report_publishes_charge_then_conditional_then_recovered_charge()
-> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let view = ViewBuilder::new().finish();
        let as_of = CalendarDate::from_calendar_date(2027, time::Month::January, 2)?;
        let lifecycle = major_fee_lifecycle_with_minor_upgrade("5.7.44-RDS.20240208.R2")?;
        let usage_start = instant("2029-06-30T23:00:00Z")?;
        let usage_end = instant(SUPPORT_EXCLUSIVE_END)?;
        let usage_window = SupportUsageWindow::new(usage_start, usage_end)?;
        let third_tier = fixture.windows.get(1).ok_or("missing third tier")?;
        let deployed_version = EngineVersion::parse("mysql", "5.7.44-RDS.20240208.R2")?;
        let deployed = deployment_ref(
            fixture.deployment.resource(),
            fixture.deployment.engine(),
            &deployed_version,
        )
        .map_err(|error| format!("invalid fixture deployment: {error:?}"))?;
        let deployed_enrollment =
            SupportEnrollment::new(&deployed, EnrollmentState::Enrolled, "support:db-prod")?;
        let usage_segments = [SupportUsageSegment::new(
            &deployed,
            usage_start,
            usage_end,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("1")?,
                tier_window: third_tier,
                source_id: "usage:past-minor-support-end",
            },
        )?];
        let accepted = public_report(
            &fixture,
            &deployed,
            deployed_enrollment,
            &lifecycle,
            &usage_segments,
            usage_window,
            as_of,
        )?;
        check_eq!(accepted.lifecycle().status, RdsExposureStatus::Complete);
        let wrong_version = EngineVersion::parse("mysql", "8.0.0")?;
        let wrong_deployment = deployment_ref(
            fixture.deployment.resource(),
            fixture.deployment.engine(),
            &wrong_version,
        )
        .map_err(|error| format!("invalid adverse deployment fixture: {error:?}"))?;
        let wrong_request = ExtendedSupportRequest {
            deployment: &wrong_deployment,
            lifecycle: &lifecycle,
            enrollment: deployed_enrollment,
            tier_windows: fixture.windows,
            usage_window,
            segments: &usage_segments,
            index: fixture.index,
        };
        check!(matches!(
            assess_rds_cost_report(
                &deployed,
                wrong_request,
                as_of,
                1095,
                inventory_core::inventory::ScopeOutcome::Complete
            ),
            Err(inventory_assessment::ops::rds_exposure::RdsCostReportError::DeploymentMismatch),
        ));
        let accepted_json: serde_json::Value =
            serde_json::from_str(&encode_with_rds_support(&view, &accepted)?)?;
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "status"],
            "charged",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "lifecycle_status"],
            "complete",
        );
        check_eq!(
            json_path(&accepted_json, &["rds_extended_support", "exposures"])
                .and_then(serde_json::Value::as_array)
                .map(Vec::len),
            Some(1)
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "exposures", "0", "date"],
            "2027-12-30",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "exposures", "0", "source"],
            "calendar:minor-support-end",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "exposures", "0", "milestone"],
            "extended_support_end",
        );
        check_eq!(
            json_path(&accepted_json, &["rds_extended_support", "milestones"])
                .and_then(serde_json::Value::as_array)
                .map(Vec::len),
            Some(2)
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "milestones", "0", "kind"],
            "extended_support_end",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "milestones", "0", "date"],
            "2027-12-30",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "milestones", "0", "source"],
            "calendar:minor-support-end",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "milestones", "1", "kind"],
            "deprecation",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "milestones", "1", "date"],
            "2027-12-31",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "milestones", "1", "source"],
            "calendar:minor-upgrade",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "charges", "0", "start"],
            "2029-06-30T23:00:00Z",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "total", "amount"],
            "0.2000000000",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "total", "currency"],
            "USD",
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "charges", "0", "end"],
            SUPPORT_EXCLUSIVE_END,
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "charges", "0", "rate_code"],
            THIRD_RATE,
        );
        assert_json_string(
            &accepted_json,
            &["rds_extended_support", "charges", "0", "rate_source_date"],
            "2026-12-17",
        );
        assert_json_string(
            &accepted_json,
            &[
                "rds_extended_support",
                "charges",
                "0",
                "rate_effective_start",
            ],
            "2026-03-01T00:00:00Z",
        );
        check_ne!(
            json_path(
                &accepted_json,
                &["rds_extended_support", "charges", "0", "rate_source_date"]
            )
            .and_then(serde_json::Value::as_str),
            json_path(
                &accepted_json,
                &[
                    "rds_extended_support",
                    "charges",
                    "0",
                    "rate_effective_start"
                ]
            )
            .and_then(serde_json::Value::as_str),
        );
        assert_json_string(
            &accepted_json,
            &[
                "rds_extended_support",
                "charges",
                "0",
                "lifecycle_sources",
                "0",
            ],
            "calendar:mysql57-standard",
        );
        assert_json_string(
            &accepted_json,
            &[
                "rds_extended_support",
                "charges",
                "0",
                "lifecycle_sources",
                "1",
            ],
            "calendar:mysql57-extended",
        );
        check_eq!(
            json_path(
                &accepted_json,
                &["rds_extended_support", "charges", "0", "rate_source_sha256"]
            )
            .and_then(serde_json::Value::as_str)
            .map(str::len),
            Some(64)
        );
        check!(
            json_path(
                &accepted_json,
                &["rds_extended_support", "charges", "0", "sku"]
            )
            .is_some()
        );
        check!(
            json_path(
                &accepted_json,
                &["rds_extended_support", "charges", "0", "usage"]
            )
            .is_some()
        );
        check!(json_path(&accepted_json, &["rds_extended_support", "resource_id"]).is_none());
        let unknown =
            SupportEnrollment::new(&deployed, EnrollmentState::Unknown, "support:unknown")?;
        let adverse = public_report(
            &fixture,
            &deployed,
            unknown,
            &lifecycle,
            &usage_segments,
            usage_window,
            as_of,
        )?;
        let adverse_json: serde_json::Value =
            serde_json::from_str(&encode_with_rds_support(&view, &adverse)?)?;
        assert_json_string(
            &adverse_json,
            &["rds_extended_support", "status"],
            "conditional",
        );
        assert_json_string(
            &adverse_json,
            &["rds_extended_support", "reason"],
            "enrollment_unknown",
        );
        assert_json_string(
            &adverse_json,
            &["rds_extended_support", "enrollment_source"],
            "support:unknown",
        );
        check!(json_path(&adverse_json, &["rds_extended_support", "total"]).is_none());
        check!(json_path(&adverse_json, &["rds_extended_support", "charges"]).is_none());
        let recovered = public_report(
            &fixture,
            &deployed,
            deployed_enrollment,
            &lifecycle,
            &usage_segments,
            usage_window,
            as_of,
        )?;
        let recovered_json: serde_json::Value =
            serde_json::from_str(&encode_with_rds_support(&view, &recovered)?)?;
        assert_json_string(
            &recovered_json,
            &["rds_extended_support", "status"],
            "charged",
        );
        assert_json_string(
            &recovered_json,
            &["rds_extended_support", "total", "amount"],
            "0.2000000000",
        );
        check_eq!(
            json_path(&accepted_json, &["rds_extended_support", "charges"])
                .and_then(serde_json::Value::as_array)
                .map(Vec::len),
            Some(1)
        );
        check_eq!(
            json_path(&recovered_json, &["rds_extended_support", "charges"])
                .and_then(serde_json::Value::as_array)
                .map(Vec::len),
            Some(1)
        );
        check_eq!(
            json_array_at(&recovered_json, &["rds_extended_support", "charges"], 0),
            json_array_at(&accepted_json, &["rds_extended_support", "charges"], 0),
        );
        check_eq!(accepted.lifecycle(), recovered.lifecycle());
        Ok(())
    })
}

#[test]
fn public_cost_report_rejects_major_only_and_ambiguous_exact_lifecycles()
-> Result<(), Box<dyn std::error::Error>> {
    with_fixture(|fixture| {
        let view = ViewBuilder::new().finish();
        let as_of = CalendarDate::from_calendar_date(2027, time::Month::January, 2)?;
        let usage_start = instant("2029-06-30T23:00:00Z")?;
        let usage_end = instant(SUPPORT_EXCLUSIVE_END)?;
        let usage_window = SupportUsageWindow::new(usage_start, usage_end)?;
        let third_tier = fixture.windows.get(1).ok_or("missing third tier")?;
        let deployed = deployment_ref(
            fixture.deployment.resource(),
            fixture.deployment.engine(),
            fixture.deployment.version(),
        )
        .map_err(|error| format!("invalid fixture deployment: {error:?}"))?;
        let enrollment =
            SupportEnrollment::new(&deployed, EnrollmentState::Enrolled, "support:db-prod")?;
        let segments = [SupportUsageSegment::new(
            &deployed,
            usage_start,
            usage_end,
            SupportUsageEvidence {
                vcpu_hours: vcpu_hours("1")?,
                tier_window: third_tier,
                source_id: "usage:major-fee-horizon",
            },
        )?];

        let exact_lifecycle = major_fee_lifecycle_with_minor_upgrade("5.7.44-RDS.20240208.R2")?;
        let exact = public_report(
            &fixture,
            &deployed,
            enrollment,
            &exact_lifecycle,
            &segments,
            usage_window,
            as_of,
        )?;
        check_eq!(exact.lifecycle().status, RdsExposureStatus::Complete);
        check!(matches!(
            exact.extended_support(),
            ExtendedSupportAssessment::Charged(_)
        ));
        let exact_json: serde_json::Value =
            serde_json::from_str(&encode_with_rds_support(&view, &exact)?)?;
        assert_json_string(&exact_json, &["rds_extended_support", "status"], "charged");
        assert_json_string(
            &exact_json,
            &[
                "rds_extended_support",
                "charges",
                "0",
                "lifecycle_sources",
                "0",
            ],
            "calendar:mysql57-standard",
        );
        assert_json_string(
            &exact_json,
            &["rds_extended_support", "exposures", "0", "source"],
            "calendar:minor-support-end",
        );

        let major_only = public_report(
            &fixture,
            &deployed,
            enrollment,
            fixture.lifecycle,
            &segments,
            usage_window,
            as_of,
        )?;
        check_eq!(major_only.lifecycle().status, RdsExposureStatus::Unknown);
        check_eq!(
            major_only
                .lifecycle()
                .unknowns
                .first()
                .map(|unknown| unknown.reason),
            Some(RdsExposureUnknownReason::NoMatchingLifecycle)
        );
        check_eq!(
            major_only.extended_support(),
            &ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::LifecycleUnavailable,
                source_id: "support:db-prod",
            }
        );
        let major_only_json: serde_json::Value =
            serde_json::from_str(&encode_with_rds_support(&view, &major_only)?)?;
        assert_json_string(
            &major_only_json,
            &["rds_extended_support", "status"],
            "conditional",
        );
        assert_json_string(
            &major_only_json,
            &["rds_extended_support", "lifecycle_status"],
            "unknown",
        );
        assert_json_string(
            &major_only_json,
            &["rds_extended_support", "reason"],
            "lifecycle_unavailable",
        );
        assert_json_string(
            &major_only_json,
            &["rds_extended_support", "unknown_lifecycles", "0", "reason"],
            "no_matching_lifecycle",
        );
        check!(json_path(&major_only_json, &["rds_extended_support", "charges"]).is_none());
        check!(json_path(&major_only_json, &["rds_extended_support", "total"]).is_none());

        let mut ambiguous_lifecycle: Vec<RdsMilestone> = exact_lifecycle.to_vec();
        ambiguous_lifecycle.push(parse_rds_milestone(&RdsCalendarRow {
            engine: "mysql",
            version: "5.7.44-RDS.20240208.R2",
            kind: MilestoneKind::ExtendedSupportEnd,
            date: "2027-12-30",
            source_id: "calendar:minor-support-end-duplicate",
        })?);
        let ambiguous = public_report(
            &fixture,
            &deployed,
            enrollment,
            &ambiguous_lifecycle,
            &segments,
            usage_window,
            as_of,
        )?;
        check_eq!(ambiguous.lifecycle().status, RdsExposureStatus::Unknown);
        check_eq!(
            ambiguous
                .lifecycle()
                .unknowns
                .first()
                .map(|unknown| unknown.reason),
            Some(RdsExposureUnknownReason::AmbiguousMilestone)
        );
        check_eq!(
            ambiguous.extended_support(),
            &ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::LifecycleUnavailable,
                source_id: "support:db-prod",
            }
        );
        let ambiguous_json: serde_json::Value =
            serde_json::from_str(&encode_with_rds_support(&view, &ambiguous)?)?;
        assert_json_string(
            &ambiguous_json,
            &["rds_extended_support", "status"],
            "conditional",
        );
        assert_json_string(
            &ambiguous_json,
            &["rds_extended_support", "lifecycle_status"],
            "unknown",
        );
        assert_json_string(
            &ambiguous_json,
            &["rds_extended_support", "reason"],
            "lifecycle_unavailable",
        );
        assert_json_string(
            &ambiguous_json,
            &["rds_extended_support", "unknown_lifecycles", "0", "reason"],
            "ambiguous_milestone",
        );
        check!(json_path(&ambiguous_json, &["rds_extended_support", "charges"]).is_none());
        check!(json_path(&ambiguous_json, &["rds_extended_support", "total"]).is_none());

        let recovered = public_report(
            &fixture,
            &deployed,
            enrollment,
            &exact_lifecycle,
            &segments,
            usage_window,
            as_of,
        )?;
        check_eq!(recovered.lifecycle().status, RdsExposureStatus::Complete);
        check!(matches!(
            recovered.extended_support(),
            ExtendedSupportAssessment::Charged(_)
        ));
        Ok(())
    })
}

proptest! {
    #![proptest_config(proptest::test_runner::Config {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA10_0024),
        ..proptest::test_runner::Config::default()
    })]

    #[test]
    fn public_enrollment_ids_gate_report_without_stale_charges(id in 0_u16..256) {
        let (accepted_json, adverse_json, recovered_json, accepted_id, unknown_id) = with_fixture(|fixture| {
            let view = ViewBuilder::new().finish();
            let as_of = CalendarDate::from_calendar_date(2027, time::Month::January, 2)?;
            let lifecycle = major_fee_lifecycle_with_minor_upgrade("5.7.44-RDS.20240208.R2")?;
            let start = instant("2029-06-30T23:00:00Z")?;
            let end = instant(SUPPORT_EXCLUSIVE_END)?;
            let usage_window = SupportUsageWindow::new(start, end)?;
            let tier = fixture.windows.get(1).ok_or("missing third tier")?;
            let deployed = deployment_ref(
                fixture.deployment.resource(), fixture.deployment.engine(), fixture.deployment.version(),
            ).map_err(|error| format!("invalid fixture deployment: {error:?}"))?;
            let segments = [SupportUsageSegment::new(
                &deployed,
                start,
                end,
                SupportUsageEvidence {
                    vcpu_hours: vcpu_hours("1")?,
                    tier_window: tier,
                    source_id: "usage:property",
                },
            )?];
            let accepted_id = format!("support:property:{id}");
            let accepted_enrollment = SupportEnrollment::new(
                &deployed, EnrollmentState::Enrolled, &accepted_id,
            )?;
            let accepted = public_report(
                &fixture, &deployed, accepted_enrollment, &lifecycle, &segments, usage_window, as_of,
            )?;
            let accepted_json: serde_json::Value = serde_json::from_str(
                &encode_with_rds_support(&view, &accepted)?,
            )?;

            let unknown_id = format!("support:unknown:{id}");
            let unknown_enrollment = SupportEnrollment::new(
                &deployed, EnrollmentState::Unknown, &unknown_id,
            )?;
            let adverse = public_report(
                &fixture, &deployed, unknown_enrollment, &lifecycle, &segments, usage_window, as_of,
            )?;
            let adverse_json: serde_json::Value = serde_json::from_str(
                &encode_with_rds_support(&view, &adverse)?,
            )?;

            let recovered = public_report(
                &fixture, &deployed, accepted_enrollment, &lifecycle, &segments, usage_window, as_of,
            )?;
            let recovered_json: serde_json::Value = serde_json::from_str(
                &encode_with_rds_support(&view, &recovered)?,
            )?;
            Ok((accepted_json, adverse_json, recovered_json, accepted_id, unknown_id))
        }).map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(
            json_path(&accepted_json, &["rds_extended_support", "status"]).and_then(serde_json::Value::as_str),
            Some("charged"),
        );
        let charges = json_path(&accepted_json, &["rds_extended_support", "charges"])
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| proptest::test_runner::TestCaseError::fail("charged policy omitted its charge array"))?;
        prop_assert!(!charges.is_empty());
        for charge in charges {
            prop_assert_eq!(charge.get("enrollment_source").and_then(serde_json::Value::as_str), Some(accepted_id.as_str()));
        }

        prop_assert_eq!(
            json_path(&adverse_json, &["rds_extended_support", "status"]).and_then(serde_json::Value::as_str),
            Some("conditional"),
        );
        prop_assert_eq!(
            json_path(&adverse_json, &["rds_extended_support", "reason"]).and_then(serde_json::Value::as_str),
            Some("enrollment_unknown"),
        );
        prop_assert_eq!(
            json_path(&adverse_json, &["rds_extended_support", "enrollment_source"]).and_then(serde_json::Value::as_str),
            Some(unknown_id.as_str()),
        );
        prop_assert!(json_path(&adverse_json, &["rds_extended_support", "total"]).is_none());
        prop_assert!(json_path(&adverse_json, &["rds_extended_support", "charges"]).is_none());

        prop_assert_eq!(
            json_path(&recovered_json, &["rds_extended_support", "status"]).and_then(serde_json::Value::as_str),
            Some("charged"),
        );
        prop_assert_eq!(
            json_path(&recovered_json, &["rds_extended_support", "charges"]),
            json_path(&accepted_json, &["rds_extended_support", "charges"]),
        );
    }
}
