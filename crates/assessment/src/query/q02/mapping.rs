use super::{FieldType, MappingField, ProjectionError, ServiceKind, SourceField};
use inventory_core::catalog::{Service, Shape, Target, runtime::RuntimeCatalog};
use inventory_core::record::FieldId;

pub(super) fn mapping(kind: ServiceKind) -> &'static [MappingField] {
    match kind {
        ServiceKind::Ec2Instance => &EC2_INSTANCE_FIELDS,
        ServiceKind::Ec2Volume => &EC2_VOLUME_FIELDS,
        ServiceKind::RdsInstance => &RDS_INSTANCE_FIELDS,
        ServiceKind::LambdaFunction => &LAMBDA_FIELDS,
        ServiceKind::S3Bucket => &S3_FIELDS,
        ServiceKind::Vpc => &VPC_FIELDS,
        ServiceKind::LoadBalancer => &LOAD_BALANCER_FIELDS,
    }
}

pub(super) fn validate_kind_contract(
    catalog: &RuntimeCatalog<'_>,
    kind: ServiceKind,
) -> Result<(), ProjectionError> {
    let service = catalog
        .service_views()
        .iter()
        .find_map(|(name, service)| (*name == kind.model_service()).then_some(*service))
        .ok_or(ProjectionError::MappingUnavailable)?;
    let root = service
        .shapes()?
        .find_map(|candidate| match candidate {
            Ok(shape) if shape.name().ok() == Some(kind.source_shape()) => {
                Some(Ok::<_, ProjectionError>(shape))
            }
            Ok(_) => None,
            Err(error) => Some(Err(error.into())),
        })
        .transpose()?
        .ok_or(ProjectionError::MappingUnavailable)?;
    if root.kind()? != "structure" {
        return Err(ProjectionError::MappingUnavailable);
    }
    for mapped in kind.mapping() {
        if !super::valid_source_path(mapped.source_path) {
            return Err(ProjectionError::MappingUnavailable);
        }
        let target = resolve_service_path(&service, &root, mapped.source_path)?;
        let target_kind = match target {
            Target::Prelude(shape) => shape,
            Target::Shape(index) => service
                .shape(index)?
                .ok_or(ProjectionError::MappingUnavailable)?
                .kind()?,
            _ => return Err(ProjectionError::MappingUnavailable),
        };
        if !kind.mapping_scalar_matches(mapped.field_type, target_kind) {
            return Err(ProjectionError::MappingUnavailable);
        }
    }
    Ok(())
}

fn resolve_service_path(
    service: &Service<'_>,
    root: &Shape<'_>,
    path: &[SourceField],
) -> Result<Target, ProjectionError> {
    let mut shape = *root;
    let mut target = Target::Prelude("void");
    for (index, field) in path.iter().enumerate() {
        if shape.kind()? != "structure" {
            return Err(ProjectionError::MappingUnavailable);
        }
        let id = FieldId::new(field.id).map_err(|error| super::map_record_error(&error))?;
        let member = shape
            .members()?
            .try_fold(None, |found, candidate| {
                let resolved_candidate = candidate?;
                if resolved_candidate.id != id {
                    return Ok(found);
                }
                if found.is_some() || resolved_candidate.name()? != field.name {
                    return Err(ProjectionError::MappingUnavailable);
                }
                Ok(Some(resolved_candidate))
            })?
            .ok_or(ProjectionError::MappingUnavailable)?;
        target = member.target;
        let Some(next_index) = index.checked_add(1) else {
            return Err(ProjectionError::MappingUnavailable);
        };
        if next_index < path.len() {
            let Target::Shape(shape_index) = target else {
                return Err(ProjectionError::MappingUnavailable);
            };
            shape = service
                .shape(shape_index)?
                .ok_or(ProjectionError::MappingUnavailable)?;
        }
    }
    Ok(target)
}

const fn source_field(name: &'static str, id: u32) -> SourceField {
    SourceField { name, id }
}

