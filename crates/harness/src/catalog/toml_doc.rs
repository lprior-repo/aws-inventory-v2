use serde_json::Value;

use crate::HarnessError;

pub(crate) fn parse(text: &str) -> Result<Value, HarnessError> {
    toml::from_str(text).map_err(|error| HarnessError::invalid(format!("invalid TOML: {error}")))
}

pub fn render(value: &Value) -> Result<String, HarnessError> {
    let table = match to_toml(value, "")? {
        toml::Value::Table(table) => table,
        toml::Value::String(_)
        | toml::Value::Integer(_)
        | toml::Value::Float(_)
        | toml::Value::Boolean(_)
        | toml::Value::Datetime(_)
        | toml::Value::Array(_) => {
            return Err(HarnessError::invalid(
                "TOML document root must be an object",
            ));
        }
    };
    toml::to_string_pretty(&table)
        .map_err(|error| HarnessError::invalid(format!("TOML encoding failed: {error}")))
}

fn to_toml(value: &Value, path: &str) -> Result<toml::Value, HarnessError> {
    Ok(match value {
        Value::Null => {
            return Err(HarnessError::invalid(format!(
                "null array element at {path} has no TOML encoding"
            )));
        }
        Value::Bool(bool_value) => toml::Value::Boolean(*bool_value),
        Value::Number(number) => number_to_toml(number, path)?,
        Value::String(text) => toml::Value::String(text.clone()),
        Value::Array(items) => toml::Value::Array(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| to_toml(item, &format!("{path}[{index}]")))
                .collect::<Result<_, _>>()?,
        ),
        Value::Object(map) => {
            let mut out = toml::Table::new();
            for (key, item) in map {
                if !item.is_null() {
                    out.insert(key.clone(), to_toml(item, &format!("{path}/{key}"))?);
                }
            }
            toml::Value::Table(out)
        }
    })
}

fn number_to_toml(number: &serde_json::Number, path: &str) -> Result<toml::Value, HarnessError> {
    if let Some(value) = number.as_i64() {
        return Ok(toml::Value::Integer(value));
    }
    if let Some(value) = number.as_u64() {
        let converted_value = i64::try_from(value).map_err(|_| {
            HarnessError::invalid(format!("integer at {path} exceeds TOML's i64 range"))
        })?;
        return Ok(toml::Value::Integer(converted_value));
    }
    number
        .as_f64()
        .map(toml::Value::Float)
        .ok_or_else(|| HarnessError::invalid(format!("number at {path} has no TOML encoding")))
}
