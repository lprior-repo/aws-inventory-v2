#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CUR2_IDENTITY_BYTES: usize = 4096;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CUR2_AMOUNT_BYTES: usize = 128;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CUR2_INTERVAL_BYTES: usize = 128;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cur2ExportRow<'a> {
    pub row_number: usize,
    pub line_item_type: Option<&'a str>,
    pub reservation_arn: Option<&'a str>,
    pub bill_billing_period_start_date: Option<&'a str>,
    pub payer_account: Option<&'a str>,
    pub usage_account: Option<&'a str>,
    pub region: Option<&'a str>,
    pub service: Option<&'a str>,
    pub usage: Option<&'a str>,
    pub usage_start: Option<&'a str>,
    pub usage_end: Option<&'a str>,
    pub usage_amount: Option<&'a str>,
    pub amount: Option<&'a str>,
    pub currency: Option<&'a str>,
    pub resource_id: Option<&'a str>,
    pub bedrock_model: Option<&'a str>,
}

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
#[cfg_attr(flux, flux::refined_by(kind: int, period: int, start: int, end: int, usage: int, cost: int, currency: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RequiredFields {
    #[cfg_attr(flux, flux::field(FieldState[kind]))]
    pub(crate) line_item_type: FieldState,
    #[cfg_attr(flux, flux::field(FieldState[period]))]
    pub(crate) billing_period_start_date: FieldState,
    #[cfg_attr(flux, flux::field(FieldState[start]))]
    pub(crate) usage_start: FieldState,
    #[cfg_attr(flux, flux::field(FieldState[end]))]
    pub(crate) usage_end: FieldState,
    #[cfg_attr(flux, flux::field(FieldState[usage]))]
    pub(crate) usage_amount: FieldState,
    #[cfg_attr(flux, flux::field(FieldState[cost]))]
    pub(crate) amount: FieldState,
    #[cfg_attr(flux, flux::field(FieldState[currency]))]
    pub(crate) currency: FieldState,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(source: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowFault {
    #[cfg_attr(flux, flux::field(usize[source]))]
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
pub(crate) fn classify_field(
    present: bool,
    empty: bool,
    bytes: usize,
    maximum: usize,
) -> FieldState {
    if field_is_valid(present, empty, bytes, maximum) {
        return FieldState::Valid;
    }
    if !present {
        return FieldState::Missing;
    }
    if empty {
        return FieldState::Empty;
    }
    FieldState::TooLong
}

#[cfg_attr(flux, flux::sig(fn(FieldState[@code]) -> bool[code == 3]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (state == FieldState::Valid)))]
fn valid_state(state: FieldState) -> bool {
    match state {
        FieldState::Valid => true,
        FieldState::Missing | FieldState::Empty | FieldState::TooLong => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(
    row_number: usize, RequiredFields[@kind, @period, @start, @end, @usage, @cost, @currency]
) -> Option<RowFault[row_number]>[
    kind != 3 || period != 3 || start != 3 || end != 3 || usage != 3 || cost != 3 || currency != 3
]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(fault => ensures
        fault.is_none() == required_fields_valid_spec(fields),
        fault == expected_fault(row_number, fields),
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

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) enum AdmissionFault {
    Required(RowFault),
    InvalidLineItemType { row_number: usize },
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct AdmittedRow<'a> {
    pub(crate) kind: &'a str,
    pub(crate) resource_id: Option<&'a str>,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match row_required_fault(row) {
        Some(fault) => result == Err(AdmissionFault::Required(fault)) && fault.row_number == row.row_number,
        None if !line_type_admitted(present_text(row.line_item_type)) =>
            result == Err(AdmissionFault::InvalidLineItemType { row_number: row.row_number }),
        None => result.is_ok()
            && result->Ok_0.kind == present_text(row.line_item_type)
            && result->Ok_0.resource_id == resource_for_normalization(row.resource_id, MAX_CUR2_IDENTITY_BYTES),
    },
    result.is_ok() && result->Ok_0.resource_id.is_some() ==> result->Ok_0.resource_id == row.resource_id,
    result.is_ok() && row.resource_id.is_none() ==> result->Ok_0.resource_id.is_none(),
))]
pub(crate) fn admit_row<'a>(row: &Cur2ExportRow<'a>) -> Result<AdmittedRow<'a>, AdmissionFault> {
    if let Some(fault) = first_fault(row.row_number, required_fields(row)) {
        return Err(AdmissionFault::Required(fault));
    }
    let kind = present(row.line_item_type);
    if !valid_line_type(kind) {
        return Err(AdmissionFault::InvalidLineItemType {
            row_number: row.row_number,
        });
    }
    Ok(AdmittedRow {
        kind,
        resource_id: normalize_resource(row.resource_id, MAX_CUR2_IDENTITY_BYTES),
    })
}

