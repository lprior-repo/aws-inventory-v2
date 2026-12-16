#![forbid(unsafe_code)]
use std::collections::BTreeMap;

pub struct Event<'a> {
    pub kind: &'a str,
    pub start_us: Option<u64>,
    pub elapsed_us: Option<u64>,
    pub ok: Option<bool>,
    pub fields: BTreeMap<&'a str, &'a str>,
}
pub struct Trace<'a> {
    pub events: Vec<Event<'a>>,
    pub metrics: BTreeMap<&'a str, &'a str>,
}
const PREFIX: &str = "TRACE inventory_timing: ";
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

struct Spec<'a> {
    /// Fields required alongside `kind` for this timing kind.
    required: &'a [&'a str],
    /// Required fields that must hold an unsigned integer.
    integers: &'a [&'a str],
    /// Required fields that must hold a boolean.
    bools: &'a [&'a str],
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
    if matches!(kind, "attempt" | "call") {
        let ok = boolean(fields.get("ok").copied().ok_or("missing timing field")?)?;
        let class = fields
            .entry("class")
            .or_insert(if ok { "ok" } else { "unclassified" });
        if (*class == "ok") != ok {
            return Err("class disagrees with ok".into());
        }
    }
    let spec = match kind {
        "startup" => Spec {
            required: &["stage", "start_us", "elapsed_us", "ok"],
            integers: &[],
            bools: &[],
        },
        "attempt" => {
            fields.entry("dropped").or_insert("false");
            Spec {
                required: &[
                    "service",
                    "operation",
                    "region",
                    "trace_id",
                    "attempt",
                    "dropped",
                    "class",
                    "start_us",
                    "elapsed_us",
                    "ok",
                ],
                integers: &["trace_id", "attempt"],
                bools: &["dropped"],
            }
        }
        "call" => Spec {
            required: &[
                "service",
                "operation",
                "region",
                "trace_id",
                "attempts",
                "class",
                "start_us",
                "elapsed_us",
                "ok",
            ],
            integers: &["trace_id", "attempts"],
            bools: &[],
        },
        "page_ready" => Spec {
            required: &[
                "service",
                "operation",
                "region",
                "generation",
                "prepare_us",
                "cache_check_us",
                "start_us",
                "elapsed_us",
                "ok",
            ],
            integers: &["generation", "prepare_us", "cache_check_us"],
            bools: &[],
        },
        "page_commit" => Spec {
            required: &[
                "service",
                "operation",
                "region",
                "generation",
                "rows",
                "done",
                "start_us",
                "elapsed_us",
                "ok",
            ],
            integers: &["generation", "rows"],
            bools: &["done"],
        },
        "connect" => Spec {
            required: &[
                "wait_us",
                "dns_us",
                "tcp_us",
                "tls_us",
                "http2",
                "cached_dns",
                "ok",
            ],
            integers: &["wait_us", "dns_us", "tcp_us", "tls_us"],
            bools: &["http2", "cached_dns"],
        },
        "derived_empty" => Spec {
            required: &["service", "operation", "region", "reason"],
            integers: &[],
            bools: &[],
        },
        "listed_batch" => Spec {
            required: &["service", "operation", "region"],
            integers: &[],
            bools: &[],
        },
        _ => return Err("unexpected timing kind".into()),
    };
    if fields.len() != spec.required.len() + 1
        || spec.required.iter().any(|key| !fields.contains_key(key))
    {
        return Err("unexpected timing event format".into());
    }
    let get = |k: &str| fields.get(k).copied().ok_or("missing timing field");
    for key in spec.integers {
        number(get(key)?)?;
    }
    for key in spec.bools {
        boolean(get(key)?)?;
    }
    let start_us = fields.get("start_us").copied().map(number).transpose()?;
    let elapsed_us = fields.get("elapsed_us").copied().map(number).transpose()?;
    let ok = fields.get("ok").copied().map(boolean).transpose()?;
    if kind == "attempt" && boolean(get("dropped")?)? && ok == Some(true) {
        return Err("invalid dropped attempt".into());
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
    events.sort_by_key(|e| e.start_us.unwrap_or(u64::MAX));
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

    #[test]
    fn connect_kind_parses_without_start_and_elapsed() -> Result<(), String> {
        let trace = parse_trace(concat!(
            "t TRACE inventory_timing: kind=\"connect\" wait_us=150 dns_us=20 tcp_us=60 tls_us=70 http2=false cached_dns=true ok=true\n",
            "metrics api_attempts=0 store_commits=0 elapsed=0\n",
        ))?;
        assert_eq!(trace.events.len(), 1);
        let connect = &trace.events[0];
        assert_eq!(connect.kind, "connect");
        assert_eq!(connect.start_us, None);
        assert_eq!(connect.elapsed_us, None);
        assert_eq!(connect.ok, Some(true));
        assert_eq!(connect.fields.get("wait_us"), Some(&"150"));
        assert_eq!(connect.fields.get("dns_us"), Some(&"20"));
        assert_eq!(connect.fields.get("tcp_us"), Some(&"60"));
        assert_eq!(connect.fields.get("tls_us"), Some(&"70"));
        assert_eq!(connect.fields.get("http2"), Some(&"false"));
        assert_eq!(connect.fields.get("cached_dns"), Some(&"true"));
        Ok(())
    }
    #[test]
    fn derived_empty_kind_parses_without_common_timing_fields() -> Result<(), String> {
        let trace = parse_trace(concat!(
            "t TRACE inventory_timing: kind=\"derived_empty\" service=\"sfn\" operation=\"ListStateMachineVersions\" region=\"us-east-1\" reason=\"no_state_machine_version\"\n",
            "metrics api_attempts=0 store_commits=0 elapsed=0\n",
        ))?;
        assert_eq!(trace.events.len(), 1);
        let event = &trace.events[0];
        assert_eq!(event.kind, "derived_empty");
        assert_eq!(event.start_us, None);
        assert_eq!(event.elapsed_us, None);
        assert_eq!(event.ok, None);
        assert_eq!(event.fields.get("service"), Some(&"sfn"));
        assert_eq!(
            event.fields.get("operation"),
            Some(&"ListStateMachineVersions")
        );
        assert_eq!(event.fields.get("region"), Some(&"us-east-1"));
        assert_eq!(
            event.fields.get("reason"),
            Some(&"no_state_machine_version")
        );
        Ok(())
    }
    #[test]
    fn listed_batch_kind_parses_without_common_timing_fields() -> Result<(), String> {
        let trace = parse_trace(concat!(
            "t TRACE inventory_timing: kind=\"listed_batch\" service=\"ec2\" operation=\"DescribeInstances\" region=\"us-east-1\"\n",
            "metrics api_attempts=0 store_commits=0 elapsed=0\n",
        ))?;
        assert_eq!(trace.events.len(), 1);
        let event = &trace.events[0];
        assert_eq!(event.kind, "listed_batch");
        assert_eq!(event.start_us, None);
        assert_eq!(event.elapsed_us, None);
        assert_eq!(event.ok, None);
        assert_eq!(event.fields.get("service"), Some(&"ec2"));
        assert_eq!(event.fields.get("operation"), Some(&"DescribeInstances"));
        assert_eq!(event.fields.get("region"), Some(&"us-east-1"));
        Ok(())
    }
    #[test]
    fn unknown_timing_kind_is_rejected() {
        let log = "t TRACE inventory_timing: kind=\"mystery\" service=\"ec2\" operation=\"DescribeInstances\" region=\"us-east-1\" start_us=1 elapsed_us=2 ok=true\nmetrics api_attempts=0 store_commits=0\n";
        let error = match parse_trace(log) {
            Err(error) => error,
            Ok(_) => String::from("unknown timing kind was accepted"),
        };
        assert!(error.contains("unexpected timing kind"), "{error}");
    }
}