const fn mapping_field(
    view_name: &'static str,
    source_path: &'static [SourceField],
    field_type: FieldType,
) -> MappingField {
    MappingField {
        view_name,
        source_path,
        field_type,
    }
}

static EC2_INSTANCE_STATE: &[SourceField] =
    &[source_field("State", 26130), source_field("Name", 17136)];
pub(super) static EC2_INSTANCE_FIELDS: [MappingField; 3] = [
    mapping_field("id", &[source_field("InstanceId", 13214)], FieldType::Text),
    mapping_field(
        "type",
        &[source_field("InstanceType", 13296)],
        FieldType::Text,
    ),
    mapping_field("state", EC2_INSTANCE_STATE, FieldType::Text),
];
pub(super) static EC2_VOLUME_FIELDS: [MappingField; 4] = [
    mapping_field("id", &[source_field("VolumeId", 30011)], FieldType::Text),
    mapping_field(
        "size_gib",
        &[source_field("Size", 25098)],
        FieldType::Integer,
    ),
    mapping_field(
        "volume_type",
        &[source_field("VolumeType", 30036)],
        FieldType::Text,
    ),
    mapping_field(
        "availability_zone",
        &[source_field("AvailabilityZone", 2406)],
        FieldType::Text,
    ),
];
pub(super) static RDS_INSTANCE_FIELDS: [MappingField; 4] = [
    mapping_field(
        "id",
        &[source_field("DBInstanceIdentifier", 6439)],
        FieldType::Text,
    ),
    mapping_field(
        "class",
        &[source_field("DBInstanceClass", 6437)],
        FieldType::Text,
    ),
    mapping_field(
        "status",
        &[source_field("DBInstanceStatus", 6442)],
        FieldType::Text,
    ),
    mapping_field("engine", &[source_field("Engine", 9225)], FieldType::Text),
];
pub(super) static LAMBDA_FIELDS: [MappingField; 4] = [
    mapping_field(
        "name",
        &[source_field("FunctionName", 11194)],
        FieldType::Text,
    ),
    mapping_field(
        "arn",
        &[source_field("FunctionArn", 11174)],
        FieldType::Text,
    ),
    mapping_field(
        "runtime",
        &[source_field("Runtime", 23245)],
        FieldType::Text,
    ),
    mapping_field(
        "handler",
        &[source_field("Handler", 11731)],
        FieldType::Text,
    ),
];
pub(super) static S3_FIELDS: [MappingField; 3] = [
    mapping_field("name", &[source_field("Name", 17136)], FieldType::Text),
    mapping_field(
        "region",
        &[source_field("BucketRegion", 3222)],
        FieldType::Text,
    ),
    mapping_field(
        "creation_date",
        &[source_field("CreationDate", 5994)],
        FieldType::Timestamp,
    ),
];
pub(super) static VPC_FIELDS: [MappingField; 4] = [
    mapping_field("id", &[source_field("VpcId", 30111)], FieldType::Text),
    mapping_field("state", &[source_field("State", 26130)], FieldType::Text),
    mapping_field(
        "cidr_block",
        &[source_field("CidrBlock", 4155)],
        FieldType::Text,
    ),
    mapping_field(
        "is_default",
        &[source_field("IsDefault", 13748)],
        FieldType::Boolean,
    ),
];
pub(super) static LOAD_BALANCER_FIELDS: [MappingField; 6] = [
    mapping_field(
        "arn",
        &[source_field("LoadBalancerArn", 15178)],
        FieldType::Text,
    ),
    mapping_field(
        "name",
        &[source_field("LoadBalancerName", 15183)],
        FieldType::Text,
    ),
    mapping_field(
        "dns_name",
        &[source_field("DNSName", 6514)],
        FieldType::Text,
    ),
    mapping_field("scheme", &[source_field("Scheme", 23875)], FieldType::Text),
    mapping_field("type", &[source_field("Type", 28770)], FieldType::Text),
    mapping_field("vpc_id", &[source_field("VpcId", 30111)], FieldType::Text),
];
