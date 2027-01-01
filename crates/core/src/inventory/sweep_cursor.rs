use crate::record::{KeyRef, MapRef, ValueRef};

pub const PAGES: u32 = 65_530;
pub const CURRENT: u32 = 65_532;
pub const PARTIAL: u32 = 65_533;
pub const MAX_CURSOR: usize = 65_536;
pub const MAX_TOKEN_RECORD: usize = 65_000;

const _: () = assert!(MAX_TOKEN_RECORD < MAX_CURSOR);
const _: () = assert!(PAGES < CURRENT);
const _: () = assert!(CURRENT < PARTIAL);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepCursorMarker {
    Opaque,
    Complete,
    Partial,
    Malformed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SweepCursor<'a> {
    Opaque,
    Wrapped {
        pages: u32,
        current: &'a [u8],
        partial: bool,
    },
    Malformed,
}

impl SweepCursorMarker {
    pub fn read(token: Option<&[u8]>) -> Self {
        match token.map(SweepCursor::decode) {
            None | Some(SweepCursor::Opaque) => Self::Opaque,
            Some(SweepCursor::Wrapped { partial: true, .. }) => Self::Partial,
            Some(SweepCursor::Wrapped { partial: false, .. }) => Self::Complete,
            Some(SweepCursor::Malformed) => Self::Malformed,
        }
    }
}

impl<'a> SweepCursor<'a> {
    #[must_use]
    pub fn decode(bytes: &'a [u8]) -> Self {
        if !matches!(bytes.first(), Some(0xa0..=0xbf)) {
            return Self::Opaque;
        }
        let Ok(cursor) = Self::read_map(bytes) else {
            return Self::Malformed;
        };
        cursor
    }

    fn read_map(bytes: &'a [u8]) -> Result<Self, crate::record::RecordError> {
        let map = MapRef::from_container_bytes(bytes, MAX_CURSOR)?;
        let mut pages = None;
        let mut current = None;
        let mut partial = None;
        for field in map.try_iter()? {
            let (KeyRef::Field(id), value) = field? else {
                continue;
            };
            match (id.value(), value) {
                (PAGES, ValueRef::Int(count)) if pages.is_none() && count > 0 => {
                    let Ok(converted_count) = u32::try_from(count) else {
                        return Ok(Self::Malformed);
                    };
                    pages = Some(converted_count);
                }
                (CURRENT, ValueRef::Bytes(record))
                    if current.is_none() && record.len() <= MAX_TOKEN_RECORD =>
                {
                    MapRef::from_bytes(record)?;
                    current = Some(record);
                }
                (PARTIAL, ValueRef::Bool(flag)) if partial.is_none() => partial = Some(flag),
                (PAGES | CURRENT | PARTIAL, _) => return Ok(Self::Malformed),
                _ => {}
            }
        }
        Ok(match (pages, current, partial) {
            (None, None, None) => Self::Opaque,
            (Some(present_pages), Some(present_current), Some(present_partial)) => Self::Wrapped {
                pages: present_pages,
                current: present_current,
                partial: present_partial,
            },
            _ => Self::Malformed,
        })
    }
}
