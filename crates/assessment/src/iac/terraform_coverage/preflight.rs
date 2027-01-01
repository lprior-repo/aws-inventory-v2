use super::{MAX_STATE_BYTES, MAX_STATE_DEPTH, MAX_STATE_INSTANCES, MAX_STATE_JSON_VALUES};
use PreflightError::{ComplexityLimit, Malformed};
use std::borrow::Cow;
use std::slice::Iter;
use token::{Reader, Start};

#[cfg(test)]
mod tests;
mod token;

const MAX_CHILDREN: usize = MAX_STATE_JSON_VALUES.saturating_sub(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::iac) enum PreflightError {
    Malformed,
    Ambiguous,
    InstanceLimit,
    ComplexityLimit,
    DepthLimit,
}

type Field<'a> = (Cow<'a, str>, Value<'a>);

pub(in crate::iac) struct Map<'a>(Vec<Field<'a>>);

impl<'a> Map<'a> {
    fn finish(mut fields: Vec<Field<'a>>) -> Result<Self, PreflightError> {
        fields.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
        if fields
            .iter()
            .zip(fields.iter().skip(1))
            .any(|((left, _), (right, _))| left == right)
        {
            return Err(PreflightError::Ambiguous);
        }
        Ok(Self(fields))
    }

    fn index_of(&self, key: &str) -> Option<usize> {
        self.0
            .binary_search_by(|(name, _)| name.as_ref().cmp(key))
            .ok()
    }

    pub(in crate::iac) fn get(&self, key: &str) -> Option<&Value<'a>> {
        self.0.get(self.index_of(key)?).map(|(_, value)| value)
    }

    pub(in crate::iac) fn remove(&mut self, key: &str) -> Option<Value<'a>> {
        let index = self.index_of(key)?;
        Some(self.0.remove(index).1)
    }

    pub(in crate::iac) fn len(&self) -> usize {
        self.0.len()
    }

    pub(in crate::iac) fn iter(&self) -> Iter<'_, (Cow<'a, str>, Value<'a>)> {
        self.0.iter()
    }

    pub(in crate::iac) fn keys(&self) -> impl Iterator<Item = &Cow<'a, str>> {
        self.iter().map(|(key, _)| key)
    }

    pub(in crate::iac) fn values(&self) -> impl Iterator<Item = &Value<'a>> {
        self.iter().map(|(_, value)| value)
    }

    #[cfg(test)]
    pub(in crate::iac) const fn new() -> Self {
        Self(Vec::new())
    }
}

impl<'map, 'a> IntoIterator for &'map Map<'a> {
    type Item = &'map (Cow<'a, str>, Value<'a>);
    type IntoIter = Iter<'map, (Cow<'a, str>, Value<'a>)>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
impl<'a> FromIterator<Field<'a>> for Map<'a> {
    fn from_iter<T: IntoIterator<Item = Field<'a>>>(fields: T) -> Self {
        let sorted: std::collections::BTreeMap<_, _> = fields.into_iter().collect();
        Self(sorted.into_iter().collect())
    }
}

