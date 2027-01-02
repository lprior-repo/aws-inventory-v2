use super::{
    EndpointClass, EndpointException, EndpointPathMode, EndpointTemplate, PlanPurpose,
    ReviewEvidence, ReviewProvenance, RuntimeCatalogError, RuntimeProtocol, ValueRef, list_value,
    map, metadata,
};
use crate::catalog::runtime::{EvidenceStatus, PayloadHeaderPolicy, SigningMode};

pub(super) fn endpoint(
    version: i64,
    map_value: crate::record::MapRef<'_>,
) -> Result<EndpointTemplate, RuntimeCatalogError> {
    let fields = metadata::IndexedFields::<8>::new(map_value)?;
    let url = fields.text(1)?;
    let signing_region = fields.text(2)?;
    let signing_name = fields.text(3)?;
    let class = match fields.integer(4)? {
        0 => EndpointClass::Global,
        1 => EndpointClass::Regional,
        2.. => return Err(RuntimeCatalogError::Capability),
    };
    let path_mode = match fields.integer(5)? {
        0 => EndpointPathMode::Standard,
        1 => EndpointPathMode::S3,
        2 => EndpointPathMode::S3Control,
        3 => EndpointPathMode::NoNormalization,
        4.. => return Err(RuntimeCatalogError::Capability),
    };
    let payload_header_policy = match (version, fields.get(7)?, fields.get(8)?) {
        (..=8, None, None) | (9, Some(ValueRef::Int(0)), Some(ValueRef::Int(0))) => {
            PayloadHeaderPolicy::Omit
        }
        (9, Some(ValueRef::Int(0)), Some(ValueRef::Int(1))) => PayloadHeaderPolicy::Sha256,
        _ => return Err(RuntimeCatalogError::Capability),
    };
    let signing_mode = SigningMode::SigV4;
    let exceptions: Box<[EndpointException]> = match fields.get(6)? {
        None | Some(ValueRef::Null) => Box::default(),
        Some(value) => {
            metadata::bounded(list_value(&value)?, endpoint_exception, metadata::MAX_ITEMS)?.into()
        }
    };
    let mut regions = std::collections::BTreeSet::new();
    if !exceptions
        .iter()
        .all(|item| regions.insert(item.region.as_str()))
    {
        return Err(RuntimeCatalogError::Capability);
    }
    fields.only_fields(&[1, 2, 3, 4, 5, 6, 7, 8])?;
    let regional_marker = url.contains("{region}") || signing_region.contains("{region}");
    if (!url.starts_with("https://") && !url.starts_with("http://"))
        || (class == EndpointClass::Regional) != regional_marker
    {
        return Err(RuntimeCatalogError::Endpoint);
    }
    Ok(EndpointTemplate {
        url,
        signing_region,
        signing_name,
        signing_mode,
        payload_header_policy,
        path_mode,
        class,
        exceptions,
    })
}

fn endpoint_exception(value: &ValueRef<'_>) -> Result<EndpointException, RuntimeCatalogError> {
    let fields = metadata::IndexedFields::<4>::new(map(value)?)?;
    let region = match fields.text(1)?.as_str() {
        "aws-global" => "-".to_owned(),
        other => other.to_owned(),
    };
    let url = fields.text(2)?;
    let signing_name = fields.text(3)?;
    let signing_region = fields.text(4)?;
    fields.only_fields(&[1, 2, 3, 4])?;
    let region_valid = region == "-" || crate::inventory::RegionId::parse(&region).is_ok();
    if !region_valid
        || !(url.starts_with("https://") || url.starts_with("http://"))
        || url.contains(['{', '}'])
    {
        return Err(RuntimeCatalogError::Endpoint);
    }
    Ok(EndpointException {
        region,
        url,
        signing_name,
        signing_region,
    })
}

pub(super) fn review(
    map_value: crate::record::MapRef<'_>,
) -> Result<ReviewProvenance, RuntimeCatalogError> {
    let fields = metadata::IndexedFields::<8>::new(map_value)?;
    let review = ReviewProvenance {
        source: fields.text(1)?,
        reviewer: fields.text(2)?,
        reviewed_on: fields.text(3)?,
        tool_version: fields.text(4)?,
        evidence: ReviewEvidence {
            machine_reviewed: evidence_status(fields.integer(5)?)?,
            manually_reviewed: evidence_status(fields.integer(6)?)?,
            fixture_tested: evidence_status(fields.integer(7)?)?,
            emulator_tested: evidence_status(fields.integer(8)?)?,
        },
    };
    fields.only_fields(&[1, 2, 3, 4, 5, 6, 7, 8])?;
    Ok(review)
}

pub(super) fn purpose(
    map_value: crate::record::MapRef<'_>,
) -> Result<PlanPurpose, RuntimeCatalogError> {
    let fields = metadata::IndexedFields::<4>::new(map_value)?;
    match fields.integer(1)? {
        0 => {
            fields.only_fields(&[1])?;
            Ok(PlanPurpose::Enumeration)
        }
        1 => {
            fields.only_fields(&[1, 2])?;
            Ok(PlanPurpose::AccountIdentity {
                account_path: metadata::id_path(fields.list(2)?)?,
            })
        }
        2 => {
            fields.only_fields(&[1, 2, 3, 4])?;
            Ok(PlanPurpose::RegionDiscovery {
                regions_path: metadata::id_path(fields.list(2)?)?,
                region_name_path: metadata::id_path(fields.list(3)?)?,
                opt_in_status_path: match fields.get(4)? {
                    None | Some(ValueRef::Null) => None,
                    Some(value) => Some(metadata::id_path(list_value(&value)?)?),
                },
            })
        }
        4 => {
            fields.only_fields(&[1])?;
            Ok(PlanPurpose::EndpointDiscovery)
        }
        5.. => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn protocol(value: i64) -> Result<RuntimeProtocol, RuntimeCatalogError> {
    metadata::choose(
        value,
        &[
            (0, RuntimeProtocol::AwsJson10),
            (1, RuntimeProtocol::AwsJson11),
            (2, RuntimeProtocol::RpcV2Cbor),
            (3, RuntimeProtocol::AwsQuery),
            (4, RuntimeProtocol::Ec2Query),
            (5, RuntimeProtocol::RestJson1),
            (6, RuntimeProtocol::RestXml),
        ],
    )
}

fn evidence_status(value: i64) -> Result<EvidenceStatus, RuntimeCatalogError> {
    metadata::choose(
        value,
        &[
            (0, EvidenceStatus::NotRecorded),
            (1, EvidenceStatus::Recorded),
        ],
    )
}
