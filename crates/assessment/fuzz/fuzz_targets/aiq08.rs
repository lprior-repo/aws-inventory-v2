#![no_main]

use inventory_assessment::query::q08;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    if input.len() > 64 {
        return;
    }
    if let Ok(text) = std::str::from_utf8(input) {
        let catalog = match q08::LocalQueryCatalog::bundled() {
            Ok(catalog) => catalog,
            Err(_) => return,
        };
        let resolved_name = catalog
            .resolve_name(text)
            .ok()
            .map(|query| query.id().get());
        let expected_name = match text {
            "sample_resources" => Some(1),
            "sample_resource_locations" => Some(2),
            _ => None,
        };
        assert_eq!(resolved_name, expected_name);
        let dispatched = catalog
            .resolve_selector(text)
            .ok()
            .map(|query| query.id().get());
        let expected_dispatch = match text {
            "sample_resources" | "Q1" => Some(1),
            "sample_resource_locations" | "Q2" => Some(2),
            _ => None,
        };
        assert_eq!(dispatched, expected_dispatch);
        if let Ok(id) = q08::parse_query_id(text) {
            let canonical = id.to_string();
            assert_eq!(
                q08::parse_query_id(&canonical).map(|parsed| parsed.get()),
                Ok(id.get())
            );
        }
    }
});
