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

use inventory_assessment::finance::owner_allocation::{
    AllocationError, Disposition, Line, OwnerResolution, allocate,
};

fn line(
    resource_id: &'static str,
    ownership: OwnerResolution<'static>,
    application: Option<&'static str>,
    amount_cents: i64,
) -> Line<'static> {
    Line::new(resource_id, ownership, application, amount_cents)
}

fn missing_total() -> String {
    "missing expected total".to_owned()
}

fn check_eq<T: PartialEq + std::fmt::Debug>(
    actual: T,
    expected: T,
    label: &'static str,
) -> Result<(), String> {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{label}: expected {expected:?}, actual {actual:?}"))
    }
}

#[test]
fn partial_resolved_ownership_does_not_claim_a_team() -> Result<(), String> {
    let fixture = [line(
        "r1",
        OwnerResolution::Resolved {
            owner: "owner-a",
            team: "",
        },
        Some("app-a"),
        23,
    )];
    let result = allocate(&fixture).map_err(|error| format!("{error:?}"))?;
    check_eq(result.len(), 1, "partial result length")?;
    let total = result.first().ok_or_else(missing_total)?;
    check_eq(total.application, None, "partial application")?;
    check_eq(total.team, None, "partial team")?;
    check_eq(
        total.disposition,
        Disposition::Unassigned,
        "partial disposition",
    )?;
    check_eq(total.total_cents, 23, "partial amount")?;
    Ok(())
}

#[test]
fn resolved_owner_without_application_keeps_known_team_allocation() -> Result<(), String> {
    let fixture = [
        line(
            "r1",
            OwnerResolution::Resolved {
                owner: "owner-a",
                team: "team-a",
            },
            None,
            23,
        ),
        line("r2", OwnerResolution::Unowned, None, 7),
    ];
    let result = allocate(&fixture).map_err(|error| format!("{error:?}"))?;
    check_eq(result.len(), 2, "optional application result length")?;
    let assigned = result
        .iter()
        .find(|total| total.disposition == Disposition::Assigned)
        .ok_or_else(missing_total)?;
    let unallocated = result
        .iter()
        .find(|total| total.disposition == Disposition::Unassigned)
        .ok_or_else(missing_total)?;
    check_eq(assigned.application, None, "assigned application")?;
    check_eq(assigned.team, Some("team-a"), "assigned team")?;
    check_eq(assigned.total_cents, 23, "assigned amount")?;
    check_eq(unallocated.application, None, "unallocated application")?;
    check_eq(unallocated.team, None, "unallocated team")?;
    check_eq(unallocated.total_cents, 7, "unallocated amount")?;
    Ok(())
}

#[test]
fn resolved_owners_produce_application_and_team_totals() -> Result<(), String> {
    let fixture = [
        line(
            "r1",
            OwnerResolution::Resolved {
                owner: "owner-a",
                team: "team-a",
            },
            Some("app-a"),
            170,
        ),
        line(
            "r2",
            OwnerResolution::Resolved {
                owner: "owner-a",
                team: "team-a",
            },
            Some("app-a"),
            55,
        ),
        line(
            "r3",
            OwnerResolution::Resolved {
                owner: "owner-b",
                team: "team-b",
            },
            Some("app-b"),
            20,
        ),
    ];
    let first = allocate(&fixture).map_err(|error| format!("{error:?}"))?;
    let repeated = allocate(&fixture).map_err(|error| format!("{error:?}"))?;
    check_eq(&first, &repeated, "repeat allocation")?;
    check_eq(first.len(), 2, "resolved result length")?;
    let app_a = first.first().ok_or_else(missing_total)?;
    check_eq(app_a.application, Some("app-a"), "app-a application")?;
    check_eq(app_a.team, Some("team-a"), "app-a team")?;
    check_eq(app_a.total_cents, 225, "app-a amount")?;
    check_eq(
        app_a.disposition,
        Disposition::Assigned,
        "app-a disposition",
    )?;
    let app_b = first.get(1).ok_or_else(missing_total)?;
    check_eq(app_b.application, Some("app-b"), "app-b application")?;
    check_eq(app_b.team, Some("team-b"), "app-b team")?;
    check_eq(app_b.total_cents, 20, "app-b amount")?;
    Ok(())
}

#[test]
fn no_ownership_after_success_goes_to_unallocated_without_stale_success() -> Result<(), String> {
    let good = [line(
        "r1",
        OwnerResolution::Resolved {
            owner: "owner-a",
            team: "team-a",
        },
        Some("app-a"),
        17,
    )];
    let prior = allocate(&good).map_err(|error| format!("{error:?}"))?;
    let unowned = [line("r2", OwnerResolution::Unowned, Some("app-a"), 29)];
    let result = allocate(&unowned).map_err(|error| format!("{error:?}"))?;
    check_eq(result.len(), 1, "unowned result length")?;
    let total = result.first().ok_or_else(missing_total)?;
    check_eq(total.application, None, "unowned application")?;
    check_eq(total.team, None, "unowned team")?;
    check_eq(total.total_cents, 29, "unowned amount")?;
    check_eq(
        total.disposition,
        Disposition::Unassigned,
        "unowned disposition",
    )?;
    let recovered = allocate(&good).map_err(|error| format!("{error:?}"))?;
    check_eq(&recovered, &prior, "recovered allocation")?;
    Ok(())
}

#[test]
fn unknown_and_conflicting_evidence_are_not_classified_as_unowned() -> Result<(), String> {
    let fixture = [
        line("r1", OwnerResolution::Unknown, Some("app-a"), 31),
        line("r2", OwnerResolution::Conflicting, Some("app-a"), 47),
    ];
    let result = allocate(&fixture).map_err(|error| format!("{error:?}"))?;
    check_eq(result.len(), 2, "unknown/conflicting result length")?;
    let unknown = result.first().ok_or_else(missing_total)?;
    check_eq(unknown.application, None, "unknown application")?;
    check_eq(unknown.team, None, "unknown team")?;
    check_eq(
        unknown.disposition,
        Disposition::Unknown,
        "unknown disposition",
    )?;
    check_eq(unknown.total_cents, 31, "unknown amount")?;
    let conflicting = result.get(1).ok_or_else(missing_total)?;
    check_eq(conflicting.application, None, "conflicting application")?;
    check_eq(conflicting.team, None, "conflicting team")?;
    check_eq(
        conflicting.disposition,
        Disposition::Conflicting,
        "conflicting disposition",
    )?;
    check_eq(conflicting.total_cents, 47, "conflicting amount")?;
    Ok(())
}

#[test]
fn conflicting_owner_is_ambiguous_and_duplicate_resources_reject() -> Result<(), String> {
    let conflict = [line("r1", OwnerResolution::Conflicting, Some("app-a"), 13)];
    let result = allocate(&conflict).map_err(|error| format!("{error:?}"))?;
    let total = result.first().ok_or_else(missing_total)?;
    check_eq(total.application, None, "conflict application")?;
    check_eq(
        total.disposition,
        Disposition::Conflicting,
        "conflict disposition",
    )?;
    check_eq(total.total_cents, 13, "conflict amount")?;

    let ambiguous = [
        line(
            "r1",
            OwnerResolution::Resolved {
                owner: "owner-a",
                team: "team-a",
            },
            Some("app-a"),
            7,
        ),
        line(
            "r1",
            OwnerResolution::Resolved {
                owner: "owner-b",
                team: "team-b",
            },
            Some("app-b"),
            9,
        ),
    ];
    check_eq(
        allocate(&ambiguous),
        Err(AllocationError::DuplicateResource("r1")),
        "duplicate resource rejection",
    )?;
    Ok(())
}
