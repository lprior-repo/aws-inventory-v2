#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/query/library/decision.rs"]
mod production_decision;

mod inventory_core {
    pub mod inventory {
        #[derive(Clone, Copy)]
        pub struct Kind {
            pub s: &'static str,
        }

        #[derive(Clone, Copy)]
        pub struct AccountId {
            pub s: &'static str,
        }

        #[derive(Clone, Copy)]
        pub struct Region {
            pub s: &'static str,
        }
    }
}

mod projection {
    use super::inventory_core::inventory::{AccountId, Kind, Region};
    use vstd::prelude::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Subject {
        pub catalog: &'static str,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ScopeStatus {
        Complete,
        Unknown,
    }

    #[derive(Clone, Copy)]
    pub struct ScopeCoverage {
        pub acct: AccountId,
        pub reg: Region,
        pub kind_f: Kind,
        pub st: ScopeStatus,
    }

    impl ScopeCoverage {
        pub fn new(acct: AccountId, reg: Region, kind_f: Kind, st: ScopeStatus) -> Self {
            Self { acct, reg, kind_f, st }
        }
    }

    #[derive(Clone)]
    pub struct CoverageReport {
        pub scopes: Vec<ScopeCoverage>,
    }

    impl CoverageReport {
        pub fn scopes(&self) -> &Vec<ScopeCoverage> {
            &self.scopes
        }

        pub fn is_complete_for(
            &self,
            subject: Subject,
            account: Option<&str>,
            region: Option<&str>,
        ) -> bool {
            super::production_decision::coverage_complete_by_scopes(self, subject, account, region)
        }
    }
}

use inventory_core::inventory::{AccountId, Kind, Region};
use projection::{CoverageReport, ScopeCoverage, ScopeStatus, Subject};
use vstd::prelude::*;

verus! {

impl Kind {
    pub open spec fn as_str(self) -> &'static str {
        self.s
    }
}

impl AccountId {
    pub open spec fn as_str(self) -> &'static str {
        self.s
    }
}

impl Region {
    pub open spec fn as_str(self) -> &'static str {
        self.s
    }
}

impl Subject {
    pub open spec fn catalog_kind(self) -> &'static str {
        self.catalog
    }
}

impl ScopeCoverage {
    pub open spec fn account(self) -> &AccountId {
        &self.acct
    }

    pub open spec fn region(self) -> &Region {
        &self.reg
    }

    pub open spec fn kind(self) -> &Kind {
        &self.kind_f
    }

    pub open spec fn status(self) -> ScopeStatus {
        self.st
    }
}

impl CoverageReport {
    pub open spec fn scopes_ref(self) -> &Vec<ScopeCoverage> {
        &self.scopes
    }
}

pub open spec fn acct_a() -> &'static str { "111111111111" }
pub open spec fn acct_b() -> &'static str { "222222222222" }
pub open spec fn east() -> &'static str { "us-east-1" }
pub open spec fn west() -> &'static str { "us-west-2" }
pub open spec fn nat_kind() -> &'static str { "AWS::EC2::NatGateway" }
pub open spec fn inst_kind() -> &'static str { "AWS::EC2::Instance" }
pub open spec fn adjacent_kind() -> &'static str { "AWS::EC2::NatGateways" }

pub open spec fn kind_nat() -> Kind { Kind { s: nat_kind() } }
pub open spec fn kind_inst() -> Kind { Kind { s: inst_kind() } }
pub open spec fn kind_adjacent() -> Kind { Kind { s: adjacent_kind() } }

pub open spec fn subject_nat() -> Subject { Subject { catalog: nat_kind() } }
pub open spec fn subject_inst() -> Subject { Subject { catalog: inst_kind() } }

pub open spec struct SScope {
    account: &'static str,
    region: &'static str,
    kind: &'static str,
    complete: bool,
}

pub open spec struct SRow {
    account: &'static str,
    region: &'static str,
    id: &'static str,
    kind: &'static str,
    state: Option<&'static str>,
    state_observed: bool,
    detail_complete: bool,
    detail_reason: Option<&'static str>,
}

pub open spec fn acct_ok(s: SScope, acct: Option<&'static str>) -> bool {
    match acct {
        None => true,
        Some(wanted) => s.account == wanted,
    }
}

