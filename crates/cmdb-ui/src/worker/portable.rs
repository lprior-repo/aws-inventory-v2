use super::{
    PortableConfig, PortableDeployment, PortableReadError, PortableRejection,
    projection::row_from_resource,
};
use crate::data::{Estate, Row};
use inventory_assessment::{
    evidence::estate::{
        EstateDisposition, EstateReason, EstateRecord, MAX_ESTATE_INPUT_BYTES, MAX_ESTATE_ROWS,
    },
    experience::x05::{self, PortableError, TagEvidenceVisibility, merge_tag_evidence},
};
use inventory_core::catalog::Catalog;
use inventory_deployment::Deployment;
use inventory_read::model::StoredResource;
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};

const MAX_CATALOG_BYTES: u64 = 64 * 1024 * 1024;
pub const GRAPH_UNAVAILABLE: &str =
    "Relationships require the database backend; portable records exports are offline";
pub const ONTOLOGY_UNAVAILABLE: &str =
    "Relationship ontology requires the database backend; portable records exports are offline";

pub struct PortableSnapshot {
    pub selected_rows: Vec<Row>,
    pub deployed: PortableDeployment,
    pub estate: Estate,
    pub resources: Arc<Vec<StoredResource>>,
    pub catalog: Arc<Vec<u8>>,
}

pub fn read(config: &PortableConfig) -> Result<PortableSnapshot, PortableReadError> {
    read_class(config, crate::data::RecordClass::Deployed)
}

pub fn read_class(
    config: &PortableConfig,
    class: crate::data::RecordClass,
) -> Result<PortableSnapshot, PortableReadError> {
    project(config, class, false)
}

pub fn read_for_inspection(config: &PortableConfig) -> Result<PortableSnapshot, PortableReadError> {
    project(config, crate::data::RecordClass::Deployed, true)
}

fn project(
    config: &PortableConfig,
    class: crate::data::RecordClass,
    inspect: bool,
) -> Result<PortableSnapshot, PortableReadError> {
    let mut selected_rows = Vec::new();
    let bytes = read_bounded_file(&config.input, MAX_ESTATE_INPUT_BYTES)?;
    if bytes.is_empty() {
        return Err(PortableReadError::new(
            PortableRejection::EmptyInput,
            "empty portable snapshot",
        ));
    }
    let catalog = read_catalog(&config.catalog)?;
    let digest = x05::catalog_digest(&catalog);
    let catalog_ref = Catalog::borrow(&catalog).map_err(|error| error.to_string())?;
    let mut input = Cursor::new(bytes.as_slice());
    let observed = x05::snapshot_evidence(&mut input, catalog_ref, &digest)?;
    input.set_position(0);

    let mut rows: Vec<Row> = Vec::new();
    let mut resources: Vec<StoredResource> = Vec::new();
    let mut records: Vec<EstateRecord> = Vec::new();
    let mut row_count = 0usize;
    let mut input_bytes = 0usize;
    let mut tag_visibility = None;
    let counts = x05::select_rows(&mut input, catalog_ref, &observed, &digest, |selected| {
        let visibility = match selected.row.tag_observation.as_ref() {
            Some(observation) => observation.visibility()?,
            None => TagEvidenceVisibility::Unobserved,
        };
        tag_visibility = Some(merge_tag_evidence(tag_visibility, visibility));
        row_count = row_count
            .checked_add(1)
            .ok_or(PortableError::InputTooLarge)?;
        input_bytes = input_bytes
            .checked_add(selected.item.len())
            .ok_or(PortableError::InputTooLarge)?;
        if row_count > MAX_ESTATE_ROWS || input_bytes > MAX_ESTATE_INPUT_BYTES {
            return Err(PortableError::InputTooLarge);
        }
        records
            .try_reserve(1)
            .map_err(|_| PortableError::AllocationFailed)?;
        let record = estate_record(&selected);
        if class != crate::data::RecordClass::Deployed
            && class.includes(record.disposition, &record.id)
        {
            selected_rows
                .try_reserve(1)
                .map_err(|_| PortableError::AllocationFailed)?;
            selected_rows.push(
                row_from_resource(&selected.row.stored_resource()?)
                    .map_err(|_| PortableError::InvalidRow("desktop resource projection"))?,
            );
        }
        if inspect
            && matches!(
                record.disposition,
                EstateDisposition::Excluded | EstateDisposition::Unknown
            )
        {
            resources
                .try_reserve(1)
                .map_err(|_| PortableError::AllocationFailed)?;
            resources.push(selected.row.stored_resource()?);
        }
        records.push(record);
        if selected.deployment == Some(Deployment::Deployed) {
            let stored = selected.row.stored_resource()?;
            let row = row_from_resource(&stored)
                .map_err(|_| PortableError::InvalidRow("desktop resource projection"))?;
            rows.try_reserve(1)
                .map_err(|_| PortableError::AllocationFailed)?;
            resources
                .try_reserve(1)
                .map_err(|_| PortableError::AllocationFailed)?;
            rows.push(row);
            resources.push(stored);
        }
        Ok(())
    })?;

    rows.sort_unstable_by(compare_rows);
    resources.sort_unstable_by(|left, right| {
        (
            left.key.account.as_str(),
            left.key.region.as_str(),
            left.key.kind.as_str(),
            left.key.id.as_str(),
        )
            .cmp(&(
                right.key.account.as_str(),
                right.key.region.as_str(),
                right.key.kind.as_str(),
                right.key.id.as_str(),
            ))
    });
    records.sort_unstable_by(|left, right| {
        (&left.account, &left.region, &left.kind, &left.id).cmp(&(
            &right.account,
            &right.region,
            &right.kind,
            &right.id,
        ))
    });
    let inner_tag_visibility = tag_visibility.unwrap_or(TagEvidenceVisibility::Unobserved);
    let deployed =
        PortableDeployment::new(rows, counts.cli_counts(), inner_tag_visibility, records)?;
    let estate = deployed.estate();
    selected_rows.sort_unstable_by(compare_rows);
    Ok(PortableSnapshot {
        selected_rows,
        deployed,
        estate,
        resources: Arc::new(resources),
        catalog: Arc::new(catalog),
    })
}

