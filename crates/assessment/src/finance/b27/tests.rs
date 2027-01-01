use super::{MANIFEST_DOMAIN, verified_snapshot_reader};
use parquet::basic::Compression;
use parquet::data_type::{ByteArray, ByteArrayType};
use parquet::file::properties::WriterProperties;
use parquet::file::reader::FileReader;
use parquet::file::writer::SerializedFileWriter;
use parquet::record::Field;
use parquet::schema::parser::parse_message_type;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::io::{Seek, SeekFrom, Write};
use std::sync::Arc;

#[test]
fn standard_zone_fallback_uses_region_and_never_returns_a_zone() {
    for (zone, expected) in [
        ("us-east-1a", "us-east-1"),
        ("eu-central-12z", "eu-central-12"),
        ("us-gov-west-1a", "us-gov-west-1"),
        ("us-iso-east-1a", "us-iso-east-1"),
        ("us-isob-east-1a", "us-isob-east-1"),
        ("eu-isoe-west-1a", "eu-isoe-west-1"),
        ("us-isof-south-1a", "us-isof-south-1"),
        ("eusc-de-east-1a", "eusc-de-east-1"),
    ] {
        assert_eq!(
            super::region_from_zone(zone.to_owned()).as_deref(),
            Some(expected)
        );
    }
    for zone in [
        "",
        "us-east-1",
        "us-east-1aa",
        "us-west-2-lax-1a",
        "use1-az1",
        "us-east-a",
        "us-east-1é",
    ] {
        assert_eq!(super::region_from_zone(zone.to_owned()), None);
    }
}

fn fixture(value: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let schema = Arc::new(parse_message_type(
        "message cur { REQUIRED BYTE_ARRAY value (UTF8); }",
    )?);
    let properties = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::UNCOMPRESSED)
            .build(),
    );
    let mut bytes = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut bytes, schema, properties)?;
    let mut group = writer.next_row_group()?;
    let mut column = group.next_column()?.ok_or("missing fixture column")?;
    column
        .typed::<ByteArrayType>()
        .write_batch(&[ByteArray::from(value)], Some(&[1]), None)?;
    column.close()?;
    group.close()?;
    writer.close()?;
    Ok(bytes)
}

#[test]
fn decoded_parquet_bytes_are_the_hashed_immutable_snapshot() -> Result<(), Box<dyn Error>> {
    let accepted_bytes = fixture("accepted")?;
    let replacement_bytes = fixture("rejected")?;
    if accepted_bytes.len() != replacement_bytes.len() {
        return Err("fixture length mismatch".into());
    }
    let expected_len = u64::try_from(accepted_bytes.len())?;
    let mut source = tempfile::tempfile()?;
    source.write_all(&accepted_bytes)?;
    let mut hasher = Sha256::new();
    hasher.update(MANIFEST_DOMAIN);
    hasher.update(expected_len.to_le_bytes());
    hasher.update(&accepted_bytes);
    let expected_digest: [u8; 32] = hasher.finalize().into();
    let (reader, actual_digest) =
        verified_snapshot_reader(&source, expected_len, &expected_digest)?;
    if actual_digest != expected_digest {
        return Err("digest mismatch".into());
    }

    source.seek(SeekFrom::Start(0))?;
    source.write_all(&replacement_bytes)?;
    source.set_len(expected_len)?;
    let mut rows = reader.get_row_iter(None)?;
    let row = rows.next().ok_or("snapshot contained no row")??;
    let (_, value) = row
        .get_column_iter()
        .next()
        .ok_or("snapshot contained no column")?;
    if !matches!(value, Field::Str(str_value) if str_value == "accepted") {
        return Err("snapshot row value mismatch".into());
    }
    Ok(())
}