pub open spec fn reg_ok(s: SScope, reg: Option<&'static str>) -> bool {
    match reg {
        None => true,
        Some(wanted) => s.region == wanted,
    }
}

pub open spec fn scope_matches(s: SScope, acct: Option<&'static str>, reg: Option<&'static str>) -> bool {
    s.kind == nat_kind() && acct_ok(s, acct) && reg_ok(s, reg)
}

pub open spec fn any_scope_match(scopes: Seq<SScope>, acct: Option<&'static str>, reg: Option<&'static str>) -> bool
    decreases scopes.len()
{
    if scopes.len() == 0 {
        false
    } else if scope_matches(scopes[0], acct, reg) {
        true
    } else {
        any_scope_match(scopes.subrange(1, scopes.len()), acct, reg)
    }
}

pub open spec fn all_scope_match_complete(scopes: Seq<SScope>, acct: Option<&'static str>, reg: Option<&'static str>) -> bool
    decreases scopes.len()
{
    if scopes.len() == 0 {
        true
    } else if !scope_matches(scopes[0], acct, reg) {
        all_scope_match_complete(scopes.subrange(1, scopes.len()), acct, reg)
    } else {
        scopes[0].complete && all_scope_match_complete(scopes.subrange(1, scopes.len()), acct, reg)
    }
}

pub open spec fn spec_admitted(scopes: Seq<SScope>, acct: Option<&'static str>, reg: Option<&'static str>) -> bool {
    any_scope_match(scopes, acct, reg) && all_scope_match_complete(scopes, acct, reg)
}

pub open spec fn any_scope_covers(scopes: Seq<SScope>, r: SRow, hi: int) -> bool
    decreases hi
{
    if hi <= 0 {
        false
    } else if scopes[hi - 1].account == r.account
        && scopes[hi - 1].region == r.region
        && scopes[hi - 1].kind == r.kind
        && scopes[hi - 1].complete
    {
        true
    } else {
        any_scope_covers(scopes, r, hi - 1)
    }
}

pub open spec fn row_retained(r: SRow, scopes: Seq<SScope>) -> bool {
    r.kind == nat_kind() && any_scope_covers(scopes, r, scopes.len())
}

pub open spec fn filter_rows(rows: Seq<SRow>, scopes: Seq<SScope>) -> Seq<SRow>
    decreases rows.len()
{
    if rows.len() == 0 {
        seq![]
    } else if row_retained(rows[0], scopes) {
        seq![rows[0]] ++ filter_rows(rows.subrange(1, rows.len()), scopes)
    } else {
        filter_rows(rows.subrange(1, rows.len()), scopes)
    }
}

pub open spec fn published(rows: Seq<SRow>, scopes: Seq<SScope>, acct: Option<&'static str>, reg: Option<&'static str>) -> Seq<SRow> {
    if spec_admitted(scopes, acct, reg) {
        filter_rows(rows, scopes)
    } else {
        seq![]
    }
}

pub open spec fn count_account(rows: Seq<SRow>, account: &'static str) -> nat {
    if rows.len() == 0 {
        0
    } else {
        (if rows[0].kind == nat_kind() && rows[0].account == account { 1 } else { 0 })
            + count_account(rows.subrange(1, rows.len()), account)
    }
}

pub open spec fn count_region(rows: Seq<SRow>, region: &'static str) -> nat {
    if rows.len() == 0 {
        0
    } else {
        (if rows[0].kind == nat_kind() && rows[0].region == region { 1 } else { 0 })
            + count_region(rows.subrange(1, rows.len()), region)
    }
}

pub open spec fn count_state(rows: Seq<SRow>, account: &'static str, region: &'static str, state: &'static str) -> nat {
    if rows.len() == 0 {
        0
    } else {
        (if rows[0].kind == nat_kind() && rows[0].state_observed
            && rows[0].account == account && rows[0].region == region
            && rows[0].state == Some(state) { 1 } else { 0 })
            + count_state(rows.subrange(1, rows.len()), account, region, state)
    }
}

pub open spec fn seen_prefix(rows: Seq<SRow>, i: int) -> bool
    decreases i
{
    if i <= 0 {
        false
    } else if rows[i - 1] == rows[i] {
        true
    } else {
        seen_prefix(rows, i - 1)
    }
}

