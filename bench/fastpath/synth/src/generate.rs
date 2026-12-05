//! Model-driven value generation: builds a typed tree of values for one response.

use crate::error::{Result, model_err};
use crate::model::{Kind, Model, target_of, trait_of};
use crate::rng::Rng;
use serde_json::{Value as Json, json};

/// Structures, lists and maps at this depth are emitted empty (bounds recursive shapes).
/// The deepest container nesting in the oracle's operations is 9 (EC2 DescribeInstances,
/// counted from the output structure); 10 emits all of it. At the old value of 4 most rows'
/// nested members were never generated, so the oracle could not see their wire names.
pub(crate) const MAX_DEPTH: usize = 10;

/// Strings that exercise escaping, Unicode and empty values. The control characters are
/// valid in JSON only; XML values are passed through [`xml_safe`].
const HARD_STRINGS: &[&str] = &[
    "bell\u{7}",
    "ctl\u{1}x",
    "plain text",
    "a&b",
    "<tag>",
    "say \"hi\"",
    "it's",
    "back\\slash",
    "tab\tsep",
    "line\nbreak",
    "caf\u{e9}",
    "emoji \u{1F600}",
    "",
    "&amp; already escaped",
    "]]> end",
    "x=1&y=<2>",
];

/// Typed value of one generated node. Shape information lives in the model, not here.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum V {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    /// Epoch microseconds.
    Ts(i64),
    Blob(Vec<u8>),
    /// Member name and value, in model order.
    Struct(Vec<(String, V)>),
    List(Vec<V>),
    /// Key and value, in generation order.
    Map(Vec<(String, V)>),
    Doc(Json),
}

/// Generator for one response, keyed by seed.
pub(crate) struct Gen<'a> {
    pub(crate) model: &'a Model,
    pub(crate) seed: u64,
}

