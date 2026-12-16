use std::borrow::Cow;

use minicbor::Decoder;
use minicbor::data::Type;

pub use crate::json::WirePresenceMask;
use crate::json::{DecodeError, push_text, write_f64, write_i64, write_string, write_u64};

const MAX_DEPTH: usize = 128;

#[derive(Debug)]
pub enum CborError {
    Minicbor(minicbor::decode::Error),
    UnexpectedType {
        expected: &'static str,
        found: Type,
        offset: usize,
    },
    IntRange {
        offset: usize,
    },
    DepthExceeded {
        offset: usize,
    },
    Json(DecodeError),
}

impl std::fmt::Display for CborError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Minicbor(e) => write!(f, "cbor decode error: {e}"),
            Self::UnexpectedType {
                expected,
                found,
                offset,
            } => write!(
                f,
                "unexpected cbor type at offset {offset}: expected {expected}, found {found}"
            ),
            Self::IntRange { offset } => write!(f, "cbor integer out of range at offset {offset}"),
            Self::DepthExceeded { offset } => {
                write!(f, "cbor nesting depth exceeded at offset {offset}")
            }
            Self::Json(e) => write!(f, "json conversion error: {e}"),
        }
    }
}

impl std::error::Error for CborError {}

impl From<minicbor::decode::Error> for CborError {
    fn from(err: minicbor::decode::Error) -> Self {
        Self::Minicbor(err)
    }
}

impl From<DecodeError> for CborError {
    fn from(err: DecodeError) -> Self {
        Self::Json(err)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CborValue<'a> {
    Null,
    Bool(bool),
    I64(i64),
    U64(u64),
    I128(i128),
    F64(f64),
    Timestamp(f64),
    Str(Cow<'a, str>),
    Bytes(Cow<'a, [u8]>),
    Jsonb(Vec<u8>),
}

pub struct CborDecoder<'a> {
    dec: Decoder<'a>,
    presence: WirePresenceMask,
}

impl<'a> CborDecoder<'a> {
    #[inline]
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            dec: Decoder::new(bytes),
            presence: WirePresenceMask::EMPTY,
        }
    }

    #[inline]
    pub fn position(&self) -> usize {
        self.dec.position()
    }

    #[inline]
    pub fn is_eof(&self) -> bool {
        self.dec.position() >= self.dec.input().len()
    }

