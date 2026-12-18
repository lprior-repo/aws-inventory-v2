use super::MAX_CALENDAR_ENTRIES;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(phase: int))]
pub(crate) enum ExposureDecision {
    #[cfg_attr(flux, flux::variant(ExposureDecision[0]))]
    StandardSupport,
    #[cfg_attr(flux, flux::variant(ExposureDecision[1]))]
    ExtendedSupport,
    #[cfg_attr(flux, flux::variant(ExposureDecision[2]))]
    EndOfSupport,
    #[cfg_attr(flux, flux::variant(ExposureDecision[3]))]
    VersionNotInCalendar,
    #[cfg_attr(flux, flux::variant(ExposureDecision[4]))]
    AmbiguousCalendarVersion,
    #[cfg_attr(flux, flux::variant(ExposureDecision[5]))]
    CalendarLimitExceeded,
    #[cfg_attr(flux, flux::variant(ExposureDecision[6]))]
    InvalidSupportWindow,
    #[cfg_attr(flux, flux::variant(ExposureDecision[7]))]
    IncompleteSupportCalendar,
}

#[cfg_attr(flux, flux::sig(fn(calendar_len: usize) -> bool[calendar_len <= MAX_CALENDAR_ENTRIES]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_calendar_within_limit(calendar_len),
))]
pub(crate) fn calendar_within_limit(calendar_len: usize) -> bool {
    calendar_len <= MAX_CALENDAR_ENTRIES
}

#[cfg_attr(
    flux,
    flux::sig(fn(
        left_year: i32,
        left_ordinal: u16,
        right_year: i32,
        right_ordinal: u16,
    ) -> bool[
        left_year < right_year
            || (left_year == right_year && left_ordinal < right_ordinal)
    ])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_date_precedes(left_year, left_ordinal, right_year, right_ordinal),
))]
pub(crate) fn date_precedes(
    left_year: i32,
    left_ordinal: u16,
    right_year: i32,
    right_ordinal: u16,
) -> bool {
    left_year < right_year || (left_year == right_year && left_ordinal < right_ordinal)
}

#[cfg_attr(
    flux,
    flux::sig(fn(
        left_year: i32,
        left_ordinal: u16,
        right_year: i32,
        right_ordinal: u16,
    ) -> bool[
        left_year < right_year
            || (left_year == right_year && left_ordinal <= right_ordinal)
    ])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_date_on_or_before(left_year, left_ordinal, right_year, right_ordinal),
))]
pub(crate) fn date_on_or_before(
    left_year: i32,
    left_ordinal: u16,
    right_year: i32,
    right_ordinal: u16,
) -> bool {
    left_year < right_year || (left_year == right_year && left_ordinal <= right_ordinal)
}

