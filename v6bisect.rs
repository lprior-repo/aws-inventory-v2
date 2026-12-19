#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[path = "proof_library_decision_bare.rs"]
mod decision;

mod inventory_core {
    pub mod inventory {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub struct Kind {
            text: &'static str,
        }
        impl Kind {
            pub const fn new(text: &'static str) -> Self {
                Self { text }
            }
            pub const fn as_str(&self) -> &str {
                self.text
            }
        }
    }
}

mod projection {
    use super::decision;
    use super::inventory_core::inventory::Kind;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Subject {
        Instances,
        Buckets,
    }

    impl Subject {
        pub const fn catalog_kind(self) -> &'static str {
            match self {
                Subject::Instances => "AWS::EC2::Instance",
                Subject::Buckets => "AWS::S3::Bucket",
            }
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum CoverageFailure {
        MissingScope,
        Partial,
        Failed,
        Truncated,
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum ScopeStatus {
        Complete,
        Unknown(CoverageFailure),
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct ScopeCoverage {
        account: &'static str,
        region: &'static str,
        kind: Kind,
        status: ScopeStatus,
    }

    impl ScopeCoverage {
        pub const fn new(
            account: &'static str,
            region: &'static str,
            kind: Kind,
            status: ScopeStatus,
        ) -> Self {
            Self {
                account,
                region,
                kind,
                status,
            }
        }
        pub const fn account(&self) -> &str {
            self.account
        }
        pub const fn region(&self) -> &str {
            self.region
        }
        pub const fn kind(&self) -> &Kind {
            &self.kind
        }
        pub const fn status(&self) -> ScopeStatus {
            self.status
        }
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct CoverageReport {
        scopes: Vec<ScopeCoverage>,
    }

    impl CoverageReport {
        pub const fn new(scopes: Vec<ScopeCoverage>) -> Self {
            Self { scopes }
        }
        pub const fn scopes(&self) -> &[ScopeCoverage] {
            &self.scopes
        }
        pub fn is_complete_for(
            &self,
            subject: Subject,
            account: Option<&str>,
            region: Option<&str>,
        ) -> bool {
            decision::coverage_complete_by_scopes(self, subject, account, region)
        }
    }
}

#[cfg(inventory_verus)]
use inventory_core::inventory::Kind;
#[cfg(inventory_verus)]
use projection::{CoverageFailure, CoverageReport, ScopeCoverage, ScopeStatus, Subject};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]

verus! {
    fn main() {}
}
