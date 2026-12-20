#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;
macro_rules! account_decisions {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

account_decisions! {
    pub const MAX_ACCOUNT_SCOPES: usize = 16_384;
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AccountCoverage {
    #[cfg_attr(flux, flux::variant(AccountCoverage[0]))]
    Complete,
    #[cfg_attr(flux, flux::variant(AccountCoverage[1]))]
    Incomplete,
    #[cfg_attr(flux, flux::variant(AccountCoverage[2]))]
    Unobserved,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(member => ensures member == (candidate@ == account@)))]
pub(crate) fn belongs_to_account(candidate: &str, account: &str) -> bool {
    let candidate_bytes = candidate.as_bytes();
    let account_bytes = account.as_bytes();
    if candidate_bytes.len() != account_bytes.len() {
        #[cfg(inventory_verus)]
        proof! {
            vstd::utf8::encode_utf8_valid_utf8(candidate@);
            vstd::utf8::encode_utf8_valid_utf8(account@);
            assert(candidate.spec_bytes() != account.spec_bytes());
            assert(candidate@ != account@);
        }
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= candidate_bytes.len(),
            candidate_bytes.len() == account_bytes.len(),
            forall|i: int| 0 <= i < index ==> candidate_bytes@[i] == account_bytes@[i],
            candidate_bytes@ =~= candidate.spec_bytes(),
            account_bytes@ =~= account.spec_bytes(),
        decreases candidate_bytes.len() - index,
    ))]
    while index < candidate_bytes.len() {
        if candidate_bytes.get(index) != account_bytes.get(index) {
            #[cfg(inventory_verus)]
            proof! {
                assert(candidate_bytes[index as int] != account_bytes[index as int]);
                assert(candidate_bytes@ != account_bytes@);
                assert(candidate.spec_bytes() != account.spec_bytes());
                assert(candidate@ != account@);
            }
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        vstd::utf8::encode_utf8_valid_utf8(candidate@);
        assert(candidate.spec_bytes() =~= account.spec_bytes());
        vstd::utf8::decode_utf8_encode_utf8(candidate.spec_bytes());
        assert(vstd::utf8::decode_utf8(vstd::utf8::encode_utf8(candidate@))
            == vstd::utf8::decode_utf8(vstd::utf8::encode_utf8(account@)));
        vstd::utf8::encode_utf8_decode_utf8(candidate@);
        vstd::utf8::encode_utf8_decode_utf8(account@);
        assert(candidate@ == account@);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(scopes: usize) -> bool[scopes <= 16384]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (scopes <= 16384)))]
pub(crate) fn scopes_admitted(scopes: usize) -> bool {
    scopes <= MAX_ACCOUNT_SCOPES
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn account_coverage_spec(
    account_complete: bool,
    account_observed: bool,
    graph_complete: bool,
    incomplete_scopes: usize,
) -> AccountCoverage {
    if !account_observed {
        AccountCoverage::Unobserved
    } else if account_complete && graph_complete && incomplete_scopes == 0 {
        AccountCoverage::Complete
    } else {
        AccountCoverage::Incomplete
    }
}

} // verus!
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(account_complete: bool, account_observed: bool, graph_complete: bool, incomplete_scopes: usize) -> bool[
        account_observed && account_complete && graph_complete && incomplete_scopes == 0
    ])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(complete => ensures
        complete == (account_observed && account_complete && graph_complete && incomplete_scopes == 0)
    )
)]
pub(crate) fn coverage_is_complete(
    account_complete: bool,
    account_observed: bool,
    graph_complete: bool,
    incomplete_scopes: usize,
) -> bool {
    account_observed && account_complete && graph_complete && incomplete_scopes == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(account_complete: bool, account_observed: bool, graph_complete: bool, incomplete_scopes: usize) -> AccountCoverage[
        if !account_observed { 2 }
        else if account_complete && graph_complete && incomplete_scopes == 0 { 0 }
        else { 1 }
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == account_coverage_spec(account_complete, account_observed, graph_complete, incomplete_scopes)
))]
pub(crate) fn account_coverage(
    account_complete: bool,
    account_observed: bool,
    graph_complete: bool,
    incomplete_scopes: usize,
) -> AccountCoverage {
    if !account_observed {
        AccountCoverage::Unobserved
    } else if coverage_is_complete(
        account_complete,
        account_observed,
        graph_complete,
        incomplete_scopes,
    ) {
        AccountCoverage::Complete
    } else {
        AccountCoverage::Incomplete
    }
}

#[cfg(inventory_verus)]
verus! {

proof fn unobserved_account_stays_unobserved(
    account_complete: bool,
    graph_complete: bool,
    incomplete_scopes: usize,
)
    ensures
        account_coverage_spec(account_complete, false, graph_complete, incomplete_scopes)
            == AccountCoverage::Unobserved,
{
    assert(account_coverage_spec(account_complete, false, graph_complete, incomplete_scopes)
        == AccountCoverage::Unobserved);
}

proof fn complete_empty_account_is_complete()
    ensures
        account_coverage_spec(true, true, true, 0) == AccountCoverage::Complete,
{
    assert(true && true && true && 0usize == 0);
    assert(account_coverage_spec(true, true, true, 0) == AccountCoverage::Complete);
}

proof fn incomplete_child_coverage_stays_incomplete(
    account_complete: bool,
    graph_complete: bool,
    incomplete_scopes: usize,
)
    requires
        incomplete_scopes > 0,
    ensures
        account_coverage_spec(account_complete, true, graph_complete, incomplete_scopes)
            == AccountCoverage::Incomplete,
{
    assert(!(account_complete && true && graph_complete && incomplete_scopes == 0));
    assert(account_coverage_spec(account_complete, true, graph_complete, incomplete_scopes)
        == AccountCoverage::Incomplete);
}

proof fn partial_graph_stays_incomplete(account_complete: bool, incomplete_scopes: usize)
    ensures
        account_coverage_spec(account_complete, true, false, incomplete_scopes)
            == AccountCoverage::Incomplete,
{
    assert(!(account_complete && true && false && incomplete_scopes == 0));
    assert(account_coverage_spec(account_complete, true, false, incomplete_scopes)
        == AccountCoverage::Incomplete);
}

} // verus!
