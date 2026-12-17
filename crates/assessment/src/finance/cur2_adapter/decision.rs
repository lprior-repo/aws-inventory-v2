#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldState {
    Missing,
    Empty,
    TooLong,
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
pub(crate) struct RequiredFields {
    pub(crate) line_item_type: FieldState,
    pub(crate) billing_period_start_date: FieldState,
    pub(crate) usage_start: FieldState,
    pub(crate) usage_end: FieldState,
    pub(crate) usage_amount: FieldState,
    pub(crate) amount: FieldState,
    pub(crate) currency: FieldState,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowFault {
    pub(crate) row_number: usize,
    pub(crate) field: RequiredField,
    pub(crate) state: FieldState,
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
pub(crate) fn field_is_valid(present: bool, empty: bool, bytes: usize, maximum: usize) -> bool {
    present && !empty && bytes <= maximum
}

#[cfg_attr(
    flux,
    flux::sig(fn(present: bool, empty: bool, bytes: usize, maximum: usize) -> FieldState[
        if !present { FieldState::Missing } else if empty { FieldState::Empty }
        else if bytes > maximum { FieldState::TooLong } else { FieldState::Valid }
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
pub(crate) fn classify_field(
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

#[cfg_attr(flux, flux::sig(fn(state: FieldState) -> bool[state == FieldState::Valid]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (state == FieldState::Valid)))]
fn valid_state(state: FieldState) -> bool {
    matches!(state, FieldState::Valid)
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
pub(crate) fn first_fault(row_number: usize, fields: RequiredFields) -> Option<RowFault> {
    if !valid_state(fields.line_item_type) {
        return Some(RowFault {
            row_number,
            field: RequiredField::LineItemType,
            state: fields.line_item_type,
        });
    }
    if !valid_state(fields.billing_period_start_date) {
        return Some(RowFault {
            row_number,
            field: RequiredField::BillingPeriodStartDate,
            state: fields.billing_period_start_date,
        });
    }
    if !valid_state(fields.usage_start) {
        return Some(RowFault {
            row_number,
            field: RequiredField::UsageStart,
            state: fields.usage_start,
        });
    }
    if !valid_state(fields.usage_end) {
        return Some(RowFault {
            row_number,
            field: RequiredField::UsageEnd,
            state: fields.usage_end,
        });
    }
    if !valid_state(fields.usage_amount) {
        return Some(RowFault {
            row_number,
            field: RequiredField::UsageAmount,
            state: fields.usage_amount,
        });
    }
    if !valid_state(fields.amount) {
        return Some(RowFault {
            row_number,
            field: RequiredField::Amount,
            state: fields.amount,
        });
    }
    if !valid_state(fields.currency) {
        return Some(RowFault {
            row_number,
            field: RequiredField::Currency,
            state: fields.currency,
        });
    }
    None
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (raw.is_some() && raw.unwrap().len() > 0),
    result.is_some() ==> result == raw,
))]
pub(crate) fn optional_resource(raw: Option<&str>) -> Option<&str> {
    let text = raw?;
    let bytes = text.len();
    if bytes == 0 { None } else { Some(text) }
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
        kani::cover!(
            present && !empty && bytes > maximum,
            "overlong raw field classified"
        );
        kani::cover!(
            present && !empty && bytes <= maximum,
            "bounded nonempty field classified"
        );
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
            (
                RequiredField::BillingPeriodStartDate,
                fields.billing_period_start_date,
            ),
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
            matches!(
                actual,
                Some(RowFault {
                    field: RequiredField::LineItemType,
                    ..
                })
            ),
            "line item type error is row-specific"
        );
        kani::cover!(
            matches!(
                actual,
                Some(RowFault {
                    field: RequiredField::BillingPeriodStartDate,
                    ..
                })
            ),
            "billing period start error is row-specific"
        );
        kani::cover!(
            matches!(
                actual,
                Some(RowFault {
                    field: RequiredField::UsageStart,
                    ..
                })
            ),
            "usage start error is row-specific"
        );
        kani::cover!(
            matches!(
                actual,
                Some(RowFault {
                    field: RequiredField::UsageEnd,
                    ..
                })
            ),
            "usage end error is row-specific"
        );
        kani::cover!(
            matches!(
                actual,
                Some(RowFault {
                    field: RequiredField::UsageAmount,
                    ..
                })
            ),
            "usage amount error is row-specific"
        );
        kani::cover!(
            matches!(
                actual,
                Some(RowFault {
                    field: RequiredField::Amount,
                    ..
                })
            ),
            "cost amount error is row-specific"
        );
        kani::cover!(
            matches!(
                actual,
                Some(RowFault {
                    field: RequiredField::Currency,
                    ..
                })
            ),
            "currency error is row-specific"
        );
    }

    #[kani::proof]
    #[kani::unwind(80)]
    fn production_batch_admission_controls_semantic_error_and_publication() {
        let choice: u8 = kani::any();
        kani::assume(choice < 3);
        const RESOURCE: &str = "i-123";
        let row = match choice {
            0 => super::super::valid(Some(RESOURCE)),
            1 => super::super::Cur2ExportRow {
                amount: Some(""),
                usage_start: Some("not-a-timestamp"),
                usage_amount: Some("not-a-decimal"),
                ..super::super::valid(None)
            },
            _ => super::super::Cur2ExportRow {
                usage_amount: Some("not-a-decimal"),
                ..super::super::valid(None)
            },
        };
        let accepted = super::super::valid(Some(RESOURCE));
        let rows = if choice == 0 {
            [row]
        } else {
            [accepted, row]
        };
        let result = super::super::adapt_cur2_rows(&rows);
        match choice {
            0 => match result {
                Ok(lines) => match lines.as_slice() {
                    [line] => {
                        assert_eq!(line.row_number(), 91);
                        assert_eq!(line.line_item_type(), "Usage");
                        assert_eq!(line.resource_id(), Some(RESOURCE));
                        assert_eq!(line.usage_interval().start(), "2026-01-05T12:00:00Z");
                        assert_eq!(line.usage_interval().end(), "2026-01-05T13:00:00Z");
                        assert_eq!(line.usage_amount().scaled_units(), 10_000_000_000);
                        assert_eq!(line.amount().scaled_units(), 2_500_000_000);
                    }
                    _ => assert!(false),
                },
                Err(_) => assert!(false),
            },
            1 => assert_eq!(
                result,
                Err(super::super::Cur2AdapterError::InvalidRequiredField {
                    row_number: 91,
                    field: RequiredField::Amount,
                    state: FieldState::Empty,
                })
            ),
            _ => assert_eq!(
                result,
                Err(super::super::Cur2AdapterError::InvalidValue {
                    row_number: 91,
                    field: RequiredField::UsageAmount,
                })
            ),
        }
        kani::cover!(choice == 0, "normalized resource is published on a valid batch");
        kani::cover!(choice == 1, "required-field error rejects a batch after a valid row");
        kani::cover!(choice == 2, "semantic usage amount error rejects a batch after a valid row");
    }
}
