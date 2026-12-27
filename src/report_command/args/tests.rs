#![allow(
    clippy::panic_in_result_fn,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test assertions and fixture arithmetic in fallible tests, as in the other command tests"
)]

use super::*;

fn raw<'a>(
    format: Format,
    output: &'a str,
    queries: &'a [String],
    history: bool,
) -> RawRequest<'a> {
    RawRequest {
        format,
        output: Path::new(output),
        source: if history {
            SourceArg::History(Path::new("history"), 0)
        } else {
            SourceArg::Database("DB")
        },
        account: None,
        queries,
    }
}

fn refused(result: Result<Request, ArgError>) -> Option<Reason> {
    match result {
        Err(ArgError::Refused(refusal)) => Some(refusal.reason),
        _ => None,
    }
}

#[test]
fn output_must_name_a_new_entry_with_the_formats_extension() {
    assert_eq!(
        output(Path::new("out/report.json"), Format::Json),
        Ok(Output {
            parent: PathBuf::from("out"),
            name: "report.json".to_owned()
        })
    );
    assert_eq!(
        output(Path::new("r.pdf"), Format::Pdf).map(|output| output.parent),
        Ok(PathBuf::from("."))
    );
    assert_eq!(
        output(Path::new("/tmp/bundle"), Format::Csv).map(|output| output.name),
        Ok("bundle".to_owned())
    );
    assert_eq!(
        output(Path::new("out/bundle/"), Format::Csv),
        Ok(Output {
            parent: PathBuf::from("out"),
            name: "bundle".to_owned()
        })
    );
    assert_eq!(
        output(Path::new("./out/./r.json"), Format::Json).map(|output| output.name),
        Ok("r.json".to_owned())
    );
    for (path, format) in [
        ("r.pdf", Format::Json),
        ("r.json/", Format::Json),
        ("r.json/.", Format::Json),
        ("out/r.pdf//", Format::Pdf),
        ("out/r.pdf/./", Format::Pdf),
        ("r", Format::Json),
        ("r.json", Format::Pdf),
        ("bundle.csv", Format::Csv),
        ("bundle.json", Format::Csv),
        ("out/..", Format::Csv),
        ("/", Format::Json),
        ("", Format::Json),
    ] {
        assert!(
            output(Path::new(path), format).is_err(),
            "{path} {format:?}"
        );
    }
}

#[test]
fn only_canonical_library_ids_other_than_missing_details_are_queries() {
    let target = query_target("Q11").map_err(|refusal| refusal.reason);
    assert_eq!(
        target,
        Ok(QueryTarget {
            id: 11,
            subject: Subject::Instances,
            question: Question::Identifiers
        })
    );
    assert_eq!(
        query_target("Q204").map(|target| target.question),
        Ok(Question::ByState)
    );
    for selector in [
        "Q1",
        "Q2",
        "Q15",
        "Q205",
        "Q10",
        "Q16",
        "Q206",
        "Q011",
        "11",
        "q11",
        "",
        "ailib01.identifiers",
    ] {
        assert_eq!(
            query_target(selector).map_err(|refusal| refusal.reason),
            Err(Reason::InvalidQuery),
            "{selector}"
        );
    }
}

#[test]
fn refusals_come_in_the_models_order() {
    let invalid = vec!["Q11".to_owned(), "Q1".to_owned()];
    assert_eq!(
        refused(check_request(&raw(Format::Json, "r.json", &invalid, true))),
        Some(Reason::InvalidQuery)
    );
    let many = (1..=17).map(|pack| format!("Q{pack}1")).collect::<Vec<_>>();
    assert_eq!(
        refused(check_request(&raw(Format::Json, "r.json", &many, true))),
        Some(Reason::TooManyQueries)
    );
    let mut many_with_invalid = many.clone();
    many_with_invalid.push("Q15".to_owned());
    assert_eq!(
        refused(check_request(&raw(
            Format::Json,
            "r.json",
            &many_with_invalid,
            false
        ))),
        Some(Reason::InvalidQuery)
    );
    let sixteen = (1..=16).map(|pack| format!("Q{pack}1")).collect::<Vec<_>>();
    assert_eq!(
        refused(check_request(&raw(Format::Json, "r.json", &sixteen, true))),
        Some(Reason::QueryNeedsDatabase)
    );
    let accepted = check_request(&raw(Format::Json, "r.json", &sixteen, false));
    assert_eq!(accepted.map(|request| request.queries.len()), Ok(16));
    let none: Vec<String> = Vec::new();
    assert!(check_request(&raw(Format::Csv, "bundle", &none, true)).is_ok());
}

#[test]
fn repeated_ids_count_once_in_first_position() {
    let queries = ["Q12", "Q11", "Q12"].map(str::to_owned);
    let request = check_request(&raw(Format::Pdf, "r.pdf", &queries, false));
    assert_eq!(
        request.map(|request| request
            .queries
            .iter()
            .map(|target| target.id)
            .collect::<Vec<_>>()),
        Ok(vec![12, 11])
    );
    let mut seventeen = (1..=16).map(|pack| format!("Q{pack}1")).collect::<Vec<_>>();
    seventeen.push("Q11".to_owned());
    assert!(check_request(&raw(Format::Json, "r.json", &seventeen, false)).is_ok());
}

#[test]
fn syntax_errors_are_usage_errors_before_any_refusal() {
    let invalid = vec!["Q1".to_owned()];
    assert!(matches!(
        check_request(&raw(Format::Json, "r.pdf", &invalid, true)),
        Err(ArgError::Usage(_))
    ));
    let none: Vec<String> = Vec::new();
    let mut bad_account = raw(Format::Json, "r.json", &none, false);
    bad_account.account = Some("not-an-account");
    assert!(matches!(
        check_request(&bad_account),
        Err(ArgError::Usage(_))
    ));
    let mut good_account = raw(Format::Json, "r.json", &none, false);
    good_account.account = Some("111111111111");
    assert_eq!(
        check_request(&good_account)
            .map(|request| request.account.map(|account| account.as_str().to_owned())),
        Ok(Some("111111111111".to_owned()))
    );
}

/// A name the publisher never accepts is an argument error before anything
/// is read, not an `io_failed` after the whole report was built.
#[test]
fn output_names_the_publisher_rejects_are_argument_errors() {
    for (path, format) in [
        ("con.json", Format::Json),
        ("out/a:b.json", Format::Json),
        ("a\\b.pdf", Format::Pdf),
        ("a?.pdf", Format::Pdf),
        ("NUL", Format::Csv),
        ("a:b", Format::Csv),
        ("bundle ", Format::Csv),
        ("a\nb", Format::Csv),
    ] {
        assert!(
            output(Path::new(path), format).is_err(),
            "{path:?} {format:?}"
        );
    }
}

/// A Linux directory entry holds at most 255 bytes. A longer name could only
/// fail when the finished report is published.
#[test]
fn an_output_name_over_255_bytes_is_an_argument_error() {
    let json = |stem: String| output(Path::new(&format!("out/{stem}.json")), Format::Json);
    assert!(json("a".repeat(250)).is_ok());
    assert!(json("a".repeat(251)).is_err());
    // 126 characters, 252 bytes: the limit counts bytes.
    assert!(json("é".repeat(126)).is_err());
    assert!(output(Path::new(&"b".repeat(255)), Format::Csv).is_ok());
    assert!(output(Path::new(&"b".repeat(256)), Format::Csv).is_err());
}
