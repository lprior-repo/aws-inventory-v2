//! Shared fixture builder for the offline inventory-question packs.
//!
//! Callers provide catalog-derived `KindSchema`s, subject field paths, and typed
//! captured records. This module never infers resource state or computes expected
//! SQL rows: pack tests own both. The baseline has complete coverage for every
//! account/Region scope represented by the supplied two-account fixture. Tests can
//! produce an adverse capture with `without_coverage`, restore the exact baseline
//! with `recovered`, and generate deterministic reorder/repeat inputs with
//! `permuted(seed, repeats)` (suitable for bounded property-test seed strategies).
//!
//! Include from a pack integration test with
//! `#[path = "../test_support/inventory_questions.rs"] mod inventory_questions;`.

use inventory_assessment::query::library::projection::{
    CapturedCoverage, CapturedInventory, CapturedProjection, CapturedResource, CapturedScope,
    CoverageFailure, Projection, ProjectionError, Subject, SubjectFieldPath,
};
use inventory_core::inventory::{AccountId, Kind, KindSchema, Region};
use inventory_read::native::NativeReadContract;
use std::{collections::BTreeSet, error::Error, sync::Arc};

pub(crate) type FixtureResult<T = ()> = Result<T, Box<dyn Error>>;

/// A captured input row exactly as authored by a pack test.
///
/// This alias intentionally prevents the harness from fabricating native records,
/// schema field IDs, or state values.
pub(crate) type ResourceInput = CapturedResource;

#[derive(Clone, Debug)]
pub(crate) struct CapturedQuestionFixture {
    subject: Subject,
    baseline: CapturedInventory,
    capture: CapturedInventory,
}

impl CapturedQuestionFixture {
    /// Build complete coverage around caller-supplied rows from exactly two accounts.
    ///
    /// Each distinct `(account, Region)` in the rows becomes one scope, including
    /// scopes whose coverage must later be withdrawn. The schema and field mapping
    /// are passed through unchanged and validated by `CapturedInventory::new`.
    pub(crate) fn two_account(
        subject: Subject,
        schemas: Vec<Arc<KindSchema>>,
        subject_fields: Vec<SubjectFieldPath>,
        mut rows: Vec<ResourceInput>,
        seed: u64,
    ) -> FixtureResult<Self> {
        let accounts = distinct_accounts(&rows, subject)?;
        if accounts.len() != 2 {
            return Err(
                "inventory question fixtures require resources from exactly two accounts".into(),
            );
        }
        shuffle(&mut rows, seed)?;
        let scopes = scopes_for(subject, &rows)?;
        let capture =
            CapturedInventory::new(fixture_contract(), schemas, subject_fields, scopes, rows)?;
        Ok(Self {
            subject,
            baseline: capture.clone(),
            capture,
        })
    }

    /// The immutable captured input used by projection and the public query runner.
    pub(crate) fn capture(&self) -> &CapturedInventory {
        &self.capture
    }

    /// Project the fixture through the production projection boundary.
    pub(crate) fn project(&self, subject: Subject) -> Result<Projection, ProjectionError> {
        CapturedProjection::project(&self.capture, subject)
    }

    /// Mark every represented Region scope for `account_id` as missing coverage.
    ///
    /// This deliberately retains the account/Region roster and records unknown
    /// coverage; consumers must not interpret absent rows as a verified zero.
    pub(crate) fn without_coverage(&self, account_id: &str) -> FixtureResult<Self> {
        let mut matched_scope = false;
        let scopes = self
            .capture
            .scopes()
            .iter()
            .map(|scope| {
                let coverage = if scope.account().as_str() == account_id {
                    matched_scope = true;
                    CapturedCoverage::Unknown(CoverageFailure::MissingScope)
                } else {
                    scope.coverage().clone()
                };
                CapturedScope::new(
                    scope.account().clone(),
                    scope.region().clone(),
                    scope.kind().clone(),
                    coverage,
                )
            })
            .collect();
        if !matched_scope {
            return Err("requested adverse account is not present in fixture coverage".into());
        }
        self.with_parts(scopes, self.capture.resources().to_vec())
    }

