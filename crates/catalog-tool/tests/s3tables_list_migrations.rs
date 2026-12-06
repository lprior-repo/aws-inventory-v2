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