#[cfg_attr(
    flux,
    flux::sig(fn(
        matching_count: usize,
        calendar_within_limit: bool,
        support_window_valid: bool,
        in_standard: bool,
        has_extended: bool,
        in_extended: bool,
    ) -> ExposureDecision[
        if !calendar_within_limit {
            5
        } else if matching_count == 0 {
            3
        } else if matching_count > 1 {
            4
        } else if !support_window_valid {
            6
        } else if in_standard {
            0
        } else if has_extended && in_extended {
            1
        } else if has_extended {
            2
        } else {
            7
        }
    ])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_classify_exposure(
        matching_count,
        calendar_within_limit,
        support_window_valid,
        in_standard,
        has_extended,
        in_extended,
    ),
    match result {
        ExposureDecision::StandardSupport => matching_count == 1
            && calendar_within_limit && support_window_valid && in_standard,
        ExposureDecision::ExtendedSupport => matching_count == 1
            && calendar_within_limit && support_window_valid && !in_standard
            && has_extended && in_extended,
        ExposureDecision::EndOfSupport => matching_count == 1
            && calendar_within_limit && support_window_valid && !in_standard
            && has_extended && !in_extended,
        ExposureDecision::VersionNotInCalendar => calendar_within_limit && matching_count == 0,
        ExposureDecision::AmbiguousCalendarVersion => calendar_within_limit && matching_count > 1,
        ExposureDecision::CalendarLimitExceeded => !calendar_within_limit,
        ExposureDecision::InvalidSupportWindow => matching_count == 1
            && calendar_within_limit && !support_window_valid,
        ExposureDecision::IncompleteSupportCalendar => matching_count == 1
            && calendar_within_limit && support_window_valid && !in_standard && !has_extended,
    },
))]
pub(crate) fn classify_exposure(
    matching_count: usize,
    calendar_within_limit: bool,
    support_window_valid: bool,
    in_standard: bool,
    has_extended: bool,
    in_extended: bool,
) -> ExposureDecision {
    if !calendar_within_limit {
        ExposureDecision::CalendarLimitExceeded
    } else if matching_count == 0 {
        ExposureDecision::VersionNotInCalendar
    } else if matching_count > 1 {
        ExposureDecision::AmbiguousCalendarVersion
    } else if !support_window_valid {
        ExposureDecision::InvalidSupportWindow
    } else if in_standard {
        ExposureDecision::StandardSupport
    } else if has_extended && in_extended {
        ExposureDecision::ExtendedSupport
    } else if has_extended {
        ExposureDecision::EndOfSupport
    } else {
        ExposureDecision::IncompleteSupportCalendar
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn spec_calendar_within_limit(calendar_len: usize) -> bool {
        calendar_len <= MAX_CALENDAR_ENTRIES
    }

    pub(crate) open spec fn spec_date_precedes(
        left_year: i32,
        left_ordinal: u16,
        right_year: i32,
        right_ordinal: u16,
    ) -> bool {
        left_year < right_year || (left_year == right_year && left_ordinal < right_ordinal)
    }

    pub(crate) open spec fn spec_date_on_or_before(
        left_year: i32,
        left_ordinal: u16,
        right_year: i32,
        right_ordinal: u16,
    ) -> bool {
        left_year < right_year || (left_year == right_year && left_ordinal <= right_ordinal)
    }

    pub(crate) open spec fn spec_classify_exposure(
        matching_count: usize,
        calendar_within_limit: bool,
        support_window_valid: bool,
        in_standard: bool,
        has_extended: bool,
        in_extended: bool,
    ) -> ExposureDecision {
        if !calendar_within_limit {
            ExposureDecision::CalendarLimitExceeded
        } else if matching_count == 0 {
            ExposureDecision::VersionNotInCalendar
        } else if matching_count > 1 {
            ExposureDecision::AmbiguousCalendarVersion
        } else if !support_window_valid {
            ExposureDecision::InvalidSupportWindow
        } else if in_standard {
            ExposureDecision::StandardSupport
        } else if has_extended && in_extended {
            ExposureDecision::ExtendedSupport
        } else if has_extended {
            ExposureDecision::EndOfSupport
        } else {
            ExposureDecision::IncompleteSupportCalendar
        }
    }

    proof fn calendar_length_limit_has_exact_inclusive_boundary() {
        assert(spec_calendar_within_limit(MAX_CALENDAR_ENTRIES));
        assert(!spec_calendar_within_limit((MAX_CALENDAR_ENTRIES + 1) as usize));
    }

    proof fn day_after_standard_support_is_extended_support() {
        let support_window_valid = spec_date_precedes(2031, 95, 2031, 200);
        let in_standard = spec_date_on_or_before(2031, 96, 2031, 95);
        let in_extended = spec_date_on_or_before(2031, 96, 2031, 200);
        assert(spec_classify_exposure(
            1,
            true,
            support_window_valid,
            in_standard,
            true,
            in_extended,
        ) == ExposureDecision::ExtendedSupport);
    }

    proof fn standard_support_boundary_is_standard() {
        let in_standard = spec_date_on_or_before(2031, 95, 2031, 95);
        assert(spec_classify_exposure(1, true, true, in_standard, true, true)
            == ExposureDecision::StandardSupport);
    }

    proof fn extended_support_boundary_is_inclusive() {
        let support_window_valid = spec_date_precedes(2031, 95, 2031, 200);
        let in_standard = spec_date_on_or_before(2031, 200, 2031, 95);
        let in_extended = spec_date_on_or_before(2031, 200, 2031, 200);
        assert(spec_classify_exposure(
            1,
            true,
            support_window_valid,
            in_standard,
            true,
            in_extended,
        ) == ExposureDecision::ExtendedSupport);
    }

    proof fn day_after_extended_support_is_end_of_support() {
        let support_window_valid = spec_date_precedes(2031, 95, 2031, 200);
        let in_standard = spec_date_on_or_before(2031, 201, 2031, 95);
        let in_extended = spec_date_on_or_before(2031, 201, 2031, 200);
        assert(spec_classify_exposure(
            1,
            true,
            support_window_valid,
            in_standard,
            true,
            in_extended,
        ) == ExposureDecision::EndOfSupport);
    }

    proof fn calendar_limit_precedes_version_matching_and_support_dates() {
        assert(spec_classify_exposure(0, false, true, true, true, true)
            == ExposureDecision::CalendarLimitExceeded);
        assert(spec_classify_exposure(1, false, false, false, true, false)
            == ExposureDecision::CalendarLimitExceeded);
        assert(spec_classify_exposure(2, false, true, true, true, true)
            == ExposureDecision::CalendarLimitExceeded);
    }

    proof fn no_match_precedes_duplicate_and_dates_within_valid_calendar() {
        assert(spec_classify_exposure(0, true, true, true, true, true)
            == ExposureDecision::VersionNotInCalendar);
    }

    proof fn duplicate_match_precedes_support_dates_within_valid_calendar() {
        assert(spec_classify_exposure(2, true, true, true, true, true)
            == ExposureDecision::AmbiguousCalendarVersion);
    }

    proof fn missing_version_is_not_supported_regardless_of_date() {
        let in_standard = spec_date_on_or_before(2031, 95, 2031, 95);
        let before_standard = spec_classify_exposure(0, true, true, in_standard, true, true);
        let after_support = spec_classify_exposure(0, true, true, false, true, false);
        assert(before_standard == ExposureDecision::VersionNotInCalendar);
        assert(after_support == ExposureDecision::VersionNotInCalendar);
    }

    proof fn unknown_calendar_version_is_not_supported() {
        let in_standard = spec_date_on_or_before(2031, 95, 2031, 95);
        assert(spec_classify_exposure(0, true, true, in_standard, true, in_standard)
            == ExposureDecision::VersionNotInCalendar);
    }
}
