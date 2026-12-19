mod text;

use super::decision::{self, AdmissionFault, present};
use super::{
    Cur2AdapterError, Cur2ExportRow, Cur2Line, RequiredField, ReservationArn, UsageInterval,
    validate_normalized_accounts,
};
#[cfg(inventory_verus)]
use super::{
    MAX_CUR2_IDENTITY_BYTES, account_id_valid, decision::present_text, normalized_account_fault,
};
#[cfg(inventory_verus)]
use super::{
    MAX_CUR2_IDENTITY_BYTES, account_id_valid, decision::present_text, normalized_account_fault,
    optional_account_id_valid,
};
use crate::finance::cur_line::{CurField, CurLine, CurParseError, RawCurLine, parse_cur_line};
#[cfg(inventory_verus)]
use crate::finance::cur_line::{normalized_result, valid_normalization};
use crate::prices::p01::{Currency, DecimalScaled, PriceError, parse_decimal};
#[cfg(inventory_verus)]
use crate::prices::p01::{
    MAX_DECIMAL_BYTES, decimal_result, decision::decimal, valid_decimal_text,
};
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg_attr(inventory_verus, verus_verify)]
struct AdmittedSource<'row, 'a> {
    row: &'row Cur2ExportRow<'a>,
    admitted: decision::AdmittedRow<'a>,
    interval: UsageInterval<'a>,
    bedrock_model: Option<&'a str>,
}

#[cfg_attr(inventory_verus, verus_verify)]
struct DecodeInputs<'a> {
    period: &'a str,
    usage_amount: DecimalScaled,
    amount: Option<&'a str>,
}

#[cfg_attr(inventory_verus, verus_verify)]
enum InputFault {
    Value(RequiredField),
    UsageAmount(PriceError),
}

#[cfg_attr(inventory_verus, verus_verify)]
enum DecodeFault {
    Input(InputFault),
    Normalization(CurParseError),
    Account(CurField),
}

#[cfg_attr(inventory_verus, verus_verify)]
struct DecodedLine<'a> {
    line: CurLine<'a>,
    usage_amount: DecimalScaled,
}

#[cfg_attr(inventory_verus, verus_verify)]
enum ReservationEvidence<'a> {
    Absent,
    Parsed(Option<ReservationArn<'a>>),
}

#[cfg_attr(inventory_verus, verus_verify)]
struct PendingReservation<'row, 'a> {
    source: AdmittedSource<'row, 'a>,
    decoded: DecodedLine<'a>,
    arn: &'a str,
}

