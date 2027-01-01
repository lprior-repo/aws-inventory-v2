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
use inventory_assessment::report::csv::field::{append_field, encoded_field_len};
use inventory_assessment::report::csv::ownership::{
    MAX_OWNERSHIP_ASSIGNMENTS, MAX_OWNERSHIP_CSV_BYTES, MAX_OWNERSHIP_OWNER_BYTES,
    OWNERSHIP_CSV_HEADER, OwnershipAssignment, OwnershipCsvError, OwnershipDeliveryError,
    PrivateExportAuthorization, PrivateExportSelection, encode_private_ownership_csv,
    encode_share_safe_ownership_csv, prepare_private_ownership_export,
    prepare_share_safe_ownership_export,
};
use inventory_assessment::report::delivery::bounds::{BoundsError, OutputLimits};
use inventory_assessment::report::redaction::{
    RedactionError, RedactionPolicy, ShareSafeReport, share_view_with_ownership,
};
use inventory_core::inventory::{AccountId, ResourceId, ResourceKey};
use proptest::prelude::*;

#[path = "../test_support/tests_mqr_support.rs"]
mod tests_mqr_support;
use tests_mqr_support::typed_resource_key;

fn resource_key(account: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    typed_resource_key(account, "us-east-1", "AWS::EC2::Instance", id)
}

fn view_with_resources<'a>(
    entries: &[(&'a ResourceKey, Eligibility, bool, &'a [u8])],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, ViewError> {
    let mut builder = ViewBuilder::new();
    add_section(&mut builder, "inventory", entries, status)?;
    Ok(builder.finish())
}

fn add_section<'a>(
    builder: &mut ViewBuilder<'a>,
    id: &'a str,
    entries: &[(&'a ResourceKey, Eligibility, bool, &'a [u8])],
    status: SectionStatus,
) -> Result<(), ViewError> {
    let coverage = entries
        .iter()
        .map(|(resource, eligibility, observed, source)| {
            ResourceCoverageEvidence::new(resource, *eligibility, *observed, source)
        })
        .collect::<Vec<_>>();
    let source_links = entries
        .iter()
        .map(|(resource, _, _, source)| (*resource, *source))
        .collect::<Vec<_>>();
    let unknown = entries
        .iter()
        .any(|(_, eligibility, _, _)| *eligibility == Eligibility::Unknown);
    let eligible_total = entries
        .iter()
        .filter(|(_, eligibility, _, _)| *eligibility == Eligibility::Eligible)
        .count();
    let eligible_observed = entries
        .iter()
        .filter(|(_, eligibility, observed, _)| *eligibility == Eligibility::Eligible && *observed)
        .count();
    let default_total = entries
        .iter()
        .filter(|(_, eligibility, _, _)| *eligibility == Eligibility::DefaultResource)
        .count();
    let default_observed = entries
        .iter()
        .filter(|(_, eligibility, observed, _)| {
            *eligibility == Eligibility::DefaultResource && *observed
        })
        .count();
    let denominators = if unknown {
        (ResourceDenominator::Unknown, ResourceDenominator::Unknown)
    } else {
        (
            ResourceDenominator::Known {
                eligible: u32::try_from(eligible_total)
                    .map_err(|_| ViewError::InvalidDenominator)?,
                observed: u32::try_from(eligible_observed)
                    .map_err(|_| ViewError::InvalidDenominator)?,
            },
            ResourceDenominator::Known {
                eligible: u32::try_from(default_total)
                    .map_err(|_| ViewError::InvalidDenominator)?,
                observed: u32::try_from(default_observed)
                    .map_err(|_| ViewError::InvalidDenominator)?,
            },
        )
    };
    builder.add_section(SectionInput {
        id,
        status,
        findings: &[],
        eligible_resources: denominators.0,
        default_resources: denominators.1,
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1,
    })
}

#[test]
fn view_fixture_accepts_success_then_adverse_input_and_recovers() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let successful = view_with_resources(&entries, SectionStatus::Complete)?;
    assert_eq!(
        successful
            .section("inventory")
            .map(|section| section.status()),
        Some(SectionStatus::Complete)
    );

    let missing_observation = [(&key, Eligibility::Eligible, false, b"source".as_slice())];
    let mut invalid_builder = ViewBuilder::new();
    assert_eq!(
        add_section(
            &mut invalid_builder,
            "inventory",
            &missing_observation,
            SectionStatus::Complete
        ),
        Err(ViewError::InvalidStatus),
    );
    let adverse = view_with_resources(&missing_observation, SectionStatus::Partial)?;
    assert_eq!(
        adverse.section("inventory").map(|section| section.status()),
        Some(SectionStatus::Partial)
    );

    let recovered = view_with_resources(&entries, SectionStatus::Complete)?;
    assert_eq!(
        recovered
            .section("inventory")
            .map(|section| section.status()),
        Some(SectionStatus::Complete)
    );
    Ok(())
}

#[test]
fn private_export_requires_inventory_section() -> Result<(), Box<dyn Error>> {
    let view = ViewBuilder::new().finish();
    let authorization =
        PrivateExportAuthorization::new(PrivateExportSelection::deliberately_selected());
    assert_eq!(
        encode_private_ownership_csv(&view, &[], authorization),
        Err(OwnershipCsvError::MissingInventorySection),
    );
    Ok(())
}