pub open spec fn dedup_identical(rows: Seq<SRow>) -> Seq<SRow>
    decreases rows.len()
{
    if rows.len() == 0 {
        seq![]
    } else if seen_prefix(rows, rows.len() - 1) {
        dedup_identical(rows.subrange(0, rows.len() - 1))
    } else {
        seq![rows[rows.len() - 1]] ++ dedup_identical(rows.subrange(0, rows.len() - 1))
    }
}

pub open spec fn baseline_rows() -> Seq<SRow> {
    seq![
        SRow { account: acct_a(), region: east(), id: "nat-0123456789abcdef0", kind: nat_kind(),
               state: Some("available"), state_observed: true, detail_complete: true, detail_reason: None },
        SRow { account: acct_a(), region: east(), id: "nat-0123456789abcdef1", kind: nat_kind(),
               state: Some("pending"), state_observed: true, detail_complete: false, detail_reason: Some("truncated") },
        SRow { account: acct_b(), region: east(), id: "nat-0fedcba9876543210", kind: nat_kind(),
               state: Some("available"), state_observed: true, detail_complete: true, detail_reason: None },
        SRow { account: acct_b(), region: west(), id: "nat-0fedcba9876543211", kind: nat_kind(),
               state: None, state_observed: false, detail_complete: false, detail_reason: Some("decode_failed") },
    ]
}

pub open spec fn baseline_scopes() -> Seq<SScope> {
    seq![
        SScope { account: acct_a(), region: east(), kind: nat_kind(), complete: true },
        SScope { account: acct_b(), region: east(), kind: nat_kind(), complete: true },
        SScope { account: acct_b(), region: west(), kind: nat_kind(), complete: true },
    ]
}

pub open spec fn adverse_scopes() -> Seq<SScope> {
    seq![
        SScope { account: acct_a(), region: east(), kind: nat_kind(), complete: false },
        SScope { account: acct_b(), region: east(), kind: nat_kind(), complete: true },
        SScope { account: acct_b(), region: west(), kind: nat_kind(), complete: true },
    ]
}

pub open spec fn permuted_rows() -> Seq<SRow> {
    seq![baseline_rows()[2], baseline_rows()[0], baseline_rows()[3], baseline_rows()[1]]
}

pub open spec fn repeated_permuted_rows() -> Seq<SRow> {
    permuted_rows() ++ seq![baseline_rows()[0]]
}

fn baseline_report() -> (report: CoverageReport)
    ensures report.scopes().len() == 3
{
    let mut scopes: Vec<ScopeCoverage> = Vec::new();
    scopes.push(ScopeCoverage::new(
        AccountId { s: acct_a() },
        Region { s: east() },
        kind_nat(),
        ScopeStatus::Complete,
    ));
    scopes.push(ScopeCoverage::new(
        AccountId { s: acct_b() },
        Region { s: east() },
        kind_nat(),
        ScopeStatus::Complete,
    ));
    scopes.push(ScopeCoverage::new(
        AccountId { s: acct_b() },
        Region { s: west() },
        kind_nat(),
        ScopeStatus::Complete,
    ));
    report = CoverageReport { scopes };
    report
}

fn adverse_report() -> (report: CoverageReport)
    ensures report.scopes().len() == 3
{
    let mut scopes: Vec<ScopeCoverage> = Vec::new();
    scopes.push(ScopeCoverage::new(
        AccountId { s: acct_a() },
        Region { s: east() },
        kind_nat(),
        ScopeStatus::Unknown,
    ));
    scopes.push(ScopeCoverage::new(
        AccountId { s: acct_b() },
        Region { s: east() },
        kind_nat(),
        ScopeStatus::Complete,
    ));
    scopes.push(ScopeCoverage::new(
        AccountId { s: acct_b() },
        Region { s: west() },
        kind_nat(),
        ScopeStatus::Complete,
    ));
    report = CoverageReport { scopes };
    report
}

fn production_fold_baseline_admits_unfiltered()
    ensures production_decision::coverage_complete_by_scopes(&baseline_report(), subject_nat(), None, None) == true
    ensures spec_admitted(baseline_scopes(), None, None) == true
{
    let report = baseline_report();
    assert(production_decision::coverage_complete_by_scopes(&report, subject_nat(), None, None));
}

