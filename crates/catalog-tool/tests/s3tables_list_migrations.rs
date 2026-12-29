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
fn given_table_migrations_when_compiled_then_bucket_arn_binds_to_list_buckets() -> TestResult {
    fixture::verify(Case {
        service: "s3tables",
        date: "2018-05-10",
        operation: "ListTableMigrations",
        parent: "ListTableBuckets",
        input: "tableBucketARN",
        output: "arn",
    })
}
