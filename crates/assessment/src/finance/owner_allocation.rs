#[path = "owner_allocation/decision.rs"]
pub mod decision;

use std::collections::{HashMap, HashSet};

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Assigned,
    Unassigned,
    Unknown,
    Conflicting,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerResolution<'a> {
    Resolved { owner: &'a str, team: &'a str },
    Unowned,
    Unknown,
    Conflicting,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line<'a> {
    pub resource_id: &'a str,
    pub ownership: OwnerResolution<'a>,
    pub application: Option<&'a str>,
    pub amount_cents: i64,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn classify_spec(line: &Line<'_>) -> Disposition {
        let (owner, team, unowned, unknown, conflicting) = match line.ownership {
            OwnerResolution::Resolved { owner, team } => (owner, team, false, false, false),
            OwnerResolution::Unowned => ("", "", true, false, false),
            OwnerResolution::Unknown => ("", "", false, true, false),
            OwnerResolution::Conflicting => ("", "", false, false, true),
        };
        let code = decision::disposition_spec(owner, team, unowned, unknown, conflicting);
        if code == 0 { Disposition::Assigned }
        else if code == 1 { Disposition::Unassigned }
        else if code == 2 { Disposition::Unknown }
        else { Disposition::Conflicting }
    }

    pub open spec fn application_key_spec<'a>(
        line: &Line<'a>,
        disposition: Disposition,
    ) -> Option<&'a str> {
        if disposition == Disposition::Assigned { line.application } else { None }
    }

    pub open spec fn team_key_spec<'a>(
        line: &Line<'a>,
        disposition: Disposition,
    ) -> Option<&'a str> {
        match (disposition, line.ownership) {
            (Disposition::Assigned, OwnerResolution::Resolved { team, .. }) => Some(team),
            _ => None,
        }
    }

    pub open spec fn optional_text_eq(left: Option<&str>, right: Option<&str>) -> bool {
        match (left, right) {
            (None, None) => true,
            (Some(left), Some(right)) => left@ == right@,
            _ => false,
        }
    }
}

