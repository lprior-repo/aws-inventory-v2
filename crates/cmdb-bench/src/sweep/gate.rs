//! Opt-in end-to-end acceptance for the full, proxied emulator workload.
//! Each cold run must pass independently. A fast median cannot hide a failure.
use super::summary::SweepLines;

pub(super) fn check(cold: &SweepLines, wall_ms: u64, admitted: Option<u64>) -> Result<(), String> {
    if wall_ms == 0 || wall_ms >= 12_000 {
        return Err(format!("cold wall time {wall_ms} ms outside (0, 12000)"));
    }
    let scopes = cold.get("scopes")?;
    if scopes == 0 || cold.get("complete")? != scopes {
        return Err(format!("incomplete coverage of {scopes} scopes"));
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
            return Err(format!("{key}={count}"));
        }
    }
    let requests = admitted.ok_or("missing ten-second proxy observation")?;
    if requests < 24_510 {
        return Err(format!("only {requests} admissions in ten seconds"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sweep::summary::{parse, tests::valid};

    #[test]
    fn every_run_requires_complete_coverage_and_a_measured_window() -> Result<(), String> {
        let text = valid()
            .replace("=1 ", "=0 ")
            .replace(" scopes=0", " scopes=1")
            .replace(" complete=0", " complete=1")
            .replace("work_remaining=1", "work_remaining=0");
        let good = parse(&text)?;
        check(&good, 11_999, Some(24_510))?;
        for (elapsed, count) in [(12_000, Some(24_510)), (11_000, Some(24_509)), (1, None)] {
            assert!(check(&good, elapsed, count).is_err());
        }
        for (from, to) in [
            ("failed=0", "failed=1"),
            ("complete=1", "complete=0"),
            ("work_remaining=0", "work_remaining=1"),
            ("child_requests_skipped=0", "child_requests_skipped=1"),
        ] {
            let bad = parse(&text.replace(from, to))?;
            assert!(check(&bad, 11_000, Some(30_000)).is_err());
        }
        Ok(())
    }
}