fn read_catalog(path: &Path) -> Result<Vec<u8>, String> {
    let max = usize::try_from(MAX_CATALOG_BYTES).unwrap_or(usize::MAX);
    read_bounded_file(path, max).map_err(|error| format!("portable catalog: {error}"))
}

fn read_bounded_file(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(|error| format!("opening {} · {error}", path.display()))?;
    let limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    let mut input = file.take(limit);
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let read = input
            .read(&mut chunk)
            .map_err(|error| format!("reading {} · {error}", path.display()))?;
        if read == 0 {
            break;
        }
        bytes
            .try_reserve(read)
            .map_err(|_| format!("reading {} · allocation failed", path.display()))?;
        let filled = chunk.get(..read).ok_or_else(|| {
            format!(
                "reading {} · reader returned an out-of-range length",
                path.display()
            )
        })?;
        bytes.extend_from_slice(filled);
        if bytes.len() > max {
            return Err(format!("{} exceeds the {} byte bound", path.display(), max));
        }
    }
    Ok(bytes)
}

fn compare_rows(left: &Row, right: &Row) -> std::cmp::Ordering {
    (&left.account, &left.region, &left.kind, &left.id).cmp(&(
        &right.account,
        &right.region,
        &right.kind,
        &right.id,
    ))
}