impl<'a> Line<'a> {
    new_from_fields!(pub (
        resource_id: &'a str,
        ownership: OwnerResolution<'a>,
        application: Option<&'a str>,
        amount_cents: i64,
    ));
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(line),))]
#[must_use]
pub fn classify(line: &Line<'_>) -> Disposition {
    let (owner, team, unowned, unknown, conflicting) = match line.ownership {
        OwnerResolution::Resolved { owner, team } => (owner, team, false, false, false),
        OwnerResolution::Unowned => ("", "", true, false, false),
        OwnerResolution::Unknown => ("", "", false, true, false),
        OwnerResolution::Conflicting => ("", "", false, false, true),
    };
    match decision::disposition_code(owner, team, unowned, unknown, conflicting) {
        0 => Disposition::Assigned,
        1 => Disposition::Unassigned,
        2 => Disposition::Unknown,
        _ => Disposition::Conflicting,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationTotal<'a> {
    pub application: Option<&'a str>,
    pub team: Option<&'a str>,
    pub disposition: Disposition,
    pub total_cents: i64,
    pub line_count: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.disposition == classify_spec(line),
    optional_text_eq(
        result.application,
        application_key_spec(line, classify_spec(line)),
    ),
    optional_text_eq(
        result.team,
        team_key_spec(line, classify_spec(line)),
    ),
    result.total_cents == line.amount_cents,
    result.line_count == 1,
))]
#[must_use]
pub fn total_for_line<'a>(line: &Line<'a>) -> ApplicationTotal<'a> {
    let disposition = classify(line);
    let (application, team) = match (disposition, line.ownership) {
        (Disposition::Assigned, OwnerResolution::Resolved { team, .. }) => {
            (line.application, Some(team))
        }
        _ => (None, None),
    };
    ApplicationTotal {
        application,
        team,
        disposition,
        total_cents: line.amount_cents,
        line_count: 1,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AllocationError<'a> {
    DuplicateResource(&'a str),
    InvalidResource(&'a str),
    Overflow,
}

struct AllocationAccumulator<'a> {
    application: Option<&'a str>,
    team: Option<&'a str>,
    disposition: Disposition,
    total_cents: i128,
    line_count: usize,
}

pub fn allocate<'a>(lines: &[Line<'a>]) -> Result<Vec<ApplicationTotal<'a>>, AllocationError<'a>> {
    let mut totals: Vec<AllocationAccumulator<'a>> = Vec::new();
    let mut positions: HashMap<(Option<&'a str>, Option<&'a str>, u8), usize> = HashMap::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for line in lines {
        if line.resource_id.is_empty() {
            return Err(AllocationError::InvalidResource(line.resource_id));
        }
        if !seen.insert(line.resource_id) {
            return Err(AllocationError::DuplicateResource(line.resource_id));
        }
        let projected = total_for_line(line);
        let group = (
            projected.application,
            projected.team,
            disposition_rank(projected.disposition),
        );
        let amount_cents = projected.total_cents;
        match positions
            .get(&group)
            .and_then(|position| totals.get_mut(*position))
        {
            Some(total) => {
                total.total_cents =
                    decision::checked_add_wide_cents(total.total_cents, amount_cents)
                        .ok_or(AllocationError::Overflow)?;
                total.line_count = total
                    .line_count
                    .checked_add(1)
                    .ok_or(AllocationError::Overflow)?;
            }
            None => {
                positions.insert(group, totals.len());
                totals.push(AllocationAccumulator {
                    application: projected.application,
                    team: projected.team,
                    disposition: projected.disposition,
                    total_cents: i128::from(projected.total_cents),
                    line_count: projected.line_count,
                });
            }
        }
    }
    let mut inner_totals = totals
        .into_iter()
        .map(|total| {
            Ok(ApplicationTotal {
                application: total.application,
                team: total.team,
                disposition: total.disposition,
                total_cents: decision::narrow_cents(total.total_cents)
                    .ok_or(AllocationError::Overflow)?,
                line_count: total.line_count,
            })
        })
        .collect::<Result<Vec<_>, AllocationError<'a>>>()?;
    inner_totals.sort_by(|left, right| {
        left.application
            .cmp(&right.application)
            .then_with(|| left.team.cmp(&right.team))
            .then_with(|| {
                disposition_rank(left.disposition).cmp(&disposition_rank(right.disposition))
            })
    });
    Ok(inner_totals)
}

