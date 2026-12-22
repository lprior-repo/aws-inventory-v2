//! Pure projection of CUR 2.0 Parquet rows onto `Cur2ExportRow`
//! (`OpenPart` schema check and `ReadRow` in specs/tla/cost_command).

use super::convert::{
    ConvError, Decimal, TimeUnit, cost_to_decimal, double_to_decimal, timestamp_text,
};
use super::refusal::{Reason, Refusal, refuse};
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use parquet::basic::{
    ConvertedType, LogicalType, Repetition, TimeUnit as ParquetTimeUnit, Type as PhysicalType,
};
use parquet::record::{Field, Row};
use parquet::schema::types::{SchemaDescriptor, Type, TypePtr};
use std::sync::Arc;

/// The `Cur2ExportRow` field a column fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    LineItemType,
    ReservationArn,
    PeriodStart,
    PayerAccount,
    UsageAccount,
    Region,
    Service,
    Usage,
    UsageStart,
    UsageEnd,
    UsageAmount,
    Amount,
    Currency,
    ResourceId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expected {
    String,
    Double,
    Timestamp,
}

/// One projected CUR 2.0 column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    pub name: &'static str,
    pub slot: Slot,
    pub expected: Expected,
    pub required: bool,
}

const fn column(name: &'static str, slot: Slot, expected: Expected, required: bool) -> Column {
    Column {
        name,
        slot,
        expected,
        required,
    }
}

/// The columns `Cur2ExportRow` needs, by their CUR 2.0 table dictionary names.
pub const COLUMNS: [Column; 14] = [
    column(
        "bill_billing_period_start_date",
        Slot::PeriodStart,
        Expected::Timestamp,
        true,
    ),
    column(
        "bill_payer_account_id",
        Slot::PayerAccount,
        Expected::String,
        true,
    ),
    column(
        "line_item_usage_account_id",
        Slot::UsageAccount,
        Expected::String,
        true,
    ),
    column(
        "line_item_line_item_type",
        Slot::LineItemType,
        Expected::String,
        true,
    ),
    column(
        "line_item_currency_code",
        Slot::Currency,
        Expected::String,
        true,
    ),
    column("line_item_usage_type", Slot::Usage, Expected::String, true),
    column("product_servicecode", Slot::Service, Expected::String, true),
    column("product_region_code", Slot::Region, Expected::String, true),
    column(
        "line_item_usage_start_date",
        Slot::UsageStart,
        Expected::Timestamp,
        true,
    ),
    column(
        "line_item_usage_end_date",
        Slot::UsageEnd,
        Expected::Timestamp,
        true,
    ),
    column(
        "line_item_usage_amount",
        Slot::UsageAmount,
        Expected::Double,
        true,
    ),
    column(
        "line_item_unblended_cost",
        Slot::Amount,
        Expected::Double,
        true,
    ),
    column(
        "reservation_reservation_a_r_n",
        Slot::ReservationArn,
        Expected::String,
        false,
    ),
    column(
        "line_item_resource_id",
        Slot::ResourceId,
        Expected::String,
        false,
    ),
];

/// How a projected column's values are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    String,
    Double,
    Timestamp(TimeUnit),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Projected {
    pub name: &'static str,
    pub slot: Slot,
    pub kind: Kind,
}

/// The projection schema handed to the Parquet row reader and how to read
/// each of its columns, in the same order.
#[derive(Clone, Debug)]
pub struct Projection {
    pub schema: Type,
    pub columns: Vec<Projected>,
}

/// Checks the part's top-level columns against `COLUMNS`: a required column
/// that is absent is `missing_column`; a projected column with another
/// physical or logical type, a repeated or nested one, or a name that occurs
/// twice is `bad_column_type`.
pub fn plan_projection(schema: &SchemaDescriptor) -> Result<Projection, Refusal> {
    let fields = schema.root_schema().get_fields();
    let mut selected: Vec<TypePtr> = Vec::with_capacity(COLUMNS.len());
    let mut columns = Vec::with_capacity(COLUMNS.len());
    for column in COLUMNS {
        let mut matches = fields.iter().filter(|field| field.name() == column.name);
        let field = match (matches.next(), matches.next()) {
            (None, _) if column.required => {
                return Err(refuse(
                    Reason::MissingColumn,
                    format!("required column {} is absent", column.name),
                ));
            }
            (None, _) => continue,
            (Some(_), Some(_)) => {
                return Err(bad_type(column.name, "the column name occurs twice"));
            }
            (Some(field), None) => field,
        };
        let kind =
            column_kind(field, column.expected).map_err(|found| bad_type(column.name, &found))?;
        selected.push(Arc::clone(field));
        columns.push(Projected {
            name: column.name,
            slot: column.slot,
            kind,
        });
    }
    let schema = Type::group_type_builder(schema.root_schema().name())
        .with_fields(selected)
        .build()
        .map_err(|error| {
            refuse(
                Reason::UnreadablePart,
                format!("projection schema: {error}"),
            )
        })?;
    Ok(Projection { schema, columns })
}

