mod parser;

use crate::HarnessError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Json {
    Null,

    Bool(bool),

    Number(String),

    String(String),

    Array(Vec<Json>),

    Object(Vec<(String, Json)>),
}

impl Json {
    #[must_use]
    pub fn object(entries: Vec<(&str, Json)>) -> Self {
        let mut normalized: Vec<(String, Json)> = Vec::with_capacity(entries.len());
        for (key, value) in entries {
            match normalized.iter_mut().find(|(name, _)| name.as_str() == key) {
                Some((_, slot)) => *slot = value,
                None => normalized.push((key.to_string(), value)),
            }
        }
        Self::Object(normalized)
    }

    #[must_use]
    pub fn array(items: Vec<Json>) -> Self {
        Self::Array(items)
    }

    pub fn string(value: impl Into<String>) -> Self {
        Self::String(value.into())
    }

    pub(super) fn strings(values: &[String]) -> Self {
        Self::array(
            values
                .iter()
                .map(|value| Self::string(value.as_str()))
                .collect(),
        )
    }

    #[must_use]
    pub fn count(value: usize) -> Self {
        Self::Number(value.to_string())
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Array(_) => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
        match self {
            Self::Object(entries) => entries
                .iter_mut()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Array(_) => None,
        }
    }

    pub fn set(&mut self, key: &str, value: Json) {
        if let Self::Object(entries) = self {
            if let Some((_, slot)) = entries.iter_mut().find(|(name, _)| name == key) {
                *slot = value;
            } else {
                entries.push((key.to_string(), value));
            }
        }
    }

    pub fn remove(&mut self, key: &str) {
        if let Self::Object(entries) = self {
            entries.retain(|(name, _)| name != key);
        }
    }

    #[must_use]
    pub fn as_object(&self) -> Option<&[(String, Json)]> {
        match self {
            Self::Object(entries) => Some(entries),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Array(_) => None,
        }
    }

    #[must_use]
    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Self::Array(items) => Some(items),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Object(_) => {
                None
            }
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut [Json]> {
        match self {
            Self::Array(items) => Some(items),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) | Self::Object(_) => {
                None
            }
        }
    }

    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::Array(_) | Self::Object(_) => None,
        }
    }

    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            Self::Null | Self::Number(_) | Self::String(_) | Self::Array(_) | Self::Object(_) => {
                None
            }
        }
    }

    #[must_use]
    pub fn at(&self, path: &[&str]) -> Option<&Json> {
        let mut current = self;
        for key in path {
            current = current.get(key)?;
        }
        Some(current)
    }

    #[must_use]
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        write_value(&mut out, self, 0);
        out
    }

    pub fn parse(text: &str) -> Result<Self, HarnessError> {
        parser::parse(text)
    }

    pub fn to_serde(&self) -> Result<serde_json::Value, HarnessError> {
        Ok(match self {
            Self::Null => serde_json::Value::Null,
            Self::Bool(value) => serde_json::Value::Bool(*value),
            Self::Number(raw) => serde_json::from_str(raw)?,
            Self::String(value) => serde_json::Value::String(value.clone()),
            Self::Array(items) => serde_json::Value::Array(
                items
                    .iter()
                    .map(Self::to_serde)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Object(entries) => {
                let mut object = serde_json::Map::new();
                for (key, value) in entries {
                    object.insert(key.clone(), value.to_serde()?);
                }
                serde_json::Value::Object(object)
            }
        })
    }

    #[must_use]
    pub fn from_serde(value: &serde_json::Value) -> Self {
        let mut frames = vec![Frame::Visit(value)];
        let mut child = None;
        while let Some(frame) = frames.pop() {
            advance(frame, &mut child, &mut frames);
        }
        match child {
            Some(converted) => converted,
            None => Self::Null,
        }
    }
}

enum Frame<'a> {
    Visit(&'a serde_json::Value),
    Array(std::slice::Iter<'a, serde_json::Value>, Vec<Json>),
    Object(
        serde_json::map::Iter<'a>,
        Vec<(String, Json)>,
        Option<String>,
    ),
}

enum Start<'a> {
    Done(Json),
    Container(Frame<'a>),
}

fn start_frame(node: &serde_json::Value) -> Start<'_> {
    match node {
        serde_json::Value::Null => Start::Done(Json::Null),
        serde_json::Value::Bool(bool_value) => Start::Done(Json::Bool(*bool_value)),
        serde_json::Value::Number(raw) => Start::Done(Json::Number(raw.to_string())),
        serde_json::Value::String(text) => Start::Done(Json::String(text.clone())),
        serde_json::Value::Array(items) => {
            Start::Container(Frame::Array(items.iter(), Vec::with_capacity(items.len())))
        }
        serde_json::Value::Object(entries) => Start::Container(Frame::Object(
            entries.iter(),
            Vec::with_capacity(entries.len()),
            None,
        )),
    }
}

