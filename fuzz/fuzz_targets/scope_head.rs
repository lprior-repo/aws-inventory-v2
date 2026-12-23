#![no_main]
#![forbid(unsafe_code)]

//! Fuzzes `decode_scope_head`, the decoder of stored scope keys (untrusted
//! PostgreSQL bytes): it never panics, a decoded head is exactly the bytes
//! the engine's encoder writes for it followed by its parent flag, and the
//! read's filter selects a head by its own fields.

use inventory_core::inventory::page_charge::put_scope_text;
use inventory_read::pg::{ScopeOutcomeFilter, decode_scope_head, head_matches};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(head) = decode_scope_head(data) else {
        return;
    };
    let mut encoded = Vec::new();
    for part in [
        head.account.as_str(),
        head.region.as_str(),
        head.service.as_str(),
        head.operation.as_str(),
    ] {
        assert!(put_scope_text(&mut encoded, part).is_ok());
    }
    encoded.push(u8::from(head.has_parent));
    assert!(
        data.starts_with(&encoded),
        "decoded head is not the key's prefix"
    );
    let operations = [(head.service.clone(), head.operation.clone())];
    let own = ScopeOutcomeFilter {
        account: Some(&head.account),
        region: Some(&head.region),
        operations: &operations,
        roots_only: !head.has_parent,
    };
    assert!(head_matches(&head, &own));
    assert!(head_matches(&head, &ScopeOutcomeFilter::default()));
    assert_eq!(
        head_matches(
            &head,
            &ScopeOutcomeFilter {
                roots_only: true,
                ..ScopeOutcomeFilter::default()
            }
        ),
        !head.has_parent
    );
});
