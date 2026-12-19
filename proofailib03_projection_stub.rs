use super::inventory_core::inventory::{AccountId, Kind, Region};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageFailure {
    MissingScope,
    Partial,
    Failed,
    Truncated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeStatus {
    Complete,
    Unknown(CoverageFailure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeCoverage {
    account: AccountId,
    region: Region,
    kind: Kind,
    status: ScopeStatus,
}

impl ScopeCoverage {
    pub fn new(account: &str, region: &str, kind: &str, status: ScopeStatus) -> Self {
        Self {
            account: AccountId(account.to_string()),
            region: Region(region.to_string()),
            kind: Kind::new(kind),
            status,
        }
    }

    pub fn account(&self) -> &AccountId {
        &self.account
    }

    pub fn region(&self) -> &Region {
        &self.region
    }

    pub fn kind(&self) -> &Kind {
        &self.kind
    }

    pub const fn status(&self) -> ScopeStatus {
        self.status
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverageReport {
    scopes: Vec<ScopeCoverage>,
}

impl CoverageReport {
    pub fn from_scopes(scopes: Vec<ScopeCoverage>) -> Self {
        Self { scopes }
    }

    pub fn scopes(&self) -> &[ScopeCoverage] {
        &self.scopes
    }

    pub fn is_complete_for(
        &self,
        subject: Subject,
        account: Option<&str>,
        region: Option<&str>,
    ) -> bool {
        super::decision::coverage_complete_by_scopes(self, subject, account, region)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Snapshots,
}

impl Subject {
    pub const fn catalog_kind(self) -> &'static str {
        "aws::ec2::snapshot"
    }
}

pub struct CapturedKindFixture;

impl CapturedKindFixture {
    pub fn new(name: &str) -> Kind {
        Kind::new(name)
    }
}