fn bad_type(name: &str, found: &str) -> Refusal {
    refuse(
        Reason::BadColumnType,
        format!("column {name} has an unexpected type: {found}"),
    )
}

/// The reading of one field, or a description of the type it has instead.
pub fn column_kind(field: &Type, expected: Expected) -> Result<Kind, String> {
    if !field.is_primitive() {
        return Err("a nested group".to_owned());
    }
    let info = field.get_basic_info();
    if info.has_repetition() && info.repetition() == Repetition::REPEATED {
        return Err("a repeated column".to_owned());
    }
    let physical = field.get_physical_type();
    let logical = info.logical_type_ref();
    let converted = info.converted_type();
    let kind = match (expected, physical) {
        (Expected::String, PhysicalType::BYTE_ARRAY)
            if converted == ConvertedType::UTF8
                && matches!(logical, None | Some(LogicalType::String)) =>
        {
            Some(Kind::String)
        }
        (Expected::Double, PhysicalType::DOUBLE)
            if converted == ConvertedType::NONE && logical.is_none() =>
        {
            Some(Kind::Double)
        }
        (Expected::Timestamp, PhysicalType::INT64) => {
            timestamp_unit(logical, converted).map(Kind::Timestamp)
        }
        _ => None,
    };
    kind.ok_or_else(|| format!("{physical} {converted} {logical:?}"))
}

fn timestamp_unit(logical: Option<&LogicalType>, converted: ConvertedType) -> Option<TimeUnit> {
    match logical {
        Some(LogicalType::Timestamp(timestamp)) if timestamp.is_adjusted_to_u_t_c => {
            match timestamp.unit {
                ParquetTimeUnit::MILLIS => Some(TimeUnit::Millis),
                ParquetTimeUnit::MICROS => Some(TimeUnit::Micros),
                ParquetTimeUnit::NANOS => None,
            }
        }
        Some(_) => None,
        None => match converted {
            ConvertedType::TIMESTAMP_MILLIS => Some(TimeUnit::Millis),
            ConvertedType::TIMESTAMP_MICROS => Some(TimeUnit::Micros),
            _ => None,
        },
    }
}

/// One projected row as owned text, ready to be viewed as a `Cur2ExportRow`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnedRow {
    pub row_number: usize,
    /// The cost's shortest decimal had more than 10 fractional digits.
    pub cost_rounded: bool,
    pub line_item_type: Option<String>,
    pub reservation_arn: Option<String>,
    pub period_start: Option<String>,
    pub payer_account: Option<String>,
    pub usage_account: Option<String>,
    pub region: Option<String>,
    pub service: Option<String>,
    pub usage: Option<String>,
    pub usage_start: Option<String>,
    pub usage_end: Option<String>,
    pub usage_amount: Option<String>,
    pub amount: Option<String>,
    pub currency: Option<String>,
    pub resource_id: Option<String>,
}

impl OwnedRow {
    fn slot_mut(&mut self, slot: Slot) -> &mut Option<String> {
        match slot {
            Slot::LineItemType => &mut self.line_item_type,
            Slot::ReservationArn => &mut self.reservation_arn,
            Slot::PeriodStart => &mut self.period_start,
            Slot::PayerAccount => &mut self.payer_account,
            Slot::UsageAccount => &mut self.usage_account,
            Slot::Region => &mut self.region,
            Slot::Service => &mut self.service,
            Slot::Usage => &mut self.usage,
            Slot::UsageStart => &mut self.usage_start,
            Slot::UsageEnd => &mut self.usage_end,
            Slot::UsageAmount => &mut self.usage_amount,
            Slot::Amount => &mut self.amount,
            Slot::Currency => &mut self.currency,
            Slot::ResourceId => &mut self.resource_id,
        }
    }

    /// The library's view of this row. The `product` map is not projected,
    /// so `bedrock_model` is `None`.
    pub fn view(&self) -> Cur2ExportRow<'_> {
        Cur2ExportRow {
            row_number: self.row_number,
            line_item_type: self.line_item_type.as_deref(),
            reservation_arn: self.reservation_arn.as_deref(),
            bill_billing_period_start_date: self.period_start.as_deref(),
            payer_account: self.payer_account.as_deref(),
            usage_account: self.usage_account.as_deref(),
            region: self.region.as_deref(),
            service: self.service.as_deref(),
            usage: self.usage.as_deref(),
            usage_start: self.usage_start.as_deref(),
            usage_end: self.usage_end.as_deref(),
            usage_amount: self.usage_amount.as_deref(),
            amount: self.amount.as_deref(),
            currency: self.currency.as_deref(),
            resource_id: self.resource_id.as_deref(),
            bedrock_model: None,
        }
    }
}