fn production_fold_adverse_matches_spec()
    ensures production_decision::coverage_complete_by_scopes(&adverse_report(), subject_nat(), None, None) == false
    ensures production_decision::coverage_complete_by_scopes(&adverse_report(), subject_nat(), Some(acct_a()), None) == false
    ensures production_decision::coverage_complete_by_scopes(&adverse_report(), subject_nat(), Some(acct_b()), None) == true
    ensures spec_admitted(adverse_scopes(), None, None) == false
    ensures spec_admitted(adverse_scopes(), Some(acct_a()), None) == false
    ensures spec_admitted(adverse_scopes(), Some(acct_b()), None) == true
{
    let report = adverse_report();
    assert(!production_decision::coverage_complete_by_scopes(&report, subject_nat(), None, None));
    assert(!production_decision::coverage_complete_by_scopes(&report, subject_nat(), Some(acct_a()), None));
    assert(production_decision::coverage_complete_by_scopes(&report, subject_nat(), Some(acct_b()), None));
}

fn kind_matching_is_exact()
    ensures production_decision::subject_kind_matches(subject_nat(), &kind_nat()) == true
    ensures production_decision::subject_kind_matches(subject_nat(), &kind_inst()) == false
    ensures production_decision::subject_kind_matches(subject_nat(), &kind_adjacent()) == false
    ensures production_decision::subject_kind_matches(subject_inst(), &kind_inst()) == true
{
    assert(production_decision::subject_kind_matches(subject_nat(), &kind_nat()));
    assert(!production_decision::subject_kind_matches(subject_nat(), &kind_inst()));
    assert(!production_decision::subject_kind_matches(subject_nat(), &kind_adjacent()));
    assert(production_decision::subject_kind_matches(subject_inst(), &kind_inst()));
}

fn identity_repeat_core_is_exact()
    ensures production_decision::identity_repeat_is_consistent(true, true) == true
    ensures production_decision::identity_repeat_is_consistent(true, false) == false
    ensures production_decision::identity_repeat_is_consistent(false, true) == true
    ensures production_decision::identity_repeat_is_consistent(false, false) == true
{
    assert(production_decision::identity_repeat_is_consistent(true, true));
    assert(!production_decision::identity_repeat_is_consistent(true, false));
    assert(production_decision::identity_repeat_is_consistent(false, true));
    assert(production_decision::identity_repeat_is_consistent(false, false));
}

fn coverage_boolean_core_is_exact()
    ensures production_decision::coverage_result_is_complete(true, true) == true
    ensures production_decision::coverage_result_is_complete(true, false) == false
    ensures production_decision::coverage_result_is_complete(false, true) == false
    ensures production_decision::coverage_result_is_complete(false, false) == false
    ensures production_decision::coverage_scope_result(true, true) == production_decision::coverage_result_is_complete(true, true)
    ensures production_decision::projection_is_safe(true, true, true, true, true) == true
    ensures production_decision::projection_is_safe(true, true, false, true, true) == false
{
    assert(production_decision::coverage_result_is_complete(true, true));
    assert(!production_decision::coverage_result_is_complete(true, false));
    assert(!production_decision::coverage_result_is_complete(false, true));
    assert(!production_decision::coverage_result_is_complete(false, false));
    assert(production_decision::projection_is_safe(true, true, true, true, true));
    assert(!production_decision::projection_is_safe(true, true, false, true, true));
}

