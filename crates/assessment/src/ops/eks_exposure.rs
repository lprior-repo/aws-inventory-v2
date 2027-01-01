use self::decision::{ExposureDecision, classify_exposure, date_on_or_before, date_precedes};
use super::calendar::CalendarDate;
use super::eks_lifecycle::{EksMilestone, EksVersion};
use super::maintenance_calendar::MAX_CALENDAR_ENTRIES;
#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum EksExposureUnknownReason {
    #[cfg_attr(flux, flux::variant(EksExposureUnknownReason[0]))]
    VersionNotInCalendar,
    #[cfg_attr(flux, flux::variant(EksExposureUnknownReason[1]))]
    AmbiguousCalendarVersion,
    #[cfg_attr(flux, flux::variant(EksExposureUnknownReason[2]))]
    CalendarLimitExceeded,
    #[cfg_attr(flux, flux::variant(EksExposureUnknownReason[3]))]
    InvalidSupportWindow,
    #[cfg_attr(flux, flux::variant(EksExposureUnknownReason[4]))]
    IncompleteSupportCalendar,
    #[cfg_attr(flux, flux::variant(EksExposureUnknownReason[5]))]
    ReleaseDateUnavailable,
    #[cfg_attr(flux, flux::variant(EksExposureUnknownReason[6]))]
    VersionNotYetReleased,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(phase: int))]