/// Projects one Parquet row read with `projection` (`ReadRow`): the billing
/// period must be `period` (`wrong_period`), then the cost goes through
/// `Conv` (`nonfinite`, `out_of_range`) and the usage amount through the
/// same rule without the line bound (`nonfinite`). A null stays `None` for
/// the library to judge.
pub fn project_row(
    row: &Row,
    projection: &Projection,
    period: &str,
    row_number: usize,
    part: &str,
) -> Result<OwnedRow, Refusal> {
    let mut owned = OwnedRow {
        row_number,
        ..OwnedRow::default()
    };
    let mut cost = None;
    let mut usage = None;
    let mut values = row.get_column_iter().map(|(_, field)| field);
    for column in &projection.columns {
        let field = values.next().ok_or_else(|| {
            refuse(
                Reason::UnreadablePart,
                format!("{part} row {row_number} has fewer values than projected columns"),
            )
        })?;
        let unexpected = || {
            refuse(
                Reason::UnreadablePart,
                format!(
                    "{part} row {row_number} column {} holds an unexpected value",
                    column.name
                ),
            )
        };
        match (column.kind, field) {
            (_, Field::Null) => {}
            (Kind::String, Field::Str(text)) => *owned.slot_mut(column.slot) = Some(text.clone()),
            (Kind::Double, Field::Double(value)) if column.slot == Slot::Amount => {
                cost = Some(*value)
            }
            (Kind::Double, Field::Double(value)) => usage = Some(*value),
            (Kind::Timestamp(unit), Field::TimestampMillis(value)) if unit == TimeUnit::Millis => {
                *owned.slot_mut(column.slot) = Some(timestamp(*value, unit, column.name)?);
            }
            (Kind::Timestamp(unit), Field::TimestampMicros(value)) if unit == TimeUnit::Micros => {
                *owned.slot_mut(column.slot) = Some(timestamp(*value, unit, column.name)?);
            }
            (Kind::Timestamp(unit), Field::Long(value)) => {
                *owned.slot_mut(column.slot) = Some(timestamp(*value, unit, column.name)?);
            }
            _ => return Err(unexpected()),
        }
    }
    if values.next().is_some() {
        return Err(refuse(
            Reason::UnreadablePart,
            format!("{part} row {row_number} has more values than projected columns"),
        ));
    }
    check_period(owned.period_start.as_deref(), period, part, row_number)?;
    if let Some(value) = cost {
        let Decimal { text, rounded } = cost_to_decimal(value)
            .map_err(|error| conv_refusal(error, "line_item_unblended_cost", part, row_number))?;
        owned.amount = Some(text);
        owned.cost_rounded = rounded;
    }
    if let Some(value) = usage {
        let decimal = double_to_decimal(value)
            .map_err(|error| conv_refusal(error, "line_item_usage_amount", part, row_number))?;
        owned.usage_amount = Some(decimal.text);
    }
    Ok(owned)
}

fn timestamp(value: i64, unit: TimeUnit, name: &str) -> Result<String, Refusal> {
    timestamp_text(value, unit).ok_or_else(|| {
        refuse(
            Reason::UnreadablePart,
            format!("column {name} holds a timestamp that cannot be written as a date"),
        )
    })
}

/// `wrong_period` when the billing period start is in another month. A null
/// start date is left to the library (`invalid_line`).
pub fn check_period(
    start: Option<&str>,
    period: &str,
    part: &str,
    row_number: usize,
) -> Result<(), Refusal> {
    match start {
        Some(text) if text.get(..7) != Some(period) => Err(refuse(
            Reason::WrongPeriod,
            format!(
                "{part} row {row_number} belongs to the billing period starting {text}, not {period}"
            ),
        )),
        _ => Ok(()),
    }
}

fn conv_refusal(error: ConvError, column: &str, part: &str, row_number: usize) -> Refusal {
    match error {
        ConvError::Nonfinite => refuse(
            Reason::Nonfinite,
            format!("{part} row {row_number} column {column} is NaN or infinite"),
        ),
        ConvError::OutOfRange => refuse(
            Reason::OutOfRange,
            format!("{part} row {row_number} column {column} is larger than 10^15 in magnitude"),
        ),
    }
}

#[cfg(test)]
mod tests;