fn baseline_published_rows_are_exact()
    ensures published(baseline_rows(), baseline_scopes(), None, None).len() == 4
    ensures count_account(baseline_rows(), acct_a()) == 2
    ensures count_account(baseline_rows(), acct_b()) == 2
    ensures count_region(baseline_rows(), east()) == 3
    ensures count_region(baseline_rows(), west()) == 1
    ensures count_state(baseline_rows(), acct_a(), east(), "available") == 1
    ensures count_state(baseline_rows(), acct_a(), east(), "pending") == 1
    ensures count_state(baseline_rows(), acct_b(), east(), "available") == 1
    ensures count_state(baseline_rows(), acct_b(), west(), "available") == 0
    ensures published(baseline_rows(), baseline_scopes(), None, None)[1].detail_complete == false
    ensures published(baseline_rows(), baseline_scopes(), None, None)[1].detail_reason == Some("truncated")
    ensures published(baseline_rows(), baseline_scopes(), None, None)[3].detail_reason == Some("decode_failed")
    ensures published(baseline_rows(), baseline_scopes(), None, None)[0].detail_complete == true
    ensures published(baseline_rows(), baseline_scopes(), None, None)[2].detail_complete == true
{
    let rows = baseline_rows();
    let scopes = baseline_scopes();
    let pub_rows = published(rows, scopes, None, None);
    assert(pub_rows.len() == 4);
    assert(count_account(rows, acct_a()) == 2);
    assert(count_account(rows, acct_b()) == 2);
    assert(count_region(rows, east()) == 3);
    assert(count_region(rows, west()) == 1);
    assert(count_state(rows, acct_a(), east(), "available") == 1);
    assert(count_state(rows, acct_a(), east(), "pending") == 1);
    assert(count_state(rows, acct_b(), east(), "available") == 1);
    assert(count_state(rows, acct_b(), west(), "available") == 0);
    assert(pub_rows[1].detail_complete == false);
    assert(pub_rows[1].detail_reason == Some("truncated"));
    assert(pub_rows[3].detail_reason == Some("decode_failed"));
    assert(pub_rows[0].detail_complete == true);
    assert(pub_rows[2].detail_complete == true);
}

fn adverse_unfiltered_publishes_nothing()
    ensures published(baseline_rows(), adverse_scopes(), None, None).len() == 0
    ensures spec_admitted(adverse_scopes(), None, None) == false
{
    assert(published(baseline_rows(), adverse_scopes(), None, None).len() == 0);
}

fn adverse_b_filter_publishes_only_b_without_zeros()
    ensures published(baseline_rows(), adverse_scopes(), Some(acct_b()), None).len() == 2
    ensures published(baseline_rows(), adverse_scopes(), Some(acct_b()), None)[0].account == acct_b()
    ensures published(baseline_rows(), adverse_scopes(), Some(acct_b()), None)[1].account == acct_b()
    ensures count_account(published(baseline_rows(), adverse_scopes(), Some(acct_b()), None), acct_a()) == 0
    ensures count_account(published(baseline_rows(), adverse_scopes(), Some(acct_b()), None), acct_b()) == 2
    ensures count_state(published(baseline_rows(), adverse_scopes(), Some(acct_b()), None), acct_b(), east(), "available") == 1
    ensures count_state(published(baseline_rows(), adverse_scopes(), Some(acct_b()), None), acct_a(), east(), "available") == 0
    ensures published(baseline_rows(), adverse_scopes(), Some(acct_b()), None)[1].detail_reason == Some("decode_failed")
{
    let pub_rows = published(baseline_rows(), adverse_scopes(), Some(acct_b()), None);
    assert(pub_rows.len() == 2);
    assert(pub_rows[0].account == acct_b());
    assert(pub_rows[1].account == acct_b());
    assert(count_account(pub_rows, acct_a()) == 0);
    assert(count_account(pub_rows, acct_b()) == 2);
    assert(count_state(pub_rows, acct_b(), east(), "available") == 1);
    assert(count_state(pub_rows, acct_a(), east(), "available") == 0);
    assert(pub_rows[1].detail_reason == Some("decode_failed"));
}

fn reorder_and_repeat_keep_exact_answers()
    ensures dedup_identical(repeated_permuted_rows()).len() == 4
    ensures count_account(dedup_identical(repeated_permuted_rows()), acct_a()) == 2
    ensures count_account(dedup_identical(repeated_permuted_rows()), acct_b()) == 2
    ensures count_region(dedup_identical(repeated_permuted_rows()), east()) == 3
    ensures count_region(dedup_identical(repeated_permuted_rows()), west()) == 1
    ensures production_decision::identity_repeat_is_consistent(true, true) == true
{
    let rows = repeated_permuted_rows();
    let deduped = dedup_identical(rows);
    assert(deduped.len() == 4);
    assert(count_account(deduped, acct_a()) == 2);
    assert(count_account(deduped, acct_b()) == 2);
    assert(count_region(deduped, east()) == 3);
    assert(count_region(deduped, west()) == 1);
}

}

fn main() {}