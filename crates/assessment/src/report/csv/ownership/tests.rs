use std::error::Error;

use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

use crate::evidence::fact::Eligibility;
use crate::evidence::view::{
    ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus,
    ViewBuilder,
};
use crate::report::csv::ownership::{
    MAX_OWNERSHIP_CSV_BYTES, MAX_OWNERSHIP_OWNER_BYTES, OWNERSHIP_CSV_HEADER, OwnershipAssignment,
    OwnershipCsvError, PrivateExportAuthorization, PrivateExportSelection,
    prepare_private_ownership_export,
};
use crate::report::delivery::bounds::{BoundsError, OutputLimits};

fn resource_key(account: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn view<'a>(
    key: &'a ResourceKey,
    status: SectionStatus,
) -> Result<crate::evidence::view::AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        b"source",
    )];
    let source_links = [(key, b"source".as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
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
    })?;
    Ok(builder.finish())
}

fn authorization() -> PrivateExportAuthorization {
    PrivateExportAuthorization::new(PrivateExportSelection::deliberately_selected())
}

fn limits(bytes: usize) -> Result<OutputLimits, Box<dyn Error>> {
    Ok(OutputLimits::new(u128::try_from(bytes)?, 1))
}

fn prepared_bytes<'a>(
    report: &'a crate::report::delivery::bounds::PreparedReport,
) -> Result<&'a [u8], Box<dyn Error>> {
    report
        .file(0)
        .ok_or_else(|| "missing prepared ownership CSV".into())
}

#[test]
fn private_export_adverse_unresolved_and_recovery_use_bounded_artifact()
-> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let owner = OwnershipAssignment::resolved(&key, "team-a")?;
    let complete = view(&key, SectionStatus::Complete)?;
    let unavailable = view(&key, SectionStatus::Unavailable)?;
    let maximum = limits(MAX_OWNERSHIP_CSV_BYTES)?;
    let success = prepare_private_ownership_export(&complete, &[owner], authorization(), maximum)?;
    let bytes = prepared_bytes(&success)?;
    assert!(std::str::from_utf8(bytes)?.contains("i-1,team-a,resolved,complete\r\n"));
    assert_eq!(success.plan().file_count(), 1);
    assert_eq!(
        success.plan().expected_bytes(),
        u128::try_from(bytes.len())?
    );

    let adverse =
        prepare_private_ownership_export(&unavailable, &[owner], authorization(), maximum)?;
    assert!(
        std::str::from_utf8(prepared_bytes(&adverse)?)?.contains("i-1,,unverified,unavailable\r\n")
    );
    let recovered =
        prepare_private_ownership_export(&complete, &[owner], authorization(), maximum)?;
    assert_eq!(prepared_bytes(&recovered)?, bytes);

    let unresolved = OwnershipAssignment::unresolved(&key);
    let unresolved_csv =
        prepare_private_ownership_export(&complete, &[unresolved], authorization(), maximum)?;
    assert_eq!(
        std::str::from_utf8(prepared_bytes(&unresolved_csv)?)?,
        format!("{OWNERSHIP_CSV_HEADER}i-1,,unresolved,complete\r\n"),
    );
    Ok(())
}

#[test]
fn private_export_bounds_accept_exact_bytes_and_reject_before_publication()
-> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let owner = OwnershipAssignment::resolved(&key, "team-a")?;
    let complete = view(&key, SectionStatus::Complete)?;
    let maximal = prepare_private_ownership_export(
        &complete,
        &[owner],
        authorization(),
        limits(MAX_OWNERSHIP_CSV_BYTES)?,
    )?;
    let bytes = prepared_bytes(&maximal)?;
    let exact = prepare_private_ownership_export(
        &complete,
        &[owner],
        authorization(),
        limits(bytes.len())?,
    )?;
    assert_eq!(prepared_bytes(&exact)?, bytes);
    let too_small = bytes.len().checked_sub(1).ok_or("empty CSV")?;
    assert!(matches!(
        prepare_private_ownership_export(&complete, &[owner], authorization(), limits(too_small)?,),
        Err(
            crate::report::csv::ownership::OwnershipDeliveryError::Bounds(
                BoundsError::ByteLimitExceeded { .. }
            )
        ),
    ));
    Ok(())
}

