use super::{PreparedInputValue, SeedError, SeedState, Value, materialize};
use inventory_core::record::Key;

enum Task<'a> {
    Visit(&'a PreparedInputValue),
    Finish(Option<Vec<Key>>, usize),
}

pub(super) fn materialize(
    state: &SeedState,
    value: &PreparedInputValue,
) -> Result<Value, SeedError> {
    let mut tasks = vec![Task::Visit(value)];
    let mut values = Vec::new();
    (0..514)
        .find_map(|_| {
            let result = match tasks.pop() {
                Some(Task::Visit(visit_value)) => {
                    visit(state, visit_value, &mut tasks, &mut values)
                }
                Some(Task::Finish(keys, count)) => finish(keys, count, &mut values),
                None => {
                    return Some(
                        values
                            .pop()
                            .ok_or(SeedError::Invalid("seed request value is missing")),
                    );
                }
            };
            result.err().map(Err)
        })
        .ok_or(SeedError::Invalid("seed request exceeds node limit"))?
}

fn visit<'a>(
    state: &SeedState,
    value: &'a PreparedInputValue,
    tasks: &mut Vec<Task<'a>>,
    values: &mut Vec<Value>,
) -> Result<(), SeedError> {
    match value {
        PreparedInputValue::List(items) => {
            tasks.push(Task::Finish(None, items.len()));
            tasks.extend(items.iter().rev().map(Task::Visit));
        }
        PreparedInputValue::Structure(fields) => {
            tasks.push(Task::Finish(
                Some(fields.iter().map(|(key, _)| key.clone()).collect()),
                fields.len(),
            ));
            tasks.extend(
                fields
                    .iter()
                    .rev()
                    .map(|(_, visit_value)| Task::Visit(visit_value)),
            );
        }
        matched_value @ (PreparedInputValue::Text(_)
        | PreparedInputValue::Boolean(_)
        | PreparedInputValue::Integer(_)
        | PreparedInputValue::PreviousOutput { .. }
        | PreparedInputValue::Literal(_)
        | PreparedInputValue::Template(_)) => values.push(scalar(state, matched_value)?),
    }
    Ok(())
}

fn finish(keys: Option<Vec<Key>>, count: usize, values: &mut Vec<Value>) -> Result<(), SeedError> {
    let start = values
        .len()
        .checked_sub(count)
        .ok_or(SeedError::Invalid("seed request container is incomplete"))?;
    let children = values.split_off(start);
    values.push(match keys {
        Some(present_keys) => Value::Map(present_keys.into_iter().zip(children).collect()),
        None => Value::List(children),
    });
    Ok(())
}

fn scalar(state: &SeedState, value: &PreparedInputValue) -> Result<Value, SeedError> {
    Ok(match value {
        PreparedInputValue::Text(text) => Value::Text(text.clone()),
        PreparedInputValue::Boolean(boolean_value) => Value::Bool(*boolean_value),
        PreparedInputValue::Integer(integer_value) => Value::Int(*integer_value),
        PreparedInputValue::Literal(literal_value) => literal_value.clone(),
        PreparedInputValue::Template(template) => materialize::template(state, template)?,
        PreparedInputValue::PreviousOutput { step, path } => {
            materialize::output_value(state, *step, path)?
        }
        PreparedInputValue::List(_) | PreparedInputValue::Structure(_) => {
            return Err(SeedError::Invalid(
                "seed request container was not materialized",
            ));
        }
    })
}
