mod archive;
mod destination;
mod limits;
mod selection;

use std::fs::{File, Metadata};
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use limits::Limits;
use selection::{MANIFEST_NAME, slash_path, walk};

use crate::hash::{encode_sha256, sha256_hex};

pub use destination::{atomic_write, begin_publish};

const ARCHIVE_PREFIX: &str = "aws-inventory-rs/";

const HASH_BUFFER_BYTES: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Payload {
    pub name: String,
    pub data: Vec<u8>,
    pub mode: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageReceipt {
    pub path: String,
    pub files: u64,
    pub bytes: u64,
    pub sha256: String,
}

impl PackageReceipt {
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("path".to_string(), Value::String(self.path.clone()));
        map.insert("files".to_string(), Value::from(self.files));
        map.insert("bytes".to_string(), Value::from(self.bytes));
        map.insert("sha256".to_string(), Value::String(self.sha256.clone()));
        Value::Object(map)
    }
}

pub fn run(root: &Path, destination: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let receipt = package(root, destination)?;
    let summary = serde_json::to_string_pretty(&receipt.to_json())?;
    println!("{summary}");
    Ok(())
}

pub fn package(
    root: &Path,
    destination: &Path,
) -> Result<PackageReceipt, Box<dyn std::error::Error>> {
    let (resolved_root, resolved_destination) = destination::validate(root, destination)?;
    let payloads = collect_payloads(&resolved_root, limits::DEFAULT)?;
    let manifest = build_manifest(&payloads);
    atomic_write(
        &resolved_root.join(MANIFEST_NAME),
        |file| -> Result<(), Box<dyn std::error::Error>> {
            use std::io::Write;
            file.write_all(manifest.as_bytes())?;
            Ok(())
        },
    )?;
    atomic_write(&resolved_destination, |file| {
        archive::write(file, &payloads, &manifest)?;
        archive::verify(file, &payloads, &manifest)?;
        receipt(&resolved_destination, file, payloads.len())
    })
}

fn collect_payloads(
    root: &Path,
    limits: Limits,
) -> Result<Vec<Payload>, Box<dyn std::error::Error>> {
    let paths = walk(root, limits)?;
    let mut keyed: Vec<(String, PathBuf)> = Vec::with_capacity(paths.len());
    for path in paths {
        keyed.push((slash_path(&path)?, path));
    }
    keyed.sort_by(|left, right| left.0.cmp(&right.0));
    let mut payloads = Vec::with_capacity(keyed.len());
    keyed.into_iter().try_fold(0, |total, (_, relative)| {
        let (payload, next) = read_payload(root, &relative, total, &limits)?;
        payloads.push(payload);
        Ok::<_, Box<dyn std::error::Error>>(next)
    })?;
    Ok(payloads)
}

fn read_payload(
    root: &Path,
    relative: &Path,
    total: u64,
    limits: &Limits,
) -> Result<(Payload, u64), Box<dyn std::error::Error>> {
    let absolute = root.join(relative);
    let mut file = File::open(&absolute)?;
    let before = file.metadata()?;
    let next = limits.bytes(&absolute, before.len(), total)?;
    let data = read_snapshot(&mut file, before.len())?;
    if stamp(&before)? != stamp(&file.metadata()?)? {
        return Err(invalid(format!(
            "file changed during packaging: {}",
            absolute.display()
        )));
    }
    Ok((
        Payload {
            name: slash_path(relative)?,
            data,
            mode: package_mode(&before),
        },
        next,
    ))
}

#[cfg(unix)]
fn package_mode(metadata: &Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    if metadata.permissions().mode() & 0o111 != 0 {
        return 0o755;
    }
    0o644
}

#[cfg(not(unix))]
fn package_mode(_metadata: &Metadata) -> u32 {
    0o644
}

fn read_snapshot(file: &mut File, length: u64) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let converted_length = usize::try_from(length)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(converted_length)?;
    bytes.resize(converted_length, 0);
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn build_manifest(payloads: &[Payload]) -> String {
    payloads
        .iter()
        .fold(String::new(), |mut manifest, payload| {
            manifest.push_str(&sha256_hex(&payload.data));
            manifest.push_str("  ");
            manifest.push_str(&payload.name);
            manifest.push('\n');
            manifest
        })
}

fn stamp(metadata: &Metadata) -> io::Result<(u64, Option<u128>)> {
    let modified = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_nanos());
    Ok((metadata.len(), modified))
}

fn receipt(
    destination: &Path,
    file: &mut File,
    payload_count: usize,
) -> Result<PackageReceipt, Box<dyn std::error::Error>> {
    let path = receipt_path(destination)?;
    let files = u64::try_from(payload_count)
        .ok()
        .and_then(|count| count.checked_add(1))
        .ok_or_else(|| invalid("payload count exceeds supported bounds"))?;
    let sha256 = hash_archive(file)?;
    Ok(PackageReceipt {
        path,
        files,
        bytes: file.metadata()?.len(),
        sha256,
    })
}

fn receipt_path(destination: &Path) -> Result<String, Box<dyn std::error::Error>> {
    destination
        .to_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid("packaged path is not valid UTF-8"))
}

fn hash_archive(file: &mut File) -> io::Result<String> {
    file.rewind()?;
    let mut digest = Sha256::new();
    let mut buffer = [0; HASH_BUFFER_BYTES];

    std::iter::from_fn(|| hash_next(file, &mut buffer, &mut digest))
        .try_for_each(std::convert::identity)?;
    Ok(encode_sha256(&digest.finalize().into()))
}

fn hash_next(file: &mut File, buffer: &mut [u8], digest: &mut Sha256) -> Option<io::Result<()>> {
    match file.read(buffer) {
        Ok(0) => None,
        Ok(count) => Some(
            buffer
                .get(..count)
                .ok_or_else(|| io::Error::other("archive read exceeded hash buffer"))
                .map(|bytes| digest.update(bytes)),
        ),
        Err(error) => Some(Err(error)),
    }
}

pub(super) fn invalid(message: impl Into<String>) -> Box<dyn std::error::Error> {
    Box::new(io::Error::new(io::ErrorKind::InvalidData, message.into()))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod safety_tests;

#[cfg(test)]
mod limits_tests;

#[cfg(all(test, unix))]
mod publication_tests;
