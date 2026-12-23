#![no_main]
#![forbid(unsafe_code)]

//! Fuzzes the query selector and filter parsing of `aws-inventory query` and
//! MCP `named_query` (untrusted command-line and JSON-RPC text): resolution
//! never panics, never falls back (an answer names exactly the selector's
//! query), and a filter that passes the checks is the value given.

#[allow(
    dead_code,
    reason = "the binary uses every item; this target uses some"
)]
#[path = "../../src/query_command"]
mod query_command {
    pub mod decision;
    pub mod select;
}

use inventory_assessment::query::{
    library::{InventoryLibrary, inventory_snapshot_schema},
    q03::SnapshotSchema,
    q07, q08,
};
use libfuzzer_sys::fuzz_target;
use query_command::select::{self, Surface, Target};
use std::sync::LazyLock;

/// The bundled catalog and the library, built once for the process.
static LOCAL: LazyLock<Option<q08::LocalQueryCatalog>> =
    LazyLock::new(|| q08::LocalQueryCatalog::bundled().ok());
static SCHEMA: LazyLock<Option<SnapshotSchema>> =
    LazyLock::new(|| inventory_snapshot_schema().ok());
static LIBRARY: LazyLock<Option<InventoryLibrary<'static>>> = LazyLock::new(|| {
    SCHEMA
        .as_ref()
        .and_then(|schema| InventoryLibrary::new(schema).ok())
});

fn parts(data: &[u8]) -> Option<(&str, Option<&str>, Option<&str>)> {
    let text = std::str::from_utf8(data).ok()?;
    let mut fields = text.splitn(3, '\u{1f}');
    let selector = fields.next()?;
    Some((selector, fields.next(), fields.next()))
}

fuzz_target!(|data: &[u8]| {
    let (Some(local), Some(library)) = (LOCAL.as_ref(), LIBRARY.as_ref()) else {
        return;
    };
    let Some((selector, account, region)) = parts(data) else {
        return;
    };
    let bundled = local.query_catalog();
    let definitions = || {
        bundled
            .definitions()
            .iter()
            .chain(library.packs().iter().flat_map(|pack| pack.definitions()))
    };
    let directory = select::Directory::new(definitions());
    let known = definitions()
        .map(|definition| (definition.name(), definition.id().get()))
        .collect::<Vec<_>>();
    for surface in [Surface::Cli, Surface::Mcp] {
        let Ok(target) = select::resolve(surface, selector, &directory) else {
            continue;
        };
        let id = match target {
            Target::Bundled(id) => id.get(),
            Target::Library(subject, question) => question.id_value(subject),
        };
        let exact = known.iter().any(|(name, value)| {
            *value == id
                && (q07::QueryId::new(id).is_ok_and(|id| id.to_string() == selector)
                    || (surface == Surface::Cli && *name == selector))
        });
        assert!(exact, "{selector:?} resolved to Q{id}");
        if let Target::Library(subject, question) = target {
            for database in [false, true] {
                match select::check_request(subject, question, database, account, region) {
                    Ok(request) => {
                        assert!(database);
                        assert_eq!(
                            request.account.as_ref().map(|value| value.as_str()),
                            account
                        );
                        assert_eq!(request.region.as_ref().map(|value| value.as_str()), region);
                    }
                    Err(reason) => assert!(
                        !database || reason.as_str() == "invalid_filter",
                        "{reason:?}"
                    ),
                }
            }
        }
    }
});