fn encode_private(
    view: &AssessmentView<'_>,
    assignments: &[OwnershipAssignment<'_>],
) -> Result<String, OwnershipCsvError> {
    encode_private_ownership_csv(
        view,
        assignments,
        PrivateExportAuthorization::new(PrivateExportSelection::deliberately_selected()),
    )
}

fn decode_row(record: &str) -> Option<Vec<String>> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut characters = record.chars().peekable();
    let mut quoted = false;
    while let Some(character) = characters.next() {
        match (quoted, character) {
            (true, '"') if characters.peek() == Some(&'"') => {
                characters.next();
                field.push('"');
            }
            (true, '"') => quoted = false,
            (false, '"') if field.is_empty() => quoted = true,
            (false, ',') => {
                fields.push(std::mem::take(&mut field));
            }
            (false, '\r') => {
                if characters.next() != Some('\n') {
                    return None;
                }
                fields.push(field);
                return characters.next().is_none().then_some(fields);
            }
            (false, matched_character) => field.push(matched_character),
            (true, matched_character) => field.push(matched_character),
        }
    }
    if quoted {
        return None;
    }
    fields.push(field);
    Some(fields)
}

fn expected_formula_protected(value: &str) -> String {
    let mut output = String::new();
    let leading_tab_or_carriage_return = value
        .chars()
        .take_while(|character| character.is_whitespace())
        .any(|character| matches!(character, '\t' | '\r'));
    let first_non_whitespace = value.chars().find(|character| !character.is_whitespace());
    if leading_tab_or_carriage_return
        || first_non_whitespace.is_some_and(|character| matches!(character, '=' | '+' | '-' | '@'))
    {
        output.push('\'');
    }
    output.push_str(value);
    output
}

#[test]
fn resolved_owner_survives_adverse_input_and_recovers() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let complete = view_with_resources(&entries, SectionStatus::Complete)?;
    let owner = OwnershipAssignment::resolved(&key, "team-a")?;
    let output = encode_private(&complete, &[owner])?;
    assert!(output.contains("i-1,team-a,resolved,complete\r\n"));

    let adverse = view_with_resources(&entries, SectionStatus::Unavailable)?;
    let adverse_output = encode_private(&adverse, &[owner])?;
    assert!(adverse_output.contains("i-1,,unverified,unavailable\r\n"));

    let recovered = encode_private(&complete, &[owner])?;
    assert_eq!(recovered, output);
    let authorization =
        PrivateExportAuthorization::new(PrivateExportSelection::deliberately_selected());
    let limit = u128::try_from(MAX_OWNERSHIP_CSV_BYTES)?;
    let complete_delivery = prepare_private_ownership_export(
        &complete,
        &[owner],
        authorization,
        OutputLimits::new(limit, 1),
    )?;
    assert_eq!(complete_delivery.file(0), Some(output.as_bytes()));
    let adverse_delivery = prepare_private_ownership_export(
        &adverse,
        &[owner],
        authorization,
        OutputLimits::new(limit, 1),
    )?;
    assert!(
        std::str::from_utf8(adverse_delivery.file(0).ok_or("missing adverse output")?)?
            .contains("i-1,,unverified,unavailable\r\n")
    );
    let recovered_delivery = prepare_private_ownership_export(
        &complete,
        &[owner],
        authorization,
        OutputLimits::new(limit, 1),
    )?;
    assert_eq!(recovered_delivery.file(0), Some(output.as_bytes()));
    assert!(recovered_delivery.plan().expected_bytes() > 0);
    assert_eq!(recovered_delivery.plan().file_count(), 1);

    let unresolved = OwnershipAssignment::unresolved(&key);
    let unresolved_output = encode_private(&complete, &[unresolved])?;
    assert!(unresolved_output.contains("i-1,,unresolved,complete\r\n"));
    let unresolved_adverse = encode_private(&adverse, &[unresolved])?;
    assert!(unresolved_adverse.contains("i-1,,unresolved,unavailable\r\n"));
    let unresolved_recovered = encode_private(&complete, &[unresolved])?;
    assert_eq!(unresolved_recovered, unresolved_output);
    Ok(())
}

