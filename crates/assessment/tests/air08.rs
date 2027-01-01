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

use inventory_assessment::evidence::fact::Eligibility;
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    ScopeOutcomeEvidence, SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use inventory_assessment::report::csv::field::{
    MAX_CSV_FIELD_BYTES, append_field, encoded_field_len,
};
use inventory_assessment::report::csv::inventory::{
    INVENTORY_CSV_HEADER, InventoryCsvError, MAX_INVENTORY_CSV_OUTPUT_BYTES,
    MAX_INVENTORY_CSV_RESOURCES, encode_inventory_csv, encode_inventory_csv_with_limit,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};

fn resource(region: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn complete_scope() -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        None,
    )?)
}

fn share<'view, 'data>(
    view: &'view AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    Ok(share_view(view, &RedactionPolicy::new(&[], &[], &[]))?)
}

fn build_view<'a>(
    status: SectionStatus,
    coverage: &'a [ResourceCoverageEvidence<'a>],
    links: &'a [(&'a ResourceKey, &'a [u8])],
    scope: Option<&'a ScopeKey>,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let has_unknown = coverage
        .iter()
        .any(|resource| resource.eligibility() == Eligibility::Unknown);
    let eligible = u32::try_from(
        coverage
            .iter()
            .filter(|resource| resource.eligibility() == Eligibility::Eligible)
            .count(),
    )?;
    let observed_eligible = u32::try_from(
        coverage
            .iter()
            .filter(|resource| {
                resource.eligibility() == Eligibility::Eligible && resource.observed()
            })
            .count(),
    )?;
    let defaults = u32::try_from(
        coverage
            .iter()
            .filter(|resource| resource.eligibility() == Eligibility::DefaultResource)
            .count(),
    )?;
    let observed_defaults = u32::try_from(
        coverage
            .iter()
            .filter(|resource| {
                resource.eligibility() == Eligibility::DefaultResource && resource.observed()
            })
            .count(),
    )?;
    let (eligible_resources, default_resources) = if has_unknown {
        (ResourceDenominator::Unknown, ResourceDenominator::Unknown)
    } else {
        (
            ResourceDenominator::Known {
                eligible,
                observed: observed_eligible,
            },
            ResourceDenominator::Known {
                eligible: defaults,
                observed: observed_defaults,
            },
        )
    };
    let scope_outcomes = scope.map_or_else(Vec::new, |inner_scope| {
        vec![ScopeOutcomeEvidence::new(
            inner_scope,
            ScopeOutcome::Complete,
            b"scope-evidence",
        )]
    });
    let expected_scopes = if status == SectionStatus::Complete {
        ScopeDenominator::Known {
            expected: u32::try_from(scope_outcomes.len())?,
        }
    } else {
        ScopeDenominator::Unknown
    };
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "inventory",
        status,
        findings: &[],
        eligible_resources,
        default_resources,
        resource_coverage: coverage,
        expected_scopes,
        scope_outcomes: &scope_outcomes,
        source_links: links,
        scope_explanations: &[],
        observed_at_ms: 0,
    })?;
    Ok(builder.finish())
}

#[test]
fn complete_inventory_emits_fixed_header_identity_and_only_bound_metrics()
-> Result<(), Box<dyn Error>> {
    let first = resource("us-east-1", "i-2")?;
    let second = resource("us-east-1", "disk,\"blue\"雪")?;
    let source = b"resource-evidence";
    let coverage = [
        ResourceCoverageEvidence::new(&first, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&second, Eligibility::DefaultResource, true, source),
    ];
    let links = [(&first, source.as_slice()), (&second, source.as_slice())];
    let scope = complete_scope()?;
    let view = build_view(SectionStatus::Complete, &coverage, &links, Some(&scope))?;
    let report = share(&view)?;

    let expected = concat!(
        "account,resource_type,resource_id,region,cost_micros,risk_score,coverage\r\n",
        "123456789012,AWS::EC2::Instance,\"disk,\"\"blue\"\"雪\",us-east-1,,,complete\r\n",
        "123456789012,AWS::EC2::Instance,i-2,us-east-1,,,complete\r\n",
    );
    let encoded = encode_inventory_csv(&report)?;
    assert_eq!(encoded, expected);
    assert_eq!(
        encode_inventory_csv_with_limit(&report, encoded.len())?,
        encoded
    );
    let one_byte_over_budget = encoded
        .len()
        .checked_sub(1)
        .ok_or_else(|| std::io::Error::other("encoded CSV unexpectedly empty"))?;
    assert!(matches!(
        encode_inventory_csv_with_limit(&report, one_byte_over_budget),
        Err(InventoryCsvError::OutputTooLarge)
    ));
    Ok(())
}

