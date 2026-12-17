#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldState {
    #[cfg_attr(flux, flux::variant(FieldState[0]))]
    Missing,
    #[cfg_attr(flux, flux::variant(FieldState[1]))]
    Empty,
    #[cfg_attr(flux, flux::variant(FieldState[2]))]
    TooLong,
    #[cfg_attr(flux, flux::variant(FieldState[3]))]
    Valid,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequiredField {
    LineItemType,
    BillingPeriodStartDate,
    UsageStart,
    UsageEnd,
    UsageAmount,
    Amount,
    Currency,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RequiredFields {
    pub(super) line_item_type: FieldState,
    pub(super) billing_period_start_date: FieldState,
    pub(super) usage_start: FieldState,
    pub(super) usage_end: FieldState,
    pub(super) usage_amount: FieldState,
    pub(super) amount: FieldState,
    pub(super) currency: FieldState,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RowFault {
    pub(super) row_number: usize,
    pub(super) field: RequiredField,
    pub(super) state: FieldState,
}

#[cfg_attr(
    flux,
    flux::sig(fn(present: bool, empty: bool, bytes: usize, maximum: usize) -> bool[
        present && !empty && bytes <= maximum
    ])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures
        valid == (present && !empty && bytes <= maximum),
    )
)]
pub(super) fn field_is_valid(
    present: bool,
    empty: bool,
    bytes: usize,
    maximum: usize,
) -> bool {
    present && !empty && bytes <= maximum
}

#[cfg_attr(
    flux,
    flux::sig(fn(present: bool, empty: bool, bytes: usize, maximum: usize) -> FieldState[
        if !present { 0 } else if empty { 1 } else if bytes > maximum { 2 } else { 3 }
    ])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(state => ensures
        state == if !present {
            FieldState::Missing
        } else if empty {
            FieldState::Empty
        } else if bytes > maximum {
            FieldState::TooLong
        } else {
            FieldState::Valid
        },
    )
)]
pub(super) fn classify_field(
    present: bool,
    empty: bool,
    bytes: usize,
    maximum: usize,
) -> FieldState {
    if field_is_valid(present, empty, bytes, maximum) {
        FieldState::Valid
    } else if !present {
        FieldState::Missing
    } else if empty {
        FieldState::Empty
    } else {
        FieldState::TooLong
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(fields: RequiredFields) -> bool[
        fields.line_item_type == FieldState::Valid
            && fields.billing_period_start_date == FieldState::Valid
            && fields.usage_start == FieldState::Valid
            && fields.usage_end == FieldState::Valid
            && fields.usage_amount == FieldState::Valid
            && fields.amount == FieldState::Valid
            && fields.currency == FieldState::Valid
    ])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures
        valid == required_fields_valid_spec(fields),
    )
)]
pub(super) fn required_fields_valid(fields: RequiredFields) -> bool {
    fields.line_item_type == FieldState::Valid
        && fields.billing_period_start_date == FieldState::Valid
        && fields.usage_start == FieldState::Valid
        && fields.usage_end == FieldState::Valid
        && fields.usage_amount == FieldState::Valid
        && fields.amount == FieldState::Valid
        && fields.currency == FieldState::Valid
}

#[cfg_attr(
    inventory_verus,
    verus_spec(fault => ensures
        fault.is_none() == required_fields_valid_spec(fields),
        fault.is_some() ==> fault.unwrap().row_number == row_number,
        fault.is_some() ==> match fault.unwrap() {
            RowFault { field: RequiredField::LineItemType, state, .. } =>
                fields.line_item_type == state && state != FieldState::Valid,
            RowFault { field: RequiredField::BillingPeriodStartDate, state, .. } =>
                fields.line_item_type == FieldState::Valid
                    && fields.billing_period_start_date == state && state != FieldState::Valid,
            RowFault { field: RequiredField::UsageStart, state, .. } =>
                fields.line_item_type == FieldState::Valid
                    && fields.billing_period_start_date == FieldState::Valid
                    && fields.usage_start == state && state != FieldState::Valid,
            RowFault { field: RequiredField::UsageEnd, state, .. } =>
                fields.line_item_type == FieldState::Valid
                    && fields.billing_period_start_date == FieldState::Valid
                    && fields.usage_start == FieldState::Valid
                    && fields.usage_end == state && state != FieldState::Valid,
            RowFault { field: RequiredField::UsageAmount, state, .. } =>
                fields.line_item_type == FieldState::Valid
                    && fields.billing_period_start_date == FieldState::Valid
                    && fields.usage_start == FieldState::Valid
                    && fields.usage_end == FieldState::Valid
                    && fields.usage_amount == state && state != FieldState::Valid,
            RowFault { field: RequiredField::Amount, state, .. } =>
                fields.line_item_type == FieldState::Valid
                    && fields.billing_period_start_date == FieldState::Valid
                    && fields.usage_start == FieldState::Valid
                    && fields.usage_end == FieldState::Valid
                    && fields.usage_amount == FieldState::Valid
                    && fields.amount == state && state != FieldState::Valid,
            RowFault { field: RequiredField::Currency, state, .. } =>
                fields.line_item_type == FieldState::Valid
                    && fields.billing_period_start_date == FieldState::Valid
                    && fields.usage_start == FieldState::Valid
                    && fields.usage_end == FieldState::Valid
                    && fields.usage_amount == FieldState::Valid
                    && fields.amount == FieldState::Valid
                    && fields.currency == state && state != FieldState::Valid,
        },
    )
)]
pub(super) fn first_fault(row_number: usize, fields: RequiredFields) -> Option<RowFault> {
    if required_fields_valid(fields) {
        return None;
    }
    if fields.line_item_type != FieldState::Valid {
        return Some(RowFault {
            row_number,
            field: RequiredField::LineItemType,
            state: fields.line_item_type,
        });
    }
    if fields.billing_period_start_date != FieldState::Valid {
        return Some(RowFault {
            row_number,
            field: RequiredField::BillingPeriodStartDate,
            state: fields.billing_period_start_date,
        });
    }
    if fields.usage_start != FieldState::Valid {
        return Some(RowFault {
            row_number,
            field: RequiredField::UsageStart,
            state: fields.usage_start,
        });
    }
    if fields.usage_end != FieldState::Valid {
        return Some(RowFault {
            row_number,
            field: RequiredField::UsageEnd,
            state: fields.usage_end,
        });
    }
    if fields.usage_amount != FieldState::Valid {
        return Some(RowFault {
            row_number,
            field: RequiredField::UsageAmount,
            state: fields.usage_amount,
        });
    }
    if fields.amount != FieldState::Valid {
        return Some(RowFault {
            row_number,
            field: RequiredField::Amount,
            state: fields.amount,
        });
    }
    if fields.currency != FieldState::Valid {
        return Some(RowFault {
            row_number,
            field: RequiredField::Currency,
            state: fields.currency,
        });
    }
    None
}

