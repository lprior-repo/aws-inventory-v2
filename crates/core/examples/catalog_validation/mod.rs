use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::Path;
pub type Result<T> = std::result::Result<T, String>;
pub const PHASES: [(&str, &[&str]); 2] = [
    ("service_validation", &["services", "shapes"]),
    ("runtime_catalog", &["plans", "schemas", "relations"]),
];

#[derive(Debug)]
struct Samples {
    counts: Value,
    ns: Vec<u64>,
}

impl Samples {
    fn median(&self) -> Value {
        let mut sorted = self.ns.clone();
        sorted.sort_unstable();
        let middle = sorted.len() / 2;
        let Some(high) = sorted.get(middle) else {
            return Value::Null;
        };
        if !sorted.len().is_multiple_of(2) {
            return json!(high);
        }
        let Some(low) = middle.checked_sub(1).and_then(|prior| sorted.get(prior)) else {
            return Value::Null;
        };
        match (json!(low).as_f64(), json!(high).as_f64()) {
            (Some(present_low), Some(present_high)) => {
                json!(f64::midpoint(present_low, present_high))
            }
            _ => Value::Null,
        }
    }

    pub fn report(&self) -> Value {
        json!({
            "counts": self.counts,
            "samples_ns": self.ns,
            "median_ns": self.median(),
            "minimum_ns": self.ns.iter().min(),
            "maximum_ns": self.ns.iter().max()
        })
    }
}

#[derive(Debug)]
pub struct Run {
    catalog_bytes: u64,
    catalog_sha256: String,
    phases: [Samples; 2],
}

impl Run {
    pub fn report(&self) -> Value {
        json!({
            "catalog_bytes": self.catalog_bytes,
            "catalog_sha256": self.catalog_sha256,
            "phases": {
                PHASES[0].0: self.phases[0].report(),
                PHASES[1].0: self.phases[1].report()
            }
        })
    }
}

pub fn parse(text: &str) -> Result<Run> {
    let mut metadata: Option<(u64, String)> = None;
    let mut phases = [
        Samples {
            counts: Value::Null,
            ns: Vec::new(),
        },
        Samples {
            counts: Value::Null,
            ns: Vec::new(),
        },
    ];
    let mut seen: [HashSet<u64>; 2] = [HashSet::new(), HashSet::new()];
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(line)
            .map_err(|err| format!("line {}: {err}", i.saturating_add(1)))?;
        let row = value
            .as_object()
            .ok_or_else(|| format!("line {}: expected an object", i.saturating_add(1)))?;
        if let Some(bytes) = row.get("catalog_bytes") {
            check_metadata(row, bytes, &mut metadata)?;
            seen = [HashSet::new(), HashSet::new()];
        }
        let phase = row.get("phase").and_then(Value::as_str);
        for (((name, fields), samples), phase_seen) in
            PHASES.iter().zip(phases.iter_mut()).zip(seen.iter_mut())
        {
            if phase != Some(name) {
                continue;
            }
            record_sample(name, fields, row, samples, phase_seen)?;
        }
    }
    let (catalog_bytes, catalog_sha256) =
        metadata.ok_or("missing or incompatible benchmark metadata")?;
    for ((name, _), samples) in PHASES.iter().zip(&phases) {
        if samples.ns.len() < 3 {
            return Err(format!("{name} needs at least three samples"));
        }
    }
    Ok(Run {
        catalog_bytes,
        catalog_sha256,
        phases,
    })
}

