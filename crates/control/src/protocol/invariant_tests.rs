use std::error::Error as StdError;

use serde::{Deserialize, Serialize};

use super::{Kind, decode_header, header, read, read_json, write, write_json};
use crate::Error;

type TestResult = Result<(), Box<dyn StdError>>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Probe {
    value: u32,
}

fn raw_header(tag: u8, length: u32) -> [u8; 12] {
    let [n0, n1, n2, n3] = length.to_be_bytes();
    [b'I', b'W', b'C', b'1', tag, 0, 0, 0, n0, n1, n2, n3]
}

#[test]
fn wire_tags_and_big_endian_lengths_match_in_both_directions() -> TestResult {
    for (kind, tag) in [(Kind::Json, 1), (Kind::Data, 2)] {
        for length in [0, 1, 5, 255, 256, 65535, 65536] {
            let bytes = raw_header(tag, u32::try_from(length)?);
            assert_eq!(header(kind, length)?, bytes);
            assert_eq!(decode_header(&bytes)?, (kind, length));
        }
    }
    assert_eq!(header(Kind::End, 0)?, raw_header(3, 0));
    assert_eq!(decode_header(&raw_header(3, 0))?, (Kind::End, 0));
    Ok(())
}

#[test]
fn malformed_prefixes_and_unknown_tags_have_distinct_errors() -> TestResult {
    for position in [0, 1, 2, 3, 5, 6, 7] {
        let mut bytes = raw_header(1, 1);
        *bytes.get_mut(position).ok_or("prefix position")? = 1;
        assert!(matches!(
            decode_header(&bytes),
            Err(Error::Protocol("magic, version, or reserved flags"))
        ));
    }
    for tag in [0, 4, 255] {
        assert!(matches!(
            decode_header(&raw_header(tag, 1)),
            Err(Error::Protocol("frame kind"))
        ));
    }
    Ok(())
}

#[test]
fn both_directions_reject_oversize_and_nonempty_end_frames() -> TestResult {
    for (kind, tag, length) in [
        (Kind::Json, 1, 65537),
        (Kind::Data, 2, 65537),
        (Kind::End, 3, 1),
    ] {
        assert!(matches!(
            header(kind, length),
            Err(Error::Protocol("frame length"))
        ));
        assert!(matches!(
            header(kind, usize::MAX),
            Err(Error::Protocol("frame length"))
        ));
        assert!(matches!(
            decode_header(&raw_header(tag, u32::try_from(length)?)),
            Err(Error::Protocol("frame length"))
        ));
        assert!(matches!(
            decode_header(&raw_header(tag, u32::MAX)),
            Err(Error::Protocol("frame length"))
        ));
    }
    Ok(())
}

fn run_case(case: impl std::future::Future<Output = TestResult>) -> TestResult {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(case)
}

#[test]
fn successive_frames_preserve_payloads_and_boundaries() -> TestResult {
    run_case(async {
        let rows: [(Kind, &[u8]); 3] = [
            (Kind::Json, br#"{"a":1}"#.as_slice()),
            (Kind::Data, b"\x00\x01\x02"),
            (Kind::End, b""),
        ];
        let mut bytes = Vec::new();
        for (kind, body) in rows {
            write(&mut bytes, kind, body).await?;
        }
        let mut reader = bytes.as_slice();
        for (kind, body) in rows {
            let frame = read(&mut reader).await?;
            assert_eq!(frame.kind, kind);
            assert_eq!(frame.body, body);
        }
        assert!(reader.is_empty());
        Ok(())
    })
}

#[test]
fn json_decoding_consumes_only_one_frame_even_on_error() -> TestResult {
    run_case(async {
        let mut bytes = Vec::new();
        write_json(&mut bytes, &Probe { value: 42 }).await?;
        write(&mut bytes, Kind::Data, br#"{"value":1}"#).await?;
        write(&mut bytes, Kind::Json, b"{").await?;
        let mut reader = bytes.as_slice();
        assert_eq!(read_json::<Probe>(&mut reader).await?, Probe { value: 42 });
        assert!(matches!(
            read_json::<Probe>(&mut reader).await,
            Err(Error::Protocol("JSON frame required"))
        ));
        assert!(
            matches!(read_json::<Probe>(&mut reader).await,Err(Error::Json(error)) if error.is_eof())
        );
        assert!(reader.is_empty());
        Ok(())
    })
}

#[tokio::test]
async fn truncated_header_or_body_returns_unexpected_eof() {
    let mut bytes = raw_header(2, 5).to_vec();
    bytes.extend_from_slice(b"ab");
    for mut reader in [b"".as_slice(), b"IWC1", bytes.as_slice()] {
        assert!(
            matches!(read(&mut reader).await,Err(Error::Io(error)) if error.kind()==std::io::ErrorKind::UnexpectedEof)
        );
    }
}

#[tokio::test]
async fn invalid_end_does_not_append_a_partial_header() {
    let mut bytes = vec![42];
    assert!(matches!(
        write(&mut bytes, Kind::End, b"x").await,
        Err(Error::Protocol("frame length"))
    ));
    assert_eq!(bytes, [42]);
}
