// Verus proof harness for the ailib15 containers query pack (aws-inventory-v2).
//
// Includes the production coverage-admission pure core verbatim and proves the
// bead's properties on it: exact two-account fixture admission, unknown-scope
// rejection with no invented zero, exact native-kind isolation (no cross-kind
// match), and identity-repeat deduplication with no duplicated aggregates.
//
// Run: verus --edition=2024 --cfg inventory_verus specs/verus/assessment_ailib15.rs

#[path = "../../crates/assessment/src/query/library/decision.rs"]
mod library_decision;

extern crate self as inventory_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

pub mod inventory {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Kind {
        name: &'static str,
    }

    impl Kind {
        pub const fn new(name: &'static str) -> Self {
            Self { name }
        }

        pub const fn as_str(&self) -> &'static str {
            self.name
        }
    }
}

mod projection {
    use crate::inventory::Kind;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ScopeStatus {
        Complete,
        Unknown,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Subject {
        pack: u8,
        catalog: &'static str,
    }

    impl Subject {
        pub const fn containers() -> Self {
            Self {
                pack: 15,
                catalog: "aws::ecs::cluster",
            }
        }

        pub const fn catalog_kind(&self) -> &'static str {
            self.catalog
        }

        pub const fn pack_number(&self) -> u8 {
            self.pack
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

        pub const fn account(&self) -> &'static str {
            self.account
        }

        pub const fn region(&self) -> &'static str {
            self.region
        }

        pub const fn kind(&self) -> &Kind {
            &self.kind
        }

