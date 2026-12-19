#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/query/library/decision.rs"]
mod decision;

mod inventory_core {
    pub mod inventory {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Kind(&'static str);

        impl Kind {
            pub const fn new(value: &'static str) -> Self {
                Self(value)
            }
            pub fn as_str(&self) -> &str {
                self.0
            }
        }
    }
}

mod projection {
    #[cfg(inventory_verus)]
    use vstd::prelude::*;

    use super::inventory_core::inventory::Kind;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Subject {
        Instances,
        LoadBalancers,
    }

    impl Subject {
        pub const fn catalog_kind(self) -> &'static str {
            match self {
                Subject::Instances => "AWS::EC2::Instance",
                Subject::LoadBalancers => "AWS::ElasticLoadBalancing::LoadBalancer",
            }
        }
        pub const fn pack_number(self) -> u8 {
            match self {
                Subject::Instances => 1,
                Subject::LoadBalancers => 8,
            }
        }
    }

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

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct AccountId(&'static str);

    impl AccountId {
        pub const fn new(value: &'static str) -> Self {
            Self(value)
        }
        pub fn as_str(&self) -> &str {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Region(&'static str);

    impl Region {
        pub const fn new(value: &'static str) -> Self {
            Self(value)
        }
        pub fn as_str(&self) -> &str {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ScopeCoverage {
        account: AccountId,
        region: Region,
        kind: Kind,
        status: ScopeStatus,
    }

    impl ScopeCoverage {
        pub const fn new(
            account: AccountId,
            region: Region,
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
        pub const fn account(&self) -> &AccountId {
            &self.account
        }
        pub const fn region(&self) -> &Region {
            &self.region
        }
        pub const fn kind(&self) -> &Kind {
            &self.kind
        }
        pub const fn status(&self) -> ScopeStatus {
            self.status
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct CoverageReport {
        scopes: [ScopeCoverage; 2],
    }

    impl CoverageReport {
        pub const fn new(scopes: [ScopeCoverage; 2]) -> Self {
            Self { scopes }
        }
        pub const fn scopes(&self) -> &[ScopeCoverage] {
            &self.scopes
        }
        #[cfg_attr(inventory_verus, verus_verify)]
        #[cfg_attr(inventory_verus, verus_spec(
            accepted => ensures accepted == super::decision::coverage_complete_by_scopes(self, subject, account, region),
        ))]
        pub fn is_complete_for(
            &self,
            subject: Subject,
            account: Option<&str>,
            region: Option<&str>,
        ) -> bool {
            super::decision::coverage_complete_by_scopes(self, subject, account, region)
        }
    }
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
use inventory_core::inventory::Kind;
#[cfg(inventory_verus)]
use projection::{
    AccountId, CoverageReport, CoverageFailure, Region, ScopeCoverage, ScopeStatus, Subject,
};

#[cfg(inventory_verus)]
const LB_KIND: &str = "AWS::ElasticLoadBalancing::LoadBalancer";
#[cfg(inventory_verus)]
const EC2_KIND: &str = "AWS::EC2::Instance";
#[cfg(inventory_verus)]
const ACCOUNT_A: &str = "111111111111";
#[cfg(inventory_verus)]
const ACCOUNT_B: &str = "222222222222";
#[cfg(inventory_verus)]
const EAST: &str = "us-east-1";
#[cfg(inventory_verus)]
const WEST: &str = "us-west-2";

#[cfg(inventory_verus)]
fn lb_scope(account: AccountId, region: Region, status: ScopeStatus) -> ScopeCoverage {
    ScopeCoverage::new(account, region, Kind::new(LB_KIND), status)
}

#[cfg(inventory_verus)]
verus! {

fn lb_kind_matches_production_subject() -> (lb_match: bool)
    ensures lb_match == true,
{
    let lb_match = decision::subject_kind_matches(Subject::LoadBalancers, &Kind::new(LB_KIND));
    (lb_match)
}

fn ec2_kind_is_rejected_for_load_balancers() -> (ec2_match: bool)
    ensures ec2_match == false,
{
    let ec2_match = decision::subject_kind_matches(Subject::Instances, &Kind::new(LB_KIND));
    (ec2_match)
}

fn cross_account_kind_is_never_admitted() -> (other_match: bool)
    ensures other_match == false,
{
    let other_match = decision::subject_kind_matches(Subject::LoadBalancers, &Kind::new(EC2_KIND));
    (other_match)
}

fn two_account_unfiltered_admits() -> (unfiltered: bool)
    ensures unfiltered == true,
{
    let report = CoverageReport::new([
        lb_scope(AccountId::new(ACCOUNT_A), Region::new(EAST), ScopeStatus::Complete),
        lb_scope(AccountId::new(ACCOUNT_B), Region::new(EAST), ScopeStatus::Complete),
    ]);
    let unfiltered = decision::coverage_complete_by_scopes(&report, Subject::LoadBalancers, None, None);
    (unfiltered)
}

fn two_account_scoped_to_a_east_admits() -> (scoped: bool)
    ensures scoped == true,
{
    let report = CoverageReport::new([
        lb_scope(AccountId::new(ACCOUNT_A), Region::new(EAST), ScopeStatus::Complete),
        lb_scope(AccountId::new(ACCOUNT_B), Region::new(EAST), ScopeStatus::Complete),
    ]);
    let scoped = decision::coverage_complete_by_scopes(&report, Subject::LoadBalancers, Some(ACCOUNT_A), Some(EAST));
    (scoped)
}

fn two_account_scoped_to_b_east_admits() -> (scoped: bool)
    ensures scoped == true,
{
    let report = CoverageReport::new([
        lb_scope(AccountId::new(ACCOUNT_A), Region::new(EAST), ScopeStatus::Complete),
        lb_scope(AccountId::new(ACCOUNT_B), Region::new(EAST), ScopeStatus::Complete),
    ]);
    let scoped = decision::coverage_complete_by_scopes(&report, Subject::LoadBalancers, Some(ACCOUNT_B), Some(EAST));
    (scoped)
}

fn removed_scope_unfiltered_rejects_instead_of_reporting_zero() -> (unfiltered: bool)
    ensures unfiltered == false,
{
    let adverse = CoverageReport::new([
        lb_scope(AccountId::new(ACCOUNT_A), Region::new(EAST), ScopeStatus::Unknown(CoverageFailure::MissingScope)),
        lb_scope(AccountId::new(ACCOUNT_B), Region::new(EAST), ScopeStatus::Complete),
    ]);
    let unfiltered = decision::coverage_complete_by_scopes(&adverse, Subject::LoadBalancers, None, None);
    (unfiltered)
}

fn removed_scope_scoped_to_a_rejects() -> (scoped: bool)
    ensures scoped == false,
{
    let adverse = CoverageReport::new([
        lb_scope(AccountId::new(ACCOUNT_A), Region::new(EAST), ScopeStatus::Unknown(CoverageFailure::MissingScope)),
        lb_scope(AccountId::new(ACCOUNT_B), Region::new(EAST), ScopeStatus::Complete),
    ]);
    let scoped = decision::coverage_complete_by_scopes(&adverse, Subject::LoadBalancers, Some(ACCOUNT_A), None);
    (scoped)
}

fn surviving_scope_admits_only_for_its_own_account() -> (scoped_b: bool)
    ensures scoped_b == true,
{
    let adverse = CoverageReport::new([
        lb_scope(AccountId::new(ACCOUNT_A), Region::new(EAST), ScopeStatus::Unknown(CoverageFailure::MissingScope)),
        lb_scope(AccountId::new(ACCOUNT_B), Region::new(EAST), ScopeStatus::Complete),
    ]);
    let scoped_b = decision::coverage_complete_by_scopes(&adverse, Subject::LoadBalancers, Some(ACCOUNT_B), None);
    (scoped_b)
}

fn unmatched_account_selects_nothing_and_rejects() -> (unmatched: bool)
    ensures unmatched == false,
{
    let adverse = CoverageReport::new([
        lb_scope(AccountId::new(ACCOUNT_A), Region::new(EAST), ScopeStatus::Unknown(CoverageFailure::MissingScope)),
        lb_scope(AccountId::new(ACCOUNT_B), Region::new(EAST), ScopeStatus::Complete),
    ]);
    let unmatched = decision::coverage_complete_by_scopes(&adverse, Subject::LoadBalancers, Some("999999999999"), None);
    (unmatched)
}

fn region_mismatch_selects_nothing_and_rejects() -> (mismatch: bool)
    ensures mismatch == false,
{
    let mixed = CoverageReport::new([
        lb_scope(AccountId::new(ACCOUNT_A), Region::new(WEST), ScopeStatus::Complete),
        lb_scope(AccountId::new(ACCOUNT_B), Region::new(EAST), ScopeStatus::Complete),
    ]);
    let mismatch = decision::coverage_complete_by_scopes(&mixed, Subject::LoadBalancers, Some(ACCOUNT_A), Some(EAST));
    (mismatch)
}

fn identity_repeat_consistent_pairs_are_accepted() -> (consistent: bool)
    ensures consistent == true,
{
    let consistent = decision::identity_repeat_is_consistent(true, true);
    (consistent)
}

fn identity_repeat_conflicting_payloads_are_rejected() -> (conflicting: bool)
    ensures conflicting == false,
{
    let conflicting = decision::identity_repeat_is_consistent(true, false);
    (conflicting)
}

fn fresh_identity_without_prior_payload_is_accepted() -> (fresh: bool)
    ensures fresh == true,
{
    let fresh = decision::identity_repeat_is_consistent(false, true);
    (fresh)
}

fn fresh_empty_identity_is_accepted() -> (fresh_empty: bool)
    ensures fresh_empty == true,
{
    let fresh_empty = decision::identity_repeat_is_consistent(false, false);
    (fresh_empty)
}

fn full_projection_evidence_is_safe() -> (safe: bool)
    ensures safe == true,
{
    let safe = decision::projection_is_safe(true, true, true, true, true);
    (safe)
}

fn missing_subject_evidence_unsafe() -> (unsafe_result: bool)
    ensures unsafe_result == false,
{
    let unsafe_result = decision::projection_is_safe(false, true, true, true, true);
    (unsafe_result)
}

fn missing_contract_evidence_unsafe() -> (unsafe_result: bool)
    ensures unsafe_result == false,
{
    let unsafe_result = decision::projection_is_safe(true, false, true, true, true);
    (unsafe_result)
}

fn missing_coverage_evidence_unsafe() -> (unsafe_result: bool)
    ensures unsafe_result == false,
{
    let unsafe_result = decision::projection_is_safe(true, true, false, true, true);
    (unsafe_result)
}

fn missing_identity_evidence_unsafe() -> (unsafe_result: bool)
    ensures unsafe_result == false,
{
    let unsafe_result = decision::projection_is_safe(true, true, true, false, true);
    (unsafe_result)
}

fn missing_detail_evidence_unsafe() -> (unsafe_result: bool)
    ensures unsafe_result == false,
{
    let unsafe_result = decision::projection_is_safe(true, true, true, true, false);
    (unsafe_result)
}

fn complete_conjunction_admits() -> (admitted: bool)
    ensures admitted == true,
{
    let admitted = decision::coverage_result_is_complete(true, true);
    (admitted)
}

fn empty_selection_is_not_zero() -> (empty_rejects: bool)
    ensures empty_rejects == false,
{
    let empty_rejects = decision::coverage_result_is_complete(false, true);
    (empty_rejects)
}

fn incomplete_scope_rejects() -> (incomplete_rejects: bool)
    ensures incomplete_rejects == false,
{
    let incomplete_rejects = decision::coverage_result_is_complete(true, false);
    (incomplete_rejects)
}

fn scope_entry_delegates_to_the_conjunction() -> (equal: bool)
    ensures equal == true,
{
    let equal = decision::coverage_scope_result(true, true) == decision::coverage_result_is_complete(true, true);
    (equal)
}

fn coverage_complete_entry_point_delegates_to_the_published_decision() -> (admission: bool)
    ensures admission == false,
{
    let report = CoverageReport::new([
        lb_scope(AccountId::new(ACCOUNT_A), Region::new(EAST), ScopeStatus::Complete),
        lb_scope(AccountId::new(ACCOUNT_B), Region::new(WEST), ScopeStatus::Unknown(CoverageFailure::Failed)),
    ]);
    let admission = decision::coverage_complete(&report, Subject::LoadBalancers, None, None);
    (admission)
}

fn main() {}
}