use super::{
    Cursor, MAX_CURSOR, PagePlan, Record, SweepError, TokenBinding, empty_record, input, tokens,
};

pub(super) fn decode(bytes: &[u8]) -> Result<Cursor, SweepError> {
    if bytes.len() > MAX_CURSOR {
        return Err(SweepError::Operation(
            "persisted pagination cursor exceeds its bound",
        ));
    }
    let inventory_core::inventory::sweep_cursor::SweepCursor::Wrapped {
        pages,
        current,
        partial,
    } = inventory_core::inventory::sweep_cursor::SweepCursor::decode(bytes)
    else {
        return Err(SweepError::Operation(
            "persisted pagination cursor has invalid token",
        ));
    };
    Ok(Cursor {
        pages,
        current: Some(Record::from_bytes(current.to_vec())?),
        partial,
    })
}

pub(super) fn request_fields(
    plan: &PagePlan,
    current: &Record,
) -> Result<Vec<input::InputField>, SweepError> {
    let fields = plan
        .tokens
        .iter()
        .map(|token| request_field(token, current))
        .filter_map(Result::transpose)
        .collect::<Result<Vec<_>, _>>()?;
    tokens::validate_tuple(plan, &fields)?;
    let canonical = input::merge_input(&empty_record()?, &fields)?;
    if canonical.as_bytes() != current.as_bytes() {
        return Err(SweepError::Operation(
            "pagination checkpoint contains unreviewed or empty fields",
        ));
    }
    Ok(fields)
}

fn request_field(
    token: &TokenBinding,
    current: &Record,
) -> Result<Option<input::InputField>, SweepError> {
    let value = tokens::path_value(current, &token.request_path)?;
    value
        .map(|item_value| tokens::typed(&item_value, token.value_type))
        .transpose()
        .map(Option::flatten)
        .map(|item_value| {
            item_value.map(|entry_value| input::InputField {
                path: token.request_path.clone(),
                value: entry_value,
            })
        })
}