#[test]
fn bounded_ownership_export_publishes_complete_adverse_and_recovered_csv()
-> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let complete = view_with_resources(&entries, SectionStatus::Complete)?;
    let unavailable = view_with_resources(&entries, SectionStatus::Unavailable)?;
    let owner = OwnershipAssignment::resolved(&key, "team-a")?;
    let authorization =
        PrivateExportAuthorization::new(PrivateExportSelection::deliberately_selected());
    let limits = OutputLimits::new(u128::try_from(MAX_OWNERSHIP_CSV_BYTES)?, 1);

    let success = prepare_private_ownership_export(&complete, &[owner], authorization, limits)?;
    let bytes = success.file(0).ok_or("missing prepared output")?.to_vec();
    assert!(std::str::from_utf8(&bytes)?.contains("i-1,team-a,resolved,complete\r\n"));

    let adverse = prepare_private_ownership_export(&unavailable, &[owner], authorization, limits)?;
    assert!(
        std::str::from_utf8(adverse.file(0).ok_or("missing adverse output")?)?
            .contains("i-1,,unverified,unavailable\r\n")
    );

    let recovered = prepare_private_ownership_export(&complete, &[owner], authorization, limits)?;
    assert_eq!(recovered.file(0), Some(bytes.as_slice()));
    let exact_limit = u128::try_from(bytes.len())?;
    let exact = prepare_private_ownership_export(
        &complete,
        &[owner],
        authorization,
        OutputLimits::new(exact_limit, 1),
    )?;
    assert_eq!(exact.file(0), Some(bytes.as_slice()));
    let below_limit = exact_limit.checked_sub(1).ok_or("empty CSV output")?;
    let rejected = prepare_private_ownership_export(
        &complete,
        &[owner],
        authorization,
        OutputLimits::new(below_limit, 1),
    );
    assert!(matches!(
        rejected,
        Err(OwnershipDeliveryError::Bounds(
            BoundsError::ByteLimitExceeded { .. }
        )),
    ));

    let unresolved = OwnershipAssignment::unresolved(&key);
    let unresolved_export =
        prepare_private_ownership_export(&complete, &[unresolved], authorization, limits)?;
    let unresolved_bytes = unresolved_export
        .file(0)
        .ok_or("missing unresolved export")?;
    assert!(std::str::from_utf8(unresolved_bytes)?.contains("i-1,,unresolved,complete\r\n"));

    let next_rejected = prepare_private_ownership_export(
        &complete,
        &[owner],
        authorization,
        OutputLimits::new(1, 1),
    );
    assert!(matches!(
        next_rejected,
        Err(OwnershipDeliveryError::Bounds(
            BoundsError::ByteLimitExceeded { .. }
        )),
    ));
    let no_files = prepare_private_ownership_export(
        &complete,
        &[owner],
        authorization,
        OutputLimits::new(u128::try_from(MAX_OWNERSHIP_CSV_BYTES)?, 0),
    );
    assert!(matches!(
        no_files,
        Err(OwnershipDeliveryError::Bounds(
            BoundsError::FileLimitExceeded { .. }
        )),
    ));
    Ok(())
}

#[test]
fn distinct_explicit_owners_are_sorted_and_kept_as_separate_rows() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    let first = OwnershipAssignment::resolved(&key, "team-a")?;
    let second = OwnershipAssignment::resolved(&key, "team-b")?;
    let output = encode_private(&view, &[second, first])?;
    assert!(output.contains("i-1,team-a,resolved,complete\r\ni-1,team-b,resolved,complete\r\n"));
    Ok(())
}

#[test]
fn owners_remain_associated_with_their_resources() -> Result<(), Box<dyn Error>> {
    let key_a = resource_key("111111111111", "i-a")?;
    let key_b = resource_key("222222222222", "i-b")?;
    let entries = [
        (&key_a, Eligibility::Eligible, true, b"source".as_slice()),
        (&key_b, Eligibility::Eligible, true, b"source".as_slice()),
    ];
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    let owner_a = OwnershipAssignment::resolved(&key_a, "team-a")?;
    let owner_b = OwnershipAssignment::resolved(&key_b, "team-b")?;
    let output = encode_private(&view, &[owner_b, owner_a])?;
    assert!(output.contains("i-a,team-a,resolved,complete\r\ni-b,team-b,resolved,complete\r\n"));
    Ok(())
}

#[test]
fn hostile_owner_fields_are_quoted_escaped_and_formula_protected() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    let owner = "=team,\"alpha\"\r\nnext";
    let assignment = OwnershipAssignment::resolved(&key, owner)?;
    let output = encode_private(&view, &[assignment])?;
    let row = output
        .strip_prefix(OWNERSHIP_CSV_HEADER)
        .and_then(|rows| rows.strip_suffix("\r\n"))
        .ok_or("missing owner row")?;
    let decoded = decode_row(row).ok_or("malformed owner row")?;
    assert_eq!(decoded.get(1), Some(&expected_formula_protected(owner)));
    Ok(())
}

#[test]
fn unknown_eligibility_hides_owner_on_private_and_share_safe_paths() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-unknown")?;
    let entries = [(&key, Eligibility::Unknown, false, b"source".as_slice())];
    let owner = OwnershipAssignment::resolved(&key, "team-private")?;
    let view = view_with_resources(&entries, SectionStatus::Partial)?;
    let private = encode_private(&view, &[owner])?;
    assert!(private.contains("i-unknown,,unverified,unknown\r\n"));
    assert!(!private.contains("team-private"));
    let safe_report = share_safe_report_with_status(
        &entries,
        &[(&key, Some("team-safe"))],
        SectionStatus::Partial,
    )?;
    let safe = encode_share_safe_ownership_csv(&safe_report)?;
    assert!(safe.contains("i-unknown,,unverified,unknown\r\n"));
    assert!(!safe.contains("team-safe"));
    Ok(())
}