macro_rules! required_fields {
    ($($field:ident: $input:ident, $maximum:expr);+ $(;)?) => {
        #[cfg(inventory_verus)]
        verus! {
            spec fn required_field_states(row: &Cur2ExportRow<'_>) -> RequiredFields {
                RequiredFields { $($field: field_state(row.$input, $maximum)),+ }
            }
        }

        #[cfg_attr(inventory_verus, verus_spec(fields => ensures fields == required_field_states(row),))]
        fn required_fields(row: &Cur2ExportRow<'_>) -> RequiredFields {
            RequiredFields { $($field: classify(row.$input, $maximum)),+ }
        }
    };
}

required_fields! {
    line_item_type: line_item_type, MAX_CUR2_IDENTITY_BYTES;
    billing_period_start_date: bill_billing_period_start_date, MAX_CUR2_INTERVAL_BYTES;
    usage_start: usage_start, MAX_CUR2_INTERVAL_BYTES;
    usage_end: usage_end, MAX_CUR2_INTERVAL_BYTES;
    usage_amount: usage_amount, MAX_CUR2_AMOUNT_BYTES;
    amount: amount, MAX_CUR2_AMOUNT_BYTES;
    currency: currency, 3;
}

#[cfg_attr(inventory_verus, verus_spec(state => ensures state == field_state(value, maximum),))]
fn classify(value: Option<&str>, maximum: usize) -> FieldState {
    let (present, empty, bytes) = match value {
        None => (false, false, 0),
        Some(text) => {
            let bytes = text.len();
            (true, bytes == 0, bytes)
        }
    };
    classify_field(present, empty, bytes, maximum)
}

#[cfg_attr(inventory_verus, verus_spec(text => ensures text == present_text(value),))]
pub(crate) fn present(value: Option<&str>) -> &str {
    let Some(text) = value else {
        return "";
    };
    text
}

#[cfg_attr(inventory_verus, verus_spec(byte => ensures
    byte == byte_at_spec(bytes@, index as int),
))]
fn byte_at(bytes: &[u8], index: usize) -> u8 {
    match bytes.get(index) {
        Some(&byte) => byte,
        None => 0,
    }
}

#[cfg_attr(inventory_verus, verus_spec(width => requires
    index < bytes.len(),
    ensures
        width == whitespace_width_spec(bytes@, index as int),
        index + width <= bytes.len(),
))]
fn whitespace_width(bytes: &[u8], index: usize) -> usize {
    let first = byte_at(bytes, index);
    if first == b' ' {
        return 1;
    }
    if !matches!(first, 0xc2 | 0xe1..=0xe3) {
        return 0;
    }
    let second = index.saturating_add(1);
    if first == 0xc2 {
        return if second < bytes.len() && byte_at(bytes, second) == 0xa0 {
            2
        } else {
            0
        };
    }
    let third = index.saturating_add(2);
    if third >= bytes.len() {
        return 0;
    }
    match (first, byte_at(bytes, second), byte_at(bytes, third)) {
        (0xe1, 0x9a, 0x80)
        | (0xe2, 0x80, 0x80..=0x8a | 0xa8 | 0xa9 | 0xaf)
        | (0xe2, 0x81, 0x9f)
        | (0xe3, 0x80, 0x80) => 3,
        _ => 0,
    }
}

#[cfg_attr(inventory_verus, verus_spec(blank => ensures blank == blank_suffix(bytes@, 0),))]
fn is_control_free_blank(bytes: &[u8]) -> bool {
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(),
            blank_suffix(bytes@, 0) == blank_suffix(bytes@, index as int),
        decreases bytes.len() - index,
    ))]
    while bytes.get(index).is_some() {
        let width = whitespace_width(bytes, index);
        #[cfg(inventory_verus)]
        proof! {
            reveal_with_fuel(blank_suffix, 2);
            assert(blank_suffix(bytes@, index as int)
                == (width > 0 && blank_suffix(bytes@, index as int + width as int)));
        }
        if width == 0 {
            return false;
        }
        index = index.saturating_add(width);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal_with_fuel(blank_suffix, 2);
        assert(blank_suffix(bytes@, index as int));
    }
    true
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resource_for_normalization(raw_resource, maximum),
    result.is_some() ==> result == raw_resource,
    raw_resource.is_none() ==> result.is_none(),
))]
pub(crate) fn normalize_resource(raw_resource: Option<&str>, maximum: usize) -> Option<&str> {
    match raw_resource {
        Some(text) if text.len() <= maximum && is_control_free_blank(text.as_bytes()) => None,
        resource => resource,
    }
}

