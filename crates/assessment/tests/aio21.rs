#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

#[path = "aio21/census.rs"]
mod census;
#[path = "aio21/support.rs"]
mod support;
#[path = "aio21/validation.rs"]
mod validation;

use inventory_assessment::evidence::edge::{NativeAuthorityEvidence, ScopeEvidence, ScopeState};
use inventory_assessment::ops::capacity_inventory::{
    CapacityCoverageState, CapacityDirection, CapacityMeasure, CapacityReportState,
    CapacityTotalState, CapacityUnit, CapacityUnknownReason, RelationshipCoverageState,
    derive_capacity_inventory, derive_capacity_inventory_for_inventory,
    derive_capacity_inventory_with_census,
};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s02::{
    ScopeCoverage, SweepCompletion, SweepIdentity, SweepIdentityInput, SweepMode, SweepSnapshot,
};
use inventory_assessment::snapshot::s05::{
    EndpointEvidence, EndpointEvidenceSet, ReferenceOutcome, ReferenceSection,
};
use inventory_assessment::snapshot::s18::CompleteInventory;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{
    AccountId, EdgeSource, EpochMillis, OperationId, Region, ResourceId, ScopeOutcome, ServiceId,
};
use inventory_core::record::ValueRef;
use inventory_fleet_core::Partition;
use std::error::Error;