#[test]
fn redacted_resource_identity_withholds_owners_until_recovery() -> Result<(), Box<dyn Error>> {
    let key_a = resource_key("111111111111", "i-hidden-a")?;
    let key_b = resource_key("111111111111", "i-hidden-b")?;
    let entries = [
        (&key_a, Eligibility::Eligible, true, b"source".as_slice()),
        (&key_b, Eligibility::Eligible, true, b"source".as_slice()),
    ];
    let owners = [(&key_a, Some("team-alpha")), (&key_b, Some("team-beta"))];
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    let redacted_ids = [key_a.id.clone(), key_b.id.clone()];
    let hidden = share_view_with_ownership(
        &view,
        &RedactionPolicy::new(&[], &redacted_ids, &[]),
        &owners,
    )?;
    let withheld = encode_share_safe_ownership_csv(&hidden)?;
    let prepared_withheld = prepare_share_safe_ownership_export(
        &hidden,
        OutputLimits::new(u128::try_from(MAX_OWNERSHIP_CSV_BYTES)?, 1),
    )?;
    assert_eq!(prepared_withheld.file(0), Some(withheld.as_bytes()));
    assert_eq!(
        withheld,
        format!("{OWNERSHIP_CSV_HEADER},,withheld,complete\r\n,,withheld,complete\r\n"),
    );
    assert!(!withheld.contains("team-alpha"));
    assert!(!withheld.contains("team-beta"));

    let recovered =
        share_view_with_ownership(&view, &RedactionPolicy::new(&[], &[], &[]), &owners)?;
    let visible = encode_share_safe_ownership_csv(&recovered)?;
    let prepared_visible = prepare_share_safe_ownership_export(
        &recovered,
        OutputLimits::new(u128::try_from(MAX_OWNERSHIP_CSV_BYTES)?, 1),
    )?;
    assert_eq!(prepared_visible.file(0), Some(visible.as_bytes()));
    assert!(visible.contains("i-hidden-a,team-alpha,resolved,complete\r\n"));
    assert!(visible.contains("i-hidden-b,team-beta,resolved,complete\r\n"));
    Ok(())
}
#[test]
fn unknown_or_unobserved_evidence_marks_verified_owner_unverified() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, false, b"source".as_slice())];
    let view = view_with_resources(&entries, SectionStatus::Partial)?;
    let owner = OwnershipAssignment::resolved(&key, "team-a")?;
    let output = encode_private(&view, &[owner])?;
    assert!(output.contains("i-1,,unverified,unknown\r\n"));
    Ok(())
}

#[test]
fn unknown_section_marks_verified_owner_unverified() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let view = view_with_resources(&entries, SectionStatus::Unknown)?;
    let owner = OwnershipAssignment::resolved(&key, "team-a")?;
    let output = encode_private(&view, &[owner])?;
    assert!(output.contains("i-1,,unverified,unknown\r\n"));
    Ok(())
}

#[test]
fn colliding_resource_ids_are_rejected_before_publication() -> Result<(), Box<dyn Error>> {
    let key_a = resource_key("111111111111", "same-id")?;
    let key_b = resource_key("222222222222", "same-id")?;
    let entries = [
        (&key_a, Eligibility::Eligible, true, b"source".as_slice()),
        (&key_b, Eligibility::Eligible, true, b"source".as_slice()),
    ];
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    assert_eq!(
        encode_private(&view, &[]),
        Err(OwnershipCsvError::AmbiguousResourceId)
    );
    Ok(())
}

#[test]
fn assignment_joins_all_resource_identity_components() -> Result<(), Box<dyn Error>> {
    let actual = resource_key("111111111111", "i-1")?;
    let mismatched = resource_key("222222222222", "i-1")?;
    let entries = [(&actual, Eligibility::Eligible, true, b"source".as_slice())];
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    let assignment = OwnershipAssignment::resolved(&mismatched, "team-a")?;
    assert_eq!(
        encode_private(&view, &[assignment]),
        Err(OwnershipCsvError::UnmatchedAssignment)
    );
    let mismatched_region =
        typed_resource_key("111111111111", "us-west-2", "AWS::EC2::Instance", "i-1")?;
    let mismatched_kind =
        typed_resource_key("111111111111", "us-east-1", "AWS::EC2::Volume", "i-1")?;
    for foreign in [&mismatched_region, &mismatched_kind] {
        let resolved_assignment = OwnershipAssignment::resolved(foreign, "team-a")?;
        assert_eq!(
            encode_private(&view, &[resolved_assignment]),
            Err(OwnershipCsvError::UnmatchedAssignment)
        );
    }
    let colliding = resource_key("222222222222", "i-1")?;
    let collision_entries = [
        (&actual, Eligibility::Eligible, true, b"source".as_slice()),
        (
            &colliding,
            Eligibility::Eligible,
            true,
            b"source".as_slice(),
        ),
    ];
    let collision_view = view_with_resources(&collision_entries, SectionStatus::Complete)?;
    assert_eq!(
        encode_private(&collision_view, &[]),
        Err(OwnershipCsvError::AmbiguousResourceId),
    );
    Ok(())
}

#[test]
fn owner_field_limit_is_checked_at_the_inclusive_boundary() -> Result<(), Box<dyn Error>> {
    let at_limit = "x".repeat(MAX_OWNERSHIP_OWNER_BYTES);
    assert!(
        OwnershipAssignment::resolved(&resource_key("111111111111", "i-1")?, &at_limit,).is_ok()
    );
    let above_limit = format!("{at_limit}x");
    assert!(matches!(
        OwnershipAssignment::resolved(&resource_key("111111111111", "i-1")?, &above_limit),
        Err(OwnershipCsvError::Field(
            inventory_assessment::report::csv::field::FieldError::InputTooLarge
        )),
    ));
    Ok(())
}

#[test]
fn assignment_bound_rejects_before_publication() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    let too_many = vec![OwnershipAssignment::unresolved(&key); MAX_OWNERSHIP_ASSIGNMENTS + 1];
    assert_eq!(
        encode_private(&view, &too_many),
        Err(OwnershipCsvError::TooManyAssignments)
    );
    Ok(())
}

