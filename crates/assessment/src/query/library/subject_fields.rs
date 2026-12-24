//! The production registry of each subject's state field: which catalog
//! field path the `by_state` question reads and how. The paths are the ones
//! the `tests/ailib01..20.rs` packs pin; they are resolved by field name in
//! the runtime catalog, so a catalog without a named field refuses the
//! subject (`UnsupportedSchema`) instead of reading the wrong field.
//!
//! The catalog's own kind schemas list only identity columns, so each
//! registration carries the typed one-kind schema `CapturedInventory` checks
//! the state path against, built from the same resolved paths.

use super::projection::{ProjectionError, Subject, SubjectFieldPath};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{Column, Kind, KindSchema, ScalarType, SqlName},
    record::FieldId,
};
use std::sync::Arc;

/// How a subject's state is read, by catalog field names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateField {
    /// A text field at this path.
    Text(&'static [&'static str]),
    /// SQS: the `FifoQueue` entry of the attribute map at this path.
    QueueFifo(&'static [&'static str]),
    /// SNS: the `FifoTopic` entry of the attribute map at this path.
    TopicFifo(&'static [&'static str]),
    /// EIP: association id, instance id and network interface id.
    EipAssociation([&'static [&'static str]; 3]),
}

/// The state field of each subject, as the `ailib` packs' tests pin it.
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
        // `Attributes` is a string map: the sweep stores `FifoQueue` under a
        // name key, so it is read by name, as SNS's `FifoTopic` is. (The
        // pack's tests stand in a catalog field, `Attributes.Name`, which no
        // stored record has.)
        Subject::Queues => StateField::QueueFifo(&["Attributes"]),
        Subject::Topics => StateField::TopicFifo(&["Attributes"]),
        Subject::LogGroups => StateField::Text(&["logGroupClass"]),
        Subject::Backups => StateField::Text(&["VaultType"]),
        Subject::Stacks => StateField::Text(&["StackStatus"]),
    }
}

/// One subject's validated state field and the one-kind schema that types it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubjectRegistration {
    pub schema: Arc<KindSchema>,
    pub field: SubjectFieldPath,
}

/// Resolves catalog field names to ids; a name the catalog lacks refuses.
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

/// The registration of one subject against `catalog`.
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
            let [association, instance, interface] = paths;
            (
                SubjectFieldPath::eip_association(association, instance, interface),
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

/// Every subject's registration, in `Subject::ALL` order.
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