pub enum EksExposure {
    #[cfg_attr(flux, flux::variant((CalendarDate) -> EksExposure[0]))]
    StandardSupport { standard_support_end: CalendarDate },
    #[cfg_attr(flux, flux::variant((CalendarDate, CalendarDate) -> EksExposure[1]))]
    ExtendedSupport {
        standard_support_end: CalendarDate,
        extended_support_end: CalendarDate,
    },
    #[cfg_attr(flux, flux::variant((CalendarDate, CalendarDate) -> EksExposure[2]))]
    EndOfSupport {
        standard_support_end: CalendarDate,
        extended_support_end: CalendarDate,
    },
    #[cfg_attr(flux, flux::variant((EksExposureUnknownReason) -> EksExposure[3]))]
    Unknown(EksExposureUnknownReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct EksExposureDates {
    pub release_date: Option<CalendarDate>,
    pub standard_support_end: Option<CalendarDate>,
    pub extended_support_end: Option<CalendarDate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct EksExposureAssessment {
    pub exposure: EksExposure,
    pub dates: EksExposureDates,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(
        decision: ExposureDecision,
        standard_support_end: CalendarDate,
        extended_support_end: Option<CalendarDate>,
    ) -> EksExposure[
        if decision == ExposureDecision::StandardSupport {
            0
        } else if decision == ExposureDecision::ExtendedSupport {
            if extended_support_end is Some { 1 } else { 3 }
        } else if decision == ExposureDecision::EndOfSupport {
            if extended_support_end is Some { 2 } else { 3 }
        } else {
            3
        }
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (decision, result) {
        (ExposureDecision::StandardSupport, EksExposure::StandardSupport {
            standard_support_end: returned_standard_end,
        }) => returned_standard_end == standard_support_end,
        (ExposureDecision::ExtendedSupport, EksExposure::ExtendedSupport {
            standard_support_end: returned_standard_end,
            extended_support_end: returned_extended_end,
        }) => returned_standard_end == standard_support_end
            && extended_support_end == Some(returned_extended_end),
        (ExposureDecision::ExtendedSupport, EksExposure::Unknown(
            EksExposureUnknownReason::IncompleteSupportCalendar,
        )) => extended_support_end.is_none(),
        (ExposureDecision::EndOfSupport, EksExposure::EndOfSupport {
            standard_support_end: returned_standard_end,
            extended_support_end: returned_extended_end,
        }) => returned_standard_end == standard_support_end
            && extended_support_end == Some(returned_extended_end),
        (ExposureDecision::EndOfSupport, EksExposure::Unknown(
            EksExposureUnknownReason::IncompleteSupportCalendar,
        )) => extended_support_end.is_none(),
        (ExposureDecision::VersionNotInCalendar, EksExposure::Unknown(
            EksExposureUnknownReason::VersionNotInCalendar,
        )) => true,
        (ExposureDecision::AmbiguousCalendarVersion, EksExposure::Unknown(
            EksExposureUnknownReason::AmbiguousCalendarVersion,
        )) => true,
        (ExposureDecision::CalendarLimitExceeded, EksExposure::Unknown(
            EksExposureUnknownReason::CalendarLimitExceeded,
        )) => true,
        (ExposureDecision::InvalidSupportWindow, EksExposure::Unknown(
            EksExposureUnknownReason::InvalidSupportWindow,
        )) => true,
        (ExposureDecision::IncompleteSupportCalendar, EksExposure::Unknown(
            EksExposureUnknownReason::IncompleteSupportCalendar,
        )) => true,
        _ => false,
    },
))]
fn exposure_from_decision(
    decision: ExposureDecision,
    standard_support_end: CalendarDate,
    extended_support_end: Option<CalendarDate>,
) -> EksExposure {
    match decision {
        ExposureDecision::StandardSupport => EksExposure::StandardSupport {
            standard_support_end,
        },
        ExposureDecision::ExtendedSupport => match extended_support_end {
            Some(present_extended_support_end) => EksExposure::ExtendedSupport {
                standard_support_end,
                extended_support_end: present_extended_support_end,
            },
            None => EksExposure::Unknown(EksExposureUnknownReason::IncompleteSupportCalendar),
        },
        ExposureDecision::EndOfSupport => match extended_support_end {
            Some(present_extended_support_end) => EksExposure::EndOfSupport {
                standard_support_end,
                extended_support_end: present_extended_support_end,
            },
            None => EksExposure::Unknown(EksExposureUnknownReason::IncompleteSupportCalendar),
        },
        ExposureDecision::VersionNotInCalendar => {
            EksExposure::Unknown(EksExposureUnknownReason::VersionNotInCalendar)
        }
        ExposureDecision::AmbiguousCalendarVersion => {
            EksExposure::Unknown(EksExposureUnknownReason::AmbiguousCalendarVersion)
        }
        ExposureDecision::CalendarLimitExceeded => {
            EksExposure::Unknown(EksExposureUnknownReason::CalendarLimitExceeded)
        }
        ExposureDecision::InvalidSupportWindow => {
            EksExposure::Unknown(EksExposureUnknownReason::InvalidSupportWindow)
        }
        ExposureDecision::IncompleteSupportCalendar => {
            EksExposure::Unknown(EksExposureUnknownReason::IncompleteSupportCalendar)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(
        cluster_version: &EksVersion,
        release_date: Option<CalendarDate>,
        milestones: &[EksMilestone][@length],
        assessment_date: CalendarDate,
    ) -> EksExposure{
        v: (length > 0 && length <= MAX_CALENDAR_ENTRIES) || v == 3
    })
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    milestones.len() > MAX_CALENDAR_ENTRIES
        ==> result == EksExposure::Unknown(EksExposureUnknownReason::CalendarLimitExceeded),
    milestones.len() == 0
        ==> result == EksExposure::Unknown(EksExposureUnknownReason::VersionNotInCalendar),
    milestones.len() == 1
        && milestones[0].version() == *cluster_version
        && (match release_date {
            None => true,
            Some(_) => false,
        })
        ==> result == EksExposure::Unknown(EksExposureUnknownReason::ReleaseDateUnavailable),
    milestones.len() == 1
        && milestones[0].version() == *cluster_version
        && (match release_date {
            Some(release) => decision::date_on_or_before(
                release.year(),
                release.ordinal(),
                milestones[0].standard_end().date().year(),
                milestones[0].standard_end().date().ordinal(),
            ) && (match milestones[0].extended_end() {
                None => true,
                Some(end) => decision::date_precedes(
                    milestones[0].standard_end().date().year(),
                    milestones[0].standard_end().date().ordinal(),
                    end.date().year(),
                    end.date().ordinal(),
                ),
            }) && decision::date_on_or_before(
                release.year(),
                release.ordinal(),
                assessment_date.year(),
                assessment_date.ordinal(),
            ) && decision::date_on_or_before(
                assessment_date.year(),
                assessment_date.ordinal(),
                milestones[0].standard_end().date().year(),
                milestones[0].standard_end().date().ordinal(),
            ),
            None => false,
        })
        ==> result == EksExposure::StandardSupport {
            standard_support_end: *milestones[0].standard_end().date(),
        },
    milestones.len() == 1
        && milestones[0].version() == *cluster_version
        && (match release_date {
            Some(release) => decision::date_on_or_before(
                release.year(),
                release.ordinal(),
                milestones[0].standard_end().date().year(),
                milestones[0].standard_end().date().ordinal(),
            ) && (match milestones[0].extended_end() {
                None => true,
                Some(end) => decision::date_precedes(
                    milestones[0].standard_end().date().year(),
                    milestones[0].standard_end().date().ordinal(),
                    end.date().year(),
                    end.date().ordinal(),
                ),
            }) && !decision::date_on_or_before(
                release.year(),
                release.ordinal(),
                assessment_date.year(),
                assessment_date.ordinal(),
            ),
            None => false,
        })
        ==> result == EksExposure::Unknown(EksExposureUnknownReason::VersionNotYetReleased),
))]
#[must_use]
pub fn assess_eks_exposure(
    cluster_version: &EksVersion,
    release_date: Option<CalendarDate>,
    milestones: &[EksMilestone],
    assessment_date: CalendarDate,
) -> EksExposure {
    if !decision::calendar_within_limit(milestones.len()) {
        return exposure_from_decision(
            classify_exposure(0, false, true, false, false, false),
            assessment_date,
            None,
        );
    }
    if milestones.is_empty() {
        return exposure_from_decision(
            ExposureDecision::VersionNotInCalendar,
            assessment_date,
            None,
        );
    }
    let mut matches = milestones
        .iter()
        .filter(|milestone| milestone.version() == *cluster_version);
    let Some(milestone) = matches.next() else {
        return exposure_from_decision(
            ExposureDecision::VersionNotInCalendar,
            assessment_date,
            None,
        );
    };
    if matches.next().is_some() {
        return exposure_from_decision(
            ExposureDecision::AmbiguousCalendarVersion,
            assessment_date,
            None,
        );
    }

    let standard_support_end = *milestone.standard_end().date();
    let extended_support_end = milestone.extended_end().map(|end| *end.date());
    let Some(present_release_date) = release_date else {
        return EksExposure::Unknown(EksExposureUnknownReason::ReleaseDateUnavailable);
    };
    let support_window_valid = date_on_or_before(
        present_release_date.year(),
        present_release_date.ordinal(),
        standard_support_end.year(),
        standard_support_end.ordinal(),
    ) && extended_support_end.is_none_or(|end| {
        date_precedes(
            standard_support_end.year(),
            standard_support_end.ordinal(),
            end.year(),
            end.ordinal(),
        )
    });
    if !support_window_valid {
        return exposure_from_decision(
            ExposureDecision::InvalidSupportWindow,
            standard_support_end,
            extended_support_end,
        );
    }
    if !date_on_or_before(
        present_release_date.year(),
        present_release_date.ordinal(),
        assessment_date.year(),
        assessment_date.ordinal(),
    ) {
        return EksExposure::Unknown(EksExposureUnknownReason::VersionNotYetReleased);
    }
    let phase = classify_exposure(
        1,
        true,
        support_window_valid,
        date_on_or_before(
            assessment_date.year(),
            assessment_date.ordinal(),
            standard_support_end.year(),
            standard_support_end.ordinal(),
        ),
        extended_support_end.is_some(),
        extended_support_end.is_some_and(|end| {
            date_on_or_before(
                assessment_date.year(),
                assessment_date.ordinal(),
                end.year(),
                end.ordinal(),
            )
        }),
    );
    exposure_from_decision(phase, standard_support_end, extended_support_end)
}

#[must_use]
pub fn assess_eks_exposure_with_dates(
    cluster_version: &EksVersion,
    release_date: Option<CalendarDate>,
    milestones: &[EksMilestone],
    assessment_date: CalendarDate,
) -> EksExposureAssessment {
    let exposure = assess_eks_exposure(cluster_version, release_date, milestones, assessment_date);
    let (standard_support_end, extended_support_end) =
        if decision::calendar_within_limit(milestones.len()) {
            let mut matching = milestones
                .iter()
                .filter(|milestone| milestone.version() == *cluster_version);
            match matching.next() {
                Some(milestone) if matching.next().is_none() => (
                    Some(*milestone.standard_end().date()),
                    milestone.extended_end().map(|end| *end.date()),
                ),
                _ => (None, None),
            }
        } else {
            (None, None)
        };
    EksExposureAssessment {
        exposure,
        dates: EksExposureDates {
            release_date,
            standard_support_end,
            extended_support_end,
        },
    }
}