fn disposition_rank(disposition: Disposition) -> u8 {
    match disposition {
        Disposition::Assigned => 0,
        Disposition::Unassigned => 1,
        Disposition::Unknown => 2,
        Disposition::Conflicting => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocation_scales_to_100k_unique_lines() -> Result<(), String> {
        const LINES: usize = 100_000;
        let resources: Vec<String> = (0..LINES).map(|index| format!("r-{index:06}")).collect();
        let applications: Vec<String> = (0..LINES)
            .rev()
            .map(|index| format!("app-{index:06}"))
            .collect();
        let mut resolved = false;
        let lines: Vec<Line<'_>> = resources
            .iter()
            .zip(&applications)
            .map(|(resource, application)| {
                resolved = !resolved;
                let ownership = if resolved {
                    OwnerResolution::Resolved {
                        owner: "owner-a",
                        team: "team-a",
                    }
                } else {
                    OwnerResolution::Unowned
                };
                Line::new(resource, ownership, Some(application), 1)
            })
            .collect();
        let started = std::time::Instant::now();
        let totals = allocate(&lines).map_err(|error| format!("{error:?}"))?;
        let elapsed = started.elapsed();
        eprintln!("allocate over {LINES} lines took {elapsed:?}");
        let counted = totals
            .iter()
            .try_fold(0usize, |sum, total| sum.checked_add(total.line_count));
        if counted != Some(LINES) || totals.len() != 50_001 {
            return Err(format!("{counted:?} lines in {} totals", totals.len()));
        }
        let Some((unassigned, assigned)) = totals.split_first() else {
            return Err("no totals".to_owned());
        };
        if unassigned.application.is_some() || unassigned.line_count != 50_000 {
            return Err(format!("unexpected first total {unassigned:?}"));
        }
        if !assigned
            .array_windows::<2>()
            .all(|[left, right]| left.application < right.application)
        {
            return Err("assigned totals are not sorted by application".to_owned());
        }
        if elapsed >= std::time::Duration::from_secs(20) {
            return Err(format!("allocation took {elapsed:?}"));
        }
        Ok(())
    }

    #[test]
    fn duplicate_resource_after_many_lines_still_rejects() {
        let lines = [
            Line::new("unique", OwnerResolution::Unknown, None, 1),
            Line::new("other", OwnerResolution::Unknown, None, 1),
            Line::new("unique", OwnerResolution::Unknown, None, 1),
        ];
        assert_eq!(
            allocate(&lines),
            Err(AllocationError::DuplicateResource("unique"))
        );
    }

    #[test]
    fn partial_resolved_owner_is_unassigned() {
        let row = Line::new(
            "r1",
            OwnerResolution::Resolved {
                owner: "owner-a",
                team: "",
            },
            Some("app-a"),
            11,
        );
        assert_eq!(classify(&row), Disposition::Unassigned);
        let totals = allocate(&[row]).unwrap();
        assert_eq!(totals[0].total_cents, 11);
        assert_eq!(totals[0].application, None);
    }

    #[test]
    fn resolved_owner_maps_to_application_and_team_spend_deterministically() {
        let rows = [
            Line::new(
                "r1",
                OwnerResolution::Resolved {
                    owner: "owner-a",
                    team: "team-a",
                },
                Some("app-a"),
                170,
            ),
            Line::new(
                "r2",
                OwnerResolution::Resolved {
                    owner: "owner-a",
                    team: "team-a",
                },
                Some("app-a"),
                55,
            ),
            Line::new(
                "r3",
                OwnerResolution::Resolved {
                    owner: "owner-b",
                    team: "team-b",
                },
                Some("app-b"),
                20,
            ),
        ];
        let first = allocate(&rows).expect("fixture allocates");
        assert_eq!(first, allocate(&rows).expect("repeat output matches"));
        assert_eq!(first.len(), 2);
        assert_eq!(first[0].application, Some("app-a"));
        assert_eq!(first[0].team, Some("team-a"));
        assert_eq!(first[0].total_cents, 225);
        assert_eq!(first[1].application, Some("app-b"));
        assert_eq!(first[1].team, Some("team-b"));
        assert_eq!(first[1].total_cents, 20);
    }

    #[test]
    fn unowned_after_success_retains_unallocated_amount_then_recovers() {
        let accepted = [Line::new(
            "r1",
            OwnerResolution::Resolved {
                owner: "owner-a",
                team: "team-a",
            },
            Some("app-a"),
            17,
        )];
        let prior = allocate(&accepted).expect("valid first call");
        let adverse = [Line::new("r2", OwnerResolution::Unowned, Some("app-a"), 29)];
        let result = allocate(&adverse).expect("unowned charge retained");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].application, None);
        assert_eq!(result[0].team, None);
        assert_eq!(result[0].disposition, Disposition::Unassigned);
        assert_eq!(result[0].total_cents, 29);
        assert_eq!(allocate(&accepted).expect("successful recovery"), prior);
    }

    #[test]
    fn unknown_and_conflicting_evidence_are_not_reported_as_unowned() {
        let rows = [
            Line::new("r1", OwnerResolution::Unknown, Some("app-a"), 31),
            Line::new("r2", OwnerResolution::Conflicting, Some("app-a"), 47),
        ];
        let totals = allocate(&rows).expect("evidence preserved");
        assert_eq!(totals.len(), 2);
        assert_eq!(totals[0].disposition, Disposition::Unknown);
        assert_eq!(totals[0].total_cents, 31);
        assert_eq!(totals[1].disposition, Disposition::Conflicting);
        assert_eq!(totals[1].total_cents, 47);
        assert!(
            totals
                .iter()
                .all(|total| total.application.is_none() && total.team.is_none())
        );
    }

    #[test]
    fn duplicate_resource_rejection_after_success_does_not_publish_or_poison() {
        let good = [Line::new(
            "r1",
            OwnerResolution::Resolved {
                owner: "owner-a",
                team: "team-a",
            },
            Some("app-a"),
            7,
        )];
        let before = allocate(&good).expect("valid first call");
        let ambiguous = [
            Line::new(
                "r1",
                OwnerResolution::Resolved {
                    owner: "owner-a",
                    team: "team-a",
                },
                Some("app-a"),
                7,
            ),
            Line::new(
                "r1",
                OwnerResolution::Resolved {
                    owner: "owner-b",
                    team: "team-b",
                },
                Some("app-b"),
                9,
            ),
        ];
        assert_eq!(
            allocate(&ambiguous),
            Err(AllocationError::DuplicateResource("r1"))
        );
        assert_eq!(allocate(&good).expect("recovery"), before);
    }

    #[test]
    fn representable_signed_totals_are_permutation_independent() {
        for (amounts, expected) in [
            ([i64::MAX, 1, -1], i64::MAX),
            ([i64::MIN, -1, 1], i64::MIN),
            ([i64::MAX, 1, i64::MIN], 0),
        ] {
            let ownership = OwnerResolution::Resolved {
                owner: "owner",
                team: "team",
            };
            let rows = [
                Line::new("r1", ownership, Some("app"), amounts[0]),
                Line::new("r2", ownership, Some("app"), amounts[1]),
                Line::new("r3", ownership, Some("app"), amounts[2]),
            ];
            let want = Ok(vec![ApplicationTotal {
                application: Some("app"),
                team: Some("team"),
                disposition: Disposition::Assigned,
                total_cents: expected,
                line_count: 3,
            }]);
            for [a, b, c] in [
                [0, 1, 2],
                [0, 2, 1],
                [1, 0, 2],
                [1, 2, 0],
                [2, 0, 1],
                [2, 1, 0],
            ] {
                assert_eq!(
                    allocate(&[rows[a].clone(), rows[b].clone(), rows[c].clone()]),
                    want
                );
            }
        }
    }

    #[test]
    fn row_validation_precedes_final_total_range_check() {
        let rows = [
            Line::new("r1", OwnerResolution::Unknown, None, i64::MAX),
            Line::new("r2", OwnerResolution::Unknown, None, 1),
            Line::new("r1", OwnerResolution::Unknown, None, 0),
        ];
        assert_eq!(
            allocate(&rows),
            Err(AllocationError::DuplicateResource("r1"))
        );
        let invalid = [
            rows[0].clone(),
            rows[1].clone(),
            Line::new("", OwnerResolution::Unknown, None, 0),
        ];
        assert_eq!(
            allocate(&invalid),
            Err(AllocationError::InvalidResource(""))
        );
        let negative = [
            Line::new("r1", OwnerResolution::Unknown, None, i64::MIN),
            Line::new("r2", OwnerResolution::Unknown, None, -1),
        ];
        assert_eq!(allocate(&negative), Err(AllocationError::Overflow));
    }

    #[test]
    fn overflow_and_invalid_resource_are_errors_not_zero() {
        let overflow = [
            Line::new(
                "r1",
                OwnerResolution::Resolved {
                    owner: "a",
                    team: "x",
                },
                Some("app"),
                i64::MAX,
            ),
            Line::new(
                "r2",
                OwnerResolution::Resolved {
                    owner: "a",
                    team: "x",
                },
                Some("app"),
                1,
            ),
        ];
        assert_eq!(allocate(&overflow), Err(AllocationError::Overflow));
        let invalid = [Line::new("", OwnerResolution::Unowned, None, 9)];
        assert_eq!(
            allocate(&invalid),
            Err(AllocationError::InvalidResource(""))
        );
        assert!(allocate(&[]).expect("observed empty input").is_empty());
    }
}