#[test]
fn empty_complete_is_header_only_and_incomplete_empty_coverage_is_explicit()
-> Result<(), Box<dyn Error>> {
    let scope = complete_scope()?;
    let empty = build_view(SectionStatus::Complete, &[], &[], Some(&scope))?;
    let resolved_empty = share(&empty)?;
    assert_eq!(encode_inventory_csv(&resolved_empty)?, INVENTORY_CSV_HEADER);

    let partial_key = resource("us-east-1", "i-partial")?;
    let partial_source = b"partial-resource-evidence";
    let partial_coverage = [ResourceCoverageEvidence::new(
        &partial_key,
        Eligibility::Eligible,
        false,
        partial_source,
    )];
    let partial_links = [(&partial_key, partial_source.as_slice())];
    let partial_view = build_view(
        SectionStatus::Partial,
        &partial_coverage,
        &partial_links,
        None,
    )?;
    let partial = share(&partial_view)?;
    assert_eq!(
        encode_inventory_csv(&partial)?,
        concat!(
            "account,resource_type,resource_id,region,cost_micros,risk_score,coverage\r\n",
            "123456789012,AWS::EC2::Instance,i-partial,us-east-1,,,unknown\r\n",
            ",,,,,,partial\r\n",
        )
    );
    let partial_empty_view = build_view(SectionStatus::Partial, &[], &[], None)?;
    let partial_empty = share(&partial_empty_view)?;
    assert_eq!(
        encode_inventory_csv(&partial_empty)?,
        format!("{INVENTORY_CSV_HEADER},,,,,,partial\r\n")
    );
    let unavailable_key = resource("us-east-1", "i-unavailable")?;
    let unavailable_source = b"unavailable-resource-evidence";
    let unavailable_coverage = [ResourceCoverageEvidence::new(
        &unavailable_key,
        Eligibility::Eligible,
        false,
        unavailable_source,
    )];
    let unavailable_links = [(&unavailable_key, unavailable_source.as_slice())];
    let unavailable_view = build_view(
        SectionStatus::Unavailable,
        &unavailable_coverage,
        &unavailable_links,
        None,
    )?;
    assert_eq!(
        encode_inventory_csv(&share(&unavailable_view)?)?,
        concat!(
            "account,resource_type,resource_id,region,cost_micros,risk_score,coverage\r\n",
            "123456789012,AWS::EC2::Instance,i-unavailable,us-east-1,,,unknown\r\n",
            ",,,,,,unavailable\r\n",
        )
    );
    let resolved_unavailable_view = build_view(SectionStatus::Unavailable, &[], &[], None)?;
    let unavailable = share(&resolved_unavailable_view)?;
    assert_eq!(
        encode_inventory_csv(&unavailable)?,
        format!("{INVENTORY_CSV_HEADER},,,,,,unavailable\r\n")
    );
    let unknown_view = build_view(SectionStatus::Unknown, &[], &[], None)?;
    let unknown = share(&unknown_view)?;
    assert_eq!(
        encode_inventory_csv(&unknown)?,
        format!("{INVENTORY_CSV_HEADER},,,,,,unknown\r\n")
    );
    Ok(())
}

#[test]
fn partial_status_remains_visible_after_all_listed_resources_are_observed()
-> Result<(), Box<dyn Error>> {
    let key = resource("us-east-1", "i-observed-partial")?;
    let source = b"complete-resource-evidence";
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source.as_slice())];
    let view = build_view(SectionStatus::Partial, &coverage, &links, None)?;
    let report = share(&view)?;
    let expected = concat!(
        "account,resource_type,resource_id,region,cost_micros,risk_score,coverage\r\n",
        "123456789012,AWS::EC2::Instance,i-observed-partial,us-east-1,,,complete\r\n",
        ",,,,,,partial\r\n",
    );
    let encoded = encode_inventory_csv(&report)?;
    assert_eq!(encoded, expected);
    assert_eq!(
        encode_inventory_csv_with_limit(&report, encoded.len())?,
        encoded
    );
    let below_limit = encoded
        .len()
        .checked_sub(1)
        .ok_or_else(|| std::io::Error::other("encoded CSV unexpectedly empty"))?;
    assert!(matches!(
        encode_inventory_csv_with_limit(&report, below_limit),
        Err(InventoryCsvError::OutputTooLarge)
    ));
    Ok(())
}

