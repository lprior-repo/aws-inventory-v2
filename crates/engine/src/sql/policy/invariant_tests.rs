use super::{MAX_SQL_BYTES, SqlDomainError, validate};

const ACCEPTED: &[&str] = &[
    "select 1",
    "with t as (select 1) select * from t",
    "values (1), (2)",
    "explain select 1",
    "table users",
    "show all",
    "select ';' -- insert; drop table users\n",
    "select 'it''s a ''drop''; string' /* delete /* nested */ still */ ;",
    "select $tag$; drop table users; $tag$ as payload",
    "select \"insert\"\"update\" from t",
    "select e'\\';drop;' from t",
];

const INVALID_INPUT: &str = "empty, oversized, or NUL-containing SQL";
const UNTERMINATED: &str = "unterminated SQL literal or comment";

fn assert_denied(query: &str, expected: &str) {
    assert!(
        matches!(validate(query), Err(SqlDomainError::QueryDenied(reason)) if reason == expected),
        "expected {expected}: {query}"
    );
}

#[test]
fn accepts_read_only_sql_with_inert_literals_and_comments() -> Result<(), SqlDomainError> {
    for query in ACCEPTED {
        validate(query)?;
    }
    Ok(())
}

#[test]
fn denies_writes_control_functions_and_broken_lexing() {
    for (query, reason) in [
        ("", INVALID_INPUT),
        ("select 1\0", INVALID_INPUT),
        (
            "select 1; select 2",
            "multiple SQL statements are forbidden",
        ),
        (
            "insert into t values (1)",
            "only SELECT, WITH, VALUES, EXPLAIN, TABLE or SHOW queries are permitted",
        ),
        (
            "WITH x AS (select 1) DELETE FROM x",
            "data-modifying SQL keywords are forbidden",
        ),
        (
            "select pg_advisory_lock(1)",
            "advisory locks and backend control functions are forbidden",
        ),
        (
            "select dblink_exec('select 1')",
            "SQL-executing functions are forbidden",
        ),
        (
            "select set_config('a', 'b', true)",
            "session configuration functions are forbidden",
        ),
        (
            "select u&\"x\"",
            "Unicode-escaped SQL identifiers are forbidden",
        ),
        ("select 'unterminated", UNTERMINATED),
        ("select /* unterminated", UNTERMINATED),
        ("select $tag$ unterminated", UNTERMINATED),
    ] {
        assert_denied(query, reason);
    }
}

#[test]
fn size_limit_boundary_is_exact() -> Result<(), SqlDomainError> {
    let padding = MAX_SQL_BYTES.saturating_sub("select ".len());
    let boundary = format!("select {}", "a".repeat(padding));
    assert_eq!(boundary.len(), MAX_SQL_BYTES);
    validate(&boundary)?;
    let oversized = format!("select {}", "a".repeat(padding + 1));
    assert_eq!(oversized.len(), MAX_SQL_BYTES + 1);
    assert_denied(&oversized, INVALID_INPUT);
    Ok(())
}

#[test]
fn comments_and_quoted_names_preserve_statement_boundaries() -> Result<(), SqlDomainError> {
    validate("/* outer /* inner */ */ SeLeCt $$; pg_notify$$; -- tail")?;
    assert_denied(
        "select 1; -- tail\rselect 2",
        "multiple SQL statements are forbidden",
    );
    assert_denied(
        "select pg_catalog.\"PG_NOTIFY\"('a','b')",
        "notification and logical message functions are forbidden",
    );
    assert_denied("select /* outer /* inner */", UNTERMINATED);
    assert_denied("select $tag$payload$TAG$", UNTERMINATED);
    Ok(())
}
