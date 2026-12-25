use std::fs::File;
use std::io::{self, Read, Seek, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, System, ZipArchive, ZipWriter};

use super::ARCHIVE_PREFIX;
use super::Payload;
use super::selection::MANIFEST_NAME;
use super::sha256_hex;

const COMPRESSION_LEVEL: i64 = 7;

pub(super) fn fixed_timestamp() -> Result<DateTime, Box<dyn std::error::Error>> {
    DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0).map_err(zip_error)
}

fn zip_error(error: impl std::fmt::Display) -> Box<dyn std::error::Error> {
    Box::new(io::Error::new(
        io::ErrorKind::InvalidData,
        format!("ZIP archive failure: {error}"),
    ))
}

pub(super) fn write(
    file: &mut File,
    payloads: &[Payload],
    manifest: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .system(System::Unix)
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(COMPRESSION_LEVEL))
        .last_modified_time(fixed_timestamp()?);
    payloads.iter().try_for_each(|payload| {
        write_entry(
            &mut writer,
            &payload.name,
            &payload.data,
            options.unix_permissions(payload.mode),
        )
    })?;
    write_entry(
        &mut writer,
        MANIFEST_NAME,
        manifest.as_bytes(),
        options.unix_permissions(0o644),
    )?;
    writer.finish().map_err(zip_error)?;
    Ok(())
}

fn write_entry(
    writer: &mut ZipWriter<&mut File>,
    name: &str,
    data: &[u8],
    options: SimpleFileOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    writer
        .start_file(format!("{ARCHIVE_PREFIX}{name}"), options)
        .map_err(zip_error)?;
    writer.write_all(data)?;
    Ok(())
}

pub(super) fn verify(
    file: &mut File,
    payloads: &[Payload],
    manifest: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    file.rewind()?;
    let mut archive = ZipArchive::new(file).map_err(zip_error)?;
    let expected = payloads
        .len()
        .checked_add(1)
        .ok_or_else(|| invalid("payload count exceeds supported bounds"))?;
    if archive.len() != expected {
        return Err(invalid("ZIP entry count mismatch"));
    }
    payloads.iter().try_for_each(|payload| {
        verify_entry(&mut archive, &payload.name, &payload.data, payload.mode)
    })?;
    let manifest_bytes = read_entry(&mut archive, &format!("{ARCHIVE_PREFIX}{MANIFEST_NAME}"))?;
    if manifest_bytes != manifest.as_bytes() {
        return Err(invalid("packaged manifest mismatch"));
    }
    Ok(())
}

fn verify_entry(
    archive: &mut ZipArchive<&mut File>,
    name: &str,
    data: &[u8],
    mode: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let entry_name = format!("{ARCHIVE_PREFIX}{name}");
    let mut entry = archive.by_name(&entry_name).map_err(zip_error)?;
    if entry.unix_mode().map(|actual| actual & 0o777) != Some(mode) {
        return Err(invalid(format!("packaged mode mismatch: {name}")));
    }
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    if sha256_hex(&bytes) != sha256_hex(data) {
        return Err(invalid(format!("packaged content hash mismatch: {name}")));
    }
    Ok(())
}

fn read_entry<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut entry = archive.by_name(name).map_err(zip_error)?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn invalid(message: impl Into<String>) -> Box<dyn std::error::Error> {
    Box::new(io::Error::new(io::ErrorKind::InvalidData, message.into()))
}
