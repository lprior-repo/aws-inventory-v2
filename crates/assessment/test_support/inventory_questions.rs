#![allow(
    dead_code,
    reason = "Integration targets import different subsets of this fixture"
)]

use inventory_assessment::query::library::projection::{
    CapturedCoverage, CapturedInventory, CapturedProjection, CapturedResource, CapturedScope,
    CoverageFailure, Projection, ProjectionError, Subject, SubjectFieldPath,
};
use inventory_core::inventory::{AccountId, Kind, KindSchema};
use inventory_read::native::NativeReadContract;
use std::{collections::BTreeSet, error::Error, sync::Arc};

pub(crate) type FixtureResult<T = ()> = Result<T, Box<dyn Error>>;

pub(crate) type ResourceInput = CapturedResource;

#[derive(Clone, Debug)]
pub(crate) struct CapturedQuestionFixture {
    subject: Subject,
    baseline: CapturedInventory,
    capture: CapturedInventory,
}

impl CapturedQuestionFixture {
    pub(crate) fn two_account(
        subject: Subject,
        schemas: Vec<Arc<KindSchema>>,
        subject_fields: Vec<SubjectFieldPath>,
        rows: Vec<ResourceInput>,
        seed: u64,
    ) -> FixtureResult<Self> {
        distinct_accounts(&rows, subject)?;
        Self::build(subject, schemas, subject_fields, rows, seed)
    }

    pub(crate) fn two_account_with_mixed_kinds(
        subject: Subject,
        schemas: Vec<Arc<KindSchema>>,
        subject_fields: Vec<SubjectFieldPath>,
        rows: Vec<ResourceInput>,
        seed: u64,
    ) -> FixtureResult<Self> {
        Self::build(subject, schemas, subject_fields, rows, seed)
    }

    fn build(
        subject: Subject,
        schemas: Vec<Arc<KindSchema>>,
        subject_fields: Vec<SubjectFieldPath>,
        mut rows: Vec<ResourceInput>,
        seed: u64,
    ) -> FixtureResult<Self> {
        let accounts = subject_accounts(&rows, subject)?;
        if accounts.len() != 2 {
            return Err(
                "inventory question fixtures require resources from exactly two accounts".into(),
            );
        }
        shuffle(&mut rows, seed)?;
        let scopes = scopes_for(&rows)?;
        let capture =
            CapturedInventory::new(fixture_contract(), schemas, subject_fields, scopes, rows)?;
        Ok(Self {
            subject,
            baseline: capture.clone(),
            capture,
        })
    }

    pub(crate) fn capture(&self) -> &CapturedInventory {
        &self.capture
    }

    pub(crate) fn project(&self, subject: Subject) -> Result<Projection, ProjectionError> {
        CapturedProjection::project(&self.capture, subject)
    }

    pub(crate) fn without_coverage(&self, account_id: &str) -> FixtureResult<Self> {
        let kind = Kind::parse(self.subject.catalog_kind())?;
        let mut matched_scope = false;
        let scopes = self
            .capture
            .scopes()
            .iter()
            .map(|scope| {
                let coverage = if scope.account().as_str() == account_id && scope.kind() == &kind {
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

    pub(crate) fn without_coverage_at(
        &self,
        account_id: &str,
        region: &str,
    ) -> FixtureResult<Self> {
        let kind = Kind::parse(self.subject.catalog_kind())?;
        let mut matched_scope = false;
        let scopes = self
            .capture
            .scopes()
            .iter()
            .map(|scope| {
                let coverage = if scope.account().as_str() == account_id
                    && scope.region().as_str() == region
                    && scope.kind() == &kind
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

    pub(crate) fn without_coverage_for_kind_at(
        &self,
        account_id: &str,
        region: &str,
        kind: &str,
    ) -> FixtureResult<Self> {
        let parsed_kind = Kind::parse(kind)?;
        let mut matched_scope = false;
        let scopes = self
            .capture
            .scopes()
            .iter()
            .map(|scope| {
                let coverage = if scope.account().as_str() == account_id
                    && scope.region().as_str() == region
                    && scope.kind() == &parsed_kind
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
            return Err("requested account/Region/kind is not present in fixture coverage".into());
        }
        self.with_parts(scopes, self.capture.resources().to_vec())
    }

    pub(crate) fn recovered(&self) -> Self {
        Self {
            subject: self.subject,
            baseline: self.baseline.clone(),
            capture: self.baseline.clone(),
        }
    }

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
    if rows.iter().any(|row| row.key().kind != kind) {
        return Err("captured fixture row kind does not match its subject".into());
    }
    subject_accounts(rows, subject)
}
fn subject_accounts(
    rows: &[CapturedResource],
    subject: Subject,
) -> FixtureResult<BTreeSet<AccountId>> {
    let kind = Kind::parse(subject.catalog_kind())?;
    Ok(rows
        .iter()
        .filter(|row| row.key().kind == kind)
        .map(|row| row.key().account.clone())
        .collect())
}

fn scopes_for(rows: &[CapturedResource]) -> FixtureResult<Vec<CapturedScope>> {
    let mut identities = BTreeSet::new();
    for row in rows {
        identities.insert((
            row.key().account.clone(),
            row.key().region.clone(),
            row.key().kind.clone(),
        ));
    }
    Ok(identities
        .into_iter()
        .map(|(account, region, scope_kind)| {
            CapturedScope::new(account, region, scope_kind, CapturedCoverage::Complete)
        })
        .collect())
}

fn shuffle(rows: &mut [CapturedResource], seed: u64) -> FixtureResult {
    let mut state = seed;
    for index in (1..rows.len()).rev() {
        let range = index
            .checked_add(1)
            .ok_or_else(|| std::io::Error::other("fixture permutation bound overflow"))?;
        let converted_range = u64::try_from(range)?;
        let swap = usize::try_from(next_seed(&mut state) % converted_range)?;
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