impl Gen<'_> {
    /// A value of `shape`. `key` names the position in the response and `depth` counts
    /// structure and collection nesting.
    pub(crate) fn value(&self, shape: &str, key: &str, depth: usize) -> Result<V> {
        let kind = self.model.kind(shape)?;
        let mut rng = Rng::at(self.seed, key);
        Ok(match kind {
            Kind::String => {
                let s = hard_string(&mut rng);
                V::Str(if self.model.protocol().is_xml() {
                    xml_safe(&s)
                } else {
                    s
                })
            }
            Kind::Enum => {
                let values = self.model.enum_values(shape)?;
                let pick = rng.below(values.len() as u64) as usize;
                V::Str(values[pick].clone())
            }
            Kind::Boolean => V::Bool(rng.next_u64() & 1 == 1),
            Kind::IntEnum => {
                let values = self.model.int_enum_values(shape)?;
                let pick = rng.below(values.len() as u64) as usize;
                V::Int(values[pick])
            }
            Kind::Byte | Kind::Short | Kind::Integer | Kind::Long => V::Int(int_in(kind, &mut rng)),
            Kind::Float | Kind::Double => V::Float(float_value(&mut rng)),
            // Big numbers travel as text in this crate's bodies.
            Kind::BigInteger => V::Str(int_in(Kind::Long, &mut rng).to_string()),
            Kind::BigDecimal => V::Str(format!("{}.5", int_in(Kind::Integer, &mut rng))),
            Kind::Timestamp => V::Ts(timestamp(&mut rng)),
            Kind::Blob => V::Blob((0..rng.below(12)).map(|_| rng.next_u64() as u8).collect()),
            Kind::Document => V::Doc(json!({"k": "v", "n": 3})),
            Kind::Structure | Kind::Union => self.structure(shape, key, depth)?,
            Kind::List => self.list(shape, key, depth)?,
            Kind::Map => self.map(shape, key, depth)?,
        })
    }

    fn structure(&self, shape: &str, key: &str, depth: usize) -> Result<V> {
        if depth >= MAX_DEPTH {
            return Ok(V::Struct(Vec::new()));
        }
        let members = self.model.members(shape)?;
        if self.model.kind(shape)? == Kind::Union {
            if members.is_empty() {
                return Ok(V::Struct(Vec::new()));
            }
            let pick = Rng::at(self.seed, key).below(members.len() as u64) as usize;
            let (name, member) = members[pick];
            let child = format!("{key}.{name}");
            let v = self.value(target_of(member)?, &child, depth + 1)?;
            return Ok(V::Struct(vec![(name.to_owned(), v)]));
        }
        let mut fields = Vec::new();
        for (name, member) in members {
            let child = format!("{key}.{name}");
            let required = trait_of(member, "smithy.api#required").is_some();
            // Optional members are omitted about a quarter of the time.
            if !required && Rng::at(self.seed, &format!("{child}?")).below(4) == 0 {
                continue;
            }
            let v = self.value(target_of(member)?, &child, depth + 1)?;
            fields.push((name.to_owned(), bound_safe(member, v)));
        }
        Ok(V::Struct(fields))
    }

    fn list(&self, shape: &str, key: &str, depth: usize) -> Result<V> {
        if depth >= MAX_DEPTH {
            return Ok(V::List(Vec::new()));
        }
        let target = target_of(self.model.list_member(shape)?)?;
        let count = Rng::at(self.seed, &format!("{key}#len")).below(4);
        let items = (0..count)
            .map(|i| self.value(target, &format!("{key}[{i}]"), depth + 1))
            .collect::<Result<Vec<_>>>()?;
        Ok(V::List(items))
    }

    fn map(&self, shape: &str, key: &str, depth: usize) -> Result<V> {
        if depth >= MAX_DEPTH {
            return Ok(V::Map(Vec::new()));
        }
        let (_, value) = self.model.map_members(shape)?;
        let value_target = target_of(value)?;
        const KEYS: [&str; 3] = ["alpha", "a&b", "<k>"];
        let count = Rng::at(self.seed, &format!("{key}#len")).below(4) as usize;
        let entries = KEYS
            .iter()
            .take(count)
            .map(|k| {
                Ok((
                    (*k).to_owned(),
                    self.value(value_target, &format!("{key}{{{k}}}"), depth + 1)?,
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(V::Map(entries))
    }

    /// A single item of the items list at `key`.
    pub(crate) fn item(&self, shape: &str, key: &str) -> Result<V> {
        self.value(shape, key, 1)
    }
}

/// Sets the value at a dotted member path, creating intermediate structures as needed.
pub(crate) fn set_member(root: &mut V, path: &[&str], value: V) -> Result<()> {
    let V::Struct(fields) = root else {
        return Err(model_err("output is not a structure"));
    };
    let (first, rest) = path
        .split_first()
        .ok_or_else(|| model_err("empty member path"))?;
    let idx = match fields.iter().position(|(n, _)| n == first) {
        Some(idx) => idx,
        None => {
            fields.push(((*first).to_owned(), V::Struct(Vec::new())));
            fields.len() - 1
        }
    };
    if rest.is_empty() {
        fields[idx].1 = value;
        Ok(())
    } else {
        set_member(&mut fields[idx].1, rest, value)
    }
}

/// Removes the member at a dotted path. Missing members are left alone.
pub(crate) fn remove_member(root: &mut V, path: &[&str]) {
    let V::Struct(fields) = root else { return };
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        fields.retain(|(n, _)| n != first);
    } else if let Some((_, child)) = fields.iter_mut().find(|(n, _)| n == first) {
        remove_member(child, rest);
    }
}

/// Reads the value at a dotted path, if present.
#[cfg(test)]
pub(crate) fn get_member<'a>(root: &'a V, path: &[&str]) -> Option<&'a V> {
    let mut cur = root;
    for seg in path {
        let V::Struct(fields) = cur else { return None };
        cur = &fields.iter().find(|(n, _)| n == seg)?.1;
    }
    Some(cur)
}

/// Header values must be visible ASCII. Header-bound members (and prefix-header maps) are
/// restricted to that set, everything else keeps the full string set.
fn bound_safe(member: &Json, v: V) -> V {
    if trait_of(member, "smithy.api#httpHeader").is_some()
        && let V::Str(s) = &v
    {
        return V::Str(header_safe(s));
    }
    if trait_of(member, "smithy.api#httpPrefixHeaders").is_some()
        && let V::Map(entries) = v
    {
        // Keys become header-name suffixes, so they must be tokens. Keys that collide after
        // sanitizing keep only their first entry, so the header list has no duplicates.
        let mut seen = std::collections::BTreeSet::new();
        return V::Map(
            entries
                .into_iter()
                .filter_map(|(k, item)| {
                    let k = token_safe(&k);
                    if !seen.insert(k.clone()) {
                        return None;
                    }
                    Some(match item {
                        V::Str(s) => (k, V::Str(header_safe(&s))),
                        other => (k, other),
                    })
                })
                .collect(),
        );
    }
    v
}

/// Replaces every character that is not visible ASCII or space with `_`.
pub(crate) fn header_safe(s: &str) -> String {
    s.chars()
        .map(|c| if (' '..='~').contains(&c) { c } else { '_' })
        .collect()
}

