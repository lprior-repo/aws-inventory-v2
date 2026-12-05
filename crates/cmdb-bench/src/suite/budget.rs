//! Bound retained observations before starting a potentially hours-long run.
//! The estimate includes pretty JSON padding and bounded sample metadata. It
//! deliberately leaves headroom below the report reader's 256 MiB ceiling.

use super::{
    MAX_REQUEST_LATENCIES, Observation, SuiteResult, Workload, args::Options, manifest::Entry,
};
use serde::Serialize;
use std::{collections::BTreeMap, io::Write};

const MAX_TOTAL_LATENCIES: u64 = 4_000_000;
const MAX_ESTIMATED_REPORT_BYTES: u64 = 240 * 1_024 * 1_024;
const SAMPLE_METADATA_BYTES: u64 = 4 * 1_024;
const CASE_METADATA_BYTES: u64 = 16 * 1_024;
const REPORT_METADATA_BYTES: u64 = 4 * 1_024 * 1_024;
// A u64 has at most 20 digits; 40 also covers indentation and separators in
// Report.results[].samples[].latencies_ns[]. No measured values are discarded.
const LATENCY_JSON_BYTES: u64 = 40;

#[derive(Debug)]
struct Estimate {
    latencies: u64,
    report_bytes: u64,
}

pub(super) fn validate(entries: &[Entry], options: &Options) -> SuiteResult {
    let estimate = estimate(entries, options)?;
    if estimate.latencies > MAX_TOTAL_LATENCIES
        || estimate.report_bytes > MAX_ESTIMATED_REPORT_BYTES
    {
        let factor = ceiling(estimate.latencies, MAX_TOTAL_LATENCIES)?
            .max(ceiling(estimate.report_bytes, MAX_ESTIMATED_REPORT_BYTES)?);
        let shards = u64::try_from(options.shard_count)?
            .checked_mul(factor)
            .ok_or("report shard estimate overflow")?;
        return Err(format!(
            "selection exceeds the retained report budget before execution: {} raw latencies \
             (limit {MAX_TOTAL_LATENCIES}), estimated {} bytes \
             (limit {MAX_ESTIMATED_REPORT_BYTES}); use --shard-count at least {shards} \
             with every --shard-index, reduce --samples, or narrow --filter; \
             hash-shard imbalance can require additional shards",
            estimate.latencies, estimate.report_bytes,
        )
        .into());
    }
    Ok(())
}

fn estimate(entries: &[Entry], options: &Options) -> SuiteResult<Estimate> {
    super::args::validate(options)?;
    if entries.is_empty() {
        return Err("cannot budget an empty benchmark selection".into());
    }
    let mut estimate = Estimate {
        latencies: 0,
        report_bytes: add(REPORT_METADATA_BYTES, nested_json_size(options)?)?,
    };
    let samples = u64::try_from(options.samples)?;
    for entry in entries {
        let per_sample = u64::try_from(latency_bound(&entry.workload)?)?;
        let retained = multiply(per_sample, samples)?;
        if retained > u64::try_from(MAX_REQUEST_LATENCIES)? {
            let permitted = u64::try_from(MAX_REQUEST_LATENCIES)?
                .checked_div(per_sample)
                .ok_or("invalid per-sample latency bound")?;
            return Err(format!(
                "{} retains up to {retained} latencies, exceeding the per-case limit \
                 {MAX_REQUEST_LATENCIES}; reduce --samples to at most {permitted} \
                 or narrow the selection; sharding cannot split a case",
                entry.metadata.id,
            )
            .into());
        }
        estimate.latencies = add(estimate.latencies, retained)?;
        let metadata = add(CASE_METADATA_BYTES, nested_json_size(entry)?)?;
        let sample_bytes = multiply(SAMPLE_METADATA_BYTES, samples)?;
        let latency_bytes = multiply(LATENCY_JSON_BYTES, retained)?;
        let case_bytes = add(metadata, add(sample_bytes, latency_bytes)?)?;
        estimate.report_bytes = add(estimate.report_bytes, case_bytes)?;
    }
    Ok(estimate)
}

pub(super) fn validate_observation(workload: &Workload, sample: &Observation) -> SuiteResult {
    sample.validate()?;
    let maximum = latency_bound(workload)?;
    if sample.latencies_ns.len() > maximum
        || (matches!(workload, Workload::Network(_)) && sample.latencies_ns.len() != maximum)
        || (matches!(workload, Workload::Database(_)) && sample.latencies_ns.is_empty())
    {
        return Err("observation latency count violates the workload measurement contract".into());
    }
    let metadata = ObservationMetadata {
        elapsed_ns: sample.elapsed_ns,
        operations: sample.operations,
        bytes: sample.bytes,
        checks: sample.checks,
        latencies_ns: &[],
        counters: &sample.counters,
    };
    // Reserve opening/closing padding when the empty latency array becomes
    // nonempty. Its element bytes are accounted for separately above.
    if add(nested_json_size(&metadata)?, 64)? > SAMPLE_METADATA_BYTES {
        return Err("observation metadata exceeds the preflight report budget".into());
    }
    Ok(())
}

fn latency_bound(workload: &Workload) -> SuiteResult<usize> {
    match workload {
        Workload::Cpu(_) => Ok(0),
        Workload::Network(case) => Ok(case.requests),
        Workload::Database(case) => case.max_latency_observations(),
    }
}

#[derive(Serialize)]
struct ObservationMetadata<'a> {
    elapsed_ns: u64,
    operations: u64,
    bytes: u64,
    checks: u64,
    latencies_ns: &'a [u64],
    counters: &'a BTreeMap<String, u64>,
}

#[derive(Default)]
struct JsonSize {
    bytes: u64,
    newlines: u64,
}

impl Write for JsonSize {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let overflow = || std::io::Error::other("report size estimate overflow");
        let length = u64::try_from(bytes.len()).map_err(|_| overflow())?;
        let newlines = u64::try_from(bytes.iter().filter(|byte| **byte == b'\n').count())
            .map_err(|_| overflow())?;
        self.bytes = self.bytes.checked_add(length).ok_or_else(overflow)?;
        self.newlines = self.newlines.checked_add(newlines).ok_or_else(overflow)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn nested_json_size(value: &impl Serialize) -> SuiteResult<u64> {
    let mut size = JsonSize::default();
    serde_json::to_writer_pretty(&mut size, value)?;
    // Sixteen extra spaces per line exceed the actual report nesting of
    // options, entries and samples. Serialization streams into a counter.
    add(size.bytes, multiply(add(size.newlines, 1)?, 16)?)
}

fn add(left: u64, right: u64) -> SuiteResult<u64> {
    left.checked_add(right)
        .ok_or_else(|| "report budget addition overflow".into())
}

fn multiply(left: u64, right: u64) -> SuiteResult<u64> {
    left.checked_mul(right)
        .ok_or_else(|| "report budget multiplication overflow".into())
}

fn ceiling(value: u64, divisor: u64) -> SuiteResult<u64> {
    add(value, divisor.saturating_sub(1))?
        .checked_div(divisor)
        .ok_or_else(|| "invalid report budget divisor".into())
}

#[cfg(test)]
mod tests;
