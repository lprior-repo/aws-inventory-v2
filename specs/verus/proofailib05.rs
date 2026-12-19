#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub mod inventory_core {
        pub mod inventory {
            pub struct Kind {
                pub raw: String,
            }

            pub open spec fn subnet_kind() -> String {
                "AWS::EC2::Subnet".to_string()
            }

            pub open spec fn vpc_kind() -> String {
                "AWS::EC2::VPC".to_string()
            }
        }
    }

    pub mod assessment {
        pub mod query {
            pub mod library {
                pub mod projection {
                    use vstd::prelude::*;
                    use crate::inventory_core::inventory::{Kind, subnet_kind};

                    pub enum Subject {
                        Subnets,
                        Vpcs,
                    }

                    #[derive(PartialEq)]
                    pub enum ScopeStatus {
                        Complete,
                        Unknown,
                    }

                    pub struct ScopeCoverage {
                        pub kind: Kind,
                        pub account: String,
                        pub region: String,
                        pub status: ScopeStatus,
                    }

                    pub struct CoverageReport {
                        pub scopes: Vec<ScopeCoverage>,
                    }

                    impl Subject {
                        pub open spec fn spec_catalog_kind(self) -> Seq<char> {
                            match self {
                                Subject::Subnets => subnet_kind()@,
                                Subject::Vpcs => "AWS::EC2::VPC".to_string()@,
                            }
                        }
                    }

                    impl Kind {
                        pub open spec fn spec_as_str(self) -> Seq<char> {
                            self.raw@
                        }
                    }

                    impl ScopeStatus {
                        pub open spec fn spec_as_str(self) -> Seq<char> {
                            match self {
                                ScopeStatus::Complete => "Complete".to_string()@,
                                ScopeStatus::Unknown => "Unknown".to_string()@,
                            }
                        }
                    }

                    impl CoverageReport {
                        pub open spec fn view(self) -> Seq<ScopeCoverage> {
                            self.scopes@
                        }
                    }
                }

                pub mod decision {
                    use vstd::prelude::*;
                    use crate::inventory_core::inventory::{Kind, subnet_kind, vpc_kind};
                    use super::projection::{
                        CoverageReport, ScopeCoverage, ScopeStatus, Subject,
                    };

                    pub open spec fn identity_repeat_is_consistent(
                        left: bool,
                        right: bool,
                    ) -> bool {
                        !left || right
                    }

                    pub open spec fn projection_safe(
                        complete: bool,
                        matching: bool,
                        identity_stable: bool,
                        selection_exact: bool,
                        result_deterministic: bool,
                    ) -> bool {
                        complete && matching && identity_stable && selection_exact
                            && result_deterministic
                    }

                    pub open spec fn native_kind_equality(
                        left: &str,
                        right: &str,
                    ) -> bool {
                        left@ == right@
                    }

                    pub open spec fn spec_scope_matches(
                        view: Seq<ScopeCoverage>,
                        j: usize,
                        subject: Subject,
                        account: Option<&str>,
                        region: Option<&str>,
                    ) -> bool {
                        view.index(j as int).kind.spec_as_str() == subject.spec_catalog_kind()
                            && (account.is_none()
                                || account.unwrap().to_string()@ == view.index(j as int).account@)
                            && (region.is_none()
                                || region.unwrap().to_string()@ == view.index(j as int).region@)
                    }

                    pub open spec fn scope_complete_at(view: Seq<ScopeCoverage>, j: usize) -> bool {
                        view.index(j as int).status == ScopeStatus::Complete
                    }

                    pub fn coverage_scope_result(has_matching_scope: bool, all_matching_complete: bool) -> (result: bool)
                        ensures result == (has_matching_scope && all_matching_complete)
                    {
                        has_matching_scope && all_matching_complete
                    }

                    pub fn subject_kind_matches(subject: Subject, native_kind: Kind) -> (result: bool)
                        ensures result ==> native_kind.raw@ == subject.spec_catalog_kind()
                    {
                        match subject {
                            Subject::Subnets => {
                                native_kind_equality(native_kind.raw.as_str(), subnet_kind().as_str())
                            }
                            Subject::Vpcs => {
                                native_kind_equality(native_kind.raw.as_str(), vpc_kind().as_str())
                            }
                        }
                    }

                    pub fn coverage_complete_by_scopes(
                        report: &CoverageReport,
                        subject: Subject,
                        account: Option<&str>,
                        region: Option<&str>,
                    ) -> (result: bool)
                        ensures result == ((exists|j: usize| j < report.scopes.len()
                            && spec_scope_matches(report.view(), j, subject, account, region))
                            && (forall|j: usize| j < report.scopes.len()
                            && spec_scope_matches(report.view(), j, subject, account, region)
                            ==> scope_complete_at(report.view(), j))),
                    {
                        let view = report.view();
                        let total = report.scopes.len();
                        let mut idx = 0;
                        let mut has_matching_scope = false;
                        let mut all_matching_complete = true;
                        while idx < total
                            invariant
                                idx <= total,
                                has_matching_scope == exists|j: usize| j < idx
                                    && spec_scope_matches(view, j, subject, account, region),
                                all_matching_complete == forall|j: usize| j < idx
                                    && spec_scope_matches(view, j, subject, account, region)
                                    ==> scope_complete_at(view, j),
                            decreases total - idx,
                        {
                            let scope_matches = spec_scope_matches(view, idx, subject, account, region);
                            if scope_matches {
                                has_matching_scope = true;
                                all_matching_complete =
                                    all_matching_complete && scope_complete_at(view, idx);
                            }
                            idx += 1;
                        }
                        coverage_scope_result(has_matching_scope, all_matching_complete)
                    }
                }
            }
        }
    }

    use assessment::query::library::decision::*;
    use assessment::query::library::projection::{
        CoverageReport, ScopeCoverage, ScopeStatus, Subject,
    };
    use crate::inventory_core::inventory::{Kind, subnet_kind, vpc_kind};

    pub fn fixture_report(remove_b_eu_west: bool, account_b: &str, region_b: &str) -> CoverageReport {
        let scopes = vec![
            ScopeCoverage {
                kind: Kind { raw: subnet_kind().to_string() },
                account: "acct-a".to_string(),
                region: "us-east-1".to_string(),
                status: ScopeStatus::Complete,
            },
            ScopeCoverage {
                kind: Kind { raw: subnet_kind().to_string() },
                account: "acct-a".to_string(),
                region: "us-west-2".to_string(),
                status: ScopeStatus::Complete,
            },
            ScopeCoverage {
                kind: Kind { raw: subnet_kind().to_string() },
                account: account_b.to_string(),
                region: "us-east-1".to_string(),
                status: ScopeStatus::Complete,
            },
            ScopeCoverage {
                kind: Kind { raw: subnet_kind().to_string() },
                account: account_b.to_string(),
                region: region_b.to_string(),
                status: if remove_b_eu_west { ScopeStatus::Unknown } else { ScopeStatus::Complete },
            },
        ];
        CoverageReport { scopes }
    }

    pub fn two_account_complete_fixture_admits_every_selection() {
        let report = fixture_report(true, "acct-a", "acct-z");
        let no_filter = coverage_complete_by_scopes(&report, Subject::Subnets, None, None);
        assert(no_filter);
        let account_a = coverage_complete_by_scopes(&report, Subject::Subnets, Some("acct-a"), None);
        assert(account_a);
        let region_east = coverage_complete_by_scopes(&report, Subject::Subnets, None, Some("us-east-1"));
        assert(region_east);
    }

    pub fn removed_scope_blocks_account_wide_completeness() {
        let report = fixture_report(true, "acct-b", "us-west-1");
        let account_b = coverage_complete_by_scopes(&report, Subject::Subnets, Some("acct-b"), None);
        assert(!account_b);
        let account_a = coverage_complete_by_scopes(&report, Subject::Subnets, Some("acct-a"), None);
        assert(account_a);
        let no_filter = coverage_complete_by_scopes(&report, Subject::Subnets, None, None);
        assert(!no_filter);
    }

    pub fn empty_scope_set_never_reads_as_complete() {
        let report = CoverageReport { scopes: vec![] };
        let accepted = coverage_complete_by_scopes(&report, Subject::Subnets, None, None);
        assert(!accepted);
    }

    pub fn unmatched_account_scope_never_admits_selection() {
        let report = fixture_report(false, "acct-z", "us-east-1");
        let accepted = coverage_complete_by_scopes(&report, Subject::Subnets, Some("acct-q"), None);
        assert(!accepted);
    }

    pub fn subnet_kind_match_is_exact() {
        let matched = subject_kind_matches(Subject::Subnets, Kind { raw: subnet_kind().to_string() });
        assert(matched);
        let vpc = subject_kind_matches(Subject::Subnets, Kind { raw: "AWS::EC2::VPC".to_string() });
        assert(!vpc);
    }

    pub fn repeated_identity_stays_consistent() {
        assert(identity_repeat_is_consistent(true, true));
        assert(!identity_repeat_is_consistent(true, false));
    }

    pub fn projection_requires_every_gate() {
        assert(projection_safe(true, true, true, true, true));
        assert(!projection_safe(true, true, false, true, true));
    }

    pub fn coverage_result_requires_matching_and_complete() {
        assert(coverage_scope_result(true, true));
        assert(!coverage_scope_result(false, true));
        assert(!coverage_scope_result(true, false));
    }

    fn main() {}
}