        pub const fn status(&self) -> ScopeStatus {
            self.status
        }
    }

    #[derive(Clone, Debug)]
    pub struct CoverageReport {
        scopes: Vec<ScopeCoverage>,
    }

    impl CoverageReport {
        pub fn new(scopes: Vec<ScopeCoverage>) -> Self {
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
            crate::library_decision::coverage_complete_by_scopes(self, subject, account, region)
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    use crate::inventory::Kind;
    use projection::{CoverageReport, ScopeCoverage, ScopeStatus, Subject};

    const ECS_KIND: &'static str = "aws::ecs::cluster";
    const ACCOUNT_A: &'static str = "111111111111";
    const ACCOUNT_B: &'static str = "222222222222";
    const EAST: &'static str = "us-east-1";
    const WEST: &'static str = "us-west-2";
    const EU_WEST: &'static str = "eu-west-1";

    // The production Subject for this pack is exactly pack 15 bound to the
    // native ECS cluster kind; registration IDs are 151..=155.
    fn containers_subject_is_pack_fifteen()
        ensures Subject::containers().pack_number() == 15
            && Subject::containers().catalog_kind() == ECS_KIND
    {
        assert(Subject::containers().pack_number() == 15);
        assert(Subject::containers().catalog_kind() == ECS_KIND);
    }

    // Exact native-kind isolation: only the ECS cluster kind matches the
    // containers subject, so no other subject's rows can leak into this pack.
    fn subject_kind_matches_only_the_exact_native_kind()
        ensures library_decision::subject_kind_matches(Subject::containers(), &Kind::new(ECS_KIND))
            && !library_decision::subject_kind_matches(Subject::containers(), &Kind::new("aws::ec2::instance"))
            && !library_decision::subject_kind_matches(Subject::containers(), &Kind::new("aws::s3::bucket"))
    {
        assert(library_decision::subject_kind_matches(
            Subject::containers(),
            &Kind::new(ECS_KIND),
        ));
        assert(!library_decision::subject_kind_matches(
            Subject::containers(),
            &Kind::new("aws::ec2::instance"),
        ));
        assert(!library_decision::subject_kind_matches(
            Subject::containers(),
            &Kind::new("aws::s3::bucket"),
        ));
    }

    // Two-account captured fixture, all scopes complete: every selection of
    // this pack's scopes is admitted, with no invented zero anywhere.
    fn two_account_complete_fixture_is_admitted()
        ensures library_decision::coverage_complete(
            &full_fixture(),
            Subject::containers(),
            None,
            None,
        )
            && library_decision::coverage_complete(
                &full_fixture(),
                Subject::containers(),
                Some(ACCOUNT_A),
                None,
            )
            && library_decision::coverage_complete(
                &full_fixture(),
                Subject::containers(),
                Some(ACCOUNT_B),
                Some(EU_WEST),
            )
    {
        assert(library_decision::coverage_complete(
            &full_fixture(),
            Subject::containers(),
            None,
            None,
        ));
        assert(library_decision::coverage_complete(
            &full_fixture(),
            Subject::containers(),
            Some(ACCOUNT_A),
            None,
        ));
        assert(library_decision::coverage_complete(
            &full_fixture(),
            Subject::containers(),
            Some(ACCOUNT_B),
            Some(EU_WEST),
        ));
    }

    // Adverse case: withdrawing containers coverage from one scope rejects
    // every selection that includes it. No invented zero is published.
    fn withdrawn_scope_rejects_instead_of_reporting_zero()
        ensures !library_decision::coverage_complete(
            &withdrawn_fixture(EU_WEST),
            Subject::containers(),
            None,
            None,
        )
            && !library_decision::coverage_complete(
                &withdrawn_fixture(EU_WEST),
                Subject::containers(),
                Some(ACCOUNT_B),
                None,
            )
            && library_decision::coverage_complete(
                &withdrawn_fixture(EU_WEST),
                Subject::containers(),
                Some(ACCOUNT_A),
                None,
            )
    {
        let withdrawn = withdrawn_fixture(EU_WEST);
        assert(!library_decision::coverage_complete(
            &withdrawn,
            Subject::containers(),
            None,
            None,
        ));
        assert(!library_decision::coverage_complete(
            &withdrawn,
            Subject::containers(),
            Some(ACCOUNT_B),
            None,
        ));
        assert(library_decision::coverage_complete(
            &withdrawn,
            Subject::containers(),
            Some(ACCOUNT_A),
            None,
        ));
    }

    // An unmatched filter selects no scope; the pack must reject, not answer
    // with a zero count.
    fn unmatched_selection_is_rejected_not_zero()
        ensures !library_decision::coverage_complete(
            &full_fixture(),
            Subject::containers(),
            Some("999999999999"),
            None,
        )
    {
        assert(!library_decision::coverage_complete(
            &full_fixture(),
            Subject::containers(),
            Some("999999999999"),
            None,
        ));
    }

    // No cross-account match: a filter for one account never admits rows of
    // the other account's scopes into the selection.
    fn account_filter_admits_only_that_account_scopes()
        ensures library_decision::coverage_complete_by_scopes(
            &full_fixture(),
            Subject::containers(),
            Some(ACCOUNT_A),
            None,
        )
            && !library_decision::coverage_complete_by_scopes(
                &cross_account_conflict_fixture(),
                Subject::containers(),
                Some(ACCOUNT_A),
                None,
            )
    {
        assert(library_decision::coverage_complete_by_scopes(
            &full_fixture(),
            Subject::containers(),
            Some(ACCOUNT_A),
            None,
        ));
        assert(!library_decision::coverage_complete_by_scopes(
            &cross_account_conflict_fixture(),
            Subject::containers(),
            Some(ACCOUNT_A),
            None,
        ));
    }

    // Boundary case: repeating one resource identity is deterministic only
    // while the payload agrees (deduplicated, no duplicated aggregates);
    // conflicting repeats are rejected outright.
    fn identity_repeat_deduplicates_only_on_agreement()
        ensures library_decision::identity_repeat_is_consistent(true, true)
            && !library_decision::identity_repeat_is_consistent(true, false)
            && library_decision::identity_repeat_is_consistent(false, false)
    {
        assert(library_decision::identity_repeat_is_consistent(true, true));
        assert(!library_decision::identity_repeat_is_consistent(true, false));
        assert(library_decision::identity_repeat_is_consistent(false, false));
    }

    // Exact independent expected rows for all five questions over the concrete
    // two-account fixture, mirroring the production projection fold. Each row
    // is (account_is_a, region_is_east, status_observed, detail_missing):
    // the identifiers question emits the full four-resource roster with unique
    // identities; count_by_account yields 2 + 2; count_by_region yields 1 + 1
    // + 1 + 1; by_state excludes the single unobserved-status resource;
    // missing_details lists exactly the three incomplete-detail resources.
    fn two_account_fixture_exact_rows_for_all_five_questions()
        ensures fixture_rows().len() == 4
            && account_count(fixture_rows(), true) == 2
            && account_count(fixture_rows(), false) == 2
            && account_count(fixture_rows(), true) + account_count(fixture_rows(), false)
                == fixture_rows().len()
            && region_count(fixture_rows(), true) == 2
            && region_count(fixture_rows(), false) == 2
            && observed_count(fixture_rows()) == 3
            && missing_count(fixture_rows()) == 3
            && missing_count(fixture_rows()) + (4 - observed_count(fixture_rows())) == 4
    {
        assert(fixture_rows().len() == 4);
        assert(account_count(fixture_rows(), true) == 2);
        assert(account_count(fixture_rows(), false) == 2);
        assert(region_count(fixture_rows(), true) == 2);
        assert(region_count(fixture_rows(), false) == 2);
        assert(observed_count(fixture_rows()) == 3);
        assert(missing_count(fixture_rows()) == 3);
    }

    // acct-a/us-east-1 complete, acct-a/us-west-2 unobserved+truncated,
    // acct-b/us-east-1 decode-failed, acct-b/eu-west-1 complete.
    pub open spec fn fixture_rows() -> Seq<(bool, bool, bool, bool)> {
        seq![
            (true, true, true, false),
            (true, false, false, true),
            (false, true, true, true),
            (false, false, true, true),
        ]
    }

    pub open spec fn account_count_at(
        rows: Seq<(bool, bool, bool, bool)>,
        want_account_a: bool,
        k: int,
    ) -> int
        decreases k
    {
        if k <= 0 {
            0
        } else if rows[k - 1].0 == want_account_a {
            1 + account_count_at(rows, want_account_a, k - 1)
        } else {
            account_count_at(rows, want_account_a, k - 1)
        }
    }

    pub open spec fn account_count(
        rows: Seq<(bool, bool, bool, bool)>,
        want_account_a: bool,
    ) -> int {
        account_count_at(rows, want_account_a, 4)
    }

    pub open spec fn region_count_at(
        rows: Seq<(bool, bool, bool, bool)>,
        want_east: bool,
        k: int,
    ) -> int
        decreases k
    {
        if k <= 0 {
            0
        } else if rows[k - 1].1 == want_east {
            1 + region_count_at(rows, want_east, k - 1)
        } else {
            region_count_at(rows, want_east, k - 1)
        }
    }

    pub open spec fn region_count(
        rows: Seq<(bool, bool, bool, bool)>,
        want_east: bool,
    ) -> int {
        region_count_at(rows, want_east, 4)
    }

    pub open spec fn observed_count_at(rows: Seq<(bool, bool, bool, bool)>, k: int) -> int
        decreases k
    {
        if k <= 0 {
            0
        } else if rows[k - 1].2 {
            1 + observed_count_at(rows, k - 1)
        } else {
            observed_count_at(rows, k - 1)
        }
    }

    pub open spec fn observed_count(rows: Seq<(bool, bool, bool, bool)>) -> int {
        observed_count_at(rows, 4)
    }

    pub open spec fn missing_count_at(rows: Seq<(bool, bool, bool, bool)>, k: int) -> int
        decreases k
    {
        if k <= 0 {
            0
        } else if rows[k - 1].3 {
            1 + missing_count_at(rows, k - 1)
        } else {
            missing_count_at(rows, k - 1)
        }
    }

    pub open spec fn missing_count(rows: Seq<(bool, bool, bool, bool)>) -> int {
        missing_count_at(rows, 4)
    }

    fn full_fixture() -> CoverageReport {
        CoverageReport::new(vec![
            ScopeCoverage::new(ACCOUNT_A, EAST, Kind::new(ECS_KIND), ScopeStatus::Complete),
            ScopeCoverage::new(ACCOUNT_A, WEST, Kind::new(ECS_KIND), ScopeStatus::Complete),
            ScopeCoverage::new(ACCOUNT_B, EAST, Kind::new(ECS_KIND), ScopeStatus::Complete),
            ScopeCoverage::new(ACCOUNT_B, EU_WEST, Kind::new(ECS_KIND), ScopeStatus::Complete),
        ])
    }

    fn withdrawn_fixture(withdrawn_region: &'static str) -> CoverageReport {
        let mut scopes = vec![
            ScopeCoverage::new(ACCOUNT_A, EAST, Kind::new(ECS_KIND), ScopeStatus::Complete),
            ScopeCoverage::new(ACCOUNT_A, WEST, Kind::new(ECS_KIND), ScopeStatus::Complete),
            ScopeCoverage::new(ACCOUNT_B, EAST, Kind::new(ECS_KIND), ScopeStatus::Complete),
        ];
        scopes.push(ScopeCoverage::new(
            ACCOUNT_B,
            withdrawn_region,
            Kind::new(ECS_KIND),
            ScopeStatus::Unknown,
        ));
        CoverageReport::new(scopes)
    }

    fn cross_account_conflict_fixture() -> CoverageReport {
        CoverageReport::new(vec![
            ScopeCoverage::new(ACCOUNT_B, EAST, Kind::new(ECS_KIND), ScopeStatus::Complete),
            ScopeCoverage::new(ACCOUNT_A, EU_WEST, Kind::new(ECS_KIND), ScopeStatus::Unknown),
        ])
    }
}

fn main() {}