    #[inline]
    pub fn input(&self) -> &'a [u8] {
        self.dec.input()
    }

    #[inline]
    pub fn presence(&self) -> WirePresenceMask {
        self.presence
    }

    #[inline]
    pub fn mark_present(&mut self, index: usize) {
        self.presence.set(index);
    }

    #[inline]
    pub fn track_key(&mut self, key: &str, members: &[&[u8]]) -> bool {
        self.presence.record_name(key.as_bytes(), members)
    }

    #[inline]
    pub fn peek_type(&self) -> Result<Type, CborError> {
        Ok(self.dec.datatype()?)
    }

    #[inline]
    pub fn enter_map(&mut self) -> Result<Option<u64>, CborError> {
        Ok(self.dec.map()?)
    }

    #[inline]
    pub fn enter_array(&mut self) -> Result<Option<u64>, CborError> {
        Ok(self.dec.array()?)
    }

    pub fn next_map_key(
        &mut self,
        remaining: &mut Option<u64>,
    ) -> Result<Option<Cow<'a, str>>, CborError> {
        match remaining {
            Some(0) => return Ok(None),
            Some(n) => *n -= 1,
            None => {
                if self.dec.datatype()? == Type::Break {
                    self.dec.set_position(self.dec.position() + 1);
                    return Ok(None);
                }
            }
        }
        Ok(Some(self.decode_str()?))
    }

    pub fn next_map_key_tracked(
        &mut self,
        remaining: &mut Option<u64>,
        members: &[&[u8]],
    ) -> Result<Option<Cow<'a, str>>, CborError> {
        let Some(key) = self.next_map_key(remaining)? else {
            return Ok(None);
        };
        self.presence.record_name(key.as_bytes(), members);
        Ok(Some(key))
    }

    pub fn next_array_item(&mut self, remaining: &mut Option<u64>) -> Result<bool, CborError> {
        match remaining {
            Some(0) => Ok(false),
            Some(n) => {
                *n -= 1;
                Ok(true)
            }
            None => {
                if self.dec.datatype()? == Type::Break {
                    self.dec.set_position(self.dec.position() + 1);
                    Ok(false)
                } else {
                    Ok(true)
                }
            }
        }
    }

    pub fn decode_str(&mut self) -> Result<Cow<'a, str>, CborError> {
        let offset = self.dec.position();
        match self.dec.datatype()? {
            Type::String => Ok(Cow::Borrowed(self.dec.str()?)),
            Type::StringIndef => {
                let mut buf = String::new();
                for chunk in self.dec.str_iter()? {
                    buf.push_str(chunk?);
                }
                Ok(Cow::Owned(buf))
            }
            found => Err(CborError::UnexpectedType {
                expected: "string",
                found,
                offset,
            }),
        }
    }

    pub fn decode_bytes(&mut self) -> Result<Cow<'a, [u8]>, CborError> {
        let offset = self.dec.position();
        match self.dec.datatype()? {
            Type::Bytes => Ok(Cow::Borrowed(self.dec.bytes()?)),
            Type::BytesIndef => {
                let mut buf = Vec::new();
                for chunk in self.dec.bytes_iter()? {
                    buf.extend_from_slice(chunk?);
                }
                Ok(Cow::Owned(buf))
            }
            found => Err(CborError::UnexpectedType {
                expected: "bytes",
                found,
                offset,
            }),
        }
    }

    #[inline]
    pub fn decode_bool(&mut self) -> Result<bool, CborError> {
        Ok(self.dec.bool()?)
    }

    #[inline]
    pub fn decode_i64(&mut self) -> Result<i64, CborError> {
        let offset = self.dec.position();
        let v = self.dec.int()?;
        i64::try_from(v).map_err(|_| CborError::IntRange { offset })
    }

    #[inline]
    pub fn decode_u64(&mut self) -> Result<u64, CborError> {
        let offset = self.dec.position();
        let v = self.dec.int()?;
        u64::try_from(v).map_err(|_| CborError::IntRange { offset })
    }

    fn decode_f16_as_f64(&mut self) -> Result<f64, CborError> {
        let pos = self.dec.position();
        let bytes = self
            .dec
            .input()
            .get(pos..pos + 3)
            .ok_or_else(|| CborError::Minicbor(minicbor::decode::Error::end_of_input()))?;
        let bits = u16::from_be_bytes([bytes[1], bytes[2]]);
        self.dec.set_position(pos + 3);
        let sign = if (bits & 0x8000) != 0 {
            -1.0_f64
        } else {
            1.0_f64
        };
        let exp = ((bits >> 10) & 0x1f) as i32;
        let mant = (bits & 0x03ff) as u32;
        let val = match exp {
            0 => sign * (mant as f64) * 2.0_f64.powi(-24),
            31 => {
                if mant == 0 {
                    sign * f64::INFINITY
                } else {
                    f64::NAN
                }
            }
            _ => sign * (1.0 + (mant as f64) / 1024.0) * 2.0_f64.powi(exp - 15),
        };
        Ok(val)
    }

    pub fn decode_f64(&mut self) -> Result<f64, CborError> {
        let offset = self.dec.position();
        match self.dec.datatype()? {
            Type::F16 => self.decode_f16_as_f64(),
            Type::F32 => Ok(f64::from(self.dec.f32()?)),
            Type::F64 => Ok(self.dec.f64()?),
            Type::U8
            | Type::U16
            | Type::U32
            | Type::U64
            | Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::Int => Ok(i128::from(self.dec.int()?) as f64),
            found => Err(CborError::UnexpectedType {
                expected: "number",
                found,
                offset,
            }),
        }
    }

    pub fn decode_timestamp(&mut self) -> Result<f64, CborError> {
        if self.dec.datatype()? == Type::Tag {
            let offset = self.dec.position();
            let tag = self.dec.tag()?;
            if tag.as_u64() != 1 {
                return Err(CborError::UnexpectedType {
                    expected: "tag(1) epoch timestamp",
                    found: Type::Tag,
                    offset,
                });
            }
        }
        self.decode_f64()
    }

    #[inline]
    pub fn decode_null(&mut self) -> Result<(), CborError> {
        Ok(self.dec.null()?)
    }

    #[inline]
    pub fn skip(&mut self) -> Result<(), CborError> {
        Ok(self.dec.skip()?)
    }

    pub fn decode_value(&mut self) -> Result<CborValue<'a>, CborError> {
        let offset = self.dec.position();
        match self.dec.datatype()? {
            Type::Null => {
                self.dec.null()?;
                Ok(CborValue::Null)
            }
            Type::Undefined => {
                self.dec.undefined()?;
                Ok(CborValue::Null)
            }
            Type::Bool => Ok(CborValue::Bool(self.dec.bool()?)),
            Type::U8 | Type::U16 | Type::U32 | Type::U64 => Ok(CborValue::U64(self.dec.u64()?)),
            Type::I8 | Type::I16 | Type::I32 | Type::I64 | Type::Int => {
                let raw = i128::from(self.dec.int()?);
                if let Ok(v) = i64::try_from(raw) {
                    Ok(CborValue::I64(v))
                } else if let Ok(v) = u64::try_from(raw) {
                    Ok(CborValue::U64(v))
                } else {
                    Ok(CborValue::I128(raw))
                }
            }
            Type::F16 => Ok(CborValue::F64(self.decode_f16_as_f64()?)),
            Type::F32 => Ok(CborValue::F64(f64::from(self.dec.f32()?))),
            Type::F64 => Ok(CborValue::F64(self.dec.f64()?)),
            Type::String | Type::StringIndef => Ok(CborValue::Str(self.decode_str()?)),
            Type::Bytes | Type::BytesIndef => Ok(CborValue::Bytes(self.decode_bytes()?)),
            Type::Tag => {
                let tag = self.dec.tag()?;
                if tag.as_u64() == 1 {
                    Ok(CborValue::Timestamp(self.decode_f64()?))
                } else {
                    self.decode_value()
                }
            }
            Type::Array | Type::ArrayIndef | Type::Map | Type::MapIndef => {
                let mut out = Vec::new();
                self.value_to_jsonb_depth(&mut out, 0)?;
                Ok(CborValue::Jsonb(out))
            }
            found => Err(CborError::UnexpectedType {
                expected: "cbor value",
                found,
                offset,
            }),
        }
    }

    pub fn value_to_jsonb(&mut self, out: &mut Vec<u8>) -> Result<(), CborError> {
        self.value_to_jsonb_depth(out, 0)
    }

    fn value_to_jsonb_depth(&mut self, out: &mut Vec<u8>, depth: usize) -> Result<(), CborError> {
        let offset = self.dec.position();
        if depth > MAX_DEPTH {
            return Err(CborError::DepthExceeded { offset });
        }
        match self.dec.datatype()? {
            Type::Null => {
                self.dec.null()?;
                out.extend_from_slice(b"null");
            }
            Type::Undefined => {
                self.dec.undefined()?;
                out.extend_from_slice(b"null");
            }
            Type::Bool => {
                if self.dec.bool()? {
                    out.extend_from_slice(b"true");
                } else {
                    out.extend_from_slice(b"false");
                }
            }
            Type::U8 | Type::U16 | Type::U32 | Type::U64 => {
                write_u64(out, self.dec.u64()?);
            }
            Type::I8 | Type::I16 | Type::I32 | Type::I64 | Type::Int => {
                let raw = i128::from(self.dec.int()?);
                if let Ok(v) = i64::try_from(raw) {
                    write_i64(out, v);
                } else if let Ok(v) = u64::try_from(raw) {
                    write_u64(out, v);
                } else {
                    use std::io::Write;
                    if write!(out, "{raw}").is_err() {}
                }
            }
            Type::F16 => write_f64(out, self.decode_f16_as_f64()?),
            Type::F32 => write_f64(out, f64::from(self.dec.f32()?)),
            Type::F64 => write_f64(out, self.dec.f64()?),
            Type::String | Type::StringIndef => {
                let s = self.decode_str()?;
                write_sanitized_json_str(out, s.as_bytes());
            }
            Type::Bytes | Type::BytesIndef => {
                let b = self.decode_bytes()?;
                write_base64_json_str(out, &b);
            }
            Type::Tag => {
                let tag = self.dec.tag()?;
                if tag.as_u64() == 1 {
                    let ts = self.decode_f64()?;
                    write_f64(out, ts);
                } else {
                    self.value_to_jsonb_depth(out, depth + 1)?;
                }
            }
            Type::Array | Type::ArrayIndef => {
                let mut rem = self.enter_array()?;
                out.push(b'[');
                let mut first = true;
                while self.next_array_item(&mut rem)? {
                    if !first {
                        out.push(b',');
                    }
                    first = false;
                    self.value_to_jsonb_depth(out, depth + 1)?;
                }
                out.push(b']');
            }
            Type::Map | Type::MapIndef => {
                let mut rem = self.enter_map()?;
                out.push(b'{');
                let mut first = true;
                while let Some(key) = self.next_map_key(&mut rem)? {
                    if !first {
                        out.push(b',');
                    }
                    first = false;
                    write_sanitized_json_str(out, key.as_bytes());
                    out.push(b':');
                    self.value_to_jsonb_depth(out, depth + 1)?;
                }
                out.push(b'}');
            }
            found => {
                return Err(CborError::UnexpectedType {
                    expected: "cbor value",
                    found,
                    offset,
                });
            }
        }
        Ok(())
    }

    pub fn root_map_to_jsonb(
        &mut self,
        out: &mut Vec<u8>,
        tracked_members: &[&[u8]],
    ) -> Result<WirePresenceMask, CborError> {
        let mut rem = self.enter_map()?;
        out.push(b'{');
        let mut first = true;
        while let Some(key) = self.next_map_key_tracked(&mut rem, tracked_members)? {
            if !first {
                out.push(b',');
            }
            first = false;
            write_sanitized_json_str(out, key.as_bytes());
            out.push(b':');
            self.value_to_jsonb_depth(out, 1)?;
        }
        out.push(b'}');
        Ok(self.presence)
    }

    #[allow(clippy::type_complexity)]
    pub fn decode_root_fields(
        &mut self,
        tracked_members: &[&[u8]],
    ) -> Result<(Vec<(Cow<'a, str>, CborValue<'a>)>, WirePresenceMask), CborError> {
        let mut rem = self.enter_map()?;
        let mut fields = match rem {
            Some(n) => Vec::with_capacity(n.min(256) as usize),
            None => Vec::new(),
        };
        while let Some(key) = self.next_map_key_tracked(&mut rem, tracked_members)? {
            let val = self.decode_value()?;
            fields.push((key, val));
        }
        Ok((fields, self.presence))
    }
}