#[test]
fn private_export_preflight_applies_requested_byte_and_file_limits() -> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let owner = OwnershipAssignment::resolved(&key, "team-a")?;
    let complete = view(&key, SectionStatus::Complete)?;
    let output_len = OWNERSHIP_CSV_HEADER.len() + "i-1,team-a,resolved,complete\r\n".len();
    let too_small = limits(output_len.checked_sub(1).ok_or("empty CSV")?)?;
    assert!(matches!(
        prepare_private_ownership_export(&complete, &[owner], authorization(), too_small),
        Err(
            crate::report::csv::ownership::OwnershipDeliveryError::Bounds(
                BoundsError::ByteLimitExceeded { .. }
            )
        ),
    ));
    let no_files = OutputLimits::new(u128::try_from(MAX_OWNERSHIP_CSV_BYTES)?, 0);
    assert!(matches!(
        prepare_private_ownership_export(&complete, &[owner], authorization(), no_files),
        Err(
            crate::report::csv::ownership::OwnershipDeliveryError::Bounds(
                BoundsError::FileLimitExceeded { .. }
            )
        ),
    ));
    Ok(())
}

fn hard_bound_owner_values() -> Result<Vec<String>, Box<dyn Error>> {
    const ROWS: usize = 256;
    const LARGE_ROWS: usize = ROWS / 2;
    const MEDIUM_ROWS: usize = ROWS / 2 - 1;
    const MAX_INPUT_BYTES: usize = MAX_OWNERSHIP_OWNER_BYTES;
    const LARGE_ENCODED_BYTES: usize = 130_000;
    const MEDIUM_ENCODED_BYTES: usize = 1_025;
    let owner_bytes = MAX_OWNERSHIP_CSV_BYTES
        .checked_sub(OWNERSHIP_CSV_HEADER.len())
        .and_then(|bytes| bytes.checked_sub(ROWS.checked_mul(24)?))
        .ok_or("hard output bound underflow")?;
    let large_total = LARGE_ROWS
        .checked_mul(LARGE_ENCODED_BYTES)
        .ok_or("large owner byte total overflow")?;
    let medium_total = MEDIUM_ROWS
        .checked_mul(MEDIUM_ENCODED_BYTES)
        .ok_or("medium owner byte total overflow")?;
    let final_encoded_bytes = owner_bytes
        .checked_sub(large_total)
        .and_then(|bytes| bytes.checked_sub(medium_total))
        .ok_or("last owner length underflow")?;
    let mut owners = Vec::new();
    owners
        .try_reserve_exact(ROWS)
        .map_err(|_| "owner vector allocation failed")?;
    for index in 0..LARGE_ROWS {
        let prefix = format!("large-{index:03}-");
        let quote_count = LARGE_ENCODED_BYTES
            .checked_sub(MAX_INPUT_BYTES)
            .and_then(|bytes| bytes.checked_sub(2))
            .ok_or("large owner quote count underflow")?;
        let plain_count = MAX_INPUT_BYTES
            .checked_sub(prefix.len())
            .and_then(|bytes| bytes.checked_sub(quote_count))
            .ok_or("large owner text length underflow")?;
        owners.push(format!(
            "{prefix}{}{}",
            "\"".repeat(quote_count),
            "x".repeat(plain_count),
        ));
    }
    for index in 0..MEDIUM_ROWS {
        let prefix = format!("medium-{index:03}-");
        let plain_count = MEDIUM_ENCODED_BYTES
            .checked_sub(prefix.len())
            .ok_or("medium owner text length underflow")?;
        owners.push(format!("{prefix}{}", "x".repeat(plain_count)));
    }
    let prefix = "medium-final-";
    let plain_count = final_encoded_bytes
        .checked_sub(prefix.len())
        .ok_or("final owner text length underflow")?;
    owners.push(format!("{prefix}{}", "x".repeat(plain_count)));
    if owners
        .iter()
        .any(|owner| owner.len() > MAX_OWNERSHIP_OWNER_BYTES)
    {
        return Err("owner fixture exceeds the per-field byte limit".into());
    }
    Ok(owners)
}

