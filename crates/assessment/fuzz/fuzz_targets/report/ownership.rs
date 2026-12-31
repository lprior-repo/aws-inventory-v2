use std::borrow::Cow;

use inventory_assessment::evidence::fact::Eligibility;
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::field::FieldError;
use inventory_assessment::report::csv::field::append_field;
use inventory_assessment::report::csv::ownership::{
    MAX_OWNERSHIP_CSV_BYTES, MAX_OWNERSHIP_OWNER_BYTES, OWNERSHIP_CSV_HEADER, OwnershipAssignment,
    OwnershipCsvError, PrivateExportAuthorization, PrivateExportSelection,
    prepare_private_ownership_export,
};
use inventory_assessment::report::delivery::bounds::{BoundsError, OutputLimits, PreparedReport};
use inventory_core::inventory::ResourceKey;

const SOURCE: &[u8] = b"inventory://report/ownership-fuzz";
const MAX_FUZZ_OWNER_INPUT_BYTES: usize = MAX_OWNERSHIP_OWNER_BYTES + 1;

fn fixture_view<'a>(key: &'a ResourceKey, status: SectionStatus) -> Option<AssessmentView<'a>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let source_links = [(key, SOURCE)];
    let mut builder = ViewBuilder::new();
    builder
        .add_section(SectionInput {
            id: "inventory",
            status,
            findings: &[],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: 1,
        })
        .ok()?;
    Some(builder.finish())
}

fn prepare_complete_output(
    key: &ResourceKey,
    assignment: OwnershipAssignment<'_>,
    limits: OutputLimits,
) -> Option<PreparedReport> {
    let complete = fixture_view(key, SectionStatus::Complete)?;
    prepare_private_ownership_export(&complete, &[assignment], authorization(), limits).ok()
}

fn authorization() -> PrivateExportAuthorization {
    PrivateExportAuthorization::new(PrivateExportSelection::deliberately_selected())
}

fn output_limits() -> Option<OutputLimits> {
    Some(OutputLimits::new(
        u128::try_from(MAX_OWNERSHIP_CSV_BYTES).ok()?,
        1,
    ))
}

fn assert_complete_csv(bytes: &[u8], owner: &str) {
    let mut encoded_owner = String::new();
    assert_eq!(append_field(&mut encoded_owner, owner), Ok(()));
    let mut expected = String::from(OWNERSHIP_CSV_HEADER);
    expected.push_str("i-0abc1234,");
    expected.push_str(&encoded_owner);
    expected.push_str(",resolved,complete\r\n");
    assert_eq!(bytes, expected.as_bytes());
}

fn exercise_adverse_recovery(
    key: &ResourceKey,
    assignment: OwnershipAssignment<'_>,
    expected_status: &str,
    complete_report: &PreparedReport,
    limits: OutputLimits,
) {
    let adverse = fixture_view(key, SectionStatus::Unavailable)
        .expect("valid bounded ownership fixture requires adverse");
    let adverse_report =
        prepare_private_ownership_export(&adverse, &[assignment], authorization(), limits)
            .expect("valid bounded ownership fixture requires adverse_report");
    let adverse_bytes = adverse_report
        .file(0)
        .expect("valid bounded ownership fixture requires adverse_bytes");
    let expected = format!("{OWNERSHIP_CSV_HEADER}i-0abc1234,,{expected_status},unavailable\r\n");
    assert_eq!(adverse_bytes, expected.as_bytes());

    let recovered = fixture_view(key, SectionStatus::Complete)
        .expect("valid bounded ownership fixture requires recovered");
    let recovered_report =
        prepare_private_ownership_export(&recovered, &[assignment], authorization(), limits)
            .expect("valid bounded ownership fixture requires recovered_report");
    assert_eq!(recovered_report.file(0), complete_report.file(0));
}

pub(super) fn exercise_owner_input(input: &[u8]) {
    if input.len() > MAX_FUZZ_OWNER_INPUT_BYTES || input.is_empty() {
        return;
    }
    let key = super::fixture_resource();
    let Some(limits) = output_limits() else {
        return;
    };
    let owner: Cow<'_, str> = String::from_utf8_lossy(input);
    let (assignment, resolved) = if owner.is_empty() {
        (OwnershipAssignment::unresolved(&key), false)
    } else {
        match OwnershipAssignment::resolved(&key, &owner) {
            Ok(assignment) => (assignment, true),
            Err(OwnershipCsvError::Field(FieldError::InputTooLarge)) => {
                assert!(owner.len() > MAX_OWNERSHIP_OWNER_BYTES);
                return;
            }
            Err(OwnershipCsvError::Field(FieldError::OutputTooLarge)) => {
                assert!(owner.len() <= MAX_OWNERSHIP_OWNER_BYTES);
                return;
            }
            Err(error) => {
                panic!("unexpected owner validation failure: {error:?}");
            }
        }
    };
    let complete_report = prepare_complete_output(&key, assignment, limits)
        .expect("valid bounded ownership fixture requires complete_report");
    let status = if resolved { "unverified" } else { "unresolved" };
    if resolved {
        let complete_bytes = complete_report
            .file(0)
            .expect("valid bounded ownership fixture requires complete_bytes");
        assert_complete_csv(complete_bytes, &owner);
    } else {
        let complete_bytes = complete_report
            .file(0)
            .expect("valid bounded ownership fixture requires complete_bytes");
        let expected = format!("{OWNERSHIP_CSV_HEADER}i-0abc1234,,unresolved,complete\r\n");
        assert_eq!(complete_bytes, expected.as_bytes());
    }
    exercise_adverse_recovery(&key, assignment, status, &complete_report, limits);

    let complete = fixture_view(&key, SectionStatus::Complete)
        .expect("valid bounded ownership fixture requires complete");
    let rejected = prepare_private_ownership_export(
        &complete,
        &[assignment],
        authorization(),
        OutputLimits::new(1, 1),
    );
    assert!(matches!(
        rejected,
        Err(
            inventory_assessment::report::csv::ownership::OwnershipDeliveryError::Bounds(
                BoundsError::ByteLimitExceeded { .. }
            )
        ),
    ));
}

pub(super) fn seed() {
    exercise_owner_input(b"team-a");
    exercise_owner_input(b"=team,\"alpha\"\r\nnext");
    exercise_owner_input(&[b'x'; MAX_OWNERSHIP_OWNER_BYTES + 1]);
    exercise_owner_input(&[0xff; 32]);
}