fn estate_record(selected: &x05::SelectedRow<'_>) -> EstateRecord {
    let row = selected.row;
    let (disposition, reason) = match selected.deployment {
        Some(Deployment::Deployed) => (EstateDisposition::Deployed, EstateReason::OwnerCreated),
        Some(Deployment::Excluded) => (EstateDisposition::Excluded, EstateReason::RuleExcluded),
        Some(Deployment::Unclassified) => {
            (EstateDisposition::Unknown, EstateReason::NoDeploymentRule)
        }
        None => (EstateDisposition::Unreadable, EstateReason::InvalidRecord),
    };
    let inner_reason = if selected.evidence.unresolved_field {
        EstateReason::UnresolvedField
    } else if selected.evidence.ambiguous {
        EstateReason::AmbiguousVpcEvidence
    } else if selected.evidence.incomplete_vpc {
        EstateReason::IncompleteVpcEvidence
    } else if selected.evidence.incomplete_resource {
        EstateReason::IncompleteResource
    } else {
        reason
    };
    EstateRecord {
        account: row.account.clone(),
        region: row.region.clone(),
        kind: row.kind.clone(),
        id: row.id.clone(),
        disposition,
        reason: inner_reason,
        evidence: selected.evidence.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::record::{Exclusions, Record, Value};
    use serde::Serialize;
    use serde_json::json;

    fn encode<T: Serialize>(value: &T) -> Vec<u8> {
        let mut bytes = Vec::new();
        ciborium::ser::into_writer(value, &mut bytes).expect("fixture CBOR encoding");
        bytes
    }

    fn fixture(catalog: &[u8], coverage: Option<&str>) -> Vec<u8> {
        let digest = x05::catalog_digest(catalog);
        let header = json!({
            "artifact": "aws-inventory.native-export",
            "version": 2,
            "projection": "records",
            "catalog_digest": digest,
        });
        let record = Record::encode(&Value::Map(Default::default())).expect("fixture record");
        let hash = record
            .content_hash(&Exclusions::none())
            .expect("fixture content hash");
        let observation = coverage.map(|inner_coverage| {
            json!({
                "coverage": inner_coverage,
                "observed_at_ms": 7,
                "last_complete_at_ms": null,
            })
        });
        let row = json!({
            "account": "000000000000",
            "region": "us-east-1",
            "kind": "AWS::S3::Bucket",
            "id": "portable-bucket",
            "name": "portable-bucket",
            "content_hash": base16ct::lower::encode_string(hash.as_bytes()),
            "first_seen_ms": 1,
            "last_changed_ms": 2,
            "record_cbor_hex": base16ct::lower::encode_string(record.as_bytes()),
            "tags": [],
            "tags_truncated": false,
            "tag_observation": observation,
        });
        let mut bytes = encode(&header);
        bytes.extend(encode(&row));

        let mut excluded = row.clone();
        excluded["kind"] = json!("AWS::ApiOnly::Ec2AccountAttribute");
        excluded["id"] = json!("excluded-account-limit");
        let mut unclassified = row.clone();
        unclassified["kind"] = json!("AWS::Fictional::Resource");
        unclassified["id"] = json!("unknown-kind");
        let mut unreadable = row.clone();
        unreadable["id"] = json!("unreadable-bucket");
        unreadable["record_cbor_hex"] = json!("zz");
        let mut later_rows = vec![excluded, unclassified, unreadable];
        if coverage == Some("failed") {
            for later in &mut later_rows {
                later["tag_observation"] = json!({
                    "coverage": "complete",
                    "observed_at_ms": 8,
                    "last_complete_at_ms": 8,
                });
            }
        }
        for later in later_rows {
            bytes.extend(encode(&later));
        }
        bytes
    }

    fn rejection(config: &PortableConfig) -> PortableReadError {
        match read(config) {
            Ok(_) => panic!("rejected portable input published a snapshot"),
            Err(error) => error,
        }
    }

    #[test]
    fn real_desktop_consumer_rejects_adverse_reopens() {
        let catalog = include_bytes!("../../../../catalog/aws-api.catalog");
        let directory = tempfile::tempdir().expect("portable fixture directory");
        let input = directory.path().join("estate.cborseq");
        let catalog_path = directory.path().join("aws.catalog");
        std::fs::write(&catalog_path, catalog).expect("fixture catalog write");
        let config = PortableConfig {
            input,
            catalog: catalog_path,
        };

        std::fs::write(&config.input, fixture(catalog, Some("complete")))
            .expect("valid fixture write");
        let valid = read(&config).expect("valid portable desktop consumer");
        let counts = valid.deployed.counts();
        assert_eq!(
            (
                counts.deployed,
                counts.excluded,
                counts.unclassified,
                counts.unreadable
            ),
            (1, 1, 1, 1)
        );
        assert_eq!(valid.estate.excluded, counts.excluded);
        assert_eq!(valid.estate.unclassified, counts.unclassified);
        assert_eq!(valid.estate.unreadable, counts.unreadable);
        assert_eq!(
            valid.resources.len(),
            usize::try_from(counts.deployed).unwrap()
        );
        assert_eq!(valid.deployed.rows().len(), 1);
        assert_eq!(
            valid.deployed.rows().first().map(|row| row.id.as_str()),
            Some("portable-bucket")
        );

        std::fs::write(&config.input, fixture(catalog, Some("failed")))
            .expect("failed-tag fixture write");
        let failed = rejection(&config);
        assert_eq!(
            failed.kind,
            super::super::PortableRejection::FailedTagEvidence
        );
        assert!(!failed.preserve_view());
        assert!(failed.message.contains("failed tag read visible"));
        assert_eq!(valid.deployed.counts().deployed, counts.deployed);

        std::fs::write(&config.input, b"").expect("empty fixture write");
        let empty = rejection(&config);
        assert_eq!(empty.kind, PortableRejection::EmptyInput);
        assert!(empty.preserve_view());
        let malformed = PortableReadError::from(PortableError::MissingHeader);
        assert_eq!(malformed.kind, PortableRejection::InvalidInput);
        assert!(!malformed.preserve_view());

        std::fs::write(&config.input, fixture(catalog, None))
            .expect("absent-optional-input fixture write");
        let reopened = read(&config).expect("offline reopen without optional tag evidence");
        assert_eq!(reopened.deployed.counts().deployed, counts.deployed);
        assert_eq!(
            reopened
                .resources
                .first()
                .map(|resource| &resource.tag_observation),
            Some(&None)
        );
    }
}