#[cfg_attr(inventory_verus, verus_verify)]
enum Adaptation<'row, 'a> {
    Published(Cur2Line<'a>),
    Pending(PendingReservation<'row, 'a>),
}

type Inputs<'a> = Result<DecodeInputs<'a>, InputFault>;
type Published<'a> = Result<Cur2Line<'a>, Cur2AdapterError>;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures adapts_row(row, result),))]
pub(super) fn adapt<'a>(row: &Cur2ExportRow<'a>) -> Published<'a> {
    let preparation = prepare_adaptation(row);
    let result = match preparation {
        Err(error) => Err(error),
        Ok(Adaptation::Published(line)) => Ok(line),
        Ok(Adaptation::Pending(pending)) => {
            let arn = pending.arn;
            let region = pending.decoded.line.region();
            let service = pending.decoded.line.service();
            #[cfg(inventory_verus)]
            proof! {
                assert(pending.source.row == row);
                assert(reservation_text(row) == Some(arn));
                assert(region == present_text(row.region) && service == present_text(row.service));
            }
            let reservation = ReservationArn::parse(arn, region, service);
            let result = publish_reservation(pending, reservation);
            #[cfg(inventory_verus)]
            proof! {
                assert(reservation == row_reservation(row));
                assert(dispatch_from(preparation, result));
                assert(reservation_dispatch(row, result));
            }
            result
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(dispatch_from(preparation, result));
        assert(dispatch_matches(row, result));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    adaptation_matches(row, result),
    admission_error(row).is_some() ==> result == Err(admission_error(row).unwrap()),
    result.is_err() ==> error_row(result->Err_0) == Some(row.row_number),
    valid_for_decoding(row) ==> result.is_ok(),
    valid_for_decoding(row) && reservation_text(row).is_none()
        ==> result.is_ok() && result->Ok_0 is Published,
    match result {
        Ok(Adaptation::Published(line)) => reservation_text(row).is_none()
            && line.resource_projection() == admitted_input(row).resource_id
            && line.row_number == row.row_number && line.line_item_type == present_text(row.line_item_type)
            && line.interval == source_interval(row) && line.reservation_arn.is_none()
            && (row.resource_id.is_none() ==> line.resource_projection().is_none())
            && (admitted_input(row).resource_id.is_some() ==> line.resource_projection() == row.resource_id)
            && preserves_decoded_values(row, line.normalized, line.usage_amount),
            Ok(Adaptation::Pending(pending)) => reservation_text(row) == Some(pending.arn)
                && pending.source.row == row
                && pending.decoded.line.resource_projection() == admitted_input(row).resource_id
                && pending.decoded.line.region_projection() == present_text(row.region)
                && pending.decoded.line.service_projection() == present_text(row.service)
            && preserves_decoded_values(row, pending.decoded.line, pending.decoded.usage_amount),
        Err(_) => true,
    },
))]
fn prepare_adaptation<'row, 'a>(
    row: &'row Cur2ExportRow<'a>,
) -> Result<Adaptation<'row, 'a>, Cur2AdapterError> {
    let source = admit_for_publication(row)?;
    let prepared = decode_inputs(&source);
    #[cfg(inventory_verus)]
    proof! {
        if let Ok(fields) = &prepared {
            if valid_for_decoding(row) {
                assert(prepared_texts(row, fields.period, fields.amount));
                assert(valid_normalization(&raw_input(row, fields.period, fields.amount)));
            }
        }
    }
    let decoded = match decode_row(&source, prepared) {
        Ok(decoded) => decoded,
        Err(error) => {
            #[cfg(inventory_verus)]
            proof! { adaptation_from_preparation(row, prepared, Err(error)); }
            return Err(error);
        }
    };
    let adaptation = match row.reservation_arn {
        Some(arn) if !arn.is_empty() => Ok(Adaptation::Pending(PendingReservation {
            source,
            decoded,
            arn,
        })),
        _ => match publish_cur2_line(&source, decoded, ReservationEvidence::Absent) {
            Ok(line) => Ok(Adaptation::Published(line)),
            Err(error) => Err(error),
        },
    };
    #[cfg(inventory_verus)]
    proof! { adaptation_from_preparation(row, prepared, adaptation); }
    adaptation
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == publication_result(pending.source.row, pending.decoded, ReservationEvidence::Parsed(reservation)),
    result.is_err() ==> error_row(result->Err_0) == Some(pending.source.row.row_number),
    result.is_ok() == reservation.is_some(),
    result.is_ok() ==> result->Ok_0.resource_projection() == admitted_input(pending.source.row).resource_id,
    result.is_ok() && pending.source.row.resource_id.is_none()
        ==> result->Ok_0.resource_projection().is_none(),
    result.is_ok() && admitted_input(pending.source.row).resource_id.is_some()
        ==> result->Ok_0.resource_projection() == pending.source.row.resource_id,
    result.is_ok() ==> result->Ok_0.row_number == pending.source.row.row_number
        && result->Ok_0.line_item_type == present_text(pending.source.row.line_item_type)
        && result->Ok_0.interval == source_interval(pending.source.row)
        && result->Ok_0.reservation_arn == reservation
        && preserves_decoded_values(pending.source.row, result->Ok_0.normalized, result->Ok_0.usage_amount),
    reservation.is_none() ==> result == Err(Cur2AdapterError::InvalidReservation {
        row_number: pending.source.row.row_number,
    }),
))]
fn publish_reservation<'a>(
    pending: PendingReservation<'_, 'a>,
    reservation: Option<ReservationArn<'a>>,
) -> Published<'a> {
    #[cfg(inventory_verus)]
    proof! { use_type_invariant(&pending); }
    publish_cur2_line(
        &pending.source,
        pending.decoded,
        ReservationEvidence::Parsed(reservation),
    )
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match admission_error(row) {
        Some(error) => result == Err(error),
        None => result.is_ok(),
    },
    result.is_err() ==> error_row(result->Err_0) == Some(row.row_number),
    result.is_ok() ==> result->Ok_0.row == row && result->Ok_0.matches_source(),
))]
fn admit_for_publication<'row, 'a>(
    row: &'row Cur2ExportRow<'a>,
) -> Result<AdmittedSource<'row, 'a>, Cur2AdapterError> {
    let bedrock_model = validate_product_model(row.row_number, row.bedrock_model)?;
    let admitted = match decision::admit_row(row) {
        Ok(admitted) => admitted,
        Err(AdmissionFault::Required(fault)) => {
            return Err(Cur2AdapterError::InvalidRequiredField {
                row_number: fault.row_number,
                field: fault.field,
                state: fault.state,
            });
        }
        Err(AdmissionFault::InvalidLineItemType { row_number }) => {
            return Err(Cur2AdapterError::InvalidValue {
                row_number,
                field: RequiredField::LineItemType,
            });
        }
    };
    let interval = UsageInterval {
        start: present(row.usage_start),
        end: present(row.usage_end),
    };
    Ok(AdmittedSource {
        row,
        admitted,
        interval,
        bedrock_model,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    prepared_from_row(source.row, result),
    result.is_ok() ==> prepared_texts(source.row, result->Ok_0.period, result->Ok_0.amount)
        && exact_usage(source.row, result->Ok_0.usage_amount),
    valid_for_decoding(source.row) ==> result.is_ok(),
))]
fn decode_inputs<'a>(source: &AdmittedSource<'_, 'a>) -> Inputs<'a> {
    #[cfg(inventory_verus)]
    proof! { use_type_invariant(source); }
    let row = source.row;
    let period = match text::billing_period(present(row.bill_billing_period_start_date)) {
        Ok(period) => period,
        Err(field) => return Err(InputFault::Value(field)),
    };
    if let Err(field) = text::usage_interval(source.interval, source.admitted.kind) {
        return Err(InputFault::Value(field));
    }
    let usage = text::exact_decimal(present(row.usage_amount));
    let usage_amount = match decode_usage_amount(usage) {
        Ok(amount) => amount,
        Err(fault) => {
            #[cfg(inventory_verus)]
            proof! { preparation_with_usage(row, usage, Err(fault)); }
            return Err(fault);
        }
    };
    let amount = text::optional_exact_decimal(row.amount);
    let prepared = Ok(DecodeInputs {
        period,
        usage_amount,
        amount,
    });
    #[cfg(inventory_verus)]
    proof! { preparation_with_usage(row, usage, prepared); }
    prepared
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match decimal_result(text) {
        Ok(amount) => Ok(amount),
        Err(error) => Err(InputFault::UsageAmount(error)),
    },
    valid_decimal_text(text) ==> result.is_ok(),
    result.is_ok() ==> decimal::exact(text.spec_bytes(), result->Ok_0.units()),
))]
fn decode_usage_amount(text: &str) -> Result<DecimalScaled, InputFault> {
    match parse_decimal(text) {
        Ok(amount) => Ok(amount),
        Err(error) => Err(InputFault::UsageAmount(error)),
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match prepared {
        Ok(fields) => {
            let raw = raw_input(source.row, fields.period, fields.amount);
            valid_normalization(&raw) && account_id_valid(raw.payer_account)
                && optional_account_id_valid(raw.usage_account) ==> result.is_ok()
        },
        Err(_) => true,
    },
    result.is_err() ==> error_row(result->Err_0) == Some(source.row.row_number),
    result.is_ok() ==> result->Ok_0.line.resource_projection() == admitted_input(source.row).resource_id,
    result.is_ok() ==> result->Ok_0.line.region_projection() == present_text(source.row.region),
    result.is_ok() ==> result->Ok_0.line.service_projection() == present_text(source.row.service),
    result.is_ok() ==> normalized_account_fault(&result->Ok_0.line).is_none(),
    result.is_ok() ==> prepared.is_ok() && result->Ok_0.usage_amount == prepared->Ok_0.usage_amount
        && result->Ok_0.line.period_projection() == prepared->Ok_0.period
        && prepared->Ok_0.amount.is_some()
        && decimal::exact(prepared->Ok_0.amount->Some_0.spec_bytes(), result->Ok_0.line.amount_projection().units()),
))]
fn decode_row<'a>(
    source: &AdmittedSource<'_, 'a>,
    prepared: Inputs<'a>,
) -> Result<DecodedLine<'a>, Cur2AdapterError> {
    let row_number = source.row.row_number;
    let fields = match prepared {
        Err(fault) => return Err(for_row(row_number, DecodeFault::Input(fault))),
        Ok(fields) => fields,
    };
    let raw = prepare_raw(source, fields.period, fields.amount);
    let line = match parse_normalization_input(&raw) {
        Err(error) => return Err(for_row(row_number, DecodeFault::Normalization(error))),
        Ok(line) => line,
    };
    if let Some(field) = validate_normalized_accounts(&line) {
        return Err(for_row(row_number, DecodeFault::Account(field)));
    }
    Ok(DecodedLine {
        usage_amount: fields.usage_amount,
        line,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == fbc_model(parsed),))]
