#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::ops::health_change::{
    HealthEventCategory, HealthEventRecord, HealthEventStatus, HealthEvidenceError,
    ScheduledChange, parse_health_batch_report,
};
use inventory_assessment::ops::o22::MAX_ORGANIZATION_HEALTH_PAGES;
use inventory_core::inventory::Region;
use libfuzzer_sys::fuzz_target;

const MAX_INPUT: usize = 1024;
const MAX_BATCH_BYTES: usize = 1024;
const EVENT_ARN: &str = "arn:aws:health:us-east-1::event/EC2/MAINTENANCE/abc";
const MAX_BATCH_RECORDS: usize = 16;
const MAX_PAGE_SEQUENCE: usize = MAX_ORGANIZATION_HEALTH_PAGES;

fn decode_record(start: &str, end: Option<&str>, status: HealthEventStatus) -> Result<HealthEventRecord, HealthEvidenceError> {
    HealthEventRecord::new(
        String::from(EVENT_ARN),
        String::from("health:scheduled-events"),
        HealthEventCategory::ScheduledChange,
        status,
        Region::parse("us-east-1").map_err(|_| HealthEvidenceError::InvalidEventArn)?,
        String::from(start),
        end.map(String::from),
    )
}

fn corpus_status(value: u8) -> HealthEventStatus {
    match value % 5 {
        0 => HealthEventStatus::Scheduled,
        1 => HealthEventStatus::Upcoming,
        2 => HealthEventStatus::Ongoing,
        3 => HealthEventStatus::Completed,
        _ => HealthEventStatus::Unknown,
    }
}

fn check_batch(records: Vec<HealthEventRecord>) {
    let first = parse_health_batch_report(records.iter().cloned());
    let second = parse_health_batch_report(records);
    assert_eq!(first, second);
    if let Ok(changes) = &first {
        for change in changes {
            assert!(!change.event_arn().is_empty());
            assert!(change.start().value() >= 0);
            assert!(change.end().is_none_or(|end| end >= change.start()));
        }
    }
}

fn exercise_batch(data: &[u8]) -> Option<usize> {
    if data.len() > MAX_INPUT || data.is_empty() {
        return None;
    }
    let count = usize::from(data.first().copied()? % u8::try_from(MAX_BATCH_RECORDS).ok()?) + 1;
    let mut records = Vec::new();
    records.try_reserve_exact(count).ok()?;
    let mut cursor = 1usize;
    for _ in 0..count {
        if cursor > MAX_BATCH_BYTES {
            return None;
        }
        let relative = data.get(cursor..)?.iter().position(|byte| *byte == 0)?;
        let split = cursor.checked_add(relative)?;
        let start = std::str::from_utf8(data.get(cursor..split)?).ok()?;
        let rest_start = split.checked_add(1)?;
        let rest = data.get(rest_start..)?;
        let end_present = rest.first().is_some_and(|flag| flag & 1 == 1);
        let status = corpus_status(rest.get(1).copied().unwrap_or(0));
        let end = if end_present {
            let end_start = rest_start.checked_add(2)?;
            let end_len = data.get(end_start..)?.iter().position(|byte| *byte == 0)?;
            let end_stop = end_start.checked_add(end_len)?;
            cursor = end_stop.checked_add(1)?;
            Some(std::str::from_utf8(data.get(end_start..end_stop)?).ok()?)
        } else {
            cursor = rest_start.checked_add(2)?;
            None
        };
        records.push(decode_record(start, end, status).ok()?);
        if cursor > data.len() || cursor > MAX_BATCH_BYTES {
            return None;
        }
    }
    check_batch(records);
    Some(count)
}

fn exercise_page_sequence(data: &[u8]) -> Option<usize> {
    if data.len() > MAX_INPUT || data.is_empty() {
        return None;
    }
    let mut pages = 0usize;
    for page_index in data {
        let next = inventory_assessment::ops::o22::next_page_count(pages, usize::from(*page_index))?;
        if next > MAX_PAGE_SEQUENCE {
            return None;
        }
        pages = next;
    }
    Some(pages)
}

fn exercise_input(data: &[u8]) -> Option<usize> {
    if data.len() > MAX_INPUT {
        return None;
    }
    let split = data.iter().position(|byte| *byte == 0)?;
    let start = std::str::from_utf8(data.get(..split)?).ok()?;
    let rest = data.get(split.checked_add(1)?..)?;
    let end_present = rest.first().is_some_and(|flag| flag & 1 == 1);
    let status = corpus_status(rest.get(1).copied().unwrap_or(0));
    let end = if end_present {
        Some(std::str::from_utf8(rest.get(2..)?).ok()?)
    } else {
        None
    };
    let record = decode_record(start, end, status).ok()?;
    check_batch(vec![record]);
    Some(1)
}

fuzz_target!(|data: &[u8]| {
    if data.len() <= MAX_INPUT {
        let _ = exercise_input(data);
        let _ = exercise_batch(data);
        let _ = exercise_page_sequence(data);
    }
});
