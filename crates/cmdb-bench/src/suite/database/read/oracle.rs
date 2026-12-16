use super::super::{SuiteResult, types::*};
use inventory_core::record::{Exclusions, Record, ValueRef, scalar_record};
use inventory_read::{ExportMode, ExportProjection, ExportSummary, ResourceHeader};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::Path,
};

struct Expected {
    account: String,
    name: String,
    id: String,
    record: Record,
}

fn expected(shape: Shape, filter: Filter, offset: usize) -> SuiteResult<Expected> {
    let per_scope = shape.per_scope()?;
    if per_scope == 0 {
        return Err("cannot address empty resource fixture".into());
    }
    let (account, index) = match filter {
        Filter::All | Filter::Tag => (
            offset.checked_div(per_scope).ok_or("zero scope size")?,
            offset.checked_rem(per_scope).ok_or("zero scope size")?,
        ),
        Filter::Account => (0, offset),
        Filter::Name => (offset, 1),
    };
    if account >= usize::from(shape.scopes) || index >= per_scope {
        return Err("oracle resource offset out of bounds".into());
    }
    let account = format!("{:012}", account.checked_add(1).ok_or("account overflow")?);
    let name = format!("bench-{index:012}");
    let id = format!("arn:aws:dynamodb:us-east-1:{account}:table/{name}");
    let record = scalar_record(ValueRef::Text(&name))?;
    Ok(Expected {
        account,
        name,
        id,
        record,
    })
}

pub(super) fn headers(
    rows: &[ResourceHeader],
    shape: Shape,
    filter: Filter,
    offset: usize,
) -> SuiteResult {
    for (index, row) in rows.iter().enumerate() {
        let expected = expected(
            shape,
            filter,
            offset.checked_add(index).ok_or("oracle offset overflow")?,
        )?;
        if row.key.account.as_str() != expected.account
            || row.key.region.as_str() != "us-east-1"
            || row.key.kind.as_str() != "AWS::DynamoDB::Table"
            || row.key.id.as_str() != expected.id
            || row.name.as_deref() != Some(expected.name.as_str())
            || row.first_seen_ms != 1_000
            || row.last_changed_ms != 1_000
            || row.content_hash != expected.record.content_hash(&Exclusions::none())?
        {
            return Err("read header differs from ordered independent fixture oracle".into());
        }
    }
    Ok(())
}

pub(super) fn export(path: &Path, case: &ExportCase, summary: &ExportSummary) -> SuiteResult {
    let expected_rows = u64::try_from(case.shape.resources()?)?;
    if summary.rows != expected_rows
        || summary.resumed
        || std::fs::metadata(path)?.len() != summary.bytes
        || (summary.mode == ExportMode::Live) != case.live
        || (summary.projection == ExportProjection::Records) != case.records
    {
        return Err("export metadata/row/byte count mismatch".into());
    }
    let mut input = Framed::new(std::fs::File::open(path)?);
    let mut digest = Sha256::new();
    let mut lines = 0_u64;
    for index in 0..expected_rows.saturating_add(2) {
        let value: Option<serde_json::Value> = input.item()?;
        let Some(value) = value else {
            break;
        };
        digest.update(&input.bytes);
        if index == 0 {
            header(&value, case, summary)?;
        } else {
            row(&value, case, usize::try_from(index.saturating_sub(1))?)?;
        }
        lines = lines.checked_add(1).ok_or("export item count overflow")?;
    }
    if lines != expected_rows.saturating_add(1)
        || base16ct::lower::encode_string(&digest.finalize()) != summary.sha256
    {
        return Err("export item count or complete-file SHA-256 mismatch".into());
    }
    Ok(())
}

struct Framed {
    inner: std::fs::File,
    bytes: Vec<u8>,
    exceeded: bool,
}

const MAX_ITEM: usize = 67_174_400;

impl Framed {
    fn new(inner: std::fs::File) -> Self {
        Self {
            inner,
            bytes: Vec::new(),
            exceeded: false,
        }
    }