#[test]
fn resource_coverage_uses_row_evidence_and_preserves_unknown() -> Result<(), Box<dyn Error>> {
    let observed_key = resource("us-east-1", "i-observed")?;
    let unobserved_key = resource("us-east-1", "i-unobserved")?;
    let unknown_key = resource("us-east-1", "i-unknown")?;
    let source = b"resource-evidence";
    let coverage = [
        ResourceCoverageEvidence::new(&observed_key, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&unobserved_key, Eligibility::Eligible, false, source),
        ResourceCoverageEvidence::new(&unknown_key, Eligibility::Unknown, false, source),
    ];
    let links = [
        (&observed_key, source.as_slice()),
        (&unobserved_key, source.as_slice()),
        (&unknown_key, source.as_slice()),
    ];
    let scope = complete_scope()?;
    let view = build_view(SectionStatus::Partial, &coverage, &links, Some(&scope))?;
    let successful_csv = concat!(
        "account,resource_type,resource_id,region,cost_micros,risk_score,coverage\r\n",
        "123456789012,AWS::EC2::Instance,i-observed,us-east-1,,,complete\r\n",
        "123456789012,AWS::EC2::Instance,i-unknown,us-east-1,,,unknown\r\n",
        "123456789012,AWS::EC2::Instance,i-unobserved,us-east-1,,,unknown\r\n",
        ",,,,,,partial\r\n",
    );
    assert_eq!(encode_inventory_csv(&share(&view)?)?, successful_csv);
    let failed_view = build_view(SectionStatus::Unavailable, &[], &[], None)?;
    let failed = share(&failed_view)?;
    assert_eq!(
        encode_inventory_csv(&failed)?,
        format!("{INVENTORY_CSV_HEADER},,,,,,unavailable\r\n")
    );
    assert_eq!(encode_inventory_csv(&share(&view)?)?, successful_csv);
    Ok(())
}

#[test]
fn partial_section_retains_status_after_fully_observed_rows() -> Result<(), Box<dyn Error>> {
    let key = resource("us-east-1", "i-scope-incomplete")?;
    let source = b"resource-evidence";
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source.as_slice())];
    let view = build_view(SectionStatus::Partial, &coverage, &links, None)?;
    assert_eq!(
        encode_inventory_csv(&share(&view)?)?,
        concat!(
            "account,resource_type,resource_id,region,cost_micros,risk_score,coverage\r\n",
            "123456789012,AWS::EC2::Instance,i-scope-incomplete,us-east-1,,,complete\r\n",
            ",,,,,,partial\r\n",
        )
    );
    Ok(())
}

#[test]
fn formula_like_identifier_is_spreadsheet_safe() -> Result<(), Box<dyn Error>> {
    for (identifier, expected_field) in [
        ("=1+1", "'=1+1"),
        ("+1", "'+1"),
        ("-1", "'-1"),
        ("@SUM(1)", "'@SUM(1)"),
        (" =1+1", "' =1+1"),
        ("\u{00a0}=1+1", "'\u{00a0}=1+1"),
        ("\u{2003}=1+1", "'\u{2003}=1+1"),
    ] {
        let key = resource("us-east-1", identifier)?;
        let source = b"resource-evidence";
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            source,
        )];
        let links = [(&key, source.as_slice())];
        let scope = complete_scope()?;
        let view = build_view(SectionStatus::Complete, &coverage, &links, Some(&scope))?;
        assert_eq!(
            encode_inventory_csv(&share(&view)?)?,
            format!(
                "{INVENTORY_CSV_HEADER}123456789012,AWS::EC2::Instance,{expected_field},us-east-1,,,complete\r\n"
            )
        );
    }
    Ok(())
}

