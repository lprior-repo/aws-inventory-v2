#![forbid(unsafe_code)]

use flate2::read::MultiGzDecoder;
use serde::Deserialize;
use serde_json::value::RawValue;
use std::io::{self, Read};

pub fn read_capture(
    input: impl Read,
    compressed_cap: u64,
    decoded_cap: usize,
) -> io::Result<String> {
    let compressed_max = compressed_cap
        .checked_add(1)
        .ok_or_else(|| io::Error::other("invalid compressed profile limit"))?;
    let decoded_max = u64::try_from(decoded_cap)
        .map_err(io::Error::other)?
        .checked_add(1)
        .ok_or_else(|| io::Error::other("invalid decoded profile limit"))?;
    let mut decoder = MultiGzDecoder::new(input.take(compressed_max));
    let mut decoded = Vec::new();
    let read = (&mut decoder).take(decoded_max).read_to_end(&mut decoded);
    if decoder.into_inner().limit() == 0 {
        return Err(io::Error::other("compressed profile exceeds byte limit"));
    }
    read.map_err(|_| io::Error::other("invalid compressed profile"))?;
    if decoded.len() > decoded_cap {
        return Err(io::Error::other("decoded profile exceeds byte limit"));
    }
    String::from_utf8(decoded).map_err(|_| io::Error::other("invalid profile encoding"))
}

#[derive(Deserialize)]
pub struct Capture<'a> {
    #[serde(borrow)]
    pub libs: &'a RawValue,
    #[serde(borrow)]
    pub threads: &'a RawValue,
}

pub fn top_level(text: &str) -> io::Result<Capture<'_>> {
    let capture: Capture<'_> =
        serde_json::from_str(text).map_err(|_| io::Error::other("invalid capture schema"))?;
    if !capture.libs.get().starts_with('[') || !capture.threads.get().starts_with('[') {
        return Err(io::Error::other("invalid capture tables"));
    }
    Ok(capture)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::io::Write;

    fn compress(bytes: &[u8]) -> io::Result<Vec<u8>> {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(bytes)?;
        enc.finish()
    }

    #[test]
    fn borrowed_columns_and_concatenated_gzip_exact_bound() -> io::Result<()> {
        let a = b"{\"libs\": []";
        let b = b",\"threads\": [],\"meta\":{\"irrelevant\":true}}";
        let mut compressed = compress(a)?;
        compressed.extend(compress(b)?);
        let output = read_capture(&compressed[..], compressed.len() as u64, a.len() + b.len())?;
        let capture = top_level(&output)?;
        assert_eq!(capture.libs.get(), "[]");
        assert_eq!(capture.threads.get(), "[]");
        Ok(())
    }

    #[test]
    fn both_compressed_and_decoded_caps_fail_closed() -> io::Result<()> {
        let compressed = compress(&[b' '; 1024])?;
        assert_eq!(
            read_capture(&compressed[..], (compressed.len() - 1) as u64, 2048)
                .unwrap_err()
                .to_string(),
            "compressed profile exceeds byte limit"
        );
        assert_eq!(
            read_capture(&compressed[..], 1000, 1023)
                .unwrap_err()
                .to_string(),
            "decoded profile exceeds byte limit"
        );
        Ok(())
    }

    #[test]
    fn corrupt_or_malformed_input_never_includes_raw_contents_in_errors() -> io::Result<()> {
        let mut compressed = compress(b"PRIVATE_DATA")?;
        compressed.pop();
        assert_eq!(
            read_capture(&compressed[..], 1000, 1000)
                .unwrap_err()
                .to_string(),
            "invalid compressed profile"
        );
        let bad = compress(b"PRIVATE_DATA\xff")?;
        assert_eq!(
            read_capture(&bad[..], 1000, 1000).unwrap_err().to_string(),
            "invalid profile encoding"
        );
        for bad in [
            "PRIVATE_DATA",
            "{\"libs\":true,\"threads\":[]}",
            "{\"libs\":[],\"libs\":[],\"threads\":[]}",
        ] {
            let result = top_level(bad);
            assert!(matches!(result, Err(ref e) if !e.to_string().contains("PRIVATE_DATA")));
        }
        Ok(())
    }
}
