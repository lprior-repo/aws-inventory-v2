use super::projection::{ProjectionError, Subject, SubjectFieldPath};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{Column, Kind, KindSchema, ScalarType, SqlName},
    record::FieldId,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateField {
    Text(&'static [&'static str]),
    QueueFifo(&'static [&'static str]),
    TopicFifo(&'static [&'static str]),
    EipAssociation([&'static [&'static str]; 3]),
}

#[must_use]
pub const fn state_field(subject: Subject) -> StateField {
    match subject {
        Subject::Instances => StateField::Text(&["State", "Name"]),
        Subject::Volumes
        | Subject::Snapshots
        | Subject::Vpcs
        | Subject::Subnets
        | Subject::NatGateways
        | Subject::Functions
        | Subject::Endpoints => StateField::Text(&["State"]),
        Subject::Addresses => StateField::EipAssociation([
            &["AssociationId"],
            &["InstanceId"],
            &["NetworkInterfaceId"],
        ]),
        Subject::LoadBalancers => StateField::Text(&["State", "Code"]),
        Subject::Databases => StateField::Text(&["DBInstanceStatus"]),
        Subject::Clusters | Subject::Containers => StateField::Text(&["status"]),
        Subject::Certificates => StateField::Text(&["Status"]),
        Subject::Buckets => StateField::Text(&["BucketRegion"]),
        Subject::Queues => StateField::QueueFifo(&["Attributes"]),
        Subject::Topics => StateField::TopicFifo(&["Attributes"]),
        Subject::LogGroups => StateField::Text(&["logGroupClass"]),
        Subject::Backups => StateField::Text(&["VaultType"]),
        Subject::Stacks => StateField::Text(&["StackStatus"]),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubjectRegistration {
    pub schema: Arc<KindSchema>,
    pub field: SubjectFieldPath,
}

fn path(catalog: &RuntimeCatalog<'_>, names: &[&str]) -> Result<Vec<FieldId>, ProjectionError> {
    names
        .iter()
        .map(|name| {
            catalog
                .catalog()
                .field_id(name)
                .ok()
                .flatten()
                .ok_or(ProjectionError::UnsupportedSchema)
        })
        .collect()
}

fn column(path: &[FieldId], scalar: ScalarType) -> Result<Column, ProjectionError> {
    Column::new(path.to_vec(), scalar).map_err(|_| ProjectionError::InvalidSubjectField)
}

pub fn subject_registration(
    catalog: &RuntimeCatalog<'_>,
    subject: Subject,
) -> Result<SubjectRegistration, ProjectionError> {
    let (field, columns) = match state_field(subject) {
        StateField::Text(names) => {
            let path = path(catalog, names)?;
            let columns = vec![column(&path, ScalarType::Text)?];
            (SubjectFieldPath::new(subject, path), columns)
        }
        StateField::QueueFifo(names) => {
            let path = path(catalog, names)?;
            let columns = vec![column(&path, ScalarType::Blob)?];
            (SubjectFieldPath::queue_fifo_attribute(path), columns)
        }
        StateField::TopicFifo(names) => {
            let path = path(catalog, names)?;
            let columns = vec![column(&path, ScalarType::Blob)?];
            (SubjectFieldPath::topic_fifo_attribute(path), columns)
        }
        StateField::EipAssociation([association, instance, interface]) => {
            let paths = [
                path(catalog, association)?,
                path(catalog, instance)?,
                path(catalog, interface)?,
            ];
            let columns = paths
                .iter()
                .map(|path| column(path, ScalarType::Text))
                .collect::<Result<Vec<_>, _>>()?;
            let [next_association, next_instance, next_interface] = paths;
            (
                SubjectFieldPath::eip_association(next_association, next_instance, next_interface),
                columns,
            )
        }
    };
    let kind =
        Kind::parse(subject.catalog_kind()).map_err(|_| ProjectionError::UnsupportedSchema)?;
    let table = SqlName::parse(&format!("ailib{:02}", subject.pack_number()))
        .map_err(|_| ProjectionError::UnsupportedSchema)?;
    let schema =
        KindSchema::new(kind, table, columns).map_err(|_| ProjectionError::InvalidSubjectField)?;
    Ok(SubjectRegistration {
        schema: Arc::new(schema),
        field,
    })
}

pub fn subject_fields(
    catalog: &RuntimeCatalog<'_>,
) -> Result<Vec<SubjectRegistration>, ProjectionError> {
    Subject::ALL
        .iter()
        .map(|subject| subject_registration(catalog, *subject))
        .collect()
}

#[cfg(test)]
mod tests;
