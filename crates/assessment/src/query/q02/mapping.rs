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
        if mapped.source_path.is_empty() || mapped.source_path.len() > 4 {
            return Err(ProjectionError::MappingUnavailable);
        }
        let target = resolve_service_path(service, root, mapped.source_path)?;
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
    service: Service<'_>,
    root: Shape<'_>,
    path: &[SourceField],
) -> Result<Target, ProjectionError> {
    let mut shape = root;
    let mut target = Target::Prelude("void");
    for (index, field) in path.iter().enumerate() {
        if shape.kind()? != "structure" {
            return Err(ProjectionError::MappingUnavailable);
        }
        let id = FieldId::new(field.id).map_err(super::map_record_error)?;
        let member = shape
            .members()?
            .try_fold(None, |found, candidate| {
                let candidate = candidate?;
                if candidate.id != id {
                    return Ok(found);
                }
                if found.is_some() || candidate.name()? != field.name {
                    return Err(ProjectionError::MappingUnavailable);
                }
                Ok(Some(candidate))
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

static EC2_INSTANCE_STATE: &[SourceField] =
    &[source_field("State", 26130), source_field("Name", 17136)];
pub(super) static EC2_INSTANCE_FIELDS: [MappingField; 3] = [
    MappingField {
        view_name: "id",
        source_path: &[source_field("InstanceId", 13214)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "type",
        source_path: &[source_field("InstanceType", 13296)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "state",
        source_path: EC2_INSTANCE_STATE,
        field_type: FieldType::Text,
    },
];
pub(super) static EC2_VOLUME_FIELDS: [MappingField; 4] = [
    MappingField {
        view_name: "id",
        source_path: &[source_field("VolumeId", 30011)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "size_gib",
        source_path: &[source_field("Size", 25098)],
        field_type: FieldType::Integer,
    },
    MappingField {
        view_name: "volume_type",
        source_path: &[source_field("VolumeType", 30036)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "availability_zone",
        source_path: &[source_field("AvailabilityZone", 2406)],
        field_type: FieldType::Text,
    },
];
pub(super) static RDS_INSTANCE_FIELDS: [MappingField; 4] = [
    MappingField {
        view_name: "id",
        source_path: &[source_field("DBInstanceIdentifier", 6439)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "class",
        source_path: &[source_field("DBInstanceClass", 6437)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "status",
        source_path: &[source_field("DBInstanceStatus", 6442)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "engine",
        source_path: &[source_field("Engine", 9225)],
        field_type: FieldType::Text,
    },
];
pub(super) static LAMBDA_FIELDS: [MappingField; 4] = [
    MappingField {
        view_name: "name",
        source_path: &[source_field("FunctionName", 11194)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "arn",
        source_path: &[source_field("FunctionArn", 11174)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "runtime",
        source_path: &[source_field("Runtime", 23245)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "handler",
        source_path: &[source_field("Handler", 11731)],
        field_type: FieldType::Text,
    },
];
pub(super) static S3_FIELDS: [MappingField; 3] = [
    MappingField {
        view_name: "name",
        source_path: &[source_field("Name", 17136)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "region",
        source_path: &[source_field("BucketRegion", 3222)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "creation_date",
        source_path: &[source_field("CreationDate", 5994)],
        field_type: FieldType::Timestamp,
    },
];
pub(super) static VPC_FIELDS: [MappingField; 4] = [
    MappingField {
        view_name: "id",
        source_path: &[source_field("VpcId", 30111)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "state",
        source_path: &[source_field("State", 26130)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "cidr_block",
        source_path: &[source_field("CidrBlock", 4155)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "is_default",
        source_path: &[source_field("IsDefault", 13748)],
        field_type: FieldType::Boolean,
    },
];
pub(super) static LOAD_BALANCER_FIELDS: [MappingField; 6] = [
    MappingField {
        view_name: "arn",
        source_path: &[source_field("LoadBalancerArn", 15178)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "name",
        source_path: &[source_field("LoadBalancerName", 15183)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "dns_name",
        source_path: &[source_field("DNSName", 6514)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "scheme",
        source_path: &[source_field("Scheme", 23875)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "type",
        source_path: &[source_field("Type", 28770)],
        field_type: FieldType::Text,
    },
    MappingField {
        view_name: "vpc_id",
        source_path: &[source_field("VpcId", 30111)],
        field_type: FieldType::Text,
    },
];
