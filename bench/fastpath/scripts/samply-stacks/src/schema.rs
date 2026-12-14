#![forbid(unsafe_code)]
use serde::{Deserialize, Deserializer};

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Profile {
    pub threads: Vec<RawThread>,
    pub libs: Vec<LibraryRow>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum LibraryRow {
    Object { path: Option<String> },
    Invalid(serde::de::IgnoredAny),
}

impl LibraryRow {
    pub fn path(&self) -> Option<&str> {
        match self {
            Self::Object { path } => path.as_deref().filter(|p| !p.is_empty()),
            Self::Invalid(_) => None,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct RawThread {
    pub samples: Samples,
    pub stack_table: StackTable,
    pub frame_table: FrameTable,
    pub func_table: FunctionTable,
    pub resource_table: ResourceTable,
    pub string_array: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Samples {
    pub length: usize,
    pub stack: Vec<Option<i64>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StackTable {
    pub length: usize,
    pub prefix: Vec<Option<i64>>,
    pub frame: Vec<Option<i64>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct FrameTable {
    pub length: usize,
    pub func: Vec<Option<i64>>,
    #[serde(deserialize_with = "addresses")]
    pub address: Option<Vec<Option<u64>>>,
}

fn addresses<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<Option<u64>>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Address {
        Unsigned(u64),
        Signed(i64),
    }
    Option::<Vec<Option<Address>>>::deserialize(d).map(|column| {
        column.map(|cells| {
            cells
                .into_iter()
                .map(|cell| match cell {
                    Some(Address::Unsigned(value)) => Some(value),
                    Some(Address::Signed(value)) => u64::try_from(value).ok(),
                    None => None,
                })
                .collect()
        })
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct FunctionTable {
    pub length: usize,
    pub resource: Vec<Option<i64>>,
    #[serde(rename = "isJS")]
    pub is_js: Vec<bool>,
    pub name: Vec<Option<i64>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ResourceTable {
    pub length: usize,
    pub lib: Vec<Option<i64>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Dimensions { thread: usize, column: &'static str },
    Limit(&'static str),
}

pub struct Validated<'a> {
    pub threads: Vec<Columns<'a>>,
    pub libraries: &'a [LibraryRow],
}
pub struct Columns<'a> {
    pub samples: &'a [Option<i64>],
    pub parents: &'a [Option<i64>],
    pub frame_indices: &'a [Option<i64>],
    pub frame_functions: &'a [Option<i64>],
    pub frame_addresses: Option<&'a [Option<u64>]>,
    pub function_resources: &'a [Option<i64>],
    pub function_is_js: &'a [bool],
    pub function_names: &'a [Option<i64>],
    pub resource_libraries: &'a [Option<i64>],
    pub strings: &'a [String],
}

const MAX_THREADS: usize = 16_384;
const MAX_ROWS: usize = 4_194_304;
const MAX_LIBRARIES: usize = 262_144;

fn limit(total: &mut usize, delta: usize, max: usize, name: &'static str) -> Result<(), Error> {
    *total = total
        .checked_add(delta)
        .filter(|n| *n <= max)
        .ok_or(Error::Limit(name))?;
    Ok(())
}

impl Profile {
    pub fn validate(&self) -> Result<Validated<'_>, Error> {
        if self.threads.len() > MAX_THREADS {
            return Err(Error::Limit("threads"));
        }
        if self.libs.len() > MAX_LIBRARIES {
            return Err(Error::Limit("libraries"));
        }
        let mut total = 0usize;
        let mut threads = Vec::with_capacity(self.threads.len());
        for (thread, t) in self.threads.iter().enumerate() {
            let s = &t.samples;
            let st = &t.stack_table;
            let f = &t.frame_table;
            let ft = &t.func_table;
            let r = &t.resource_table;
            for (column, declared, observed) in [
                ("samples.stack", s.length, s.stack.len()),
                ("stackTable.prefix", st.length, st.prefix.len()),
                ("stackTable.frame", st.length, st.frame.len()),
                ("frameTable.func", f.length, f.func.len()),
                (
                    "frameTable.address",
                    f.length,
                    f.address.as_ref().map_or(f.length, Vec::len),
                ),
                ("funcTable.resource", ft.length, ft.resource.len()),
                ("funcTable.isJS", ft.length, ft.is_js.len()),
                ("funcTable.name", ft.length, ft.name.len()),
                ("resourceTable.lib", r.length, r.lib.len()),
            ] {
                if declared != observed {
                    return Err(Error::Dimensions { thread, column });
                }
            }
            for size in [
                s.length,
                st.length,
                f.length,
                ft.length,
                r.length,
                t.string_array.len(),
            ] {
                limit(&mut total, size, MAX_ROWS, "table rows")?;
            }
            threads.push(Columns {
                samples: &s.stack,
                parents: &st.prefix,
                frame_indices: &st.frame,
                frame_functions: &f.func,
                frame_addresses: f.address.as_deref(),
                function_resources: &ft.resource,
                function_is_js: &ft.is_js,
                function_names: &ft.name,
                resource_libraries: &r.lib,
                strings: &t.string_array,
            });
        }
        Ok(Validated {
            threads,
            libraries: &self.libs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SHAPE: &str = r#"{"threads":[{"samples":{"length":2,"stack":[0,null]},"stackTable":{"length":1,"prefix":[null],"frame":[0]},"frameTable":{"length":1,"func":[0],"address":[5]},"funcTable":{"length":1,"resource":[0],"isJS":[false],"name":[0]},"resourceTable":{"length":1,"lib":[0]},"stringArray":["symbol"]}],"libs":[{"path":"/allow/object"},{"path":3},false,{"path":""}]}"#;

    #[test]
    fn retains_raw_nullable_columns_and_invalid_library_slots() -> Result<(), String> {
        let p: Profile = serde_json::from_str(SHAPE).map_err(|e| e.to_string())?;
        let v = p.validate().map_err(|e| format!("{e:?}"))?;
        let t = v.threads.first().ok_or("thread")?;
        assert_eq!(t.samples, [Some(0), None]);
        assert_eq!(t.parents, [None]);
        assert_eq!(t.frame_addresses, Some([Some(5)].as_slice()));
        assert_eq!(
            v.libraries.iter().map(LibraryRow::path).collect::<Vec<_>>(),
            [Some("/allow/object"), None, None, None]
        );
        Ok(())
    }

    #[test]
    fn dimensions_fail_closed_in_every_column_family() -> Result<(), String> {
        for (from, to, column) in [
            (r#""stack":[0,null]"#, r#""stack":[0]"#, "samples.stack"),
            (r#""prefix":[null]"#, r#""prefix":[]"#, "stackTable.prefix"),
            (r#""frame":[0]"#, r#""frame":[0,0]"#, "stackTable.frame"),
            (r#""func":[0]"#, r#""func":[]"#, "frameTable.func"),
            (r#""address":[5]"#, r#""address":[]"#, "frameTable.address"),
            (
                r#""resource":[0]"#,
                r#""resource":[]"#,
                "funcTable.resource",
            ),
            (r#""isJS":[false]"#, r#""isJS":[]"#, "funcTable.isJS"),
            (r#""name":[0]"#, r#""name":[]"#, "funcTable.name"),
            (r#""lib":[0]"#, r#""lib":[]"#, "resourceTable.lib"),
        ] {
            let p: Profile =
                serde_json::from_str(&SHAPE.replace(from, to)).map_err(|e| e.to_string())?;
            assert_eq!(
                p.validate().err(),
                Some(Error::Dimensions { thread: 0, column })
            );
        }
        Ok(())
    }

    #[test]
    fn legacy_missing_address_allowed_wrong_type_rejected() -> Result<(), String> {
        let p: Profile = serde_json::from_str(&SHAPE.replace(r#","address":[5]"#, ""))
            .map_err(|e| e.to_string())?;
        let v = p.validate().map_err(|e| format!("{e:?}"))?;
        assert!(v.threads.first().ok_or("thread")?.frame_addresses.is_none());
        assert!(
            serde_json::from_str::<Profile>(&SHAPE.replace("[0,null]", "[true,null]")).is_err()
        );
        Ok(())
    }
}

#[test]
fn address_domain_preserves_slots_and_full_unsigned_range() -> Result<(), serde_json::Error> {
    let table: FrameTable =
        serde_json::from_str(r#"{"length":3,"address":[18446744073709551615,null,-1]}"#)?;
    assert_eq!(table.address, Some(vec![Some(u64::MAX), None, None]));
    assert!(serde_json::from_str::<FrameTable>(r#"{"address":[true]}"#).is_err());
    Ok(())
}