    fn item<T: serde::de::DeserializeOwned>(&mut self) -> SuiteResult<Option<T>> {
        self.bytes.clear();
        self.exceeded = false;
        let result = ciborium::de::from_reader::<T, _>(&mut *self);
        if self.exceeded {
            return Err("oversized export item".into());
        }
        match result {
            Ok(value) => Ok(Some(value)),
            Err(ciborium::de::Error::Io(error))
                if self.bytes.is_empty()
                    && error.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                Ok(None)
            }
            Err(error) => Err(format!("invalid export CBOR item: {error}").into()),
        }
    }
}

impl Read for Framed {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        let remaining = MAX_ITEM
            .checked_sub(self.bytes.len())
            .filter(|remaining| *remaining > 0)
            .ok_or_else(|| {
                self.exceeded = true;
                std::io::Error::other("export item exceeds its byte bound")
            })?;
        let want = buffer.len().min(remaining);
        let read = self.inner.read(&mut buffer[..want])?;
        self.bytes.try_reserve(read).map_err(std::io::Error::other)?;
        self.bytes.extend_from_slice(&buffer[..read]);
        Ok(read)
    }
}

fn header(value: &serde_json::Value, case: &ExportCase, summary: &ExportSummary) -> SuiteResult {
    if text(value, "artifact")? != "aws-inventory.native-export"
        || text(value, "projection")? != if case.records { "records" } else { "headers" }
        || text(value, "mode")? != if case.live { "live" } else { "snapshot" }
        || text(value, "contract")? != summary.contract
        || text(value, "catalog_digest")? != summary.catalog_digest
        || value.get("version").and_then(serde_json::Value::as_u64) != Some(2)
    {
        return Err("export header contract mismatch".into());
    }
    Ok(())
}

fn row(value: &serde_json::Value, case: &ExportCase, index: usize) -> SuiteResult {
    let expected = expected(case.shape, Filter::All, index)?;
    if text(value, "account")? != expected.account
        || text(value, "region")? != "us-east-1"
        || text(value, "kind")? != "AWS::DynamoDB::Table"
        || text(value, "id")? != expected.id
        || text(value, "name")? != expected.name
        || value
            .get("first_seen_ms")
            .and_then(serde_json::Value::as_i64)
            != Some(1_000)
        || value
            .get("last_changed_ms")
            .and_then(serde_json::Value::as_i64)
            != Some(1_000)
        || text(value, "content_hash")?
            != base16ct::lower::encode_string(
                expected
                    .record
                    .content_hash(&Exclusions::none())?
                    .as_bytes(),
            )
    {
        return Err("export row differs from exact ordered fixture oracle".into());
    }
    if case.records {
        record(value, &expected.record)?;
    } else if value.get("record_cbor_hex").is_some() || value.get("tags").is_some() {
        return Err("header export unexpectedly contains record fields".into());
    }
    Ok(())
}

fn record(value: &serde_json::Value, expected: &Record) -> SuiteResult {
    if text(value, "record_cbor_hex")? != base16ct::lower::encode_string(expected.as_bytes())
        || value
            .get("tags_truncated")
            .and_then(serde_json::Value::as_bool)
            != Some(false)
    {
        return Err("export record bytes or tag truncation mismatch".into());
    }
    let tags = value
        .get("tags")
        .and_then(serde_json::Value::as_array)
        .ok_or("export tags missing")?;
    if tags.len() != 2
        || !tags.iter().any(|tag| pair(tag, "owner", "inventory"))
        || !tags.iter().any(|tag| pair(tag, "environment", "bench"))
    {
        return Err("export tag contents mismatch".into());
    }
    Ok(())
}

fn pair(value: &serde_json::Value, key: &str, expected: &str) -> bool {
    value.as_array().is_some_and(|values| {
        matches!(values.as_slice(), [left, right]
        if left.as_str() == Some(key) && right.as_str() == Some(expected))
    })
}

fn text<'a>(value: &'a serde_json::Value, name: &str) -> SuiteResult<&'a str> {
    value
        .get(name)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("export field {name} is absent or not text").into())
}

#[cfg(test)]
mod tests;
