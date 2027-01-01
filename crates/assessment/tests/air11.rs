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
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder, ViewError,
};
use inventory_assessment::report::csv::lifecycle::{
    LIFECYCLE_CSV_HEADER, LifecycleCoverage, LifecycleCoverageAssertion, LifecycleCsvError,
    LifecycleObservation, LifecycleState, LifecycleStateError, MAX_LIFECYCLE_STATE_BYTES,
    encode_lifecycle_csv as encode_lifecycle_csv_with_safe,
    project_lifecycle as project_lifecycle_with_safe,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{EpochMillis, ResourceKey};
use proptest::prelude::*;

#[path = "../test_support/tests_mqr_support.rs"]
mod tests_mqr_support;
use tests_mqr_support::typed_resource_key as resource;

fn safe_view<'view>(
    view: &AssessmentView<'view>,
) -> Result<ShareSafeReport<'view>, Box<dyn Error>> {
    Ok(share_view(view, &RedactionPolicy::new(&[], &[], &[]))?)
}

fn encode_lifecycle_csv(
    view: &AssessmentView<'_>,
    observations: &[LifecycleObservation<'_, '_, '_>],
) -> Result<String, Box<dyn Error>> {
    let safe = safe_view(view)?;
    Ok(encode_lifecycle_csv_with_safe(view, observations, &safe)?)
}

fn project_lifecycle(
    view: &AssessmentView<'_>,
    observations: &[LifecycleObservation<'_, '_, '_>],
) -> Result<Vec<(String, Option<String>, Option<i64>, LifecycleCoverage)>, Box<dyn Error>> {
    let safe = safe_view(view)?;
    let rows = project_lifecycle_with_safe(view, observations, &safe)?;
    Ok(rows
        .iter()
        .map(|row| {
            (
                row.resource_id().to_owned(),
                row.state().map(LifecycleState::as_str).map(str::to_owned),
                row.observed_at().map(EpochMillis::value),
                row.coverage(),
            )
        })
        .collect())
}

fn complete_view<'a>(resources: &'a [ResourceKey]) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage: Vec<_> = resources
        .iter()
        .map(|resource| {
            ResourceCoverageEvidence::new(resource, Eligibility::Eligible, true, b"lifecycle")
        })
        .collect();
    let links: Vec<_> = resources
        .iter()
        .map(|resource| (resource, b"lifecycle".as_slice()))
        .collect();
    let mut builder = ViewBuilder::new();
    let count = u32::try_from(resources.len())?;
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
        observed_at_ms: 200,
    })?;
    Ok(builder.finish())
}

fn view<'a>(resources: &'a [ResourceKey]) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage: Vec<_> = resources
        .iter()
        .map(|resource| {
            ResourceCoverageEvidence::new(resource, Eligibility::Eligible, true, b"lifecycle")
        })
        .collect();
    let links: Vec<_> = resources
        .iter()
        .map(|resource| (resource, b"lifecycle".as_slice()))
        .collect();
    let mut builder = ViewBuilder::new();
    let eligible = u32::try_from(resources.len())?;
    builder.add_section(SectionInput {
        id: "inventory",
        status: SectionStatus::Partial,
        findings: &[],
        eligible_resources: ResourceDenominator::Known {
            eligible,
            observed: eligible,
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
        observed_at_ms: 200,
    })?;
    Ok(builder.finish())
}

fn observation<'resource, 'source, 'state>(
    resource: &'resource ResourceKey,
    state: &'state str,
    observed_at: Option<i64>,
    coverage: LifecycleCoverageAssertion,
) -> Result<LifecycleObservation<'resource, 'source, 'state>, Box<dyn Error>> {
    let resolved_state = LifecycleState::new(state)?;
    let timestamp = observed_at.map(EpochMillis::new).transpose()?;
    Ok(LifecycleObservation::new(
        resource,
        b"lifecycle",
        200,
        Some(resolved_state),
        timestamp,
        coverage,
    )?)
}

