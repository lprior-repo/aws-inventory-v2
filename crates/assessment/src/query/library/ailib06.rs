//! Offline inventory questions for native EC2 Elastic IP addresses.
//!
//! Address identity is the captured public IP text. The query state's
//! `associated`/`unassociated` values are derived only from catalog-backed
//! AssociationId, InstanceId, and NetworkInterfaceId evidence; when details are
//! unavailable and no association evidence is present, state remains SQL NULL.

use super::{InventoryPack, LibraryBuildError, Question};
use super::projection::Subject;
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as AddressPack, Question as AddressQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Addresses;

/// Build the five validated, kind-bound EC2 Elastic IP questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// Construct the address question set with its stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}

/// The five named questions registered for native EC2 Elastic IP addresses.
pub const QUESTIONS: [Question; 5] = Question::ALL;