proptest! {
    #[test]
    fn arbitrary_share_safe_owner_values_are_escaped_and_protected(
        characters in prop::collection::vec(any::<char>(), 1..=256)
    ) {
        let value = String::from_iter(characters);
        let key = resource_key("111111111111", "i-1")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
        let view = view_with_resources(&entries, SectionStatus::Complete)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let report = share_view_with_ownership(
            &view,
            &RedactionPolicy::new(&[], &[], &[]),
            &[(&key, Some(value.as_str()))],
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let output = encode_share_safe_ownership_csv(&report)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let row = output
            .strip_prefix(OWNERSHIP_CSV_HEADER)
            .and_then(|rows| rows.strip_suffix("\r\n"))
            .ok_or_else(|| TestCaseError::fail("missing share-safe owner row"))?;
        let decoded = decode_row(row).ok_or_else(|| TestCaseError::fail("malformed share-safe owner row"))?;
        let owner = if value.is_empty() || value.chars().any(char::is_control) {
            ""
        } else {
            value.as_str()
        };
        prop_assert_eq!(decoded.get(1), Some(&expected_formula_protected(owner)));
    }
}

proptest! {
    #[test]
    fn arbitrary_owner_values_round_trip_with_formula_protection(
        characters in prop::collection::vec(any::<char>(), 1..512)
    ) {
        let value = String::from_iter(characters);
        let key = resource_key("111111111111", "i-1").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
        let view = view_with_resources(&entries, SectionStatus::Complete).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let assignment = OwnershipAssignment::resolved(&key, &value).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let output = encode_private(&view, &[assignment]).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let row = output
            .strip_prefix(OWNERSHIP_CSV_HEADER)
            .and_then(|rows| rows.strip_suffix("\r\n"))
            .ok_or_else(|| TestCaseError::fail("missing row"))?;
        let decoded = decode_row(row).ok_or_else(|| TestCaseError::fail("malformed row"))?;
        prop_assert_eq!(decoded.get(1), Some(&expected_formula_protected(&value)));
    }
}

#[test]
fn shared_field_length_is_the_owner_cell_byte_length() -> Result<(), Box<dyn Error>> {
    let value = "=a,\"b\"";
    let mut encoded = String::new();
    append_field(&mut encoded, value)?;
    assert_eq!(encoded_field_len(value), Ok(encoded.len()));
    Ok(())
}

fn share_safe_report<'a>(
    entries: &[(&'a ResourceKey, Eligibility, bool, &'a [u8])],
    owners: &[(&'a ResourceKey, Option<&'a str>)],
) -> Result<ShareSafeReport<'a>, Box<dyn Error>> {
    share_safe_report_with_status(entries, owners, SectionStatus::Complete)
}

fn share_safe_report_with_status<'a>(
    entries: &[(&'a ResourceKey, Eligibility, bool, &'a [u8])],
    owners: &[(&'a ResourceKey, Option<&'a str>)],
    status: SectionStatus,
) -> Result<ShareSafeReport<'a>, Box<dyn Error>> {
    let view = view_with_resources(entries, status)?;
    let policy = RedactionPolicy::new(&[], &[], &[]);
    Ok(share_view_with_ownership(&view, &policy, owners)?)
}

#[test]
fn safe_ownership_bindings_follow_inventory_section_after_zero_and_multiple_resource_sections()
-> Result<(), Box<dyn Error>> {
    let inventory_a =
        typed_resource_key("111111111111", "us-east-1", "AWS::EC2::Instance", "same-id")?;
    let inventory_b = typed_resource_key("222222222222", "us-west-2", "AWS::EC2::Volume", "vol-2")?;
    let prefix_a = typed_resource_key(
        "333333333333",
        "eu-west-1",
        "AWS::EC2::Instance",
        "prefix-a",
    )?;
    let prefix_b = typed_resource_key(
        "333333333333",
        "eu-west-1",
        "AWS::EC2::Instance",
        "prefix-b",
    )?;
    let empty_prefix: [(&ResourceKey, Eligibility, bool, &[u8]); 0] = [];
    let prefix_entries = [
        (&prefix_a, Eligibility::Eligible, true, b"source".as_slice()),
        (&prefix_b, Eligibility::Eligible, true, b"source".as_slice()),
    ];
    let inventory_entries = [
        (
            &inventory_a,
            Eligibility::Eligible,
            true,
            b"source".as_slice(),
        ),
        (
            &inventory_b,
            Eligibility::Eligible,
            true,
            b"source".as_slice(),
        ),
    ];
    let mut builder = ViewBuilder::new();
    add_section(
        &mut builder,
        "a-empty",
        &empty_prefix,
        SectionStatus::Partial,
    )?;
    add_section(
        &mut builder,
        "b-prefix",
        &prefix_entries,
        SectionStatus::Complete,
    )?;
    add_section(
        &mut builder,
        "inventory",
        &inventory_entries,
        SectionStatus::Complete,
    )?;
    let view = builder.finish();
    let owner_a = "team-private@example.test";
    let owners = [
        (&inventory_a, Some(owner_a)),
        (&inventory_b, Some("team-b")),
    ];
    let accounts = [AccountId::parse("111111111111")?];
    let resources = [ResourceId::parse("same-id")?];
    let contacts = [owner_a];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let report = share_view_with_ownership(&view, &policy, &owners)?;
    let rows = report.inventory_resources().collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].section_id(), Some("inventory"));
    let output = encode_share_safe_ownership_csv(&report)?;
    assert!(output.contains(",,withheld,complete\r\n"));
    assert!(output.contains("vol-2,team-b,resolved,complete\r\n"));
    assert!(!output.contains("same-id"));
    assert!(!output.contains(owner_a));
    assert!(!output.contains("111111111111"));
    assert!(!output.contains("222222222222"));
    assert!(!output.contains("prefix-a"));
    assert!(!output.contains("prefix-b"));
    Ok(())
}