fn decode_record(record: &str) -> Option<Vec<String>> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut closed_quote = false;
    let mut characters = record.chars().peekable();
    while let Some(character) = characters.next() {
        if quoted {
            if character == '"' {
                if characters.peek() == Some(&'"') {
                    characters.next();
                    field.push('"');
                } else {
                    quoted = false;
                    closed_quote = true;
                }
            } else {
                field.push(character);
            }
        } else if closed_quote {
            if character != ',' {
                return None;
            }
            fields.push(std::mem::take(&mut field));
            closed_quote = false;
        } else {
            match character {
                '"' if field.is_empty() => quoted = true,
                ',' => fields.push(std::mem::take(&mut field)),
                '"' | '\r' | '\n' => return None,
                other => field.push(other),
            }
        }
    }
    if quoted {
        return None;
    }
    fields.push(field);
    Some(fields)
}

fn csv_safe(value: &str) -> String {
    let mut safe = String::new();
    let marker = value.chars().find(|character| !character.is_whitespace());
    let unsafe_leading_control = value
        .chars()
        .take_while(|character| character.is_whitespace())
        .any(|character| matches!(character, '\t' | '\r'));
    if unsafe_leading_control
        || marker.is_some_and(|character| matches!(character, '=' | '+' | '-' | '@'))
    {
        safe.push('\'');
    }
    safe.push_str(value);
    safe
}

#[test]
fn state_survives_success_adverse_and_recovery_with_partial_time_evidence()
-> Result<(), Box<dyn Error>> {
    let resource = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let view = complete_view(std::slice::from_ref(&resource))?;
    let success = [observation(
        &resource,
        "running",
        Some(100),
        LifecycleCoverageAssertion::Complete,
    )?];
    let adverse = [observation(
        &resource,
        "stopped",
        None,
        LifecycleCoverageAssertion::Partial,
    )?];
    let recovery = [observation(
        &resource,
        "running",
        Some(120),
        LifecycleCoverageAssertion::Complete,
    )?];

    assert_eq!(
        encode_lifecycle_csv(&view, &success)?,
        concat!(
            "resource_id,state,observed_at,coverage\r\n",
            "i-1,running,100,complete\r\n",
        )
    );
    assert_eq!(
        encode_lifecycle_csv(&view, &adverse)?,
        concat!(
            "resource_id,state,observed_at,coverage\r\n",
            "i-1,stopped,,partial\r\n",
        )
    );
    assert_eq!(
        encode_lifecycle_csv(&view, &recovery)?,
        concat!(
            "resource_id,state,observed_at,coverage\r\n",
            "i-1,running,120,complete\r\n",
        )
    );
    Ok(())
}

#[test]
fn missing_timestamp_preserves_explicit_lifecycle_coverage() -> Result<(), Box<dyn Error>> {
    let resource = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let view = complete_view(std::slice::from_ref(&resource))?;
    let observation = [observation(
        &resource,
        "stopped",
        None,
        LifecycleCoverageAssertion::Complete,
    )?];
    let rows = project_lifecycle(&view, &observation)?;
    let row = rows
        .first()
        .ok_or("known lifecycle observation was omitted")?;
    assert_eq!(row.1.as_deref(), Some("stopped"));
    assert_eq!(row.2, None);
    assert_eq!(row.3, LifecycleCoverage::Complete);
    assert_eq!(
        encode_lifecycle_csv(&view, &observation)?,
        concat!(
            "resource_id,state,observed_at,coverage\r\n",
            "i-1,stopped,,complete\r\n",
        )
    );
    Ok(())
}

