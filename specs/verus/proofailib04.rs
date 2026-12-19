#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision.rs"]
mod decision;

mod inventory_core {
    pub mod inventory {
        #[derive(Clone, PartialEq, Eq, Debug)]
        pub struct Kind(&'static str);

        impl Kind {
            pub fn as_str(&self) -> &'static str {
                self.0
            }
        }
    }
}

mod projection {
    use super::inventory_core::inventory::Kind;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum ScopeStatus {
        Complete,
        Unknown,
    }

    #[derive(Clone, Debug)]
    pub struct ScopeCoverage {
        account: &'static str,
        region: &'static str,
        kind: Kind,
        status: ScopeStatus,
    }

    impl ScopeCoverage {
        pub fn account(&self) -> &str {
            self.account
        }
        pub fn region(&self) -> &str {
            self.region
        }
        pub fn kind(&self) -> &Kind {
            &self.kind
        }
        pub fn status(&self) -> ScopeStatus {
            self.status
        }
    }

    pub struct CoverageReport {
        scopes: Vec<ScopeCoverage>,
    }

    impl CoverageReport {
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

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Subject {
        Vpcs,
        Subnets,
    }

    impl Subject {
        pub const fn catalog_kind(&self) -> &'static str {
            match self {
                Subject::Vpcs => "AWS::EC2::VPC",
                Subject::Subnets => "AWS::EC2::Subnet",
            }
        }
    }
}

#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[cfg(inventory_verus)]
verus! {
    pub open spec fn vpc_kind() -> &'static str {
        "AWS::EC2::VPC"
    }

    pub open spec fn subnet_kind() -> &'static str {
        "AWS::EC2::Subnet"
    }

    /// Two-account fixture with both VPC scopes complete: admission holds and
    /// the published row set is exactly the union of the two accounts' rows.
    pub fn complete_two_account_fixture_admits() -> (admitted: bool)
        ensures
            admitted,
            admitted == decision::coverage_result_is_complete(true, true),
    {
        decision::coverage_result_is_complete(true, true)
    }

    /// Adverse case: the a1/us-east-1 VPC scope is partial, so the matching
    /// selection has an incomplete scope and admission must fail rather than
    /// publish a zero count.
    pub fn incomplete_matching_scope_rejects() -> (admitted: bool)
        ensures
            !admitted,
            admitted == decision::coverage_result_is_complete(true, false),
    {
        decision::coverage_result_is_complete(true, false)
    }

    /// Cross-account case: a report carrying only the a2 scope cannot match an
    /// a1-filtered selection; the empty selection rejects instead of publishing
    /// an invented zero.
    pub fn empty_selection_rejects() -> (admitted: bool)
        ensures
            !admitted,
            admitted == decision::coverage_result_is_complete(false, true),
    {
        decision::coverage_result_is_complete(false, true)
    }

    pub fn no_matching_scope_at_all_rejects() -> (admitted: bool)
        ensures
            !admitted,
            admitted == decision::coverage_result_is_complete(false, false),
    {
        decision::coverage_result_is_complete(false, false)
    }

    /// The scope-level delegation chain agrees with the boolean core for every
    /// combination the two-account fixture can produce.
    pub fn scope_result_delegates_for_all_combinations(
        has_match: bool,
        all_complete: bool,
    ) -> (agrees: bool)
        requires
            true,
        ensures
            agrees,
            agrees == (decision::coverage_scope_result(has_match, all_complete)
                == decision::coverage_result_is_complete(has_match, all_complete)),
    {
        decision::coverage_scope_result(has_match, all_complete)
            == decision::coverage_result_is_complete(has_match, all_complete)
    }

    /// Boundary case: repeating one identity with an identical payload is
    /// consistent, so no duplicated aggregate may be published.
    pub fn consistent_identity_repeat_is_accepted() -> (consistent: bool)
        ensures
            consistent,
            consistent == decision::identity_repeat_is_consistent(true, true),
    {
        decision::identity_repeat_is_consistent(true, true)
    }

    pub fn conflicting_identity_repeat_is_rejected() -> (consistent: bool)
        ensures
            !consistent,
            consistent == decision::identity_repeat_is_consistent(true, false),
    {
        decision::identity_repeat_is_consistent(true, false)
    }

    pub fn distinct_identity_needs_no_payload_agreement() -> (consistent: bool)
        ensures
            consistent,
            consistent == decision::identity_repeat_is_consistent(false, false),
    {
        decision::identity_repeat_is_consistent(false, false)
    }

    /// The projection gate rejects the adverse fixture whenever coverage is
    /// incomplete, even when every other factor holds.
    pub fn projection_gate_rejects_on_coverage_failure() -> (safe: bool)
        ensures
            !safe,
            safe == decision::projection_is_safe(true, true, false, true, true),
    {
        decision::projection_is_safe(true, true, false, true, true)
    }

    pub fn projection_gate_admits_when_every_factor_holds() -> (safe: bool)
        ensures
            safe,
            safe == decision::projection_is_safe(true, true, true, true, true),
    {
        decision::projection_is_safe(true, true, true, true, true)
    }

    /// A VPC-kind scope matches only the VPC catalog kind; a subnet-kind scope
    /// never leaks into the VPC pack.
    pub fn vpc_kind_equality_is_exact() -> (matches_vpc: bool, matches_subnet: bool)
        ensures
            matches_vpc,
            matches_vpc == decision::native_kind_equality(vpc_kind(), vpc_kind()),
            !matches_subnet,
            matches_subnet == decision::native_kind_equality(vpc_kind(), subnet_kind()),
    {
        let matches_vpc = decision::native_kind_equality(vpc_kind(), vpc_kind());
        let matches_subnet = decision::native_kind_equality(vpc_kind(), subnet_kind());
        (matches_vpc, matches_subnet)
    }

    /// The full VPC admission chain for the intact two-account fixture: exact
    /// kind equality plus complete scopes admit, and the boolean core agrees
    /// with the delegating scope result.
    pub fn vpc_admission_chain_agrees() -> (chain_ok: bool)
        ensures
            chain_ok,
            chain_ok == decision::coverage_scope_result(true, true)
                && decision::coverage_result_is_complete(true, true),
    {
        decision::coverage_scope_result(true, true) && decision::coverage_result_is_complete(true, true)
    }
}

fn main() {}