#[inline]
fn write_sanitized_json_str(out: &mut Vec<u8>, s: &[u8]) {
    if !crate::json::needs_text_check(s) {
        write_string(out, s);
        return;
    }
    let mut clean = Vec::with_capacity(s.len());
    push_text(&mut clean, s);
    write_string(out, &clean);
}

fn write_base64_json_str(out: &mut Vec<u8>, bytes: &[u8]) {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    out.reserve(bytes.len().div_ceil(3) * 4 + 2);
    out.push(b'"');
    let mut chunks = bytes.chunks_exact(3);
    for c in &mut chunks {
        let n = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);
        out.extend_from_slice(&[
            TABLE[((n >> 18) & 63) as usize],
            TABLE[((n >> 12) & 63) as usize],
            TABLE[((n >> 6) & 63) as usize],
            TABLE[(n & 63) as usize],
        ]);
    }
    match chunks.remainder() {
        [a] => {
            let n = (*a as u32) << 16;
            out.extend_from_slice(&[
                TABLE[((n >> 18) & 63) as usize],
                TABLE[((n >> 12) & 63) as usize],
                b'=',
                b'=',
            ]);
        }
        [a, b] => {
            let n = ((*a as u32) << 16) | ((*b as u32) << 8);
            out.extend_from_slice(&[
                TABLE[((n >> 18) & 63) as usize],
                TABLE[((n >> 12) & 63) as usize],
                TABLE[((n >> 6) & 63) as usize],
                b'=',
            ]);
        }
        _ => {}
    }
    out.push(b'"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use minicbor::Encoder;
    use minicbor::data::Tag;

    #[test]
    fn decodes_rpc_v2_cbor_root_fields_and_presence_mask() {
        let mut buf = Vec::new();
        let mut enc = Encoder::new(&mut buf);
        enc.map(6).unwrap();
        enc.str("MetricName")
            .unwrap()
            .str("CPUUtilization")
            .unwrap();
        enc.str("Timestamp")
            .unwrap()
            .tag(Tag::new(1))
            .unwrap()
            .f64(1_700_000_000.5)
            .unwrap();
        enc.str("SampleCount").unwrap().u64(42).unwrap();
        enc.str("Payload").unwrap().bytes(b"hello").unwrap();
        enc.str("Tags").unwrap().array(1).unwrap();
        enc.map(2).unwrap();
        enc.str("Key").unwrap().str("env").unwrap();
        enc.str("Value").unwrap().str("prod").unwrap();
        enc.str("IsTruncated").unwrap().bool(false).unwrap();

        let tracked: &[&[u8]] = &[b"Tags", b"IsTruncated", b"NextToken"];
        let mut dec = CborDecoder::new(&buf);
        let (fields, mask) = dec.decode_root_fields(tracked).unwrap();

        assert!(dec.is_eof());
        assert!(mask.contains(0));
        assert!(mask.contains(1));
        assert!(!mask.contains(2));

        assert_eq!(fields.len(), 6);
        assert_eq!(
            fields[0],
            (
                Cow::Borrowed("MetricName"),
                CborValue::Str(Cow::Borrowed("CPUUtilization"))
            )
        );
        assert_eq!(
            fields[1],
            (
                Cow::Borrowed("Timestamp"),
                CborValue::Timestamp(1_700_000_000.5)
            )
        );
        assert_eq!(
            fields[2],
            (Cow::Borrowed("SampleCount"), CborValue::U64(42))
        );
        assert_eq!(
            fields[3],
            (
                Cow::Borrowed("Payload"),
                CborValue::Bytes(Cow::Borrowed(b"hello"))
            )
        );
        assert_eq!(
            fields[4],
            (
                Cow::Borrowed("Tags"),
                CborValue::Jsonb(br#"[{"Key":"env","Value":"prod"}]"#.to_vec())
            )
        );
        assert_eq!(
            fields[5],
            (Cow::Borrowed("IsTruncated"), CborValue::Bool(false))
        );
    }

    #[test]
    fn transcodes_indefinite_cbor_blobs_and_non_finite_floats_to_jsonb() {
        let mut buf = Vec::new();
        let mut enc = Encoder::new(&mut buf);
        enc.begin_map().unwrap();
        enc.str("blob").unwrap().bytes(b"abc").unwrap();
        enc.str("nan").unwrap().f64(f64::NAN).unwrap();
        enc.str("inf").unwrap().f64(f64::INFINITY).unwrap();
        enc.str("list").unwrap().begin_array().unwrap();
        enc.i64(-7).unwrap();
        enc.null().unwrap();
        enc.end().unwrap();
        enc.str("nul").unwrap().str("a\0b").unwrap();
        enc.end().unwrap();

        let tracked: &[&[u8]] = &[b"blob", b"list", b"missing"];
        let mut dec = CborDecoder::new(&buf);
        let mut jsonb = Vec::new();
        let mask = dec.root_map_to_jsonb(&mut jsonb, tracked).unwrap();

        assert!(mask.contains(0));
        assert!(mask.contains(1));
        assert!(!mask.contains(2));
        assert_eq!(
            String::from_utf8(jsonb).unwrap(),
            r#"{"blob":"YWJj","nan":"NaN","inf":"Infinity","list":[-7,null],"nul":"a�b"}"#
        );
    }

    #[test]
    fn handles_base64_padding_variants() {
        let mut out = Vec::new();
        write_base64_json_str(&mut out, b"f");
        assert_eq!(out, br#""Zg==""#);
        out.clear();
        write_base64_json_str(&mut out, b"fo");
        assert_eq!(out, br#""Zm8=""#);
        out.clear();
        write_base64_json_str(&mut out, b"foo");
        assert_eq!(out, br#""Zm9v""#);
    }
}
