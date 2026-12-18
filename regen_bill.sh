#!/usr/bin/env bash
set -e
cd /home/lewis/src/isoloated/ship.Tde3c6v7/land-aib141850
ASSESS=crates/assessment/src

# 1. strip real sources into harness copies
python3 strip_thiserror.py

# 2. proof_source_identity.rs: point BillError at harness bill_file, keep sha2 at crate root
python3 - "$ASSESS/finance/bill/source_identity.rs" <<'PY'
import sys
s=open(sys.argv[1]).read()
s=s.replace('use super::BillError;','use crate::bill_file::BillError;')
s=s.replace('use sha2::{Digest, Sha256};','use crate::sha2::{Digest, Sha256};')
open('proof_source_identity.rs','w').write(s)
PY

# 3. proof_bill.rs: re-add #[path] submodules + From impls the thiserror strip removed
python3 - <<'PY'
s=open('proof_bill.rs').read()
s=s.replace("mod decision;\nmod source_identity;",
            '#[path = "crates/assessment/src/finance/bill/decision.rs"]\nmod decision;\n#[path = "proof_source_identity.rs"]\nmod source_identity;',1)
anchor="pub type BillingError<'a> = BillError<'a>;"
impls=anchor+"""
impl<'a> From<crate::finance::cur2_adapter::Cur2AdapterError> for BillError<'a> {
    fn from(e: crate::finance::cur2_adapter::Cur2AdapterError) -> Self { BillError::Cur2Adapter(e) }
}
impl<'a> From<crate::prices::p01::PriceError> for BillError<'a> {
    fn from(e: crate::prices::p01::PriceError) -> Self { BillError::Amount(e) }
}"""
assert anchor in s, "BillingError anchor missing"
s=s.replace(anchor, impls, 1)
# external_type_specification for BillError (thiserror strip removed verus awareness)
ext=anchor+"""
#[verifier::external_type_specification]
pub struct ExBillError<'a>(crate::bill_file::BillError<'a>);"""
s=s.replace(anchor, ext, 1)
# assume_specification block inside verus! for external fns/methods verus specs call
vb="verus! {"
assume=vb+"""
    pub assume_specification<'rows, 'data> [crate::bill_file::duplicate_file_id] (_0: &[crate::bill_file::BillFile<'rows, 'data>]) -> std::result::Result<std::option::Option<&'rows str>, crate::bill_file::BillError<'rows>>;
    pub assume_specification<'rows, 'data> [crate::bill_file::collect_source_evidence] (_0: &[crate::bill_file::BillFile<'rows, 'data>], _1: usize) -> std::result::Result<(std::vec::Vec<crate::bill_file::BillSourceEvidence>, std::vec::Vec<usize>), crate::bill_file::BillError<'rows>>;
    pub assume_specification<'a> [crate::cur2_adapter_file::Cur2Line::<'a>::currency] (_0: crate::cur2_adapter_file::Cur2Line<'a>) -> crate::prices_p01_file::Currency;
    pub assume_specification<F> [std::cmp::Ordering::then_with] (_0: std::cmp::Ordering, _1: F) -> std::cmp::Ordering
    where
        F: std::ops::FnOnce() -> std::cmp::Ordering;
    pub assume_specification<'a> [crate::bill_file::validate_file_id] (_0: &'a str) -> std::result::Result<(), crate::bill_file::BillError<'a>>;
    pub assume_specification [crate::bill_file::compare_contributions] (_0: &crate::bill_file::BillContribution<'_>, _1: &crate::bill_file::BillContribution<'_>) -> std::cmp::Ordering;
    pub assume_specification<'a> [crate::bill_file::BillContribution::<'a>::key] (_0: crate::bill_file::BillContribution<'a>) -> crate::bill_file::BillKey<'a>;
    pub assume_specification<'a> [crate::bill_file::BillContribution::<'a>::amount] (_0: crate::bill_file::BillContribution<'a>) -> crate::prices_p01_file::Money;"""
assert vb in s, "verus! anchor missing"
s=s.replace(vb, assume, 1)
open('proof_bill.rs','w').write(s)
print("proof_bill.rs patched")
PY

# 4. proof_cur2_adapter.rs: re-add #[path] submodules + RegionId import
python3 - <<'PY'
s=open('proof_cur2_adapter.rs').read()
s=s.replace("mod decision;\nmod pipeline;",
            '#[path = "crates/assessment/src/finance/cur2_adapter/decision.rs"]\nmod decision;\n#[path = "crates/assessment/src/finance/cur2_adapter/pipeline.rs"]\nmod pipeline;',1)
# RegionId used in reservation mod via `use inventory_core::inventory::RegionId;`
s=s.replace("use inventory_core::inventory::RegionId;",
            "use crate::inventory_core::inventory::RegionId;",1)
open('proof_cur2_adapter.rs','w').write(s)
print("proof_cur2_adapter.rs patched")
PY

echo "=== regen complete ==="