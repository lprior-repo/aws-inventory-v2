//! A single request per connection, with length checked before allocation.
//! Cancellation or a timeout invalidates the entire stream; frames are never
//! resumed after a partial read/write. Reports use bounded data frames.
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::{Error, MAX_FRAME_BYTES, Report, Result};

const MAGIC: [u8; 4] = *b"IWC1";
const HEADER_BYTES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Json = 1,
    Data = 2,
    End = 3,
}

pub struct Frame {
    pub kind: Kind,
    pub body: Vec<u8>,
}

pub fn header(kind: Kind, length: usize) -> Result<[u8; HEADER_BYTES]> {
    if length > MAX_FRAME_BYTES || (kind == Kind::End && length != 0) {
        return Err(Error::Protocol("frame length"));
    }
    let size = u32::try_from(length)
        .map_err(|_| Error::Protocol("frame length"))?
        .to_be_bytes();
    let tag = match kind {
        Kind::Json => 1,
        Kind::Data => 2,
        Kind::End => 3,
    };
    Ok([
        b'I',
        b'W',
        b'C',
        b'1',
        tag,
        0,
        0,
        0,
        size.first().copied().ok_or(Error::Protocol("length"))?,
        size.get(1).copied().ok_or(Error::Protocol("length"))?,
        size.get(2).copied().ok_or(Error::Protocol("length"))?,
        size.get(3).copied().ok_or(Error::Protocol("length"))?,
    ])
}

pub fn decode_header(bytes: &[u8; HEADER_BYTES]) -> Result<(Kind, usize)> {
    let [a, b, c, d, tag, r0, r1, r2, n0, n1, n2, n3] = *bytes;
    if [a, b, c, d] != MAGIC || [r0, r1, r2] != [0, 0, 0] {
        return Err(Error::Protocol("magic, version, or reserved flags"));
    }
    let kind = match tag {
        1 => Kind::Json,
        2 => Kind::Data,
        3 => Kind::End,
        _ => return Err(Error::Protocol("frame kind")),
    };
    let length = usize::try_from(u32::from_be_bytes([n0, n1, n2, n3]))
        .map_err(|_| Error::Protocol("frame length"))?;
    if length > MAX_FRAME_BYTES || (kind == Kind::End && length != 0) {
        return Err(Error::Protocol("frame length"));
    }
    Ok((kind, length))
}

pub async fn read(reader: &mut (impl AsyncRead + Unpin)) -> Result<Frame> {
    let mut prefix = [0_u8; HEADER_BYTES];
    reader.read_exact(&mut prefix).await?;
    let (kind, length) = decode_header(&prefix)?;
    let mut body = Vec::new();
    body.try_reserve_exact(length)?;
    body.resize(length, 0);
    reader.read_exact(&mut body).await?;
    Ok(Frame { kind, body })
}

pub async fn write(writer: &mut (impl AsyncWrite + Unpin), kind: Kind, body: &[u8]) -> Result<()> {
    writer.write_all(&header(kind, body.len())?).await?;
    writer.write_all(body).await?;
    Ok(())
}

pub async fn write_json(
    writer: &mut (impl AsyncWrite + Unpin),
    value: &impl serde::Serialize,
) -> Result<()> {
    let bounded = Report::encode_json(
        value,
        u32::try_from(MAX_FRAME_BYTES).map_err(|_| Error::Protocol("frame bound"))?,
    )?;
    write(writer, Kind::Json, bounded.bytes()).await
}

pub async fn read_json<T: serde::de::DeserializeOwned>(
    reader: &mut (impl AsyncRead + Unpin),
) -> Result<T> {
    let frame = read(reader).await?;
    if frame.kind != Kind::Json {
        return Err(Error::Protocol("JSON frame required"));
    }
    Ok(serde_json::from_slice(&frame.body)?)
}
