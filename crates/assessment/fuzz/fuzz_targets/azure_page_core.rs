#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::{AzurePage, CloudKeyError, NativeRow, PageBody, plan_azure};
use inventory_core::inventory::ScopeOutcome;
use libfuzzer_sys::fuzz_target;
use std::num::NonZeroU16;

const SCOPE: &str = "6f1c2a3e-0000-4000-8000-000000000001";
const MAX_INPUT_BYTES: usize = 65_536;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }
    let selector = match data.first() {
        Some(value) => *value,
        None => 0,
    };
    let token = match selector % 5 {
        0 => None,
        1 => Some(String::new()),
        2 => Some(String::from("opaque")),
        3 => Some("x".repeat(4097)),
        _ => Some(
            String::from_utf8_lossy(match data.get(1..) {
                Some(payload) => payload,
                None => &[],
            })
            .into_owned(),
        ),
    };
    let row = NativeRow {
        location: String::from("eastus"),
        kind: String::from("Microsoft.Compute/virtualMachines"),
        id: String::from_utf8_lossy(data).into_owned(),
    };
    let page = AzurePage {
        subscription: String::from(SCOPE),
        skip_token: token,
        rows: PageBody::Rows(vec![row]),
    };
    let selected = vec![String::from(SCOPE)];
    let coverage = plan_azure(&selected, &[page], NonZeroU16::MIN);
    assert!(coverage.rows.len() <= 1);
    assert!(matches!(
        coverage.scopes.get(SCOPE),
        Some(ScopeOutcome::Failed | ScopeOutcome::Partial | ScopeOutcome::Complete)
    ));
    if coverage.rows.is_empty() {
        assert!(!coverage.is_complete());
    } else {
        assert!(matches!(coverage.errors.as_slice(), []));
        assert!(
            coverage.is_complete() || coverage.scopes.get(SCOPE) == Some(&ScopeOutcome::Partial)
        );
    }
    assert!(coverage.errors.iter().all(|(_, error)| matches!(
        error,
        CloudKeyError::TokenEmpty
            | CloudKeyError::TokenCycle
            | CloudKeyError::TokenTooLong
            | CloudKeyError::Location
            | CloudKeyError::Kind
            | CloudKeyError::Id
            | CloudKeyError::RowShape
            | CloudKeyError::ScopeMismatch
    )));
});