#[test]
fn mixed_batch_keeps_unobserved_view_resources_unknown() -> Result<(), Box<dyn Error>> {
    let observed = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let unobserved = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-2")?;
    let resources = [observed.clone(), unobserved.clone()];
    let view = complete_view(&resources)?;
    let observations = [observation(
        &observed,
        "running",
        Some(100),
        LifecycleCoverageAssertion::Complete,
    )?];
    let rows = project_lifecycle(&view, &observations)?;
    assert_eq!(rows.len(), 2);
    let unobserved_row = rows
        .iter()
        .find(|row| row.0 == unobserved.id.as_str())
        .ok_or("unobserved source resource was dropped")?;
    assert!(unobserved_row.1.is_none());
    assert!(unobserved_row.2.is_none());
    assert_eq!(unobserved_row.3, LifecycleCoverage::Unknown);
    assert_eq!(
        encode_lifecycle_csv(&view, &observations)?,
        concat!(
            "resource_id,state,observed_at,coverage\r\n",
            "i-1,running,100,complete\r\n",
            "i-2,,,unknown\r\n",
        )
    );
    Ok(())
}

#[test]
fn explicit_unknown_observation_is_accepted_without_state_or_time() -> Result<(), Box<dyn Error>> {
    let resource = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let view = view(std::slice::from_ref(&resource))?;
    let observation = LifecycleObservation::new(
        &resource,
        b"lifecycle",
        200,
        None,
        None,
        LifecycleCoverageAssertion::Unknown,
    )?;
    let rows = project_lifecycle(&view, &[observation])?;
    let row = rows
        .first()
        .ok_or("explicit unknown observation was omitted")?;
    assert!(row.1.is_none());
    assert!(row.2.is_none());
    assert_eq!(row.3, LifecycleCoverage::Unknown);
    assert_eq!(
        encode_lifecycle_csv(&view, &[observation])?,
        concat!(
            "resource_id,state,observed_at,coverage\r\n",
            "i-1,,,unknown\r\n",
        )
    );
    Ok(())
}

#[test]
fn lifecycle_observation_requires_source_linked_lifecycle_coverage() -> Result<(), Box<dyn Error>> {
    let resource = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let view = complete_view(std::slice::from_ref(&resource))?;
    let state = LifecycleState::new("running")?;
    let asserted_complete = LifecycleObservation::new(
        &resource,
        b"lifecycle",
        200,
        Some(state),
        Some(EpochMillis::new(120)?),
        LifecycleCoverageAssertion::Complete,
    )?;
    let rows = project_lifecycle(&view, &[asserted_complete])?;
    let row = rows.first().ok_or("inventory resource was omitted")?;
    assert_eq!(row.1.as_deref(), Some("running"));
    assert_eq!(row.3, LifecycleCoverage::Complete);
    Ok(())
}

#[test]
fn absent_observation_is_unknown_without_inventing_a_terminal_state() -> Result<(), Box<dyn Error>>
{
    let resource = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let view = complete_view(std::slice::from_ref(&resource))?;
    let last_success = [observation(
        &resource,
        "running",
        Some(100),
        LifecycleCoverageAssertion::Complete,
    )?];
    let success = project_lifecycle(&view, &last_success)?;
    let successful_row = success
        .first()
        .ok_or("last successful lifecycle observation was omitted")?;
    assert_eq!(successful_row.1.as_deref(), Some("running"));
    let projected = project_lifecycle(&view, &[])?;
    let row = projected
        .first()
        .ok_or("inventory source coverage was not retained")?;
    assert_eq!(row.0, resource.id.as_str());
    assert!(row.1.is_none());
    assert!(row.2.is_none());
    assert_eq!(row.3, LifecycleCoverage::Unknown);
    assert_eq!(
        encode_lifecycle_csv(&view, &[])?,
        concat!(
            "resource_id,state,observed_at,coverage\r\n",
            "i-1,,,unknown\r\n",
        )
    );
    Ok(())
}

