use super::{
    PortableConfig, PortableDeployment, PortableReadError, PortableRejection,
    projection::row_from_resource,
};
use crate::data::{Estate, Row};
use inventory_assessment::{
    evidence::estate::{
        EstateClassifier, EstateDisposition, EstateRecord, MAX_ESTATE_INPUT_BYTES,
        MAX_ESTATE_ROWS,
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

pub const COST_UNAVAILABLE: &str = "Cost checks need a database. This file is an offline copy.";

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

    let mut classifier = EstateClassifier::default();
    let mut scratch = Vec::new();
    x05::select_rows(&mut input, catalog_ref, &observed, &digest, |selected| {
        let bytes = x05::record_bytes(&selected.row.record_cbor_hex, &mut scratch)?;
        classifier
            .observe(selected.row.stored(bytes), catalog_ref)
            .map_err(|_| PortableError::InvalidRow("estate evidence"))
    })?;
    input.set_position(0);
    let mut projection = Projection {
        class,
        inspect,
        selected_rows: Vec::new(),
        rows: Vec::new(),
        resources: Vec::new(),
        records: Vec::new(),
        row_count: 0,
        input_bytes: 0,
        tag_visibility: None,
        classifier,
        scratch,
    };
    x05::select_rows(&mut input, catalog_ref, &observed, &digest, |selected| {
        projection.verify(selected)
    })?;
    projection
        .classifier
        .finish_input_verification()
        .map_err(|_| PortableError::InvalidRow("estate input"))?;
    input.set_position(0);
    let counts = x05::select_rows(&mut input, catalog_ref, &observed, &digest, |selected| {
        projection.absorb(&selected, catalog_ref)
    })?;
    projection
        .classifier
        .finish_classification()
        .map_err(|_| PortableError::InvalidRow("estate classification"))?;
    let mut final_counts = x05::BoundaryCounts::default();
    for record in &projection.records {
        match record.disposition {
            EstateDisposition::Deployed => final_counts.deployed += 1,
            EstateDisposition::Excluded => final_counts.excluded += 1,
            EstateDisposition::Unknown => final_counts.unclassified += 1,
            EstateDisposition::Unreadable => final_counts.unreadable += 1,
        }
    }
    finish_projection(projection, final_counts, catalog)
}

fn finish_projection(
    projection: Projection,
    counts: x05::BoundaryCounts,
    catalog: Vec<u8>,
) -> Result<PortableSnapshot, PortableReadError> {
    let Projection {
        mut selected_rows,
        mut rows,
        mut resources,
        mut records,
        tag_visibility,
        ..
    } = projection;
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
    let visibility = tag_visibility.unwrap_or(TagEvidenceVisibility::Unobserved);
    let deployed = PortableDeployment::new(rows, counts, visibility, records)?;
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

struct Projection {
    class: crate::data::RecordClass,
    inspect: bool,
    selected_rows: Vec<Row>,
    rows: Vec<Row>,
    resources: Vec<StoredResource>,
    records: Vec<EstateRecord>,
    row_count: usize,
    input_bytes: usize,
    tag_visibility: Option<TagEvidenceVisibility>,
    classifier: EstateClassifier,
    scratch: Vec<u8>,
}

impl Projection {
    fn verify(&mut self, selected: &x05::SelectedRow<'_>) -> Result<(), PortableError> {
        let bytes = x05::record_bytes(&selected.row.record_cbor_hex, &mut self.scratch)?;
        self.classifier
            .verify_classification_input(selected.row.stored(bytes))
            .map_err(|_| PortableError::InvalidRow("estate input"))
    }

    fn absorb(
        &mut self,
        selected: &x05::SelectedRow<'_>,
        catalog: Catalog<'_>,
    ) -> Result<(), PortableError> {
        let visibility = match selected.row.tag_observation.as_ref() {
            Some(observation) => observation.visibility()?,
            None => TagEvidenceVisibility::Unobserved,
        };
        self.tag_visibility = Some(merge_tag_evidence(self.tag_visibility, visibility));
        self.row_count = self
            .row_count
            .checked_add(1)
            .ok_or(PortableError::InputTooLarge)?;
        self.input_bytes = self
            .input_bytes
            .checked_add(selected.item.len())
            .ok_or(PortableError::InputTooLarge)?;
        if self.row_count > MAX_ESTATE_ROWS || self.input_bytes > MAX_ESTATE_INPUT_BYTES {
            return Err(PortableError::InputTooLarge);
        }
        self.records
            .try_reserve(1)
            .map_err(|_| PortableError::AllocationFailed)?;
        let record = estate_record(
            &mut self.classifier,
            selected,
            catalog,
            &mut self.scratch,
        )?;
        if self.class != crate::data::RecordClass::Deployed
            && self.class.includes(record.disposition, &record.id)
        {
            self.selected_rows
                .try_reserve(1)
                .map_err(|_| PortableError::AllocationFailed)?;
            self.selected_rows.push(
                row_from_resource(&selected.row.stored_resource()?)
                    .map_err(|_| PortableError::InvalidRow("desktop resource projection"))?,
            );
        }
        if self.inspect
            && matches!(
                record.disposition,
                EstateDisposition::Excluded | EstateDisposition::Unknown
            )
        {
            self.resources
                .try_reserve(1)
                .map_err(|_| PortableError::AllocationFailed)?;
            self.resources.push(selected.row.stored_resource()?);
        }
        self.records.push(record);
        self.absorb_deployed(selected, record.disposition)
    }

    fn absorb_deployed(
        &mut self,
        selected: &x05::SelectedRow<'_>,
        disposition: EstateDisposition,
    ) -> Result<(), PortableError> {
        if disposition != EstateDisposition::Deployed {
            return Ok(());
        }
        let stored = selected.row.stored_resource()?;
        let row = row_from_resource(&stored)
            .map_err(|_| PortableError::InvalidRow("desktop resource projection"))?;
        self.rows
            .try_reserve(1)
            .map_err(|_| PortableError::AllocationFailed)?;
        self.resources
            .try_reserve(1)
            .map_err(|_| PortableError::AllocationFailed)?;
        self.rows.push(row);
        self.resources.push(stored);
        Ok(())
    }
}

fn read_catalog(path: &Path) -> Result<Vec<u8>, PortableReadError> {
    let max = usize::try_from(MAX_CATALOG_BYTES).unwrap_or(usize::MAX);
    read_bounded_file(path, max)
        .map_err(|error| PortableReadError::invalid(format!("portable catalog: {error}")))
}

fn read_bounded_file(path: &Path, max: usize) -> Result<Vec<u8>, PortableReadError> {
    let file = File::open(path).map_err(|error| {
        PortableReadError::invalid(format!("opening {} · {error}", path.display()))
    })?;
    let limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    let mut input = file.take(limit);
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];

    for _ in 0..=limit {
        let read = input.read(&mut chunk).map_err(|error| {
            PortableReadError::invalid(format!("reading {} · {error}", path.display()))
        })?;
        if read == 0 {
            return Ok(bytes);
        }
        bytes.try_reserve(read).map_err(|_| {
            PortableReadError::invalid(format!("reading {} · allocation failed", path.display()))
        })?;
        let filled = chunk.get(..read).ok_or_else(|| {
            PortableReadError::invalid(format!(
                "reading {} · reader returned an out-of-range length",
                path.display()
            ))
        })?;
        bytes.extend_from_slice(filled);
        if bytes.len() > max {
            return Err(PortableReadError::invalid(format!(
                "{} exceeds the {} byte bound",
                path.display(),
                max
            )));
        }
    }
    Err(PortableReadError::invalid(format!(
        "reading {} · reader did not reach the end",
        path.display()
    )))
}

fn compare_rows(left: &Row, right: &Row) -> std::cmp::Ordering {
    (&left.account, &left.region, &left.kind, &left.id).cmp(&(
        &right.account,
        &right.region,
        &right.kind,
        &right.id,
    ))
}

fn estate_record(
    classifier: &mut EstateClassifier,
    selected: &x05::SelectedRow<'_>,
    catalog: Catalog<'_>,
    scratch: &mut Vec<u8>,
) -> Result<EstateRecord, PortableError> {
    let row = selected.row;
    let bytes = x05::record_bytes(&row.record_cbor_hex, scratch)?;
    classifier
        .classify(row.stored(bytes), catalog)
        .map_err(|_| PortableError::InvalidRow("estate classification"))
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
