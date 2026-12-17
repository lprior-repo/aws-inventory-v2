use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value, map::Entry};
use std::fmt;

pub(super) fn decode(bytes: &[u8]) -> serde_json::Result<Value> {
    serde_json::from_slice::<Evidence>(bytes).map(|value| value.0)
}

struct Evidence(Value);
struct ObjectOrText;

impl<'de> Deserialize<'de> for Evidence {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ObjectOrText)
    }
}

impl<'de> Visitor<'de> for ObjectOrText {
    type Value = Evidence;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON evidence with unique member names")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut input: M) -> Result<Evidence, M::Error> {
        let mut map = Map::new();
        while let Some(key) = input.next_key::<String>()? {
            let Entry::Vacant(slot) = map.entry(key) else {
                return Err(M::Error::custom("duplicate JSON member"));
            };
            slot.insert(input.next_value::<Evidence>()?.0);
        }
        Ok(Evidence(Value::Object(map)))
    }

    fn visit_seq<S: SeqAccess<'de>>(self, mut input: S) -> Result<Evidence, S::Error> {
        while input.next_element::<Evidence>()?.is_some() {}
        self.visit_unit()
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<Evidence, E> {
        Ok(Evidence(Value::String(text.to_owned())))
    }

    fn visit_unit<E: Error>(self) -> Result<Evidence, E> {
        Ok(Evidence(Value::Null))
    }

    fn visit_bool<E: Error>(self, _: bool) -> Result<Evidence, E> {
        self.visit_unit()
    }

    fn visit_u64<E: Error>(self, _: u64) -> Result<Evidence, E> {
        self.visit_unit()
    }

    fn visit_i64<E: Error>(self, _: i64) -> Result<Evidence, E> {
        self.visit_unit()
    }

    fn visit_f64<E: Error>(self, _: f64) -> Result<Evidence, E> {
        self.visit_unit()
    }
}