#[cfg_attr(inventory_verus, verus_spec(found =>
    requires i < bytes.len(),
    ensures found == control_at(bytes@, i as int),
))]
fn control_byte(bytes: &[u8], i: usize) -> bool {
    match byte_at(bytes, i) {
        0..=0x1f | 0x7f => true,
        0xc2 => matches!(byte_at(bytes, i.saturating_add(1)), 0x80..=0x9f),
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == control_free(bytes@),))]
fn has_no_controls(bytes: &[u8]) -> bool {
    let mut i = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant i <= bytes.len(),
            forall|j: int| 0 <= j < i ==> #[trigger] control_at(bytes@, j) == false,
        decreases bytes.len() - i,
    ))]
    while bytes.get(i).is_some() {
        if control_byte(bytes, i) {
            #[cfg(inventory_verus)]
            proof! {
                assert(control_at(bytes@, i as int));
                assert(!control_free(bytes@));
            }
            return false;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|j: int| 0 <= j <= i implies #[trigger] control_at(bytes@, j) == false by {
                if j < i {
                    assert(!control_at(bytes@, j));
                }
            }
        }
        i = i.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == line_type_admitted(kind),))]
pub(crate) fn valid_line_type(kind: &str) -> bool {
    !is_control_free_blank(kind.as_bytes()) && has_no_controls(kind.as_bytes())
}

#[cfg(inventory_verus)]
verus! {
    spec fn field_state(value: Option<&str>, maximum: usize) -> FieldState {
        match value {
            None => FieldState::Missing,
            Some(text) if text.len() == 0 => FieldState::Empty,
            Some(text) if text.len() > maximum => FieldState::TooLong,
            Some(_) => FieldState::Valid,
        }
    }

    pub open spec fn present_text(value: Option<&str>) -> &str {
        match value { Some(text) => text, None => "" }
    }

    spec fn byte_at_spec(bytes: Seq<u8>, index: int) -> u8 {
        if 0 <= index < bytes.len() { bytes[index] } else { 0 }
    }

    spec fn whitespace_width_spec(bytes: Seq<u8>, index: int) -> int {
        let first = byte_at_spec(bytes, index);
        let second = byte_at_spec(bytes, index + 1);
        let third = byte_at_spec(bytes, index + 2);
        if first == 0x20 {
            1
        } else if index + 1 < bytes.len() && first == 0xc2 && second == 0xa0 {
            2
        } else if index + 2 < bytes.len() && (
            (first == 0xe1 && second == 0x9a && third == 0x80)
            || (first == 0xe2 && second == 0x80
                && (0x80 <= third <= 0x8a || third == 0xa8 || third == 0xa9 || third == 0xaf))
            || (first == 0xe2 && second == 0x81 && third == 0x9f)
            || (first == 0xe3 && second == 0x80 && third == 0x80)
        ) {
            3
        } else {
            0
        }
    }

    spec fn blank_suffix(bytes: Seq<u8>, start: int) -> bool
        decreases bytes.len() - start,
    {
        if 0 <= start < bytes.len() {
            let width = whitespace_width_spec(bytes, start);
            if width > 0 { blank_suffix(bytes, start + width) } else { false }
        } else {
            start == bytes.len()
        }
    }

    spec fn control_at(bytes: Seq<u8>, i: int) -> bool {
        let first = byte_at_spec(bytes, i);
        let second = byte_at_spec(bytes, i + 1);
        0 <= i < bytes.len() && (first <= 0x1f || first == 0x7f
            || (first == 0xc2 && 0x80 <= second <= 0x9f))
    }

    spec fn control_free(bytes: Seq<u8>) -> bool {
        forall|i: int| 0 <= i < bytes.len() ==> #[trigger] control_at(bytes, i) == false
    }

    pub(crate) closed spec fn line_type_admitted(kind: &str) -> bool {
        !blank_suffix(kind.spec_bytes(), 0) && control_free(kind.spec_bytes())
    }

    pub(crate) closed spec fn resource_for_normalization(
        raw: Option<&str>, maximum: usize,
    ) -> Option<&str> {
        match raw {
            Some(text) if text.len() <= maximum && blank_suffix(text.spec_bytes(), 0) => None,
            _ => raw,
        }
    }

    pub(crate) closed spec fn row_required_fault(row: &Cur2ExportRow<'_>) -> Option<RowFault> {
        expected_fault(row.row_number, required_field_states(row))
    }

    pub(crate) closed spec fn expected_fault(row_number: usize, fields: RequiredFields) -> Option<RowFault> {
        if fields.line_item_type != FieldState::Valid {
            Some(RowFault { row_number, field: RequiredField::LineItemType, state: fields.line_item_type })
        } else if fields.billing_period_start_date != FieldState::Valid {
            Some(RowFault { row_number, field: RequiredField::BillingPeriodStartDate, state: fields.billing_period_start_date })
        } else if fields.usage_start != FieldState::Valid {
            Some(RowFault { row_number, field: RequiredField::UsageStart, state: fields.usage_start })
        } else if fields.usage_end != FieldState::Valid {
            Some(RowFault { row_number, field: RequiredField::UsageEnd, state: fields.usage_end })
        } else if fields.usage_amount != FieldState::Valid {
            Some(RowFault { row_number, field: RequiredField::UsageAmount, state: fields.usage_amount })
        } else if fields.amount != FieldState::Valid {
            Some(RowFault { row_number, field: RequiredField::Amount, state: fields.amount })
        } else if fields.currency != FieldState::Valid {
            Some(RowFault { row_number, field: RequiredField::Currency, state: fields.currency })
        } else {
            None
        }
    }
    pub(crate) closed spec fn required_fields_valid_spec(fields: RequiredFields) -> bool {
        fields.line_item_type == FieldState::Valid
            && fields.billing_period_start_date == FieldState::Valid
            && fields.usage_start == FieldState::Valid
            && fields.usage_end == FieldState::Valid
            && fields.usage_amount == FieldState::Valid
            && fields.amount == FieldState::Valid
            && fields.currency == FieldState::Valid
    }
}