#[test]
fn evidence_source_and_future_timestamps_fail_closed() -> Result<(), Box<dyn Error>> {
    let in_view = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let view = complete_view(std::slice::from_ref(&in_view))?;
    let wrong_source = LifecycleObservation::new(
        &in_view,
        b"other-source",
        200,
        Some(LifecycleState::new("running")?),
        Some(EpochMillis::new(100)?),
        LifecycleCoverageAssertion::Complete,
    )?;
    let safe = safe_view(&view)?;
    assert!(matches!(
        project_lifecycle_with_safe(&view, &[wrong_source], &safe),
        Err(LifecycleCsvError::UnlinkedLifecycleEvidence),
    ));
    let future = LifecycleObservation::new(
        &in_view,
        b"lifecycle",
        200,
        Some(LifecycleState::new("running")?),
        Some(EpochMillis::new(201)?),
        LifecycleCoverageAssertion::Complete,
    )?;
    assert!(matches!(
        project_lifecycle_with_safe(&view, &[future], &safe),
        Err(LifecycleCsvError::FutureObservation),
    ));
    let future_source_as_of = LifecycleObservation::new(
        &in_view,
        b"lifecycle",
        201,
        Some(LifecycleState::new("running")?),
        Some(EpochMillis::new(201)?),
        LifecycleCoverageAssertion::Complete,
    )?;
    assert!(matches!(
        project_lifecycle_with_safe(&view, &[future_source_as_of], &safe),
        Err(LifecycleCsvError::FutureObservation),
    ));
    Ok(())
}

#[test]
fn matching_requires_the_entire_resource_key() -> Result<(), Box<dyn Error>> {
    let in_view = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "shared")?;
    let other_account = resource("210987654321", "us-east-1", "AWS::EC2::Instance", "shared")?;
    let view = complete_view(std::slice::from_ref(&in_view))?;
    let observation = [observation(
        &other_account,
        "running",
        Some(42),
        LifecycleCoverageAssertion::Complete,
    )?];
    let safe = safe_view(&view)?;
    assert!(matches!(
        project_lifecycle_with_safe(&view, &observation, &safe),
        Err(LifecycleCsvError::UnmatchedObservation),
    ));
    Ok(())
}

#[test]
fn exact_duplicate_observations_are_rejected_deterministically() -> Result<(), Box<dyn Error>> {
    let resource = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let view = complete_view(std::slice::from_ref(&resource))?;
    let first = observation(
        &resource,
        "running",
        Some(1),
        LifecycleCoverageAssertion::Complete,
    )?;
    let second = observation(
        &resource,
        "stopped",
        Some(2),
        LifecycleCoverageAssertion::Partial,
    )?;
    let safe = safe_view(&view)?;
    assert!(matches!(
        project_lifecycle_with_safe(&view, &[first, second], &safe),
        Err(LifecycleCsvError::DuplicateObservation),
    ));
    Ok(())
}

#[test]
fn state_validation_enforces_empty_control_and_byte_boundaries() -> Result<(), Box<dyn Error>> {
    assert_eq!(LifecycleState::new(""), Err(LifecycleStateError::Empty));
    assert_eq!(
        LifecycleState::new("\nactive"),
        Err(LifecycleStateError::ControlCharacter),
    );
    let boundary = "x".repeat(MAX_LIFECYCLE_STATE_BYTES);
    assert_eq!(LifecycleState::new(&boundary)?.as_str(), boundary);
    let oversized = "x".repeat(MAX_LIFECYCLE_STATE_BYTES + 1);
    assert!(matches!(
        LifecycleState::new(&oversized),
        Err(LifecycleStateError::TooLong { .. })
    ));
    Ok(())
}

#[test]
fn formula_like_state_after_whitespace_is_protected() -> Result<(), Box<dyn Error>> {
    let resource = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let view = view(std::slice::from_ref(&resource))?;
    let observation = [observation(
        &resource,
        "  =SUM(1)",
        None,
        LifecycleCoverageAssertion::Partial,
    )?];
    assert_eq!(
        encode_lifecycle_csv(&view, &observation)?,
        concat!(
            "resource_id,state,observed_at,coverage\r\n",
            "i-1,'  =SUM(1),,partial\r\n",
        )
    );
    Ok(())
}

#[test]
fn distinct_resources_with_the_same_csv_id_are_rejected() -> Result<(), Box<dyn Error>> {
    let first = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "shared")?;
    let second = resource("210987654321", "eu-west-1", "AWS::S3::Bucket", "shared")?;
    let resources = [first, second];
    let view = view(&resources)?;
    let safe = safe_view(&view)?;
    assert!(matches!(
        project_lifecycle_with_safe(&view, &[], &safe),
        Err(LifecycleCsvError::AmbiguousResourceIds),
    ));
    Ok(())
}