#[test]
fn private_export_accepts_exact_hard_bound_and_rejects_one_byte_over() -> Result<(), Box<dyn Error>>
{
    let key = resource_key("111111111111", "i-1")?;
    let complete = view(&key, SectionStatus::Complete)?;
    let mut owner_values = hard_bound_owner_values()?;
    let assignments = owner_values
        .iter()
        .map(|owner| OwnershipAssignment::resolved(&key, owner))
        .collect::<Result<Vec<_>, _>>()?;
    let exact = prepare_private_ownership_export(
        &complete,
        &assignments,
        authorization(),
        limits(MAX_OWNERSHIP_CSV_BYTES)?,
    )?;
    assert_eq!(prepared_bytes(&exact)?.len(), MAX_OWNERSHIP_CSV_BYTES);
    drop(exact);
    drop(assignments);
    owner_values
        .last_mut()
        .ok_or("missing final owner")?
        .push('x');
    let over_assignments = owner_values
        .iter()
        .map(|owner| OwnershipAssignment::resolved(&key, owner))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        crate::report::csv::ownership::encode_private_ownership_csv(
            &complete,
            &over_assignments,
            authorization(),
        ),
        Err(OwnershipCsvError::OutputTooLarge),
    );
    assert!(matches!(
        prepare_private_ownership_export(
            &complete,
            &over_assignments,
            authorization(),
            limits(MAX_OWNERSHIP_CSV_BYTES)?,
        ),
        Err(
            crate::report::csv::ownership::OwnershipDeliveryError::Bounds(
                BoundsError::ByteLimitExceeded { .. }
            )
        ),
    ));
    let limit_above_cap = MAX_OWNERSHIP_CSV_BYTES
        .checked_add(1)
        .ok_or("hard bound overflow")?;
    assert!(matches!(
        prepare_private_ownership_export(
            &complete,
            &over_assignments,
            authorization(),
            limits(limit_above_cap)?,
        ),
        Err(crate::report::csv::ownership::OwnershipDeliveryError::Csv(
            OwnershipCsvError::OutputTooLarge
        )),
    ));
    Ok(())
}
#[test]
fn share_safe_export_preflight_applies_requested_limits_before_publication()
-> Result<(), Box<dyn Error>> {
    let key = resource_key("111111111111", "i-1")?;
    let complete = view(&key, SectionStatus::Complete)?;
    let owners = [(&key, Some("team-a"))];
    let report = crate::report::redaction::share_view_with_ownership(
        &complete,
        &crate::report::redaction::RedactionPolicy::new(&[], &[], &[]),
        &owners,
    )?;
    let output_len = OWNERSHIP_CSV_HEADER.len() + "i-1,team-a,resolved,complete\r\n".len();
    let exact = crate::report::csv::ownership::prepare_share_safe_ownership_export(
        &report,
        limits(output_len)?,
    )?;
    assert_eq!(prepared_bytes(&exact)?.len(), output_len);
    let too_small = limits(output_len.checked_sub(1).ok_or("empty CSV output")?)?;
    assert!(matches!(
        crate::report::csv::ownership::prepare_share_safe_ownership_export(&report, too_small),
        Err(
            crate::report::csv::ownership::OwnershipDeliveryError::Bounds(
                BoundsError::ByteLimitExceeded { .. }
            )
        ),
    ));
    let no_files = OutputLimits::new(u128::try_from(MAX_OWNERSHIP_CSV_BYTES)?, 0);
    assert!(matches!(
        crate::report::csv::ownership::prepare_share_safe_ownership_export(&report, no_files),
        Err(
            crate::report::csv::ownership::OwnershipDeliveryError::Bounds(
                BoundsError::FileLimitExceeded { .. }
            )
        ),
    ));
    Ok(())
}

#[test]
fn assignment_for_foreign_identity_is_rejected_without_a_row() -> Result<(), Box<dyn Error>> {
    let observed = resource_key("111111111111", "i-1")?;
    let foreign = resource_key("222222222222", "i-1")?;
    let owner = OwnershipAssignment::resolved(&foreign, "team-a")?;
    let complete = view(&observed, SectionStatus::Complete)?;
    assert!(matches!(
        prepare_private_ownership_export(&complete, &[owner], authorization(), limits(1024)?),
        Err(crate::report::csv::ownership::OwnershipDeliveryError::Csv(
            OwnershipCsvError::UnmatchedAssignment
        )),
    ));
    Ok(())
}