#[cfg(any(test, kani))]
pub(super) fn valid(resource_id: Option<&str>) -> super::Cur2ExportRow<'_> {
    super::Cur2ExportRow {
        row_number: 91,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("123456789012"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:m7i.large"),
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("1"),
        amount: Some("0.25"),
        currency: Some("USD"),
        resource_id,
        bedrock_model: None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Cur2AdapterError, Cur2ExportRow, MAX_CUR2_IDENTITY_BYTES, adapt_cur2_row, adapt_cur2_rows,
    };
    use super::valid;
    use crate::finance::cur_line::{CurField, CurParseError};

    #[test]
    fn optional_resource_bounds_distinguish_blank_from_oversize() -> Result<(), Cur2AdapterError> {
        const LIMIT: usize = MAX_CUR2_IDENTITY_BYTES;
        const ADJACENT: [usize; 3] = [LIMIT - 1, LIMIT, LIMIT + 1];
        let blank = "\u{2003}".repeat((LIMIT - 1) / 3) + "  ";
        let visible = "x".repeat(LIMIT - 3) + "éxx";
        let unallocated = adapt_cur2_row(&valid(None))?;
        let too_long = Cur2AdapterError::Normalization {
            row_number: 91,
            source: CurParseError::FieldTooLong(CurField::ResourceId),
        };
        for bytes in ADJACENT {
            let inner_blank = blank.get(..bytes);
            let inner_visible = visible.get(..bytes);
            assert!(inner_blank.is_some() && inner_visible.is_some());
            let blank_line = adapt_cur2_row(&valid(inner_blank));
            let visible_line = adapt_cur2_row(&valid(inner_visible));
            if bytes > LIMIT {
                assert_eq!(blank_line, Err(too_long));
                assert_eq!(visible_line, Err(too_long));
            } else {
                assert_eq!(blank_line, Ok(unallocated));
                assert_eq!(visible_line?.normalized().resource_id(), inner_visible);
            }
        }
        Ok(())
    }

    #[test]
    fn unicode_whitespace_preserves_allocation_and_control_error_boundaries()
    -> Result<(), Cur2AdapterError> {
        const BLANK: &str = " \u{a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\
                             \u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{2028}\u{2029}\u{202f}\
                             \u{205f}\u{3000}";
        const RESOURCE: &str = "\u{a0}i-123\u{2003}";
        let row = valid(Some(RESOURCE));
        let accepted = adapt_cur2_row(&row)?;
        let unallocated = adapt_cur2_row(&valid(None))?;
        assert_eq!(accepted.normalized().resource_id(), Some(RESOURCE));
        assert_eq!(unallocated.normalized().resource_id(), None);
        assert_eq!(adapt_cur2_row(&valid(Some(BLANK))), Ok(unallocated));
        for resource in [" \t", "\u{85}", "i-123\u{85}", "\u{2003}i-123\0"] {
            let invalid = Cur2ExportRow {
                row_number: 92,
                resource_id: Some(resource),
                ..row
            };
            let expected = Cur2AdapterError::Normalization {
                row_number: 92,
                source: CurParseError::InvalidIdentity(CurField::ResourceId),
            };
            assert_eq!(adapt_cur2_row(&invalid), Err(expected));
            assert_eq!(adapt_cur2_rows(&[row, invalid]), Err(expected));
        }
        assert_eq!(adapt_cur2_rows(&[row])?.as_slice(), &[accepted]);
        Ok(())
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::super::{
        Cur2AdapterError, Cur2ExportRow, Cur2Line, MAX_CUR2_IDENTITY_BYTES, adapt_cur2_row,
        adapt_cur2_rows,
    };
    use super::{FieldState, RequiredField, RequiredFields, RowFault, first_fault, valid};
    use crate::finance::cur_line::{CurField, CurParseError};
    use crate::prices::p01::{Currency, PriceError};

    macro_rules! eight {
        ($part:expr) => {
            concat!($part, $part, $part, $part, $part, $part, $part, $part)
        };
    }

    #[kani::proof]
    #[kani::unwind(4097)]
    fn symbolic_optional_resource_is_retained_or_rejected_without_stale_line() {
        const BELOW_LIMIT: usize = MAX_CUR2_IDENTITY_BYTES - 1;
        let choice = kani::any::<u8>() % 5;
        let max_resource = eight!(eight!(eight!(eight!("0"))));
        let over_resource = concat!(eight!(eight!(eight!(eight!("0")))), "0");
        let below_resource = max_resource.get(..BELOW_LIMIT);
        assert_eq!(below_resource.map(str::len), Some(4095));
        assert_eq!(max_resource.len(), 4096);
        assert_eq!(over_resource.len(), 4097);
        let resource = match choice {
            0 => None,
            1 => Some(""),
            2 => below_resource,
            3 => Some(max_resource),
            _ => Some(over_resource),
        };
        let accepted = adapt_cur2_row(&valid(None));
        assert_eq!(accepted.map(|line| line.resource_id()), Ok(None));
        let result = adapt_cur2_row(&valid(resource));
        if choice == 4 {
            assert_eq!(
                result,
                Err(Cur2AdapterError::Normalization {
                    row_number: 91,
                    source: CurParseError::FieldTooLong(CurField::ResourceId),
                })
            );
            assert_eq!(adapt_cur2_row(&valid(None)), accepted);
        } else {
            let expected = if choice < 2 { None } else { resource };
            assert_eq!(
                result.map(|line| (
                    line.row_number(),
                    line.line_item_type(),
                    line.usage_interval().start(),
                    line.usage_interval().end(),
                    line.usage_amount().scaled_units(),
                    line.amount().scaled_units(),
                    line.currency(),
                    line.resource_id(),
                )),
                Ok((
                    91,
                    "Usage",
                    "2026-01-05T12:00:00Z",
                    "2026-01-05T13:00:00Z",
                    10_000_000_000,
                    2_500_000_000,
                    Currency::USD,
                    expected,
                )),
            );
        }
        kani::cover!(choice == 0, "absent resource keeps the line");
        kani::cover!(choice == 1, "empty export resource remains unallocated");
        kani::cover!(
            choice == 2,
            "resource just below the byte limit is retained"
        );
        kani::cover!(choice == 3, "maximum resource size is retained");
        kani::cover!(choice == 4, "one byte above resource limit is rejected");
    }

    #[kani::proof]
    #[kani::unwind(80)]
    fn unicode_optional_resource_reaches_normalization_or_returns_the_exact_row_error() {
        let choice = kani::any::<u8>() % 8;
        let invalid_identity = Err(CurParseError::InvalidIdentity(CurField::ResourceId));
        let (resource, expected) = match choice {
            0 => (Some(" \t"), invalid_identity),
            1 => (Some("\u{85}"), invalid_identity),
            2 => (Some(" \u{a0}\u{2003}\u{3000}"), Ok(None)),
            3 => (Some("\u{a0}i-123\u{2003}"), Ok(Some("\u{a0}i-123\u{2003}"))),
            4 => (Some("\u{200b}"), Ok(Some("\u{200b}"))),
            5 => (Some("\u{1f680}"), Ok(Some("\u{1f680}"))),
            6 => (Some("i-123\u{85}"), invalid_identity),
            _ => (Some("\u{2003}i-123\0"), invalid_identity),
        };
        let row_number = kani::any();
        let row = Cur2ExportRow {
            row_number,
            ..valid(resource)
        };
        assert_eq!(
            adapt_cur2_row(&row).map(|line| (
                line.row_number(),
                line.normalized().resource_id(),
                line.usage_amount().scaled_units(),
                line.amount().scaled_units(),
            )),
            expected
                .map(|id| (row_number, id, 10_000_000_000, 2_500_000_000))
                .map_err(|source| Cur2AdapterError::Normalization { row_number, source }),
        );
        kani::cover!(choice == 0, "ASCII whitespace control is rejected");
        kani::cover!(choice == 1, "Unicode whitespace control alone is rejected");
        kani::cover!(choice == 2, "mixed Unicode whitespace is absent");
        kani::cover!(
            choice == 3,
            "whitespace padding is retained on a visible identifier"
        );
        kani::cover!(choice == 4, "zero-width space is not Unicode whitespace");
        kani::cover!(choice == 5, "four-byte scalar is retained");
        kani::cover!(
            choice == 6,
            "whitespace control in a visible identifier is rejected"
        );
        kani::cover!(choice == 7, "non-whitespace control is rejected");
    }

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
    fn each_structural_fault_blocks_typed_publication_with_the_original_row_number() {
        let field = match kani::any::<u8>() % 7 {
            0 => RequiredField::LineItemType,
            1 => RequiredField::BillingPeriodStartDate,
            2 => RequiredField::UsageStart,
            3 => RequiredField::UsageEnd,
            4 => RequiredField::UsageAmount,
            5 => RequiredField::Amount,
            _ => RequiredField::Currency,
        };
        let (value, state) = match kani::any::<u8>() % 3 {
            0 => (None, FieldState::Missing),
            1 => (Some(""), FieldState::Empty),
            _ => {
                const OVER_KIND: &str = concat!(eight!(eight!(eight!(eight!("x")))), "x");
                const OVER_INTERVAL_OR_AMOUNT: &str = concat!(eight!(eight!("xx")), "x");
                let over = match field {
                    RequiredField::LineItemType => OVER_KIND,
                    RequiredField::Currency => "USDX",
                    _ => OVER_INTERVAL_OR_AMOUNT,
                };
                (Some(over), FieldState::TooLong)
            }
        };
        let row_number = kani::any();
        let mut row = Cur2ExportRow {
            row_number,
            ..valid(Some("i-123"))
        };
        match field {
            RequiredField::LineItemType => row.line_item_type = value,
            RequiredField::BillingPeriodStartDate => row.bill_billing_period_start_date = value,
            RequiredField::UsageStart => row.usage_start = value,
            RequiredField::UsageEnd => row.usage_end = value,
            RequiredField::UsageAmount => row.usage_amount = value,
            RequiredField::Amount => row.amount = value,
            RequiredField::Currency => row.currency = value,
        }
        assert_eq!(
            adapt_cur2_row(&row),
            Err(Cur2AdapterError::InvalidRequiredField {
                row_number,
                field,
                state,
            }),
        );
        kani::cover!(field == RequiredField::LineItemType && state == FieldState::TooLong);
        kani::cover!(field == RequiredField::Amount && state == FieldState::Empty);
        kani::cover!(field == RequiredField::Currency && state == FieldState::Missing);
    }

    #[kani::proof]
    #[kani::unwind(80)]
    fn production_batch_admission_controls_semantic_error_and_publication() {
        let choice = kani::any::<u8>() % 6;
        let resource = match kani::any::<u8>() % 3 {
            0 => None,
            1 => Some("i-123"),
            _ => Some("\u{a0}i-456\u{2003}"),
        };
        const RESOURCE: &str = "i-123";
        let row = match choice {
            0 => Cur2ExportRow {
                payer_account: Some("000111222333"),
                usage_account: Some("444555666777"),
                region: Some("eu-west-1"),
                service: Some("AmazonRDS"),
                usage: Some("InstanceUsage"),
                currency: Some("EUR"),
                usage_amount: Some("3.5"),
                amount: Some("-0.010000000000"),
                ..valid(resource)
            },
            1 => Cur2ExportRow {
                amount: Some(""),
                usage_start: Some("not-a-timestamp"),
                usage_amount: Some("not-a-decimal"),
                ..valid(None)
            },
            2 => Cur2ExportRow {
                usage_amount: Some("not-a-decimal"),
                ..valid(None)
            },
            3 => Cur2ExportRow {
                amount: Some("not-a-decimal"),
                ..valid(Some(RESOURCE))
            },
            _ => Cur2ExportRow {
                line_item_type: Some(if choice == 4 {
                    "\u{2003}"
                } else {
                    "Usage\u{85}"
                }),
                ..valid(Some(RESOURCE))
            },
        };
        let accepted = Cur2ExportRow {
            row_number: 90,
            ..valid(Some(RESOURCE))
        };
        let baseline = adapt_cur2_rows(&[accepted]);
        assert!(
            matches!(baseline.as_deref(), Ok([line]) if line.row_number() == 90
            && line.normalized().resource_id() == Some(RESOURCE))
        );
        let result = if choice == 0 {
            adapt_cur2_rows(&[row])
        } else {
            adapt_cur2_rows(&[accepted, row])
        };
        match choice {
            0 => match result {
                Ok(lines) => match lines.as_slice() {
                    [line] => {
                        assert_eq!(line.row_number(), 91);
                        assert_eq!(line.line_item_type(), "Usage");
                        let normalized = line.normalized();
                        assert_eq!(line.resource_id(), resource);
                        assert_eq!(normalized.resource_id(), resource);
                        assert_eq!(normalized.payer_account(), "000111222333");
                        assert_eq!(normalized.usage_account(), Some("444555666777"));
                        assert_eq!(normalized.region(), "eu-west-1");
                        assert_eq!(normalized.service(), "AmazonRDS");
                        assert_eq!(normalized.usage(), "InstanceUsage");
                        assert_eq!(normalized.period(), "2026-01");
                        assert_eq!(line.usage_interval().start(), "2026-01-05T12:00:00Z");
                        assert_eq!(line.usage_interval().end(), "2026-01-05T13:00:00Z");
                        assert_eq!(line.usage_amount().scaled_units(), 35_000_000_000);
                        assert_eq!(line.amount().scaled_units(), -100_000_000);
                        assert_eq!(line.currency(), Currency::EUR);
                        kani::cover!(line.resource_id().is_none());
                        kani::cover!(line.resource_id() == Some(RESOURCE));
                        kani::cover!(line.resource_id() == Some("\u{a0}i-456\u{2003}"));
                    }
                    _ => assert!(false),
                },
                Err(_) => assert!(false),
            },
            1 => assert_eq!(
                result,
                Err(Cur2AdapterError::InvalidRequiredField {
                    row_number: 91,
                    field: RequiredField::Amount,
                    state: FieldState::Empty,
                })
            ),
            2 => assert_eq!(
                result,
                Err(Cur2AdapterError::InvalidUsageAmount {
                    row_number: 91,
                    source: PriceError::InvalidDecimal,
                })
            ),
            3 => assert_eq!(
                result,
                Err(Cur2AdapterError::Normalization {
                    row_number: 91,
                    source: CurParseError::InvalidAmount(PriceError::InvalidDecimal),
                })
            ),
            _ => assert_eq!(
                result,
                Err(Cur2AdapterError::InvalidValue {
                    row_number: 91,
                    field: RequiredField::LineItemType,
                })
            ),
        }
        assert_eq!(adapt_cur2_rows(&[accepted]), baseline);
        kani::cover!(
            choice == 1,
            "required-field error rejects a batch after a valid row"
        );
        kani::cover!(
            choice == 2,
            "semantic usage amount error rejects a batch after a valid row"
        );
        kani::cover!(
            choice == 3,
            "publication amount error rejects a batch after a valid row"
        );
        kani::cover!(
            choice == 4,
            "Unicode blank line item type rejects the batch"
        );
        kani::cover!(
            choice == 5,
            "Unicode control in line item type rejects the batch"
        );
    }

    fn assert_leap_day_output(lines: &[Cur2Line<'_>], rollover_first: bool) {
        let mut expected = [
            (
                90,
                "DiscountedUsage",
                Some("i-morning"),
                "2004-02-29T11:00:00Z",
                "2004-02-29T12:00:00Z",
                20_000_000_000,
                -100_000_000,
                Currency::EUR,
            ),
            (
                92,
                "Usage",
                Some("i-leap-day"),
                "2004-02-29T23:00:00Z",
                "2004-03-01T00:00:00Z",
                15_000_000_000,
                1_250_000_000,
                Currency::USD,
            ),
            (
                94,
                "Fee",
                None,
                "2004-02-29T22:00:00Z",
                "2004-02-29T23:00:00Z",
                22_500_000_000,
                3_750_000_000,
                Currency::USD,
            ),
        ];
        if rollover_first {
            expected.swap(0, 1);
        }
        assert_eq!(lines.len(), expected.len());
        for (line, expected) in lines.iter().zip(expected) {
            assert_eq!(
                (
                    line.row_number(),
                    line.line_item_type(),
                    line.resource_id(),
                    line.usage_interval().start(),
                    line.usage_interval().end(),
                    line.usage_amount().scaled_units(),
                    line.amount().scaled_units(),
                    line.currency(),
                ),
                expected,
            );
            let normalized = line.normalized();
            assert_eq!(normalized.resource_id(), line.resource_id());
            assert_eq!(normalized.period(), "2004-02");
            assert_eq!(normalized.payer_account(), "123456789012");
            assert_eq!(normalized.usage_account(), Some("123456789012"));
            assert_eq!(normalized.region(), "us-east-1");
            assert_eq!(normalized.service(), "AmazonEC2");
            assert_eq!(normalized.usage(), "BoxUsage:m7i.large");
            assert_eq!(line.reservation_arn(), None);
        }
    }

    #[kani::proof]
    #[kani::unwind(80)]
    fn public_leap_day_batch_replays_distinct_lines_in_order_with_unallocated_tail() {
        let rollover_first: bool = kani::any();
        let rollover = Cur2ExportRow {
            row_number: 92,
            bill_billing_period_start_date: Some("2004-02-01T00:00:00Z"),
            usage_start: Some("2004-02-29T23:00:00Z"),
            usage_end: Some("2004-03-01T00:00:00Z"),
            usage_amount: Some("1.5"),
            amount: Some("0.125"),
            ..valid(Some("i-leap-day"))
        };
        let morning = Cur2ExportRow {
            row_number: 90,
            line_item_type: Some("DiscountedUsage"),
            resource_id: Some("i-morning"),
            usage_start: Some("2004-02-29T11:00:00Z"),
            usage_end: Some("2004-02-29T12:00:00Z"),
            usage_amount: Some("2"),
            amount: Some("-0.01"),
            currency: Some("EUR"),
            ..rollover
        };
        let tail = Cur2ExportRow {
            row_number: 94,
            line_item_type: Some("Fee"),
            resource_id: None,
            usage_start: Some("2004-02-29T22:00:00Z"),
            usage_end: Some("2004-02-29T23:00:00Z"),
            usage_amount: Some("2.25"),
            amount: Some("0.375"),
            ..rollover
        };
        let mut rows = if rollover_first {
            [rollover, morning, tail]
        } else {
            [morning, rollover, tail]
        };
        let published = adapt_cur2_rows(&rows);
        assert!(published.is_ok());
        if let Ok(lines) = &published {
            assert_leap_day_output(lines, rollover_first);
        }

        let [.., tail] = &mut rows;
        let valid_start = tail.usage_start.replace("1900-02-29T22:00:00Z");
        assert_eq!(
            adapt_cur2_rows(&rows),
            Err(Cur2AdapterError::InvalidValue {
                row_number: 94,
                field: RequiredField::UsageStart,
            }),
        );
        let [.., tail] = &mut rows;
        tail.usage_start = valid_start;
        let replayed = adapt_cur2_rows(&rows);
        assert_eq!(replayed, published);
        kani::cover!(
            rollover_first && replayed.is_ok(),
            "rollover-first replay succeeds"
        );
        kani::cover!(
            !rollover_first && replayed.is_ok(),
            "morning-first replay succeeds"
        );
    }
}
