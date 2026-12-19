#![feature(proc_macro_hygiene)]
#![cfg_attr(not(inventory_verus), allow(dead_code))]
use vstd::prelude::*;
verus! {

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ScopeStatus { Complete, Missing }

pub struct ScopeCoverage {
    pub account_id: String,
    pub region: String,
    pub kind: String,
    pub status: ScopeStatus,
}

pub struct CoverageReport { pub scopes: [ScopeCoverage; 2] }

impl CoverageReport {
    pub fn new(scopes: [ScopeCoverage; 2]) -> Self { Self { scopes } }

    pub fn scopes(&self) -> &[ScopeCoverage] {
        &self.scopes
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    pub fn all_complete(&self, kind: &str) -> (matched: bool) {
        let mut matched = false;
        for scope in self.scopes() {
            if scope.kind == kind {
                matched = true;
                if scope.status != ScopeStatus::Complete {
                    return false;
                }
            }
        }
        matched
    }
}

pub fn lb_report() -> CoverageReport {
    CoverageReport::new([
        ScopeCoverage {
            account_id: String::from("111111111111"),
            region: String::from("us-east-1"),
            kind: String::from("AWS::ElasticLoadBalancing::LoadBalancer"),
            status: ScopeStatus::Complete,
        },
        ScopeCoverage {
            account_id: String::from("222222222222"),
            region: String::from("us-west-2"),
            kind: String::from("AWS::ElasticLoadBalancing::LoadBalancer"),
            status: ScopeStatus::Complete,
        },
    ])
}

} // verus!

fn main() {}