fn failed_before_currency<'a>(parsed: &Result<CurLine<'a>, CurParseError>) -> bool {
    match parsed {
        Err(
            CurParseError::EmptyField(CurField::Amount)
            | CurParseError::FieldTooLong(CurField::Amount),
        ) => false,
        Err(
            CurParseError::EmptyField(_)
            | CurParseError::FieldTooLong(_)
            | CurParseError::InvalidIdentity(_)
            | CurParseError::InvalidPeriod,
        ) => true,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    valid_normalization(raw) ==> result.is_ok(),
    result.is_ok() ==> result->Ok_0.resource_projection() == raw.resource_id,
    result.is_ok() ==> result->Ok_0.payer_projection() == raw.payer_account,
    result.is_ok() ==> result->Ok_0.usage_account_projection() == raw.usage_account,
    result.is_ok() ==> result->Ok_0.region_projection() == raw.region,
    result.is_ok() ==> result->Ok_0.service_projection() == raw.service,
    result.is_ok() ==> result->Ok_0.period_projection() == raw.period,
    result.is_ok() ==> raw.amount.is_some()
        && decimal::exact(raw.amount->Some_0.spec_bytes(), result->Ok_0.amount_projection().units()),
))]
fn parse_normalization_input<'a>(raw: &RawCurLine<'a>) -> Result<CurLine<'a>, CurParseError> {
    let parsed = parse_cur_line(raw);
    if failed_before_currency(&parsed) && Currency::parse(raw.currency).is_err() {
        return Err(CurParseError::InvalidCurrency);
    }
    parsed
}

