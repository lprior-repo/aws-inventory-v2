#![no_main]
#![forbid(unsafe_code)]

//! Fuzzes the argument checks of `aws-inventory report` (untrusted command
//! line text): `check_request` never panics; an accepted request has at most
//! 16 distinct library queries, none a bundled sample or `missing_details`,
//! none with a `.snap` source; `--output` carries the format's extension;
//! and refusals come in the model's order.

#[allow(
    dead_code,
    reason = "the binary uses every item; this target uses some"
)]
#[path = "../../src/query_command"]
mod query_command {
    pub mod decision;
    pub mod select;
}

#[allow(
    dead_code,
    reason = "the binary uses every item; this target uses some"
)]
#[path = "../../src/report_command"]
mod report_command {
    pub mod args;
    pub mod decision;
}

use inventory_assessment::query::library::Question;
use libfuzzer_sys::fuzz_target;
use report_command::args::{ArgError, Format, RawRequest, SourceArg, check_request, extension};
use report_command::decision::{MAX_QUERIES, Reason};
use std::path::Path;

fuzz_target!(|data: &[u8]| {
    let Some((&control, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let mut fields = text.split('\u{1f}');
    let output = fields.next().unwrap_or_default();
    let account = fields.next().filter(|_| control & 0x10 != 0);
    let queries: Vec<String> = fields.map(str::to_owned).collect();
    let format = match control % 3 {
        0 => Format::Json,
        1 => Format::Csv,
        _ => Format::Pdf,
    };
    let history = control & 0x20 != 0;
    let raw = RawRequest {
        format,
        output: Path::new(output),
        source: if history {
            SourceArg::History(Path::new("dir"), 0)
        } else {
            SourceArg::Database("ENV")
        },
        account,
        queries: &queries,
    };
    match check_request(&raw) {
        Ok(request) => {
            assert!(request.queries.len() <= MAX_QUERIES);
            assert!(!history || request.queries.is_empty());
            for (index, target) in request.queries.iter().enumerate() {
                assert!(target.question != Question::MissingDetails);
                assert!(queries.contains(&format!("Q{}", target.id)));
                assert!(!request.queries[..index].contains(target));
            }
            let named = Path::new(&request.output.name);
            assert_eq!(
                named.extension().and_then(|value| value.to_str()),
                extension(format)
            );
            assert_eq!(request.account.is_some(), account.is_some());
        }
        Err(ArgError::Refused(refusal)) => {
            assert!(matches!(
                refusal.reason,
                Reason::InvalidQuery | Reason::TooManyQueries | Reason::QueryNeedsDatabase
            ));
            if refusal.reason != Reason::InvalidQuery {
                // Every id was valid: invalid_query comes first.
                assert!(
                    queries
                        .iter()
                        .all(|query| report_command::args::query_target(query).is_ok())
                );
            }
            if refusal.reason == Reason::QueryNeedsDatabase {
                assert!(history && !queries.is_empty());
            }
        }
        Err(ArgError::Usage(message)) => assert!(!message.is_empty()),
    }
});