#[test]
fn maximum_resource_count_reaches_csv_consumer_and_one_over_is_rejected_by_view_builder()
-> Result<(), Box<dyn Error>> {
    let keys = (0..MAX_INVENTORY_CSV_RESOURCES)
        .map(|index| resource("us-east-1", &format!("resource-{index}")))
        .collect::<Result<Vec<_>, _>>()?;
    let source = b"resource-evidence";
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, source))
        .collect::<Vec<_>>();
    let links = keys
        .iter()
        .map(|key| (key, source.as_slice()))
        .collect::<Vec<_>>();
    let view = build_view(SectionStatus::Partial, &coverage, &links, None)?;
    let csv = encode_inventory_csv(&share(&view)?)?;
    assert!(csv.len() <= MAX_INVENTORY_CSV_OUTPUT_BYTES);
    assert_eq!(
        csv.lines()
            .filter(|line| line.starts_with("123456789012,"))
            .count(),
        MAX_INVENTORY_CSV_RESOURCES
    );
    let extra_key = resource("us-east-1", "resource-over-limit")?;
    let over_coverage = coverage
        .iter()
        .copied()
        .chain(std::iter::once(ResourceCoverageEvidence::new(
            &extra_key,
            Eligibility::Eligible,
            true,
            source,
        )))
        .collect::<Vec<_>>();
    let over_limit = build_view(SectionStatus::Partial, &over_coverage, &links, None)
        .err()
        .and_then(|error| error.downcast::<ViewError>().ok())
        .map(|error| *error);
    assert_eq!(over_limit, Some(ViewError::TooManyResourceCoverage));
    let over_report = share(&view)?;
    assert!(matches!(
        encode_inventory_csv_with_limit(&over_report, usize::MAX),
        Ok(encoded) if encoded == csv
    ));
    let below_actual_output = csv
        .len()
        .checked_sub(1)
        .ok_or_else(|| std::io::Error::other("encoded CSV unexpectedly empty"))?;
    assert!(matches!(
        encode_inventory_csv_with_limit(&over_report, below_actual_output),
        Err(InventoryCsvError::OutputTooLarge)
    ));
    Ok(())
}

#[test]
fn mismatched_full_resource_identity_fails_then_a_fresh_success_recovers()
-> Result<(), Box<dyn Error>> {
    let key = resource("us-east-1", "i-1")?;
    let mismatched_link_key = resource("us-west-2", "i-1")?;
    let source = b"resource-evidence";
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mismatched_links = [(&mismatched_link_key, source.as_slice())];
    let mismatch = build_view(SectionStatus::Complete, &coverage, &mismatched_links, None)
        .err()
        .and_then(|error| error.downcast::<ViewError>().ok())
        .map(|error| *error);
    assert_eq!(mismatch, Some(ViewError::ResourceCoverageWithoutLink));

    let links = [(&key, source.as_slice())];
    let scope = complete_scope()?;
    let view = build_view(SectionStatus::Complete, &coverage, &links, Some(&scope))?;
    let successful = share(&view)?;
    let successful_csv = encode_inventory_csv(&successful)?;
    assert!(successful_csv.starts_with(INVENTORY_CSV_HEADER));

    let adverse_view = build_view(SectionStatus::Unavailable, &[], &[], None)?;
    let adverse = share(&adverse_view)?;
    assert_eq!(
        encode_inventory_csv(&adverse)?,
        format!("{INVENTORY_CSV_HEADER},,,,,,unavailable\r\n")
    );
    let recovered = share(&view)?;
    assert_eq!(encode_inventory_csv(&recovered)?, successful_csv);
    Ok(())
}

#[test]
fn public_field_expansion_length_matches_escaped_bytes() {
    let value = "\"".repeat(MAX_CSV_FIELD_BYTES);
    let mut output = String::new();
    assert_eq!(append_field(&mut output, &value), Ok(()));
    assert_eq!(encoded_field_len(&value), Ok(output.len()));
    assert_eq!(
        MAX_CSV_FIELD_BYTES
            .checked_mul(2)
            .and_then(|length| length.checked_add(2)),
        Some(output.len())
    );
    assert!(output.starts_with("\"\"\""));
    assert!(output.ends_with("\"\"\""));
}
