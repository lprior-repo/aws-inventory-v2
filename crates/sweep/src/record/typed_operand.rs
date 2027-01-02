use std::borrow::Cow;
use std::fmt::Write;

use super::{IdentityTextOperandValidation, SweepError, path_value};
use inventory_core::record::{FieldId, RecordRead, ValueRef};
pub(super) fn integer<'a>(
    record: &'a dyn RecordRead,
    path: &[FieldId],
    minimum: i64,
    maximum: i64,
) -> Result<Cow<'a, str>, SweepError> {
    if minimum > maximum {
        return Err(SweepError::Operation("invalid identity integer bounds"));
    }
    let value = path_value(record.root(), path)?
        .ok_or(SweepError::Operation("modeled identity path is absent"))?;
    let ValueRef::Int(int_value) = value else {
        return Err(SweepError::Operation(
            "modeled identity operand must be integer",
        ));
    };
    if !(minimum..=maximum).contains(&int_value) {
        return Err(SweepError::Operation(
            "modeled identity integer is out of range",
        ));
    }
    Ok(Cow::Owned(int_value.to_string()))
}

pub(super) fn string_list<'a>(
    record: &'a dyn RecordRead,
    path: &[FieldId],
    max_items: u32,
    max_item_bytes: u32,
    element: &IdentityTextOperandValidation<'_, '_>,
) -> Result<Cow<'a, str>, SweepError> {
    if !(1..=64).contains(&max_items) || !(1..=4096).contains(&max_item_bytes) {
        return Err(SweepError::Operation("invalid identity string list bounds"));
    }
    let (list, count) = checked_list(record, path, max_items)?;
    let mut text = String::new();
    write!(text, "list:{count}")
        .map_err(|_| SweepError::Operation("identity formatting failed"))?;
    list.try_iter()?
        .take(65)
        .try_for_each(|value| append_member(&mut text, &value?, max_item_bytes, element))?;
    Ok(Cow::Owned(text))
}

fn checked_list<'a>(
    record: &'a dyn RecordRead,
    path: &[FieldId],
    max_items: u32,
) -> Result<(inventory_core::record::ListRef<'a>, usize), SweepError> {
    let value = path_value(record.root(), path)?
        .ok_or(SweepError::Operation("modeled identity path is absent"))?;
    let ValueRef::List(list) = value else {
        return Err(SweepError::Operation(
            "modeled identity operand must be string list",
        ));
    };
    let count = list.count()?;
    if u32::try_from(count).map_or(true, |item_count| item_count > max_items) {
        return Err(SweepError::Operation(
            "modeled identity string list count is out of range",
        ));
    }
    Ok((list, count))
}

fn append_member(
    text: &mut String,
    value: &ValueRef<'_>,
    max_item_bytes: u32,
    element: &IdentityTextOperandValidation<'_, '_>,
) -> Result<(), SweepError> {
    let ValueRef::Text(component) = *value else {
        return Err(SweepError::Operation(
            "modeled identity list member must be text",
        ));
    };
    if component.is_empty()
        || component.chars().any(char::is_control)
        || u32::try_from(component.len()).map_or(true, |length| length > max_item_bytes)
    {
        return Err(SweepError::Operation(
            "modeled identity list member is empty, malformed, or too long",
        ));
    }
    element.accepts(component)?;
    append(text, component)
}

fn append(text: &mut String, component: &str) -> Result<(), SweepError> {
    let digits = usize::try_from(component.len().ilog10().saturating_add(1))
        .map_err(|_| SweepError::Operation("identity length overflow"))?;
    let additional = component
        .len()
        .checked_add(digits)
        .and_then(|length| length.checked_add(2))
        .ok_or(SweepError::Operation("identity length overflow"))?;
    if text
        .len()
        .checked_add(additional)
        .is_none_or(|length| length > 4096)
    {
        return Err(SweepError::Operation(
            "modeled resource identity is too long",
        ));
    }
    text.try_reserve(additional)?;
    write!(text, "|{}:{component}", component.len())
        .map_err(|_| SweepError::Operation("identity formatting failed"))
}