#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == same_resource(expected, actual),))]
fn resource_ids_match(expected: Option<&str>, actual: Option<&str>) -> bool {
    match (expected, actual) {
        (Some(expected), Some(actual)) => expected == actual,
        (None, None) => true,
        _ => false,
    }
}

fn validate_product_model(
    row_number: usize,
    product_model: Option<&str>,
) -> Result<Option<&str>, Cur2AdapterError> {
    match product_model {
        None | Some("") => Ok(None),
        Some(value) if value.len() <= super::MAX_CUR2_IDENTITY_BYTES => Ok(Some(value)),
        Some(_) => Err(Cur2AdapterError::InvalidProductModel { row_number }),
    }
}

fn publish_cur2_line<'a>(
    source: &AdmittedSource<'_, 'a>,
    decoded: DecodedLine<'a>,
    reservation: ReservationEvidence<'a>,
) -> Published<'a> {
    #[cfg(inventory_verus)]
    proof! {
        use_type_invariant(source);
    }
    let row_number = source.row.row_number;
    let reservation_arn = match reservation {
        ReservationEvidence::Absent => None,
        ReservationEvidence::Parsed(Some(arn)) => Some(arn),
        ReservationEvidence::Parsed(None) => {
            return Err(Cur2AdapterError::InvalidReservation { row_number });
        }
    };
    if !resource_ids_match(source.admitted.resource_id, decoded.line.resource_id()) {
        return Err(Cur2AdapterError::ResourceMismatch { row_number });
    }
    let line = Cur2Line {
        row_number,
        line_item_type: source.admitted.kind,
        reservation_arn,
        interval: source.interval,
        usage_amount: decoded.usage_amount,
        normalized: decoded.line,
        bedrock_model: source.bedrock_model,
    };
    #[cfg(inventory_verus)]
    proof! {
        line.resource_projection_matches();
    }
    Ok(line)
}

#[cfg_attr(inventory_verus, verus_spec(error => ensures
    error == decode_error(row_number, fault),
    error_row(error) == Some(row_number),
))]
fn for_row(row_number: usize, fault: DecodeFault) -> Cur2AdapterError {
    match fault {
        DecodeFault::Input(InputFault::Value(field)) => {
            Cur2AdapterError::InvalidValue { row_number, field }
        }
        DecodeFault::Input(InputFault::UsageAmount(source)) => {
            Cur2AdapterError::InvalidUsageAmount { row_number, source }
        }
        DecodeFault::Normalization(CurParseError::InvalidCurrency) => {
            Cur2AdapterError::InvalidValue {
                row_number,
                field: RequiredField::Currency,
            }
        }
        DecodeFault::Normalization(source) => {
            Cur2AdapterError::Normalization { row_number, source }
        }
        DecodeFault::Account(field) => Cur2AdapterError::InvalidAccount { row_number, field },
    }
}