pub(in crate::iac) enum Value<'a> {
    Null,
    Boolean,
    Number(Cow<'a, str>),
    String(Cow<'a, str>),
    Object(Map<'a>),
    Array(Vec<Value<'a>>),
}

impl<'a> Value<'a> {
    pub(in crate::iac) fn as_object(&self) -> Option<&Map<'a>> {
        if let Self::Object(fields) = self {
            Some(fields)
        } else {
            None
        }
    }

    pub(in crate::iac) fn as_array(&self) -> Option<&[Self]> {
        if let Self::Array(values) = self {
            Some(values)
        } else {
            None
        }
    }

    pub(in crate::iac) fn as_str(&self) -> Option<&str> {
        if let Self::String(value) = self {
            Some(value)
        } else {
            None
        }
    }

    pub(in crate::iac) fn as_u64(&self) -> Option<u64> {
        if let Self::Number(token) = self {
            token.parse().ok()
        } else {
            None
        }
    }
}

#[derive(Clone, Copy)]
enum Role {
    Root,
    Resources,
    Resource,
    Instances,
    Other,
}

enum Frame<'a> {
    Object(Role, Vec<Field<'a>>, Option<Cow<'a, str>>),
    Array(Role, Vec<Value<'a>>),
}

impl<'a> Frame<'a> {
    fn child(&self) -> Role {
        match self {
            Self::Object(Role::Root, _, Some(key)) if key == "resources" => Role::Resources,
            Self::Array(Role::Resources, _) => Role::Resource,
            Self::Object(Role::Resource, _, Some(key)) if key == "instances" => Role::Instances,
            Self::Object(..) | Self::Array(..) => Role::Other,
        }
    }

    fn next(&mut self, reader: &mut Reader<'a>, values: usize) -> Result<Next, PreflightError> {
        match self {
            Self::Object(_, fields, pending) => {
                if !reader.next_item(b'}', !fields.is_empty())? {
                    return Ok(Next::Close);
                }
                reader.require(b'"')?;
                admit_value(values)?;
                *pending = Some(reader.string_body()?);
                reader.skip_whitespace();
                reader.require(b':')?;
                reader.skip_whitespace();
            }
            Self::Array(_, items) => {
                if !reader.next_item(b']', !items.is_empty())? {
                    return Ok(Next::Close);
                }
            }
        }
        reader.start().map(Next::Value)
    }

    fn finish(self) -> Result<Value<'a>, PreflightError> {
        match self {
            Self::Object(_, fields, None) => Map::finish(fields).map(Value::Object),
            Self::Object(..) => Err(Malformed),
            Self::Array(_, items) => Ok(Value::Array(items)),
        }
    }

    fn push_value(&mut self, value: Value<'a>) -> Result<(), PreflightError> {
        match self {
            Self::Array(role, items) => {
                let limit = if matches!(role, Role::Instances) {
                    MAX_STATE_INSTANCES
                } else {
                    MAX_CHILDREN
                };
                reserve_slot(items, limit)?;
                items.push(value);
            }
            Self::Object(_, fields, pending) => {
                let key = pending.take().ok_or(Malformed)?;
                reserve_slot(fields, MAX_CHILDREN)?;
                fields.push((key, value));
            }
        }
        Ok(())
    }
}

fn reserve_slot<T>(items: &mut Vec<T>, limit: usize) -> Result<(), PreflightError> {
    let len = items.len();
    if len >= limit {
        return Err(ComplexityLimit);
    }
    if len == items.capacity() {
        let target = len.saturating_mul(2).max(4).min(limit);
        items
            .try_reserve_exact(target.saturating_sub(len))
            .map_err(|_| ComplexityLimit)?;
    }
    Ok(())
}

fn admit_value(values: usize) -> Result<(), PreflightError> {
    (values < MAX_STATE_JSON_VALUES)
        .then_some(())
        .ok_or(ComplexityLimit)
}

enum Next {
    Close,
    Value(Start),
}

struct Parser<'a> {
    reader: Reader<'a>,
    stack: Vec<Frame<'a>>,
    values: usize,
    instances: usize,
}

impl<'a> Parser<'a> {
    fn parse(mut self) -> Result<Value<'a>, PreflightError> {
        loop {
            self.reader.skip_whitespace();
            let next = match self.stack.last_mut() {
                Some(frame) => frame.next(&mut self.reader, self.values)?,
                None => Next::Value(self.reader.start()?),
            };
            let value = match next {
                Next::Close => self.stack.pop().ok_or(Malformed)?.finish()?,
                Next::Value(start) => match self.read_value(start)? {
                    Some(value) => value,
                    None => continue,
                },
            };
            if let Some(parent) = self.stack.last_mut() {
                parent.push_value(value)?;
            } else {
                self.reader.skip_whitespace();
                return self.reader.is_empty().then_some(value).ok_or(Malformed);
            }
        }
    }

    fn count_value(&mut self) -> Result<(), PreflightError> {
        admit_value(self.values)?;
        self.values = self.values.saturating_add(1);
        if !matches!(self.stack.last(), Some(Frame::Array(Role::Instances, _))) {
            return Ok(());
        }
        if self.instances >= MAX_STATE_INSTANCES {
            return Err(PreflightError::InstanceLimit);
        }
        self.instances = self.instances.saturating_add(1);
        Ok(())
    }

    fn read_value(&mut self, start: Start) -> Result<Option<Value<'a>>, PreflightError> {
        self.count_value()?;
        let value = match start {
            Start::Object | Start::Array => {
                self.enter_container(start)?;
                return Ok(None);
            }
            Start::String => Value::String(self.reader.string_body()?),
            Start::Number => Value::Number(Cow::Borrowed(self.reader.number()?)),
            Start::True => {
                self.reader.literal(b"true")?;
                Value::Boolean
            }
            Start::False => {
                self.reader.literal(b"false")?;
                Value::Boolean
            }
            Start::Null => {
                self.reader.literal(b"null")?;
                Value::Null
            }
        };
        Ok(Some(value))
    }

    fn enter_container(&mut self, start: Start) -> Result<(), PreflightError> {
        if self.stack.len() >= MAX_STATE_DEPTH {
            return Err(PreflightError::DepthLimit);
        }
        let role = self.stack.last().map_or(Role::Root, Frame::child);
        reserve_slot(&mut self.stack, MAX_STATE_DEPTH)?;
        let frame = if matches!(start, Start::Object) {
            Frame::Object(role, Vec::new(), None)
        } else {
            Frame::Array(role, Vec::new())
        };
        self.stack.push(frame);
        Ok(())
    }
}

pub(in crate::iac) fn inspect(bytes: &[u8]) -> Result<Value<'_>, PreflightError> {
    if bytes.len() > MAX_STATE_BYTES {
        return Err(Malformed);
    }
    Parser {
        reader: Reader::new(bytes),
        stack: Vec::new(),
        values: 0,
        instances: 0,
    }
    .parse()
}
