#![forbid(unsafe_code)]
use std::collections::BTreeMap;

pub struct Event<'a> {
    pub kind: &'a str,
    pub start_us: u64,
    pub elapsed_us: u64,
    pub ok: bool,
    pub fields: BTreeMap<&'a str, &'a str>,
}
pub struct Trace<'a> {
    pub events: Vec<Event<'a>>,
    pub metrics: BTreeMap<&'a str, &'a str>,
}
const PREFIX: &str = "TRACE inventory_timing: ";
const COMMON: &[&str] = &["kind", "start_us", "elapsed_us", "ok"];
const OP: &[&str] = &["service", "operation", "region"];

pub fn strip_ansi(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut remaining = input;
    while let Some((before, after)) = remaining.split_once("\x1b[") {
        output.push_str(before);
        let len = after
            .bytes()
            .take_while(|b| b.is_ascii_digit() || *b == b';')
            .count();
        if after.as_bytes().get(len) == Some(&b'm') {
            remaining = &after[len + 1..];
        } else {
            output.push_str("\x1b[");
            remaining = after;
        }
    }
    output.push_str(remaining);
    output
}

fn number(s: &str) -> Result<u64, String> {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
        return s.parse().map_err(|_| "timing integer exceeds u64".into());
    }
    Err("invalid timing integer".into())
}
fn boolean(s: &str) -> Result<bool, String> {
    match s {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("invalid timing boolean".into()),
    }
}
fn key_is_valid(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

fn event(payload: &str) -> Result<Event<'_>, String> {
    let mut fields = BTreeMap::new();
    for token in payload.split_whitespace() {
        let (key, raw) = token
            .split_once('=')
            .ok_or("unexpected timing event format")?;
        let value = if let Some(value) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            if value.is_empty()
                || !value
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
            {
                return Err("unexpected timing event format".into());
            }
            value
        } else {
            if !matches!(raw, "true" | "false")
                && (raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err("unexpected timing event format".into());
            }
            raw
        };
        if !key_is_valid(key) || fields.insert(key, value).is_some() {
            return Err("unexpected or duplicate timing field".into());
        }
    }
    let kind = fields.get("kind").copied().ok_or("missing timing kind")?;
    let (scoped, extra, integers): (_, &[_], &[_]) = match kind {
        "startup" => (false, &["stage"], &[]),
        "attempt" => {
            fields.entry("dropped").or_insert("false");
            (
                true,
                &["trace_id", "attempt", "dropped"],
                &["trace_id", "attempt"],
            )
        }
        "call" => (true, &["trace_id", "attempts"], &["trace_id", "attempts"]),
        "page_ready" => (
            true,
            &["generation", "prepare_us", "cache_check_us"],
            &["generation", "prepare_us", "cache_check_us"],
        ),
        "page_commit" => (
            true,
            &["generation", "rows", "done"],
            &["generation", "rows"],
        ),
        _ => return Err("unexpected timing kind".into()),
    };
    let scope = if scoped { OP } else { &[] };
    if fields.len() != COMMON.len() + scope.len() + extra.len()
        || COMMON
            .iter()
            .chain(scope)
            .chain(extra)
            .any(|k| !fields.contains_key(k))
    {
        return Err("unexpected timing event format".into());
    }
    let get = |k: &str| fields.get(k).copied().ok_or("missing timing field");
    for key in integers {
        number(get(key)?)?;
    }
    let start_us = number(get("start_us")?)?;
    let elapsed_us = number(get("elapsed_us")?)?;
    let ok = boolean(get("ok")?)?;
    if kind == "attempt" && boolean(get("dropped")?)? && ok {
        return Err("invalid dropped attempt".into());
    }
    if kind == "page_commit" {
        boolean(get("done")?)?;
    }
    Ok(Event {
        kind,
        start_us,
        elapsed_us,
        ok,
        fields,
    })
}