#[test]
fn share_safe_owners_are_bound_to_producer_rows_without_raw_resource_keys()
-> Result<(), Box<dyn Error>> {
    let key_a = resource_key("111111111111", "same-id")?;
    let key_b = resource_key("222222222222", "different-id")?;
    let entries = [
        (&key_a, Eligibility::Eligible, true, b"source".as_slice()),
        (&key_b, Eligibility::Eligible, true, b"source".as_slice()),
    ];
    let owners = [(&key_a, Some("team-a")), (&key_b, Some("team-b"))];
    let report = share_safe_report(&entries, &owners)?;
    let output = encode_share_safe_ownership_csv(&report)?;
    let prepared = prepare_share_safe_ownership_export(
        &report,
        OutputLimits::new(u128::try_from(MAX_OWNERSHIP_CSV_BYTES)?, 1),
    )?;
    assert_eq!(prepared.file(0), Some(output.as_bytes()));
    let below_limit = u128::try_from(output.len())?
        .checked_sub(1)
        .ok_or("empty CSV output")?;
    assert!(matches!(
        prepare_share_safe_ownership_export(&report, OutputLimits::new(below_limit, 1)),
        Err(OwnershipDeliveryError::Bounds(
            BoundsError::ByteLimitExceeded { .. }
        )),
    ));
    let exact = prepare_share_safe_ownership_export(
        &report,
        OutputLimits::new(u128::try_from(output.len())?, 1),
    )?;
    assert_eq!(exact.file(0), Some(output.as_bytes()));
    assert!(matches!(
        prepare_share_safe_ownership_export(
            &report,
            OutputLimits::new(u128::try_from(output.len())?, 0)
        ),
        Err(OwnershipDeliveryError::Bounds(
            BoundsError::FileLimitExceeded { .. }
        )),
    ));
    assert!(output.contains("same-id,team-a,resolved,complete\r\n"));
    assert!(output.contains("different-id,team-b,resolved,complete\r\n"));
    assert!(!output.contains("111111111111"));
    assert!(!output.contains("222222222222"));
    Ok(())
}

#[test]
fn share_safe_redaction_withholds_owner_text_without_changing_resolution()
-> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let owner = "sensitive-team";
    let owners = [(&key, Some(owner))];
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    let contacts = [owner];
    let policy = RedactionPolicy::new(&[], &[], &contacts);
    let report = share_view_with_ownership(&view, &policy, &owners)?;
    let output = encode_share_safe_ownership_csv(&report)?;
    assert!(output.contains("i-1,,withheld,complete\r\n"));
    assert!(!output.contains("sensitive-team"));
    Ok(())
}

#[test]
fn share_safe_unknown_coverage_is_unverified_and_owner_text_is_blank() -> Result<(), Box<dyn Error>>
{
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, false, b"source".as_slice())];
    let owners = [(&key, Some("team-a"))];
    let view = view_with_resources(&entries, SectionStatus::Partial)?;
    let report = share_view_with_ownership(&view, &RedactionPolicy::new(&[], &[], &[]), &owners)?;
    let output = encode_share_safe_ownership_csv(&report)?;
    assert!(output.contains("i-1,,unverified,unknown\r\n"));
    Ok(())
}

#[test]
fn safe_binding_preserves_multiple_distinct_owners_per_resource() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let owners = [(&key, Some("team-b")), (&key, Some("team-a")), (&key, None)];
    let report = share_safe_report(&entries, &owners)?;
    let rows = report.inventory_resources().collect::<Vec<_>>();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].ownership_bindings().count(), 3);
    let output = encode_share_safe_ownership_csv(&report)?;
    assert_eq!(output.matches("i-1,").count(), 3);
    assert!(
        output.find("i-1,,unresolved,complete\r\n")
            < output.find("i-1,team-a,resolved,complete\r\n")
    );
    assert!(
        output.find("i-1,team-a,resolved,complete\r\n")
            < output.find("i-1,team-b,resolved,complete\r\n")
    );
    assert!(output.contains("i-1,,unresolved,complete\r\n"));
    assert!(output.contains("i-1,team-a,resolved,complete\r\n"));
    assert!(output.contains("i-1,team-b,resolved,complete\r\n"));
    Ok(())
}

#[test]
fn share_safe_visible_hostile_owner_is_escaped_and_formula_protected() -> Result<(), Box<dyn Error>>
{
    let key = resource_key("111111111111", "i-hostile")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let owner = "=safe,\"team\"";
    let report = share_safe_report(&entries, &[(&key, Some(owner))])?;
    let output = encode_share_safe_ownership_csv(&report)?;
    let row = output
        .strip_prefix(OWNERSHIP_CSV_HEADER)
        .and_then(|rows| rows.strip_suffix("\r\n"))
        .ok_or("missing share-safe owner row")?;
    let fields = decode_row(row).ok_or("malformed share-safe owner row")?;
    assert_eq!(fields.get(1), Some(&expected_formula_protected(owner)));
    assert!(row.contains("\"'=safe,\"\"team\"\"\""));
    Ok(())
}

