#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(expected: u8{1 <= expected && expected <= 4}, actual: u8{actual <= 4}) -> bool[actual == 0 || actual == expected]))]
#[cfg_attr(inventory_verus, verus_spec(accepted => ensures
    accepted == (actual == 0 || actual == expected),
))]
pub(super) fn parameter_binding_matches(expected: u8, actual: u8) -> bool {
    actual == 0 || actual == expected
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StatementClass {
    #[cfg_attr(flux, flux::variant(StatementClass[1]))]
    ReadQuery,
    #[cfg_attr(flux, flux::variant(StatementClass[2]))]
    MutationOrOther,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(class: StatementClass[@code]) -> Result<(), ()>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if class == StatementClass::ReadQuery { Ok(()) } else { Err(()) },
))]
pub(super) fn authorize_statement(class: StatementClass) -> Result<(), ()> {
    match class {
        StatementClass::ReadQuery => Ok(()),
        StatementClass::MutationOrOther => Err(()),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SourceFactorKind {
    #[cfg_attr(flux, flux::variant(SourceFactorKind[1]))]
    SnapshotTable,
    #[cfg_attr(flux, flux::variant(SourceFactorKind[2]))]
    ExternalFunction,
    #[cfg_attr(flux, flux::variant(SourceFactorKind[3]))]
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(kind: SourceFactorKind[@code]) -> Result<(), ()>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if kind == SourceFactorKind::SnapshotTable { Ok(()) } else { Err(()) },
))]
pub(super) fn authorize_source_factor(kind: SourceFactorKind) -> Result<(), ()> {
    match kind {
        SourceFactorKind::SnapshotTable => Ok(()),
        SourceFactorKind::ExternalFunction | SourceFactorKind::Other => Err(()),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AggregateKind {
    #[cfg_attr(flux, flux::variant(AggregateKind[1]))]
    Count,
    #[cfg_attr(flux, flux::variant(AggregateKind[2]))]
    Sum,
    #[cfg_attr(flux, flux::variant(AggregateKind[3]))]
    Min,
    #[cfg_attr(flux, flux::variant(AggregateKind[4]))]
    Max,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(name: &str) -> Option<AggregateKind>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (if name@ == "count"@ { Some(AggregateKind::Count) }
        else if name@ == "sum"@ { Some(AggregateKind::Sum) }
        else if name@ == "min"@ { Some(AggregateKind::Min) }
        else if name@ == "max"@ { Some(AggregateKind::Max) }
        else { None }),
))]
pub(super) fn authorize_aggregate_function(name: &str) -> Option<AggregateKind> {
    if name == "count" {
        Some(AggregateKind::Count)
    } else if name == "sum" {
        Some(AggregateKind::Sum)
    } else if name == "min" {
        Some(AggregateKind::Min)
    } else if name == "max" {
        Some(AggregateKind::Max)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(count: i64, present: bool) -> bool[!present || count < 9223372036854775807]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (!present || count < i64::MAX),
))]
pub(super) fn aggregate_count_can_increment(count: i64, present: bool) -> bool {
    !present || count < i64::MAX
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(next: usize, limit: usize) -> bool[next <= limit]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (next as int <= limit as int),
))]
pub(super) fn work_within_limit(next: usize, limit: usize) -> bool {
    next <= limit
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(value) => value as int == count as int + if present { 1int } else { 0int },
        Err(()) => present && count == i64::MAX,
    },
))]
pub(super) fn aggregate_count_step(count: i64, present: bool) -> Result<i64, ()> {
    if !aggregate_count_can_increment(count, present) {
        return Err(());
    }
    if present {
        count.checked_add(1).ok_or(())
    } else {
        Ok(count)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[value >= -9223372036854775808 && value <= 9223372036854775807]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (i64::MIN as int <= value as int && value as int <= i64::MAX as int),
))]
pub(super) fn value_fits_i64(value: i128) -> bool {
    if value < -9_223_372_036_854_775_808i128 {
        return false;
    }
    if value > 9_223_372_036_854_775_807i128 {
        return false;
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if i64::MIN as int <= value as int <= i64::MAX as int {
        Some(value as i64)
    } else {
        None
    },
))]
pub(super) fn checked_i64_result(value: i128) -> Option<i64> {
    if value_fits_i64(value) {
        i64::try_from(value).ok()
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SqlValue<'a> {
    Null,
    Boolean(bool),
    Integer(i64),
    Text(&'a str),
    TimestampMillis(i64),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SqlEquality {
    Equal,
    NotEqual,
    Null,
    TypeMismatch,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match value {
        SqlValue::Boolean(admitted) => result == Ok(admitted),
        SqlValue::Null => result == Ok(false),
        _ => result == Err(()),
    },
))]
pub(super) fn filter_row_admission(value: SqlValue<'_>) -> Result<bool, ()> {
    match value {
        SqlValue::Boolean(admitted) => Ok(admitted),
        SqlValue::Null => Ok(false),
        SqlValue::Integer(_) | SqlValue::Text(_) | SqlValue::TimestampMillis(_) => Err(()),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match (left, right) {
        (SqlValue::Null, _) | (_, SqlValue::Null) => SqlEquality::Null,
        (SqlValue::Boolean(left), SqlValue::Boolean(right)) => {
            if left == right { SqlEquality::Equal } else { SqlEquality::NotEqual }
        }
        (SqlValue::Integer(left), SqlValue::Integer(right))
        | (SqlValue::TimestampMillis(left), SqlValue::TimestampMillis(right)) => {
            if left == right { SqlEquality::Equal } else { SqlEquality::NotEqual }
        }
        (SqlValue::Text(left), SqlValue::Text(right)) => {
            if left@ == right@ { SqlEquality::Equal } else { SqlEquality::NotEqual }
        }
        _ => SqlEquality::TypeMismatch,
    },
))]
pub(super) fn sql_typed_equality(left: SqlValue<'_>, right: SqlValue<'_>) -> SqlEquality {
    match (left, right) {
        (SqlValue::Null, _) | (_, SqlValue::Null) => SqlEquality::Null,
        (SqlValue::Boolean(boolean_left), SqlValue::Boolean(boolean_right)) => {
            if boolean_left == boolean_right {
                SqlEquality::Equal
            } else {
                SqlEquality::NotEqual
            }
        }
        (SqlValue::Integer(integer_left), SqlValue::Integer(integer_right))
        | (SqlValue::TimestampMillis(integer_left), SqlValue::TimestampMillis(integer_right)) => {
            if integer_left == integer_right {
                SqlEquality::Equal
            } else {
                SqlEquality::NotEqual
            }
        }
        (SqlValue::Text(text_left), SqlValue::Text(text_right)) => {
            if text_left == text_right {
                SqlEquality::Equal
            } else {
                SqlEquality::NotEqual
            }
        }
        _ => SqlEquality::TypeMismatch,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match (left, right) {
        (SqlValue::Null, SqlValue::Null) => true,
        (SqlValue::Null, _) | (_, SqlValue::Null) => false,
        (SqlValue::Boolean(left), SqlValue::Boolean(right)) => left == right,
        (SqlValue::Integer(left), SqlValue::Integer(right))
        | (SqlValue::TimestampMillis(left), SqlValue::TimestampMillis(right)) => left == right,
        (SqlValue::Text(left), SqlValue::Text(right)) => left@ == right@,
        _ => false,
    },
))]
pub(super) fn group_key_component_equal(left: SqlValue<'_>, right: SqlValue<'_>) -> bool {
    match (left, right) {
        (SqlValue::Null, SqlValue::Null) => true,
        (SqlValue::Null, _) | (_, SqlValue::Null) => false,
        _ => match sql_typed_equality(left, right) {
            SqlEquality::Equal => true,
            SqlEquality::NotEqual => false,
            SqlEquality::Null => false,
            SqlEquality::TypeMismatch => false,
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (result, value) {
        (Ok(next), SqlValue::Null) => next == count,
        (Ok(next), _) => next as int == count as int + 1int,
        (Err(()), SqlValue::Null) => false,
        (Err(()), _) => count == i64::MAX,
    },
))]
pub(super) fn counted_row_step(count: i64, value: SqlValue<'_>) -> Result<i64, ()> {
    let present = !matches!(value, SqlValue::Null);
    aggregate_count_step(count, present)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (keys_match && match (group_value, row_value) {
        (SqlValue::Null, SqlValue::Null) => true,
        (SqlValue::Null, _) | (_, SqlValue::Null) => false,
        (SqlValue::Boolean(left), SqlValue::Boolean(right)) => left == right,
        (SqlValue::Integer(left), SqlValue::Integer(right))
        | (SqlValue::TimestampMillis(left), SqlValue::TimestampMillis(right)) => left == right,
        (SqlValue::Text(left), SqlValue::Text(right)) => left@ == right@,
        _ => false,
    }),
))]
pub(super) fn group_membership_step(
    keys_match: bool,
    group_value: SqlValue<'_>,
    row_value: SqlValue<'_>,
) -> bool {
    keys_match && group_key_component_equal(group_value, row_value)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match admission {
        SqlValue::Boolean(admitted) => Ok(keys_match && admitted),
        SqlValue::Null => Ok(false),
        _ => Err(()),
    },
))]
pub(super) fn row_for_group(keys_match: bool, admission: SqlValue<'_>) -> Result<bool, ()> {
    let admitted = filter_row_admission(admission)?;
    Ok(keys_match && admitted)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (result, admission) {
        (Ok(next), SqlValue::Boolean(admitted)) => {
            (next as int) == (count as int) + (if keys_match && admitted { 1int } else { 0int })
        }
        (Ok(next), SqlValue::Null) => next == count,
        (Ok(_), _) => false,
        (Err(()), SqlValue::Boolean(admitted)) => {
            count == i64::MAX && keys_match && admitted
        }
        (Err(()), SqlValue::Null) => false,
        (Err(()), _) => true,
    },
))]
pub(super) fn admitted_group_count_step(
    count: i64,
    keys_match: bool,
    admission: SqlValue<'_>,
) -> Result<i64, ()> {
    let member = row_for_group(keys_match, admission)?;
    aggregate_count_step(count, member)
}