pub fn parse_trace(input: &str) -> Result<Trace<'_>, String> {
    let mut metrics = None;
    let mut events = Vec::new();
    for (index, line) in input.lines().enumerate() {
        let line = line.trim();
        if let Some(summary) = line.strip_prefix("metrics ") {
            if metrics.is_some() {
                return Err("supply a single sweep log".into());
            }
            let mut values = BTreeMap::new();
            for token in summary.split_whitespace() {
                if let Some((key, value)) = token.split_once('=')
                    && key_is_valid(key)
                    && number(value).is_ok()
                    && values.insert(key, value).is_some()
                {
                    return Err("duplicate sweep metric".into());
                }
            }
            metrics = Some(values);
        }
        if let Some((_, payload)) = line.split_once(PREFIX) {
            if events.len() >= 500_000 {
                return Err("trace exceeds the 500,000-event limit".into());
            }
            events.push(event(payload).map_err(|error| format!("line {}: {error}", index + 1))?);
        }
    }
    let metrics = metrics
        .filter(|m| !m.is_empty())
        .ok_or("missing sweep metrics")?;
    if events.is_empty() {
        return Err("missing timing events, use RUST_LOG=inventory_timing=trace".into());
    }
    for (kind, key) in [
        ("attempt", "api_attempts"),
        ("page_commit", "store_commits"),
    ] {
        let actual = u64::try_from(events.iter().filter(|e| e.kind == kind).count())
            .map_err(|_| "event count exceeds u64")?;
        let expected = metrics.get(key).map(|v| number(v)).transpose()?;
        if expected != Some(actual) {
            return Err(format!(
                "event counts disagree with the sweep summary ({key}: {actual}/{expected:?})"
            ));
        }
    }
    let numeric_field =
        |e: &Event<'_>, k: &str| number(e.fields.get(k).copied().ok_or("missing timing integer")?);
    let mut calls = BTreeMap::new();
    for e in events.iter().filter(|e| e.kind == "call") {
        if calls
            .insert(numeric_field(e, "trace_id")?, (e, Vec::new()))
            .is_some()
        {
            return Err("duplicate call ID".into());
        }
    }
    for e in events.iter().filter(|e| e.kind == "attempt") {
        let (call, ordinals) = calls
            .get_mut(&numeric_field(e, "trace_id")?)
            .ok_or("unmatched attempt")?;
        if OP.iter().any(|k| call.fields.get(k) != e.fields.get(k)) {
            return Err("unmatched attempt".into());
        }
        ordinals.push(numeric_field(e, "attempt")?);
    }
    for (call, ordinals) in calls.values_mut() {
        ordinals.sort_unstable();
        let observed = u64::try_from(ordinals.len()).map_err(|_| "attempt count exceeds u64")?;
        if observed != numeric_field(call, "attempts")? || ordinals.iter().copied().ne(1..=observed)
        {
            return Err("missing or duplicate attempt".into());
        }
    }
    events.sort_by_key(|e| e.start_us);
    Ok(Trace { events, metrics })
}

#[cfg(test)]
mod tests {
    use super::*;
    const TRACE: &str = concat!(
        "t TRACE inventory_timing: kind=\"call\" service=\"ec2\" operation=\"List\" region=\"global\" trace_id=2 attempts=2 start_us=1 elapsed_us=9 ok=true\n",
        "t TRACE inventory_timing: kind=\"attempt\" service=\"ec2\" operation=\"List\" region=\"global\" trace_id=2 attempt=2 start_us=3 elapsed_us=6 ok=false dropped=true\n",
        "t TRACE inventory_timing: kind=\"attempt\" service=\"ec2\" operation=\"List\" region=\"global\" trace_id=2 attempt=1 start_us=1 elapsed_us=2 ok=true\n",
        "t TRACE inventory_timing: kind=\"page_ready\" service=\"ec2\" operation=\"List\" region=\"global\" generation=4 start_us=9 elapsed_us=1 ok=true prepare_us=1 cache_check_us=0\n",
        "t TRACE inventory_timing: kind=\"page_commit\" service=\"ec2\" operation=\"List\" region=\"global\" generation=4 start_us=10 elapsed_us=1 ok=true rows=1 done=true\n",
        "t TRACE inventory_timing: kind=\"startup\" stage=\"init\" start_us=0 elapsed_us=1 ok=true\n",
        "metrics api_attempts=2 store_commits=1 elapsed=11\n",
    );

    #[test]
    fn complete_old_and_new_records_in_stable_order() -> Result<(), String> {
        let colored = TRACE.replace("TRACE", "\x1b[2mTRACE\x1b[0m");
        let normalized = strip_ansi(&colored);
        assert_eq!(normalized, TRACE);
        let trace = parse_trace(&normalized)?;
        assert_eq!(
            trace.events.iter().map(|e| e.kind).collect::<Vec<_>>(),
            [
                "startup",
                "call",
                "attempt",
                "attempt",
                "page_ready",
                "page_commit"
            ]
        );
        assert_eq!(trace.events[2].fields.get("dropped"), Some(&"false"));
        assert_eq!(trace.events[3].fields.get("dropped"), Some(&"true"));
        assert_eq!(trace.metrics.get("api_attempts"), Some(&"2"));
        Ok(())
    }
    #[test]
    fn malicious_or_incomplete_accounting_is_rejected() {
        for (before, after) in [
            ("api_attempts=2", "api_attempts=3"),
            ("store_commits=1", "store_commits=0"),
            ("attempt=2", "attempt=1"),
            ("attempt=2", "attempt=0"),
            ("attempts=2", "attempts=18446744073709551615"),
            ("attempt=2", "attempt=2 injected=\"secret\""),
            ("attempt=2", "attempt=2 attempt=2"),
            ("trace_id=2 attempt=2", "trace_id=3 attempt=2"),
            (
                "region=\"global\" trace_id=2 attempt=2",
                "region=\"west\" trace_id=2 attempt=2",
            ),
            ("ok=false dropped=true", "ok=true dropped=true"),
            ("done=true", "done=1"),
            (
                "store_commits=1",
                "store_commits=1\nmetrics store_commits=1",
            ),
        ] {
            assert!(
                parse_trace(&TRACE.replace(before, after)).is_err(),
                "{before} to {after}"
            );
        }
        let duplicate = TRACE
            .lines()
            .next()
            .map(|line| format!("{TRACE}{line}"))
            .unwrap_or_default();
        assert!(parse_trace(&duplicate).is_err());
    }
}