#[test]
fn safe_binding_rejects_missing_unmatched_and_duplicate_resources() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let other = resource_key("222222222222", "i-2")?;
    let entries = [(&key, Eligibility::Eligible, true, b"source".as_slice())];
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    let policy = RedactionPolicy::new(&[], &[], &[]);
    assert!(matches!(
        share_view_with_ownership(&view, &policy, &[]),
        Err(RedactionError::OwnerBindingMissing),
    ));
    assert!(matches!(
        share_view_with_ownership(&view, &policy, &[(&other, Some("team"))]),
        Err(RedactionError::OwnerBindingUnmatched),
    ));
    assert!(matches!(
        share_view_with_ownership(&view, &policy, &[(&key, Some("a")), (&key, Some("a"))]),
        Err(RedactionError::OwnerBindingDuplicate),
    ));
    let too_many_per_resource = (0
        ..=inventory_assessment::report::redaction::MAX_OWNER_BINDINGS_PER_RESOURCE)
        .map(|index| (&key, Some(format!("team-{index:02}"))))
        .collect::<Vec<_>>();
    let owner_references = too_many_per_resource
        .iter()
        .map(|(resource, owner)| (*resource, owner.as_ref().map(String::as_str)))
        .collect::<Vec<_>>();
    assert!(matches!(
        share_view_with_ownership(&view, &policy, &owner_references),
        Err(RedactionError::OwnerBindingLimit),
    ));
    Ok(())
}

#[test]
fn safe_binding_producer_rejects_one_row_above_total_limit() -> Result<(), Box<dyn Error>> {
    const RESOURCE_ROWS: usize = 2_049;
    const OWNERS_PER_RESOURCE: usize = 32;
    const BINDINGS: usize = inventory_assessment::report::redaction::MAX_OWNER_BINDING_ROWS + 1;
    let keys = (0..RESOURCE_ROWS)
        .map(|index| resource_key("111111111111", &format!("i-{index:04}")))
        .collect::<Result<Vec<_>, _>>()?;
    let entries = keys
        .iter()
        .map(|key| (key, Eligibility::Eligible, true, b"source".as_slice()))
        .collect::<Vec<_>>();
    let owner_values = (0..OWNERS_PER_RESOURCE)
        .map(|index| format!("team-{index:02}"))
        .collect::<Vec<_>>();
    let owners = keys
        .iter()
        .enumerate()
        .flat_map(|(index, key)| {
            let count = if index + 1 == RESOURCE_ROWS {
                1
            } else {
                OWNERS_PER_RESOURCE
            };
            owner_values
                .iter()
                .take(count)
                .map(move |owner| (key, Some(owner.as_str())))
        })
        .collect::<Vec<_>>();
    assert_eq!(owners.len(), BINDINGS);
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    assert!(matches!(
        share_view_with_ownership(&view, &RedactionPolicy::new(&[], &[], &[]), &owners),
        Err(RedactionError::OwnerBindingLimit),
    ));
    Ok(())
}

fn share_safe_owner_bindings<'a>(
    keys: &'a [ResourceKey],
    base_owners: &'a [String],
    final_owner: &'a str,
) -> Result<Vec<(&'a ResourceKey, Option<&'a str>)>, Box<dyn Error>> {
    let owner_count = keys
        .len()
        .checked_mul(base_owners.len())
        .ok_or("owner count overflow")?;
    let mut bindings = Vec::new();
    bindings
        .try_reserve_exact(owner_count)
        .map_err(|_| "owner binding allocation failed")?;
    for (resource_index, key) in keys.iter().enumerate() {
        for (owner_index, owner) in base_owners.iter().enumerate() {
            let visible_owner =
                if resource_index + 1 == keys.len() && owner_index + 1 == base_owners.len() {
                    final_owner
                } else {
                    owner.as_str()
                };
            bindings.push((key, Some(visible_owner)));
        }
    }
    Ok(bindings)
}

fn share_safe_hard_bound_report(
    final_owner_encoded_length: usize,
    exceeds_limit: bool,
) -> Result<(), Box<dyn Error>> {
    const RESOURCE_ROWS: usize = 512;
    const OWNERS_PER_RESOURCE: usize = 32;
    const OWNER_TEXT_BYTES: usize = 997;
    let keys = (0..RESOURCE_ROWS)
        .map(|index| resource_key("111111111111", &format!("i-{index:04}")))
        .collect::<Result<Vec<_>, _>>()?;
    let entries = keys
        .iter()
        .map(|key| (key, Eligibility::Eligible, true, b"source".as_slice()))
        .collect::<Vec<_>>();
    let mut base_owners = Vec::new();
    base_owners
        .try_reserve_exact(OWNERS_PER_RESOURCE)
        .map_err(|_| "owner fixture allocation failed")?;
    for index in 0..OWNERS_PER_RESOURCE {
        let prefix = format!("owner-{index:02}-");
        let plain_count = OWNER_TEXT_BYTES
            .checked_sub(prefix.len())
            .ok_or("owner text length underflow")?;
        base_owners.push(format!("{prefix}{}", "x".repeat(plain_count)));
    }
    let prefix = "final-31-";
    let plain_count = final_owner_encoded_length
        .checked_sub(prefix.len())
        .ok_or("final owner too short")?;
    let final_owner = format!("{prefix}{}", "x".repeat(plain_count));
    let owner_bindings = share_safe_owner_bindings(&keys, &base_owners, &final_owner)?;
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    let report =
        share_view_with_ownership(&view, &RedactionPolicy::new(&[], &[], &[]), &owner_bindings)?;
    assert_share_safe_hard_bound_delivery(&report, exceeds_limit)
}