impl<'a> Frame<'a> {
    fn absorb(&mut self, value: Json) {
        if let Self::Array(_, values) = self {
            values.push(value);
            return;
        }
        if let Self::Object(_, entries, pending) = self
            && let Some(key) = pending.take()
        {
            entries.push((key, value));
        }
    }

    fn next_child(&mut self) -> Option<&'a serde_json::Value> {
        match self {
            Self::Array(items, _) => items.next(),
            Self::Object(entries, _, pending) => {
                let (key, item) = entries.next()?;
                *pending = Some(key.clone());
                Some(item)
            }
            Self::Visit(_) => None,
        }
    }

    fn finish(self) -> Json {
        match self {
            Self::Array(_, values) => Json::Array(values),
            Self::Object(_, entries, _) => Json::Object(entries),
            Self::Visit(_) => Json::Null,
        }
    }
}

fn advance<'a>(frame: Frame<'a>, child: &mut Option<Json>, frames: &mut Vec<Frame<'a>>) {
    let mut frame = match frame {
        Frame::Visit(node) => match start_frame(node) {
            Start::Done(done) => {
                *child = Some(done);
                return;
            }
            Start::Container(container) => container,
        },
        container => container,
    };
    if let Some(done) = child.take() {
        frame.absorb(done);
    }
    if let Some(node) = frame.next_child() {
        frames.push(frame);
        frames.push(Frame::Visit(node));
        return;
    }
    *child = Some(frame.finish());
}

fn write_value(out: &mut String, value: &Json, depth: usize) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Number(raw) => out.push_str(raw),
        Json::String(text) => crate::json::write_string(out, text, true),
        Json::Array(items) if items.is_empty() => out.push_str("[]"),
        Json::Array(items) => write_array(out, items, depth),
        Json::Object(entries) if entries.is_empty() => out.push_str("{}"),
        Json::Object(entries) => write_object(out, entries, depth),
    }
}

fn write_array(out: &mut String, items: &[Json], depth: usize) {
    out.push('[');
    for (index, item) in items.iter().enumerate() {
        if index != 0 {
            out.push(',');
        }
        newline(out, depth.saturating_add(1));
        write_value(out, item, depth.saturating_add(1));
    }
    newline(out, depth);
    out.push(']');
}

fn write_object(out: &mut String, entries: &[(String, Json)], depth: usize) {
    out.push('{');
    for (index, (key, item)) in entries.iter().enumerate() {
        if index != 0 {
            out.push(',');
        }
        newline(out, depth.saturating_add(1));
        crate::json::write_string(out, key, true);
        out.push_str(": ");
        write_value(out, item, depth.saturating_add(1));
    }
    newline(out, depth);
    out.push('}');
}

fn newline(out: &mut String, depth: usize) {
    out.push('\n');
    for _ in 0..depth {
        out.push_str("  ");
    }
}

#[cfg(test)]
mod tests {
    use super::Json;

    #[test]
    fn given_duplicate_object_keys_when_constructed_then_lookup_conversion_and_pretty_agree() {
        let object = Json::object(vec![
            ("x", Json::count(1)),
            ("x", Json::count(2)),
            ("y", Json::string("kept")),
        ]);
        assert_eq!(object.get("x"), Some(&Json::count(2)));
        assert_eq!(object.get("y"), Some(&Json::string("kept")));
        let converted = object.to_serde().ok();
        assert_eq!(
            converted.as_ref().and_then(|value| value.get("x")),
            Some(&serde_json::json!(2))
        );
        let pretty = object.pretty();
        assert!(pretty.contains("\"x\": 2"));
        assert!(!pretty.contains("1"));
        let mut mutated = object.clone();
        mutated.set("x", Json::count(3));
        assert_eq!(mutated.get("x"), Some(&Json::count(3)));
        assert_eq!(mutated.get("y"), Some(&Json::string("kept")));
    }

    #[test]
    fn parsed_objects_follow_the_same_duplicate_key_policy() {
        let parsed = Json::parse(r#"{"x":1,"x":2,"y":"kept"}"#).ok();
        assert_eq!(
            parsed.as_ref().and_then(|value| value.get("x")),
            Some(&Json::count(2))
        );
        assert_eq!(
            parsed.as_ref().and_then(|value| value.get("y")),
            Some(&Json::string("kept"))
        );
    }
}
