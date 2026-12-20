//! Offline inventory questions for native AWS Backup vaults.
//!
//! The state question groups the captured native `vaultType` classification
//! (vault kind, not lifecycle state); it does not infer state from backup jobs
//! or vault configuration. Questions
//! are admitted only for completely covered account/Region vault scopes.

use super::projection::Subject;
use super::{InventoryPack, LibraryBuildError, Question};
use crate::query::q03::SnapshotSchema;

pub use super::{InventoryPack as BackupPack, Question as BackupQuestion};

/// Native kind used by every registration in this pack.
pub const SUBJECT: Subject = Subject::Backups;

/// Native AWS Backup vault-type classification field grouped by the state
/// question. This is the modeled `vaultType` (vault kind), not the
/// `VaultState` lifecycle enumeration, and not backup-job status.
pub const STATE_FIELD_NAME: &str = "VaultType";

/// Build the five validated, kind-bound AWS Backup vault questions.
pub fn new(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    InventoryPack::new(SUBJECT, schema)
}

/// The five named questions registered for native AWS Backup vaults.
pub const QUESTIONS: [Question; 5] = Question::ALL;

/// Construct the backup-vault question set with its stable catalog query names.
pub fn register(schema: &SnapshotSchema) -> Result<InventoryPack<'_>, LibraryBuildError> {
    new(schema)
}
