use super::summary::SweepLines;
use crate::error::BenchResult;

pub(super) fn check(cold: &SweepLines, wall_ms: u64, admitted: Option<u64>) -> BenchResult {
    if wall_ms == 0 || wall_ms >= 12_000 {
        return Err(format!("cold wall time {wall_ms} ms outside (0, 12000)").into());
    }
    let scopes = cold.get("scopes")?;
    if scopes == 0 || cold.get("complete")? != scopes {
        return Err(format!("incomplete coverage of {scopes} scopes").into());
    }
    for key in [
        "partial",
        "inaccessible",
        "unsupported",
        "failed",
        "unobserved",
        "work_remaining",
        "child_requests_skipped",
    ] {
        let count = cold.get(key)?;
        if count != 0 {
            return Err(format!("{key}={count}").into());
        }
    }
    let requests = admitted.ok_or("missing ten-second proxy observation")?;
    if requests < 24_510 {
        return Err(format!("only {requests} admissions in ten seconds").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sweep::summary::{parse, tests::valid};

    fn without_key(text: &str, key: &str) -> String {
        text.lines()
            .map(|line| {
                line.split_whitespace()
                    .filter(|field| {
                        field
                            .split_once('=')
                            .is_none_or(|(field_key, _)| field_key != key)
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn every_run_requires_complete_coverage_and_a_measured_window() -> BenchResult {
        let text = valid()
            .replace("=1 ", "=0 ")
            .replace(" scopes=0", " scopes=1")
            .replace(" complete=0", " complete=1")
            .replace("work_remaining=1", "work_remaining=0");
        let good = parse(&text)?;
        check(&good, 11_999, Some(24_510))?;
        for (elapsed, count) in [
            (0, Some(24_510)),
            (12_000, Some(24_510)),
            (11_000, Some(24_509)),
            (1, None),
        ] {
            assert!(check(&good, elapsed, count).is_err());
        }
        for key in [
            "partial",
            "inaccessible",
            "unsupported",
            "failed",
            "unobserved",
            "work_remaining",
            "child_requests_skipped",
        ] {
            let bad = parse(&text.replace(&format!("{key}=0"), &format!("{key}=1")))?;
            assert!(check(&bad, 11_000, Some(30_000)).is_err(), "{key}");
        }
        for key in [
            "scopes",
            "complete",
            "partial",
            "inaccessible",
            "unsupported",
            "failed",
            "unobserved",
            "work_remaining",
            "child_requests_skipped",
        ] {
            let missing = without_key(&text, key);
            let parsed = parse(&missing);
            assert_eq!(
                parsed.as_ref().err().map(|error| error.to_string()),
                Some(format!("missing key {key}")),
                "missing {key}"
            );
        }
        let empty = parse(&text.replace("scopes=1 complete=1", "scopes=0 complete=0"))?;
        assert!(check(&empty, 11_000, Some(30_000)).is_err());
        Ok(())
    }
}
