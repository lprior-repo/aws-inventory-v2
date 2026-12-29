#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "support/required_parent.rs"]
mod fixture;
use fixture::{Case, TestResult};

#[test]
fn given_mapped_resources_when_compiled_then_stream_arn_is_required() -> TestResult {
    fixture::verify(Case {
        service: "kinesis-video",
        date: "2017-09-30",
        operation: "DescribeMappedResourceConfiguration",
        parent: "ListStreams",
        input: "StreamARN",
        output: "StreamARN",
    })
}