#[test]
fn observation_state_and_coverage_must_agree() -> Result<(), Box<dyn Error>> {
    let resource = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let state = LifecycleState::new("running")?;
    assert!(
        LifecycleObservation::new(
            &resource,
            b"lifecycle",
            200,
            Some(state),
            None,
            LifecycleCoverageAssertion::Unknown,
        )
        .is_err()
    );
    assert!(
        LifecycleObservation::new(
            &resource,
            b"lifecycle",
            200,
            None,
            None,
            LifecycleCoverageAssertion::Complete,
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn empty_inventory_rejects_unsubstantiated_complete_status() -> Result<(), Box<dyn Error>> {
    let complete = complete_view(&[]);
    assert!(matches!(
        complete
            .as_ref()
            .err()
            .and_then(|error| error.downcast_ref::<ViewError>()),
        Some(ViewError::InvalidStatus),
    ));
    let partial = view(&[])?;
    assert_eq!(encode_lifecycle_csv(&partial, &[])?, LIFECYCLE_CSV_HEADER,);
    Ok(())
}

#[test]
fn csv_uses_the_fixed_header_and_escapes_free_form_state() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        LIFECYCLE_CSV_HEADER,
        "resource_id,state,observed_at,coverage\r\n"
    );
    let resource = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let view = view(std::slice::from_ref(&resource))?;
    let observation = [observation(
        &resource,
        "ready, \"quoted\"",
        Some(7),
        LifecycleCoverageAssertion::Partial,
    )?];
    assert_eq!(
        encode_lifecycle_csv(&view, &observation)?,
        concat!(
            "resource_id,state,observed_at,coverage\r\n",
            "i-1,\"ready, \"\"quoted\"\"\",7,partial\r\n",
        )
    );
    Ok(())
}

#[test]
fn over_limit_observation_batches_are_rejected_before_joining() -> Result<(), Box<dyn Error>> {
    let resource = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?;
    let view = view(std::slice::from_ref(&resource))?;
    let observation = observation(
        &resource,
        "running",
        None,
        LifecycleCoverageAssertion::Complete,
    )?;
    let observations = vec![observation; 4097];
    let safe = safe_view(&view)?;
    assert!(matches!(
        project_lifecycle_with_safe(&view, &observations, &safe),
        Err(LifecycleCsvError::TooManyObservations {
            actual: 4097,
            max: 4096
        }),
    ));
    Ok(())
}

proptest! {
    #[test]
    fn arbitrary_free_form_unicode_states_round_trip_through_the_real_csv_encoder(
        characters in prop::collection::vec(any::<char>(), 1..40)
            .prop_map(String::from_iter)
            .prop_filter("state must fit the public bound and contain no controls", |value| {
                value.len() <= MAX_LIFECYCLE_STATE_BYTES
                    && !value.chars().any(char::is_control)
            })
    ) {
        let key = resource("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let resources = [key.clone()];
        let view = complete_view(&resources).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let state = LifecycleState::new(&characters)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let observation = LifecycleObservation::new(
            &key,
            b"lifecycle",
            200,
            Some(state),
            Some(EpochMillis::new(19).map_err(|error| TestCaseError::fail(error.to_string()))?),
            LifecycleCoverageAssertion::Complete,
        ).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let csv = encode_lifecycle_csv(&view, &[observation])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let row = csv.split("\r\n").nth(1)
            .ok_or_else(|| TestCaseError::fail("encoded CSV row missing"))?;
        let fields = decode_record(row)
            .ok_or_else(|| TestCaseError::fail("encoded CSV row is not valid RFC4180"))?;
        let expected_state = csv_safe(&characters);
        prop_assert_eq!(fields.as_slice(), ["i-1", expected_state.as_str(), "19", "complete"]);
    }
}