/// Replaces characters outside the XML 1.0 `Char` production with `?`. Carriage return is
/// replaced too: XML parsers normalize a raw `\r` to `\n`, so it cannot survive a round trip.
pub(crate) fn xml_safe(s: &str) -> String {
    s.chars()
        .map(|c| if is_xml_char(c) { c } else { '?' })
        .collect()
}

fn is_xml_char(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
    )
}

/// Makes a prefix-header map key an HTTP token: characters outside the token set become `_`,
/// and an empty key becomes `_`.
pub(crate) fn token_safe(s: &str) -> String {
    let token = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
    if s.is_empty() {
        return "_".to_owned();
    }
    s.chars().map(|c| if token(c) { c } else { '_' }).collect()
}

fn hard_string(rng: &mut Rng) -> String {
    if rng.below(3) == 0 {
        return format!("res-{:06x}", rng.next_u64() & 0xff_ffff);
    }
    HARD_STRINGS[rng.below(HARD_STRINGS.len() as u64) as usize].to_owned()
}

fn int_in(kind: Kind, rng: &mut Rng) -> i64 {
    let (lo, hi): (i64, i64) = match kind {
        Kind::Byte => (i64::from(i8::MIN), i64::from(i8::MAX)),
        Kind::Short => (i64::from(i16::MIN), i64::from(i16::MAX)),
        Kind::Integer | Kind::IntEnum => (i64::from(i32::MIN), i64::from(i32::MAX)),
        _ => (i64::MIN, i64::MAX),
    };
    const SPECIAL: [i64; 6] = [0, -1, 42, 2_147_483_652, -9_000_000_007, i64::MAX];
    let special: Vec<i64> = SPECIAL
        .iter()
        .copied()
        .filter(|v| (lo..=hi).contains(v))
        .collect();
    if rng.below(3) == 0 && !special.is_empty() {
        return special[rng.below(special.len() as u64) as usize];
    }
    let span = (i128::from(hi) - i128::from(lo) + 1) as u128;
    let offset = u128::from(rng.next_u64()) % span;
    (i128::from(lo) + offset as i128) as i64
}

fn float_value(rng: &mut Rng) -> f64 {
    const SPECIAL: [f64; 6] = [0.0, -2.5, 1024.5, 3.0e10, 0.000_976_562_5, -0.125];
    if rng.below(3) == 0 {
        return SPECIAL[rng.below(SPECIAL.len() as u64) as usize];
    }
    // Exact binary fractions, so the value survives text and f32 round trips.
    ((rng.next_u64() % (1 << 20)) as f64 - 524_288.0) / 1024.0
}

fn timestamp(rng: &mut Rng) -> i64 {
    let secs = 1_600_000_000 + rng.below(200_000_000) as i64;
    let millis = if rng.below(2) == 0 {
        0
    } else {
        rng.below(1000) as i64
    };
    secs * 1_000_000 + millis * 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_and_remove_create_intermediate_structs() {
        let mut root = V::Struct(vec![("A".into(), V::Int(1))]);
        set_member(&mut root, &["B", "C"], V::Str("x".into())).unwrap();
        assert_eq!(get_member(&root, &["B", "C"]), Some(&V::Str("x".into())));
        remove_member(&mut root, &["B", "C"]);
        assert_eq!(get_member(&root, &["B", "C"]), None);
        assert_eq!(get_member(&root, &["A"]), Some(&V::Int(1)));
    }

    #[test]
    fn xml_and_header_sanitizers_keep_only_legal_characters() {
        assert_eq!(xml_safe("a\u{1}b\tc\nd\u{1F600}"), "a?b\tc\nd\u{1F600}");
        assert_eq!(xml_safe("a\rb"), "a?b");
        assert_eq!(token_safe("X-Key:1 é"), "X-Key_1__");
        assert_eq!(token_safe(""), "_");
        assert!(xml_safe(HARD_STRINGS[0]).chars().all(is_xml_char));
        assert_eq!(header_safe("caf\u{e9} x\ty"), "caf_ x_y");
        assert!(
            header_safe("\u{1F600}")
                .chars()
                .all(|c| (' '..='~').contains(&c))
        );
    }

    #[test]
    fn int_in_respects_range() {
        let mut rng = Rng::at(9, "int");
        for _ in 0..500 {
            let b = int_in(Kind::Byte, &mut rng);
            assert!((-128..=127).contains(&b));
            let i = int_in(Kind::Integer, &mut rng);
            assert!(i32::try_from(i).is_ok());
        }
    }
}
