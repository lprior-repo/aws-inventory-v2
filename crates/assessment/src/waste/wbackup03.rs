//! wbackup03 — Backup waste checks: `backup.stale_ami_backing_chain` and
//! `backup.duplicate_policy_schedules`.
//!
//! Pure, deterministic, table-driven; no I/O. Each check isolates one subject:
//! an AMI backing chain only ever matches the stale-AMI check and a Backup
//! Plan only ever matches the duplicate-schedules check, so exactly one check
//! ID, one evidence summary and one explicit economic effect are emitted per
//! subject. Missing or partial evidence yields [`Disposition::NotAssessed`],
//! never a zero, a negative, or a savings claim.
//!
//! This slice has no applicable published price quantity for either signal:
//! stale AMI age and chain membership do not establish incremental billed EBS
//! snapshot bytes; schedule counts are configuration hygiene, not billable
//! AWS Backup usage. Findings therefore report an explicit unpriced reason;
//! caller-supplied byte/rate scalars cannot produce a billing claim.
//! Catalog pricing must remain unavailable until an exact offer,
//! unit, currency, scope, and effective-date evidence is linked. A legal hold,
//! Vault Lock, or retained policy is an exclusion with no cleanup guidance.

mod cargo;
pub use cargo::*;

#[cfg(test)]
mod tests;
