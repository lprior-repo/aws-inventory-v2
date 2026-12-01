use bytes::Bytes;
use flate2::read::GzDecoder;
use http::{
    HeaderMap,
    header::{CONTENT_ENCODING, CONTENT_LENGTH},
};
use std::io::{self, Read};

use super::TransportError;

pub(super) fn decompress(
    body: Bytes,
    headers: &mut HeaderMap,
    limit: usize,
) -> Result<Bytes, TransportError> {
    let Some(encoding) = headers.get(CONTENT_ENCODING) else {
        return Ok(body);
    };
    let encoding = encoding
        .to_str()
        .map_err(|error| TransportError::Protocol(Box::new(error)))?;
    if !encoding.trim().eq_ignore_ascii_case("gzip") {
        return Err(TransportError::Protocol(Box::new(io::Error::new(
            io::ErrorKind::InvalidData,
            "unsupported response content encoding",
        ))));
    }
    let output_limit = limit
        .checked_add(1)
        .ok_or(TransportError::BodyTooLarge { limit })?;
    let read_limit =
        u64::try_from(output_limit).map_err(|_| TransportError::BodyTooLarge { limit })?;
    let mut decoded = Vec::new();
    GzDecoder::new(body.as_ref())
        .take(read_limit)
        .read_to_end(&mut decoded)
        .map_err(|error| TransportError::Protocol(Box::new(error)))?;
    if decoded.len() > limit {
        return Err(TransportError::BodyTooLarge { limit });
    }
    headers.remove(CONTENT_ENCODING);
    headers.remove(CONTENT_LENGTH);
    Ok(Bytes::from(decoded))
}

#[cfg(test)]
mod tests {
    use super::{TransportError, decompress};
    use bytes::Bytes;
    use flate2::{Compression, write::GzEncoder};
    use http::{
        HeaderMap, HeaderValue,
        header::{CONTENT_ENCODING, CONTENT_LENGTH},
    };
    use std::io::{self, Write};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn compressed(input: &[u8]) -> io::Result<Vec<u8>> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(input)?;
        encoder.finish()
    }

    fn gzip_headers() -> Result<HeaderMap, http::header::InvalidHeaderValue> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        headers.insert(CONTENT_LENGTH, HeaderValue::from_static("20"));
        headers.insert("x-amz-crc32", HeaderValue::from_static("97466654"));
        Ok(headers)
    }

    #[test]
    fn gzip_response_is_decoded_and_representation_headers_are_removed() -> TestResult {
        let mut headers = gzip_headers()?;
        let output = decompress(Bytes::from(compressed(b"response")?), &mut headers, 8)?;

        assert_eq!(output.as_ref(), b"response");
        assert!(!headers.contains_key(CONTENT_ENCODING));
        assert!(!headers.contains_key(CONTENT_LENGTH));
        assert_eq!(
            headers.get("x-amz-crc32").map(HeaderValue::as_bytes),
            Some(b"97466654".as_slice())
        );
        Ok(())
    }

    #[test]
    fn decompressed_body_over_limit_is_rejected() -> TestResult {
        let mut headers = gzip_headers()?;
        let result = decompress(Bytes::from(compressed(&[b'x'; 129])?), &mut headers, 128);

        assert!(matches!(
            result,
            Err(TransportError::BodyTooLarge { limit: 128 })
        ));
        Ok(())
    }

    #[test]
    fn corrupt_gzip_checksum_is_rejected() -> TestResult {
        let mut corrupted = compressed(b"checksum")?;
        let last = corrupted
            .last_mut()
            .ok_or_else(|| io::Error::other("gzip encoding unexpectedly empty"))?;
        *last ^= 1;
        let mut headers = gzip_headers()?;
        let result = decompress(Bytes::from(corrupted), &mut headers, 128);

        assert!(matches!(result, Err(TransportError::Protocol(_))));
        Ok(())
    }

    #[test]
    fn uncompressed_response_preserves_bytes_and_headers() -> TestResult {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_LENGTH, HeaderValue::from_static("4"));
        let body = Bytes::from_static(b"data");
        let output = decompress(body.clone(), &mut headers, 4)?;

        assert_eq!(output.as_ptr(), body.as_ptr());
        assert_eq!(output, body);
        assert!(headers.contains_key(CONTENT_LENGTH));
        Ok(())
    }
}