fn assert_share_safe_hard_bound_delivery(
    report: &ShareSafeReport<'_>,
    exceeds_limit: bool,
) -> Result<(), Box<dyn Error>> {
    let encoded = encode_share_safe_ownership_csv(report);
    if !exceeds_limit {
        let output = encoded?;
        let prepared = prepare_share_safe_ownership_export(
            report,
            OutputLimits::new(u128::try_from(MAX_OWNERSHIP_CSV_BYTES)?, 1),
        )?;
        let bytes = prepared.file(0).ok_or("missing exact-bound CSV")?;
        if output.len() != MAX_OWNERSHIP_CSV_BYTES || bytes != output.as_bytes() {
            return Err("exact output boundary or consumer bytes mismatch".into());
        }
        return Ok(());
    }
    if encoded != Err(OwnershipCsvError::OutputTooLarge) {
        return Err("over-bound output was not rejected".into());
    }
    let max_bytes = u128::try_from(MAX_OWNERSHIP_CSV_BYTES)?;
    let hard_bound_error = u128::try_from(
        MAX_OWNERSHIP_CSV_BYTES
            .checked_add(1)
            .ok_or("hard bound overflow")?,
    )?;
    for limit in [max_bytes, hard_bound_error] {
        let result = prepare_share_safe_ownership_export(report, OutputLimits::new(limit, 1));
        let expected = if limit == max_bytes {
            OwnershipDeliveryError::Bounds(BoundsError::ByteLimitExceeded {
                actual: hard_bound_error,
                limit,
            })
        } else {
            OwnershipDeliveryError::Csv(OwnershipCsvError::OutputTooLarge)
        };
        if result.err() != Some(expected) {
            return Err("bounded consumer error precedence mismatch".into());
        }
    }
    Ok(())
}

#[test]
fn share_safe_export_enforces_exact_csv_hard_bound() -> Result<(), Box<dyn Error>> {
    const RESOURCE_ROWS: usize = 512;
    const OWNERS_PER_RESOURCE: usize = 32;
    const ROWS: usize = RESOURCE_ROWS * OWNERS_PER_RESOURCE;
    const OWNER_ENCODED_BYTES: usize = 997;
    const FIXED_ROW_BYTES: usize = 6 + 8 + 8 + 3 + 2;
    let fixed_rows = ROWS
        .checked_mul(FIXED_ROW_BYTES)
        .ok_or("fixed byte total overflow")?;
    let preceding_owner_rows = ROWS
        .checked_sub(1)
        .and_then(|rows| rows.checked_mul(OWNER_ENCODED_BYTES))
        .ok_or("owner byte total overflow")?;
    let exact_last_owner_encoded_length = MAX_OWNERSHIP_CSV_BYTES
        .checked_sub(OWNERSHIP_CSV_HEADER.len())
        .and_then(|bytes| bytes.checked_sub(fixed_rows))
        .and_then(|bytes| bytes.checked_sub(preceding_owner_rows))
        .ok_or("exact owner length underflow")?;
    share_safe_hard_bound_report(exact_last_owner_encoded_length, false)?;
    let over_length = exact_last_owner_encoded_length
        .checked_add(1)
        .ok_or("over-bound owner length overflow")?;
    share_safe_hard_bound_report(over_length, true)
}

#[test]
fn safe_bindings_accept_the_producer_total_limit() -> Result<(), Box<dyn Error>> {
    const RESOURCE_ROWS: usize = 2_048;
    const OWNERS_PER_RESOURCE: usize = 32;
    const BINDINGS: usize = RESOURCE_ROWS * OWNERS_PER_RESOURCE;
    assert_eq!(
        BINDINGS,
        inventory_assessment::report::redaction::MAX_OWNER_BINDING_ROWS
    );
    let keys = (0..RESOURCE_ROWS)
        .map(|index| resource_key("111111111111", &format!("i-{index:03}")))
        .collect::<Result<Vec<_>, _>>()?;
    let entries = keys
        .iter()
        .map(|key| (key, Eligibility::Eligible, true, b"source".as_slice()))
        .collect::<Vec<_>>();
    let owner_values = (0..OWNERS_PER_RESOURCE)
        .map(|index| format!("team-{index:02}"))
        .collect::<Vec<_>>();
    let owners = keys
        .iter()
        .flat_map(|key| {
            owner_values
                .iter()
                .map(move |owner| (key, Some(owner.as_str())))
        })
        .collect::<Vec<_>>();
    assert_eq!(owners.len(), BINDINGS);
    let view = view_with_resources(&entries, SectionStatus::Complete)?;
    let report = share_view_with_ownership(&view, &RedactionPolicy::new(&[], &[], &[]), &owners)?;
    let output = encode_share_safe_ownership_csv(&report)?;
    assert_eq!(output.matches("\r\n").count(), BINDINGS + 1);
    Ok(())
}
