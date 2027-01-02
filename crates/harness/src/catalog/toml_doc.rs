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

enum Frame<'a> {
    Visit(&'a Value, String),
    Array(std::slice::Iter<'a, Value>, String, usize, Vec<toml::Value>),
    Object(
        serde_json::map::Iter<'a>,
        String,
        toml::Table,
        Option<String>,
    ),
}

enum Start<'a> {
    Done(toml::Value),
    Container(Frame<'a>),
}

fn start_frame(node: &Value, path: String) -> Result<Start<'_>, HarnessError> {
    match node {
        Value::Null => Err(HarnessError::invalid(format!(
            "null array element at {path} has no TOML encoding"
        ))),
        Value::Bool(bool_value) => Ok(Start::Done(toml::Value::Boolean(*bool_value))),
        Value::Number(number) => Ok(Start::Done(number_to_toml(number, &path)?)),
        Value::String(text) => Ok(Start::Done(toml::Value::String(text.clone()))),
        Value::Array(items) => Ok(Start::Container(Frame::Array(
            items.iter(),
            path,
            0,
            Vec::with_capacity(items.len()),
        ))),
        Value::Object(map) => Ok(Start::Container(Frame::Object(
            map.iter(),
            path,
            toml::Table::new(),
            None,
        ))),
    }
}

impl<'a> Frame<'a> {
    fn absorb(&mut self, value: toml::Value) {
        if let Self::Array(_, _, _, values) = self {
            values.push(value);
            return;
        }
        if let Self::Object(_, _, table, pending) = self
            && let Some(key) = pending.take()
        {
            table.insert(key, value);
        }
    }

    fn next_child(&mut self) -> Option<(&'a Value, String)> {
        match self {
            Self::Array(items, path, index, _) => {
                let item = items.next()?;
                let child_path = format!("{path}[{index}]");
                *index = index.saturating_add(1);
                Some((item, child_path))
            }
            Self::Object(entries, path, _, pending) => Self::object_child(entries, path, pending),
            Self::Visit(_, _) => None,
        }
    }

    fn object_child(
        entries: &mut serde_json::map::Iter<'a>,
        path: &str,
        pending: &mut Option<String>,
    ) -> Option<(&'a Value, String)> {
        for (key, item) in entries.by_ref() {
            if item.is_null() {
                continue;
            }
            *pending = Some(key.clone());
            return Some((item, format!("{path}/{key}")));
        }
        None
    }

    fn finish(self) -> toml::Value {
        match self {
            Self::Array(_, _, _, values) => toml::Value::Array(values),
            Self::Object(_, _, table, _) => toml::Value::Table(table),
            Self::Visit(_, _) => toml::Value::Boolean(false),
        }
    }
}

fn advance<'a>(
    frame: Frame<'a>,
    child: &mut Option<toml::Value>,
    frames: &mut Vec<Frame<'a>>,
) -> Result<(), HarnessError> {
    let mut frame = match frame {
        Frame::Visit(node, path) => match start_frame(node, path)? {
            Start::Done(done) => {
                *child = Some(done);
                return Ok(());
            }
            Start::Container(container) => container,
        },
        container => container,
    };
    if let Some(done) = child.take() {
        frame.absorb(done);
    }
    if let Some((node, path)) = frame.next_child() {
        frames.push(frame);
        frames.push(Frame::Visit(node, path));
        return Ok(());
    }
    *child = Some(frame.finish());
    Ok(())
}

fn to_toml(value: &Value, path: &str) -> Result<toml::Value, HarnessError> {
    let mut frames = vec![Frame::Visit(value, path.to_owned())];
    let mut child = None;
    while let Some(frame) = frames.pop() {
        advance(frame, &mut child, &mut frames)?;
    }
    child.ok_or_else(|| HarnessError::invalid("TOML conversion produced no root value"))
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
