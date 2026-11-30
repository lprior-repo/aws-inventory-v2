use bytes::{Bytes, BytesMut};
use http_body_util::{BodyExt, Limited};
use hyper::body::Incoming;
use std::io;

use super::error::Source;

pub(super) async fn collect(body: Limited<Incoming>) -> Result<Bytes, Source> {
    let mut body = body;
    let mut collected = Collected::Empty;
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|error| Box::new(error) as Source)?;
        if let Ok(bytes) = frame.into_data() {
            collected.push(bytes)?;
        }
    }
    Ok(collected.finish())
}

enum Collected {
    Empty,
    One(Bytes),
    Multiple(BytesMut),
}

impl Collected {
    fn push(&mut self, bytes: Bytes) -> Result<(), Source> {
        match self {
            Self::Empty => *self = Self::One(bytes),
            Self::One(first) => {
                let capacity = first
                    .len()
                    .checked_add(bytes.len())
                    .ok_or_else(|| allocation_error(io::Error::other("body length overflow")))?;
                let mut joined = BytesMut::new();
                joined.try_reserve(capacity).map_err(allocation_error)?;
                joined.extend_from_slice(first);
                joined.extend_from_slice(&bytes);
                *self = Self::Multiple(joined);
            }
            Self::Multiple(buffer) => {
                buffer.try_reserve(bytes.len()).map_err(allocation_error)?;
                buffer.extend_from_slice(&bytes);
            }
        }
        Ok(())
    }

    fn finish(self) -> Bytes {
        match self {
            Self::Empty => Bytes::new(),
            Self::One(bytes) => bytes,
            Self::Multiple(buffer) => buffer.freeze(),
        }
    }
}

fn allocation_error(error: impl std::error::Error + Send + Sync + 'static) -> Source {
    Box::new(io::Error::other(error))
}
#[cfg(test)]
mod tests {
    use super::Collected;
    use bytes::Bytes;
    use std::io;

    #[test]
    fn one_frame_keeps_the_original_bytes_allocation() -> Result<(), Box<dyn std::error::Error>> {
        let original = Bytes::from_static(b"one response frame");
        let address = original.as_ptr();
        let mut collected = Collected::Empty;
        collected.push(original)?;
        let output = collected.finish();

        assert_eq!(output.as_ptr(), address);
        Ok(())
    }

    #[test]
    fn multiple_frames_are_combined_without_recopying_prior_chunks()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut collected = Collected::Empty;
        collected.push(Bytes::from_static(b"first"))?;
        collected.push(Bytes::from_static(b" second"))?;
        collected.push(Bytes::from_static(b" third"))?;

        assert_eq!(collected.finish().as_ref(), b"first second third");
        Ok(())
    }
}
