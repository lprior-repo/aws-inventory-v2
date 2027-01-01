#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::{CloudKeyError, PageBody, key_from_parts, parse_azure_graph_page};
use libfuzzer_sys::fuzz_target;

const SUBSCRIPTION: &str = "6f1c2a3e-0000-4000-8000-000000000001";
const MAX_FUZZ_BYTES: usize = 1_048_576;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_FUZZ_BYTES {
        return;
    }
    let page = parse_azure_graph_page(SUBSCRIPTION, data);
    match page.rows {
        PageBody::Malformed => {}
        PageBody::Rows(rows) => {
            assert!(rows.len() <= 1_000);
            for row in rows {
                let key = key_from_parts(
                    Some("azure"),
                    SUBSCRIPTION,
                    &row.location,
                    &row.kind,
                    &row.id,
                );
                assert!(matches!(
                    key,
                    Ok(_) | Err(CloudKeyError::Location | CloudKeyError::Kind | CloudKeyError::Id)
                ));
            }
        }
    }
});