fn check_metadata(
    row: &serde_json::Map<String, Value>,
    raw_bytes: &Value,
    metadata: &mut Option<(u64, String)>,
) -> Result<()> {
    if row.get("file_io_excluded").and_then(Value::as_bool) != Some(true) {
        return Err("missing or incompatible benchmark metadata".into());
    }
    let bytes = raw_bytes
        .as_u64()
        .ok_or("catalog_bytes must be an unsigned integer")?;
    let digest = row
        .get("catalog_sha256")
        .and_then(Value::as_str)
        .filter(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or("missing or inconsistent catalog content digest")?;
    if let Some((previous_bytes, previous_digest)) = metadata.as_ref() {
        if *previous_bytes != bytes {
            return Err("catalog size changed between samples".into());
        }
        if previous_digest != digest {
            return Err("missing or inconsistent catalog content digest".into());
        }
    } else {
        *metadata = Some((bytes, digest.to_owned()));
    }
    Ok(())
}

fn record_sample(
    name: &str,
    fields: &[&str],
    row: &serde_json::Map<String, Value>,
    samples: &mut Samples,
    seen: &mut HashSet<u64>,
) -> Result<()> {
    let count_map: serde_json::Map<String, Value> = fields
        .iter()
        .map(|field| {
            row.get(*field)
                .and_then(Value::as_u64)
                .map(|value| ((*field).into(), json!(value)))
                .ok_or_else(|| format!("{name}: missing or invalid count {field}"))
        })
        .collect::<Result<_>>()?;
    let counts = Value::Object(count_map);
    if samples.ns.is_empty() {
        samples.counts = counts;
    } else if samples.counts != counts {
        return Err(format!("{name}: output counts changed between samples"));
    }
    let elapsed = row
        .get("elapsed_ns")
        .and_then(Value::as_u64)
        .filter(|&ns| ns > 0)
        .ok_or_else(|| format!("{name}: nonpositive/noninteger duration"))?;
    note_sample(name, row, seen)?;
    samples.ns.push(elapsed);
    Ok(())
}

fn note_sample(
    name: &str,
    row: &serde_json::Map<String, Value>,
    seen: &mut HashSet<u64>,
) -> Result<()> {
    let sample = row
        .get("sample")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{name}: missing or invalid sample identifier"))?;
    if !seen.insert(sample) {
        return Err(format!(
            "{name}: duplicate sample {sample} within one invocation"
        ));
    }
    Ok(())
}

pub fn compare(old: &Run, new: &Run, thresholds: [f64; 2]) -> Result<Value> {
    if old.catalog_bytes != new.catalog_bytes || old.catalog_sha256 != new.catalog_sha256 {
        return Err("catalog content differs; benchmarks are not comparable".into());
    }
    let mut comparisons = serde_json::Map::new();
    let mut passed = true;
    for (((name, _), current_old), (current_new, threshold)) in PHASES
        .into_iter()
        .zip(&old.phases)
        .zip(new.phases.iter().zip(thresholds))
    {
        if current_old.ns.len() != current_new.ns.len() {
            return Err(format!("{name}: sample counts differ"));
        }
        if current_old.counts != current_new.counts {
            return Err(format!("{name}: semantic output counts differ"));
        }
        let old_median = current_old.median();
        let new_median = current_new.median();
        let (o, n) = (
            old_median.as_f64().ok_or("missing baseline median")?,
            new_median.as_f64().ok_or("missing candidate median")?,
        );
        let ratio = n / o;
        let phase_passed = ratio <= threshold;
        passed &= phase_passed;
        comparisons.insert(
            name.into(),
            json!({
                "counts": current_old.counts,
                "baseline_median_ns": old_median,
                "candidate_median_ns": new_median,
                "candidate_over_baseline": ratio,
                "speedup": o / n,
                "reduction_percent": (1.0 - ratio) * 100.0,
                "maximum_ratio": threshold,
                "passed": phase_passed
            }),
        );
    }
    Ok(
        json!({ "passed": passed, "phases": comparisons, "baseline": old.report(), "candidate": new.report() }),
    )
}

pub fn read(path: &Path) -> Result<Run> {
    std::fs::read_to_string(path)
        .map_err(|err| err.to_string())
        .and_then(|text| parse(&text))
        .map_err(|err| format!("{}: {err}", path.display()))
}
