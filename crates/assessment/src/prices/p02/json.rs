use serde::de::{Deserialize, DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use std::cell::Cell;
use std::fmt::{Formatter, Result as FmtResult};
use std::rc::Rc;

const MAX_JSON_NODES: usize = 1_000_000;

pub(super) struct StrictValue(pub(super) Value);

pub(super) fn parse(bytes: &[u8]) -> Result<StrictValue, serde_json::Error> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let budget = Rc::new(Cell::new(MAX_JSON_NODES));
    let parsed = ValueSeed { budget }.deserialize(&mut deserializer)?;
    deserializer.end()?;
    Ok(parsed)
}

struct ValueSeed {
    budget: Rc<Cell<usize>>,
}

impl<'de> DeserializeSeed<'de> for ValueSeed {
    type Value = StrictValue;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        let remaining = self.budget.get();
        if remaining == 0 {
            return Err(D::Error::custom("JSON value exceeds the node budget"));
        }
        self.budget.set(remaining - 1);
        deserializer.deserialize_any(ValueVisitor { budget: self.budget })
    }
}

struct ValueVisitor {
    budget: Rc<Cell<usize>>,
}

impl<'de> Visitor<'de> for ValueVisitor {
    type Value = StrictValue;

    fn expecting(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str("a bounded JSON value without duplicate object keys")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(StrictValue(Value::Bool(value)))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(StrictValue(Value::Number(Number::from(value))))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(StrictValue(Value::Number(Number::from(value))))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        Number::from_f64(value)
            .map(Value::Number)
            .map(StrictValue)
            .ok_or_else(|| E::custom("non-finite JSON number"))
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
        Ok(StrictValue(Value::String(value.to_owned())))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
        Ok(StrictValue(Value::String(value)))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(StrictValue(Value::Null))
    }

    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(StrictValue(Value::Null))
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut values = Vec::new();
        while let Some(StrictValue(value)) = sequence.next_element_seed(ValueSeed {
            budget: self.budget.clone(),
        })? {
            values
                .try_reserve(1)
                .map_err(|_| A::Error::custom("JSON array exceeds available memory"))?;
            values.push(value);
        }
        Ok(StrictValue(Value::Array(values)))
    }

    fn visit_map<A>(self, mut entries: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut values = Map::new();
        while let Some(key) = entries.next_key::<String>()? {
            if values.contains_key(&key) {
                return Err(A::Error::custom("duplicate JSON object key"));
            }
            let StrictValue(value) = entries.next_value_seed(ValueSeed {
                budget: self.budget.clone(),
            })?;
            values.insert(key, value);
        }
        Ok(StrictValue(Value::Object(values)))
    }
}