#[cfg_attr(inventory_verus, verus_spec(raw => ensures raw == raw_input(source.row, period, amount),))]
fn prepare_raw<'a>(
    source: &AdmittedSource<'_, 'a>,
    period: &'a str,
    amount: Option<&'a str>,
) -> RawCurLine<'a> {
    #[cfg(inventory_verus)]
    proof! {
        use_type_invariant(source);
    }
    let row = source.row;
    RawCurLine {
        payer_account: present(row.payer_account),
        usage_account: row.usage_account,
        region: present(row.region),
        service: present(row.service),
        usage: present(row.usage),
        period,
        currency: present(row.currency),
        amount,
        resource_id: source.admitted.resource_id,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn adapts_row<'a>(row: &Cur2ExportRow<'a>, result: Published<'a>) -> bool {
        dispatch_matches(row, result)
            && (admission_error(row).is_some() ==> result == Err(admission_error(row).unwrap()))
            && (result.is_err() ==> error_row(result->Err_0) == Some(row.row_number))
            && (valid_for_decoding(row) ==> reservation_dispatch(row, result))
            && (result.is_ok() ==> result->Ok_0.row_number == row.row_number
                && result->Ok_0.line_item_type == present_text(row.line_item_type)
                && result->Ok_0.interval == source_interval(row)
                && result->Ok_0.reservation_arn == row_reservation(row)
                && result->Ok_0.reservation_arn.is_none() == reservation_text(row).is_none()
                && result->Ok_0.resource_projection() == admitted_input(row).resource_id
                && (row.resource_id.is_none() ==> result->Ok_0.resource_projection().is_none())
                && (admitted_input(row).resource_id.is_some()
                    ==> result->Ok_0.resource_projection() == row.resource_id)
                && preserves_decoded_values(row, result->Ok_0.normalized, result->Ok_0.usage_amount))
    }

    spec fn dispatch_matches<'row, 'a>(row: &'row Cur2ExportRow<'a>, result: Published<'a>) -> bool {
        exists|preparation: Result<Adaptation<'row, 'a>, Cur2AdapterError>|
            #[trigger] dispatch_from(preparation, result) && adaptation_matches(row, preparation)
    }

    spec fn dispatch_from<'row, 'a>(
        preparation: Result<Adaptation<'row, 'a>, Cur2AdapterError>, result: Published<'a>,
    ) -> bool {
        match preparation {
            Err(error) => result == Err(error),
            Ok(Adaptation::Published(line)) => result == Ok(line),
            Ok(Adaptation::Pending(pending)) => result == publication_result(
                pending.source.row,
                pending.decoded,
                ReservationEvidence::Parsed(ReservationArn::parse(
                    pending.arn, pending.decoded.line.region_projection(), pending.decoded.line.service_projection(),
                )),
            ),
        }
    }

    spec fn row_reservation<'a>(row: &Cur2ExportRow<'a>) -> Option<ReservationArn<'a>> {
        match reservation_text(row) {
            None => None,
            Some(arn) => ReservationArn::parse(arn, present_text(row.region), present_text(row.service)),
        }
    }

    spec fn reservation_dispatch<'a>(row: &Cur2ExportRow<'a>, result: Published<'a>) -> bool {
        let reservation = row_reservation(row);
        if reservation_text(row).is_some() && reservation.is_none() {
            result == Err(Cur2AdapterError::InvalidReservation { row_number: row.row_number })
        } else {
            result.is_ok() && result->Ok_0.reservation_arn == reservation
        }
    }

    spec fn adaptation_matches<'row, 'a>(
        row: &'row Cur2ExportRow<'a>, result: Result<Adaptation<'row, 'a>, Cur2AdapterError>,
    ) -> bool {
        match admission_error(row) {
            Some(error) => result == Err(error),
            None => exists|prepared: Inputs<'a>| #[trigger] adaptation_from(row, prepared, result),
        }
    }

    spec fn adaptation_from<'row, 'a>(
        row: &'row Cur2ExportRow<'a>, prepared: Inputs<'a>, result: Result<Adaptation<'row, 'a>, Cur2AdapterError>,
    ) -> bool {
        prepared_from_row(row, prepared) && match decoded_result(row, prepared) {
            Err(error) => result == Err(error),
            Ok(decoded) => match reservation_text(row) {
                Some(arn) => match result {
                    Ok(Adaptation::Pending(pending)) => pending.arn == arn
                        && pending.source.row == row && pending.decoded == decoded,
                    _ => false,
                },
                None => result == Ok(Adaptation::Published(published_line(row, decoded.usage_amount, decoded.line, None))),
            },
        }
    }

    proof fn adaptation_from_preparation<'row, 'a>(
        row: &'row Cur2ExportRow<'a>, prepared: Inputs<'a>, result: Result<Adaptation<'row, 'a>, Cur2AdapterError>,
    )
        requires admission_error(row).is_none(), adaptation_from(row, prepared, result),
        ensures adaptation_matches(row, result),
    {
        assert(exists|input: Inputs<'a>| #[trigger] adaptation_from(row, input, result));
    }

    spec fn reservation_text<'a>(row: &Cur2ExportRow<'a>) -> Option<&'a str> {
        match row.reservation_arn {
            Some(arn) if !arn.is_empty() => Some(arn),
            _ => None,
        }
    }

    spec fn prepared_from_row<'a>(row: &Cur2ExportRow<'a>, result: Inputs<'a>) -> bool {
        if !text::valid_billing_start(present_text(row.bill_billing_period_start_date)) {
            result == Err(InputFault::Value(RequiredField::BillingPeriodStartDate))
        } else if let Err(field) = text::interval_result(source_interval(row), present_text(row.line_item_type)) {
            result == Err(InputFault::Value(field))
        } else {
            exists|usage: &'a str| #[trigger] usage_matches(row, usage, result)
        }
    }

    spec fn usage_matches(row: &Cur2ExportRow<'_>, usage: &str, result: Inputs<'_>) -> bool {
        usage.spec_bytes() == text::exact_bytes(present_text(row.usage_amount))
            && match decimal_result(usage) {
                Err(error) => !valid_decimal_text(usage) && result == Err(InputFault::UsageAmount(error)),
                Ok(value) => match result {
                    Ok(fields) => fields.usage_amount == value && prepared_texts(row, fields.period, fields.amount),
                    Err(_) => false,
                },
            }
    }

    proof fn preparation_with_usage<'a>(row: &Cur2ExportRow<'a>, usage: &'a str, result: Inputs<'a>)
        requires text::valid_billing_start(present_text(row.bill_billing_period_start_date)),
            text::interval_result(source_interval(row), present_text(row.line_item_type)).is_ok(),
            usage_matches(row, usage, result),
        ensures prepared_from_row(row, result),
    {
        assert(exists|value: &'a str| #[trigger] usage_matches(row, value, result));
    }

    spec fn exact_usage(row: &Cur2ExportRow<'_>, usage_amount: DecimalScaled) -> bool {
        decimal::exact(text::exact_bytes(present_text(row.usage_amount)), usage_amount.units())
    }

    spec fn preserves_decoded_values(row: &Cur2ExportRow<'_>, line: CurLine<'_>, usage_amount: DecimalScaled) -> bool {
        line.period_projection().spec_bytes() == present_text(row.bill_billing_period_start_date).spec_bytes().take(7)
            && exact_usage(row, usage_amount)
            && match row.amount {
                Some(raw) => decimal::exact(text::exact_bytes(raw), line.amount_projection().units()),
                None => false,
            }
    }

    spec fn prepared_texts(row: &Cur2ExportRow<'_>, period: &str, amount: Option<&str>) -> bool {
        period.spec_bytes() == present_text(row.bill_billing_period_start_date).spec_bytes().take(7)
            && text::optional_exact_bytes(row.amount, amount)
    }

    spec fn valid_for_decoding(row: &Cur2ExportRow<'_>) -> bool {
        let usage = text::exact_bytes(present_text(row.usage_amount));
        admission_error(row).is_none()
            && text::valid_billing_start(present_text(row.bill_billing_period_start_date))
            && text::interval_result(source_interval(row), present_text(row.line_item_type)).is_ok()
            && usage.len() <= MAX_DECIMAL_BYTES && decimal::valid(usage)
            && account_id_valid(present_text(row.payer_account)) && optional_account_id_valid(row.usage_account)
            && (forall|period: &str, amount: Option<&str>| #[trigger] prepared_texts(row, period, amount)
                ==> valid_normalization(&raw_input(row, period, amount)))
    }

    spec fn decoded_result<'a>(row: &Cur2ExportRow<'a>, prepared: Inputs<'a>) -> Result<DecodedLine<'a>, Cur2AdapterError> {
        match prepared {
            Err(fault) => Err(decode_error(row.row_number, DecodeFault::Input(fault))),
            Ok(fields) => match normalization_result(&raw_input(row, fields.period, fields.amount)) {
                Err(error) => Err(decode_error(row.row_number, DecodeFault::Normalization(error))),
                Ok(line) => match normalized_account_fault(&line) {
                    Some(field) => Err(decode_error(row.row_number, DecodeFault::Account(field))),
                    None => Ok(DecodedLine { line, usage_amount: fields.usage_amount }),
                },
            },
        }
    }

    spec fn source_interval<'a>(row: &Cur2ExportRow<'a>) -> UsageInterval<'a> {
        UsageInterval { start: present_text(row.usage_start), end: present_text(row.usage_end) }
    }

    spec fn same_resource(expected: Option<&str>, actual: Option<&str>) -> bool {
        match (expected, actual) {
            (Some(expected), Some(actual)) => expected@ == actual@,
            (None, None) => true,
            _ => false,
        }
    }

    spec fn admitted_input<'a>(row: &Cur2ExportRow<'a>) -> decision::AdmittedRow<'a> {
        decision::AdmittedRow {
            kind: present_text(row.line_item_type),
            resource_id: decision::resource_for_normalization(row.resource_id, MAX_CUR2_IDENTITY_BYTES),
        }
    }

    impl<'row, 'a> PendingReservation<'row, 'a> {
        #[verifier::type_invariant]
        spec fn matches_decoded_row(&self) -> bool {
            reservation_text(self.source.row) == Some(self.arn)
                && self.decoded.line.resource_projection() == admitted_input(self.source.row).resource_id
                && self.decoded.line.region_projection() == present_text(self.source.row.region)
                && self.decoded.line.service_projection() == present_text(self.source.row.service)
                && preserves_decoded_values(self.source.row, self.decoded.line, self.decoded.usage_amount)
        }
    }

    impl<'row, 'a> AdmittedSource<'row, 'a> {
        #[verifier::type_invariant]
        spec fn matches_source(&self) -> bool {
            admission_error(self.row).is_none()
                && self.admitted == admitted_input(self.row)
                && self.interval == source_interval(self.row)
                && (self.admitted.resource_id.is_some() ==> self.admitted.resource_id == self.row.resource_id)
                && (self.row.resource_id.is_none() ==> self.admitted.resource_id.is_none())
                && self.bedrock_model == product_model_projection(self.row.bedrock_model)
        }
    }

    spec fn raw_input<'a>(row: &Cur2ExportRow<'a>, period: &'a str, amount: Option<&'a str>) -> RawCurLine<'a> {
        RawCurLine {
            payer_account: present_text(row.payer_account),
            usage_account: row.usage_account,
            region: present_text(row.region),
            service: present_text(row.service),
            usage: present_text(row.usage),
            period,
            currency: present_text(row.currency),
            amount,
            resource_id: admitted_input(row).resource_id,
        }
    }

    pub(crate) closed spec fn fbc_model<'a>(parsed: &Result<CurLine<'a>, CurParseError>) -> bool {
        match parsed {
            Err(CurParseError::EmptyField(CurField::Amount) | CurParseError::FieldTooLong(CurField::Amount)) => false,
            Err(CurParseError::EmptyField(_) | CurParseError::FieldTooLong(_)
                | CurParseError::InvalidIdentity(_) | CurParseError::InvalidPeriod) => true,
            _ => false,
        }
    }


    spec fn normalization_result<'a>(raw: &RawCurLine<'a>) -> Result<CurLine<'a>, CurParseError> {
        let parsed = normalized_result(raw);
        if fbc_model(&parsed) && !Currency::valid_text(raw.currency) {
            Err(CurParseError::InvalidCurrency)
        } else {
            parsed
        }
    }

    impl<'a> ReservationEvidence<'a> {
        spec fn accepted(self) -> bool {
            match self {
                Self::Parsed(None) => false,
                _ => true,
            }
        }
    }

    spec fn publication_result<'a>(
        row: &Cur2ExportRow<'a>,
        decoded: DecodedLine<'a>,
        reservation: ReservationEvidence<'a>,
    ) -> Published<'a> {
        let arn = match reservation {
            ReservationEvidence::Absent => None,
            ReservationEvidence::Parsed(arn) => arn,
        };
        if !reservation.accepted() {
            Err(Cur2AdapterError::InvalidReservation { row_number: row.row_number })
        } else if !same_resource(admitted_input(row).resource_id, decoded.line.resource_projection()) {
            Err(Cur2AdapterError::ResourceMismatch { row_number: row.row_number })
        } else {
            Ok(published_line(row, decoded.usage_amount, decoded.line, arn))
        }
    }

    spec fn published_line<'a>(row: &Cur2ExportRow<'a>, usage_amount: DecimalScaled,
        normalized: CurLine<'a>, reservation_arn: Option<ReservationArn<'a>>) -> Cur2Line<'a> {
        Cur2Line {
            row_number: row.row_number,
            line_item_type: present_text(row.line_item_type),
            reservation_arn,
            interval: source_interval(row),
            usage_amount,
            normalized,
            bedrock_model: match row.bedrock_model {
                Some(model) if model@.len() > 0 => Some(model),
                _ => None,
            },
        }
    }

    spec fn decode_error(row_number: usize, fault: DecodeFault) -> Cur2AdapterError {
        match fault {
            DecodeFault::Input(InputFault::Value(field)) => Cur2AdapterError::InvalidValue { row_number, field },
            DecodeFault::Input(InputFault::UsageAmount(source)) => Cur2AdapterError::InvalidUsageAmount { row_number, source },
            DecodeFault::Normalization(CurParseError::InvalidCurrency) => Cur2AdapterError::InvalidValue {
                row_number, field: RequiredField::Currency,
            },
            DecodeFault::Normalization(source) => Cur2AdapterError::Normalization { row_number, source },
            DecodeFault::Account(field) => Cur2AdapterError::InvalidAccount { row_number, field },
        }
    }

    spec fn error_row(error: Cur2AdapterError) -> Option<usize> {
        match error {
            Cur2AdapterError::TooManyRows | Cur2AdapterError::AllocationFailure => None,
            Cur2AdapterError::InvalidRequiredField { row_number, .. }
            | Cur2AdapterError::InvalidValue { row_number, .. }
            | Cur2AdapterError::InvalidUsageAmount { row_number, .. }
            | Cur2AdapterError::InvalidAccount { row_number, .. }
            | Cur2AdapterError::InvalidReservation { row_number }
            | Cur2AdapterError::ResourceMismatch { row_number }
            | Cur2AdapterError::InvalidProductModel { row_number }
            | Cur2AdapterError::Normalization { row_number, .. } => Some(row_number),
        }
    }

    spec fn admission_error(row: &Cur2ExportRow<'_>) -> Option<Cur2AdapterError> {
        if !product_model_valid(row.bedrock_model) {
            Some(Cur2AdapterError::InvalidProductModel { row_number: row.row_number })
        } else {
            match decision::row_required_fault(row) {
                Some(fault) => Some(Cur2AdapterError::InvalidRequiredField {
                    row_number: row.row_number, field: fault.field, state: fault.state,
                }),
                None if !decision::line_type_admitted(present_text(row.line_item_type)) =>
                    Some(Cur2AdapterError::InvalidValue {
                        row_number: row.row_number, field: RequiredField::LineItemType,
                    }),
                None => None,
            }
        }
    }

    spec fn product_model_valid(model: Option<&str>) -> bool {
        match model {
            None | Some("") => true,
            Some(value) => value@.len() <= super::MAX_CUR2_IDENTITY_BYTES as int,
        }
    }

    spec fn product_model_projection(model: Option<&str>) -> Option<&str> {
        match model {
            Some(value) if value@.len() > 0 => Some(value),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Cur2ExportRow, FieldState, adapt_cur2_row, adapt_cur2_rows, valid};
    use super::{
        Cur2AdapterError, RequiredField, ReservationEvidence, admit_for_publication, decode_inputs,
        decode_row, publish_cur2_line,
    };
    use crate::finance::charge_category::{ChargeCategory, classify_cur_line};
    use crate::finance::cur_line::CurParseError;
    use crate::finance::resource_identity::{CurResourceIdentity, normalize_cur_line};
    use crate::prices::p01::PriceError;

    #[test]
    fn same_row_replay_rejects_bad_cost_and_retains_corrected_evidence()
    -> Result<(), Cur2AdapterError> {
        const ID: &str = "i-0123456789abcdef0";
        let accepted = Cur2ExportRow {
            row_number: 77,
            line_item_type: Some("Fee"),
            bill_billing_period_start_date: Some("2026-01-01T00:00:00.000Z"),
            usage_start: Some("2026-01-05T12:00:00.00000000001Z"),
            usage_end: Some("2026-01-05T12:00:00.00000000002Z"),
            usage_amount: Some("1.250000000000"),
            amount: Some("0.250000000000"),
            ..valid(Some(ID))
        };
        let corrected = Cur2ExportRow {
            amount: Some("0.500000000000"),
            ..accepted
        };
        let rejections = [
            (
                None,
                Cur2AdapterError::InvalidRequiredField {
                    row_number: 77,
                    field: RequiredField::Amount,
                    state: FieldState::Missing,
                },
            ),
            (
                Some("1e3"),
                Cur2AdapterError::Normalization {
                    row_number: 77,
                    source: CurParseError::InvalidAmount(PriceError::InvalidDecimal),
                },
            ),
        ];
        for _ in 0..2 {
            observe_fee(&accepted, ID, 2_500_000_000)?;
        }
        for (amount, rejection) in rejections {
            let rejected = Cur2ExportRow { amount, ..accepted };
            for _ in 0..2 {
                assert_eq!(adapt_cur2_row(&rejected), Err(rejection));
                assert_eq!(adapt_cur2_rows(&[accepted, rejected]), Err(rejection));
            }
            observe_fee(&corrected, ID, 5_000_000_000)?;
        }
        Ok(())
    }

    fn observe_fee(row: &Cur2ExportRow<'_>, id: &str, units: i128) -> Result<(), Cur2AdapterError> {
        let line = adapt_cur2_row(row)?;
        let batch = adapt_cur2_rows(std::slice::from_ref(row))?;
        assert_eq!(batch.as_slice(), &[line]);
        for line in std::iter::once(&line).chain(&batch) {
            assert_eq!(line.row_number(), 77);
            assert_eq!(line.normalized().period(), "2026-01");
            assert_eq!(
                line.usage_interval().start(),
                "2026-01-05T12:00:00.00000000001Z"
            );
            assert_eq!(
                line.usage_interval().end(),
                "2026-01-05T12:00:00.00000000002Z"
            );
            assert_eq!(line.usage_amount().scaled_units(), 12_500_000_000);
            let charge = classify_cur_line(line);
            assert_eq!(charge.category(), ChargeCategory::Fee);
            assert_eq!(charge.line().amount().scaled_units(), units);
            assert!(matches!(
                normalize_cur_line(charge.line().normalized()),
                CurResourceIdentity::Matched(key) if key.resource_id().as_str() == id
            ));
        }
        Ok(())
    }

    #[test]
    fn publication_rejects_dropped_added_and_substituted_resources() -> Result<(), Cur2AdapterError>
    {
        for (expected, actual) in [
            (Some("table/Orders"), None),
            (None, Some("table/Orders")),
            (Some("table/Orders"), Some("table/orders")),
        ] {
            let row = valid(expected);
            let source = admit_for_publication(&row)?;
            let actual_row = valid(actual);
            let actual_source = admit_for_publication(&actual_row)?;
            let decoded = decode_row(&actual_source, decode_inputs(&actual_source))?;
            assert_eq!(
                publish_cur2_line(&source, decoded, ReservationEvidence::Absent),
                Err(Cur2AdapterError::ResourceMismatch {
                    row_number: row.row_number,
                }),
            );
        }
        Ok(())
    }
}