    /// Mark one exact account/Region scope unknown while preserving its rows.
    pub(crate) fn without_coverage_at(
        &self,
        account_id: &str,
        region: &str,
    ) -> FixtureResult<Self> {
        let mut matched_scope = false;
        let scopes = self
            .capture
            .scopes()
            .iter()
            .map(|scope| {
                let coverage = if scope.account().as_str() == account_id
                    && scope.region().as_str() == region
                {
                    matched_scope = true;
                    CapturedCoverage::Unknown(CoverageFailure::MissingScope)
                } else {
                    scope.coverage()
                };
                CapturedScope::new(
                    scope.account().clone(),
                    scope.region().clone(),
                    scope.kind().clone(),
                    coverage,
                )
            })
            .collect();
        if !matched_scope {
            return Err(
                "requested adverse account/Region is not present in fixture coverage".into(),
            );
        }
        self.with_parts(scopes, self.capture.resources().to_vec())
    }

    /// Restore the original complete capture after an adverse case.
    pub(crate) fn recovered(&self) -> Self {
        Self {
            subject: self.subject,
            baseline: self.baseline.clone(),
            capture: self.baseline.clone(),
        }
    }

    /// Create deterministic row-order variants and optionally repeat one identity.
    ///
    /// Repetition clones an existing typed capture row exactly, so it tests
    /// idempotency rather than conflicting duplicate contents. Both `seed` and
    /// `repeats` are explicit inputs and therefore shrink cleanly in property tests.
    pub(crate) fn permuted(&self, seed: u64, repeats: bool) -> FixtureResult<Self> {
        let mut rows = self.capture.resources().to_vec();
        shuffle(&mut rows, seed)?;
        if repeats {
            let Some(first) = rows.first().cloned() else {
                return Err("cannot repeat an identity in an empty fixture".into());
            };
            rows.push(first);
        }
        self.with_parts(self.capture.scopes().to_vec(), rows)
    }

    fn with_parts(
        &self,
        scopes: Vec<CapturedScope>,
        resources: Vec<CapturedResource>,
    ) -> FixtureResult<Self> {
        let capture = CapturedInventory::new(
            self.capture.contract().clone(),
            self.capture.schemas().to_vec(),
            self.capture.subject_fields().to_vec(),
            scopes,
            resources,
        )?;
        Ok(Self {
            subject: self.subject,
            baseline: self.baseline.clone(),
            capture,
        })
    }
}

fn fixture_contract() -> NativeReadContract {
    NativeReadContract {
        endpoint_host: "fixture".to_owned(),
        endpoint_port: 5432,
        catalog_digest: [1; 32],
        database_name: "inventory".to_owned(),
        database_oid: 1,
        collation: "C".to_owned(),
        collation_version: None,
        collation_provider: "libc".to_owned(),
        locale: Some("C".to_owned()),
        actual_collation_version: None,
    }
}

fn distinct_accounts(
    rows: &[CapturedResource],
    subject: Subject,
) -> FixtureResult<BTreeSet<AccountId>> {
    let kind = Kind::parse(subject.catalog_kind())?;
    let mut accounts = BTreeSet::new();
    for row in rows {
        if row.key().kind != kind {
            return Err("captured fixture row kind does not match its subject".into());
        }
        accounts.insert(row.key().account.clone());
    }
    Ok(accounts)
}

fn scopes_for(subject: Subject, rows: &[CapturedResource]) -> FixtureResult<Vec<CapturedScope>> {
    let kind = Kind::parse(subject.catalog_kind())?;
    let mut identities = BTreeSet::new();
    for row in rows {
        identities.insert((row.key().account.clone(), row.key().region.clone()));
    }
    Ok(identities
        .into_iter()
        .map(|(account, region)| {
            CapturedScope::new(account, region, kind.clone(), CapturedCoverage::Complete)
        })
        .collect())
}

fn shuffle(rows: &mut [CapturedResource], seed: u64) -> FixtureResult {
    let mut state = seed;
    for index in (1..rows.len()).rev() {
        let range = index
            .checked_add(1)
            .ok_or_else(|| std::io::Error::other("fixture permutation bound overflow"))?;
        let range = u64::try_from(range)?;
        let swap = usize::try_from(next_seed(&mut state) % range)?;
        rows.swap(index, swap);
    }
    Ok(())
}

fn next_seed(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}