#[cfg(inventory_verus)]
verus! {
    spec fn required_fields_valid_spec(fields: RequiredFields) -> bool {
        fields.line_item_type == FieldState::Valid
            && fields.billing_period_start_date == FieldState::Valid
            && fields.usage_start == FieldState::Valid
            && fields.usage_end == FieldState::Valid
            && fields.usage_amount == FieldState::Valid
            && fields.amount == FieldState::Valid
            && fields.currency == FieldState::Valid
    }

    fn rejected_row_keeps_its_input_index(row_number: usize, fields: RequiredFields) {
        let fault = first_fault(row_number, fields);
        match fault {
            Some(rejection) => {
                assert(rejection.row_number == row_number);
                assert(!required_fields_valid_spec(fields));
            },
            None => assert(required_fields_valid_spec(fields)),
        }
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{FieldState, RequiredField, RequiredFields, RowFault, first_fault};

    #[kani::proof]
    #[kani::unwind(1)]
    fn symbolic_raw_field_state_matches_presence_and_byte_limit() {
        let present: bool = kani::any();
        let empty: bool = kani::any();
        let bytes: usize = kani::any();
        let maximum: usize = kani::any();
        let actual = super::classify_field(present, empty, bytes, maximum);
        assert_eq!(
            super::field_is_valid(present, empty, bytes, maximum),
            actual == FieldState::Valid,
        );
        assert_eq!(actual == FieldState::Missing, !present);
        assert_eq!(actual == FieldState::Empty, present && empty);
        assert_eq!(
            actual == FieldState::TooLong,
            present && !empty && bytes > maximum,
        );
        kani::cover!(!present, "missing raw field classified");
        kani::cover!(present && empty, "empty raw field classified");
        kani::cover!(present && !empty && bytes > maximum, "overlong raw field classified");
        kani::cover!(present && !empty && bytes <= maximum, "bounded nonempty field classified");
    }

    fn symbolic_state(selector: u8) -> FieldState {
        match selector % 4 {
            0 => FieldState::Missing,
            1 => FieldState::Empty,
            2 => FieldState::TooLong,
            _ => FieldState::Valid,
        }
    }

    fn oracle(row_number: usize, fields: RequiredFields) -> Option<RowFault> {
        let ordered = [
            (RequiredField::LineItemType, fields.line_item_type),
            (RequiredField::BillingPeriodStartDate, fields.billing_period_start_date),
            (RequiredField::UsageStart, fields.usage_start),
            (RequiredField::UsageEnd, fields.usage_end),
            (RequiredField::UsageAmount, fields.usage_amount),
            (RequiredField::Amount, fields.amount),
            (RequiredField::Currency, fields.currency),
        ];
        for (field, state) in ordered {
            if state != FieldState::Valid {
                return Some(RowFault {
                    row_number,
                    field,
                    state,
                });
            }
        }
        None
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn symbolic_required_fields_report_the_first_fault_for_the_same_row() {
        let row_number: usize = kani::any();
        let fields = RequiredFields {
            line_item_type: symbolic_state(kani::any()),
            billing_period_start_date: symbolic_state(kani::any()),
            usage_start: symbolic_state(kani::any()),
            usage_end: symbolic_state(kani::any()),
            usage_amount: symbolic_state(kani::any()),
            amount: symbolic_state(kani::any()),
            currency: symbolic_state(kani::any()),
        };
        let actual = first_fault(row_number, fields);
        assert_eq!(actual, oracle(row_number, fields));
        kani::cover!(actual.is_none(), "all required fields admitted");
        kani::cover!(
            matches!(actual, Some(RowFault { field: RequiredField::LineItemType, .. })),
            "line item type error is row-specific"
        );
        kani::cover!(
            matches!(actual, Some(RowFault { field: RequiredField::BillingPeriodStartDate, .. })),
            "billing period start error is row-specific"
        );
        kani::cover!(
            matches!(actual, Some(RowFault { field: RequiredField::UsageStart, .. })),
            "usage start error is row-specific"
        );
        kani::cover!(
            matches!(actual, Some(RowFault { field: RequiredField::UsageEnd, .. })),
            "usage end error is row-specific"
        );
        kani::cover!(
            matches!(actual, Some(RowFault { field: RequiredField::UsageAmount, .. })),
            "usage amount error is row-specific"
        );
        kani::cover!(
            matches!(actual, Some(RowFault { field: RequiredField::Amount, .. })),
            "cost amount error is row-specific"
        );
        kani::cover!(
            matches!(actual, Some(RowFault { field: RequiredField::Currency, .. })),
            "currency error is row-specific"
        );
    }
}
