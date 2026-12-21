use super::owner::{OperationalOwner, OperationalOwnerStatus};
use super::report::CoverageClass;
use super::u02::OwnerId;
use super::u03::CandidateOrigin;
use crate::maps::inherited_ownership::InheritedOwnershipView;

mod decision;

pub(super) fn coverage_asset_admitted(eligible: bool, deployed: bool) -> bool {
    decision::coverage_denominator_admitted(eligible, deployed)
}

pub(super) fn classify(
    view: Option<&InheritedOwnershipView>,
) -> (CoverageClass, Option<OwnerId>) {
    let Some(view) = view else {
        return (CoverageClass::Unavailable, None);
    };
    let owner = OperationalOwner::new(view.outcome());
    match owner.status() {
        OperationalOwnerStatus::Assigned => {
            let Some(selected) = owner.selected() else {
                return (CoverageClass::Unavailable, None);
            };
            let direct = selected.origin() == CandidateOrigin::Direct;
            let code = decision::coverage_class_code(decision::OPERATIONAL_ASSIGNED, direct);
            if decision::coverage_team_group_admitted(code) {
                (class_from_code(code), Some(selected.owner().to_owned()))
            } else {
                (CoverageClass::Unavailable, None)
            }
        }
        OperationalOwnerStatus::Unowned => (
            class_from_code(decision::coverage_class_code(
                decision::OPERATIONAL_UNOWNED,
                false,
            )),
            None,
        ),
        OperationalOwnerStatus::Conflicting => (
            class_from_code(decision::coverage_class_code(
                decision::OPERATIONAL_CONFLICTING,
                false,
            )),
            None,
        ),
        OperationalOwnerStatus::NotAssigned => (
            class_from_code(decision::coverage_class_code(
                decision::OPERATIONAL_NOT_ASSIGNED,
                false,
            )),
            None,
        ),
        OperationalOwnerStatus::Unknown => (
            class_from_code(decision::coverage_class_code(
                decision::OPERATIONAL_UNKNOWN,
                false,
            )),
            None,
        ),
    }
}

pub(super) fn coverage_asset_admitted(eligible: bool, deployed: bool) -> bool {
    decision::coverage_denominator_admitted(eligible, deployed)
}

fn class_from_code(code: u8) -> CoverageClass {
    match code {
        decision::COVERAGE_KNOWN => CoverageClass::Known,
        decision::COVERAGE_INFERRED => CoverageClass::Inferred,
        decision::COVERAGE_CONFLICTING => CoverageClass::Conflicting,
        decision::COVERAGE_UNMAPPED => CoverageClass::Unmapped,
        decision::COVERAGE_UNAVAILABLE => CoverageClass::Unavailable,
        decision::COVERAGE_NOT_ASSIGNED => CoverageClass::NotAssigned,
        _ => CoverageClass::Unavailable,
    }
}
