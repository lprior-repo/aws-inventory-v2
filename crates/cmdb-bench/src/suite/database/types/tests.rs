use super::*;
use crate::suite::check;

#[test]
fn latency_bounds_count_batch_calls_and_parallel_reader_pages() -> SuiteResult {
    let shape = Shape {
        rows: 4,
        pages: 3,
        scopes: 8,
    };
    let batch = Case::Write(WriteCase {
        shape,
        phase: Phase::Insert,
        strategy: Strategy::Batch { batch_pages: 3 },
        copy_min_rows: 256,
    });
    check(
        batch.max_latency_observations()? == 9,
        "batch bound must count atomic calls",
    )?;
    let direct = Case::Write(WriteCase {
        shape,
        phase: Phase::Insert,
        strategy: Strategy::Direct {
            concurrency: 8,
            pool: 4,
        },
        copy_min_rows: 256,
    });
    check(
        direct.max_latency_observations()? == 24,
        "direct bound must count page calls",
    )?;
    let read = Case::Read(ReadCase {
        shape,
        page_rows: 7,
        state: State::Loaded,
        filter: Filter::All,
        access: Access::All,
    });
    check(
        read.max_latency_observations()? == 14,
        "read bound must count pages",
    )?;
    let overlap = Case::Overlap(OverlapCase {
        shape,
        readers: 3,
        page_rows: 7,
        writer_concurrency: 8,
    });
    check(
        overlap.max_latency_observations()? == 42,
        "overlap bound must count each reader's pages",
    )?;
    check(
        Case::Ready(shape).max_latency_observations()? == 1,
        "ready bound must count one full operation",
    )?;
    Ok(())
}

#[test]
fn latency_bounds_respect_filtered_and_deep_read_work() -> SuiteResult {
    let shape = Shape {
        rows: 4,
        pages: 3,
        scopes: 8,
    };
    let case = ReadCase {
        shape,
        page_rows: 7,
        state: State::Loaded,
        filter: Filter::Account,
        access: Access::All,
    };
    check(
        Case::Read(case.clone()).max_latency_observations()? == 2,
        "filtered bound must use matching rows",
    )?;
    check(
        Case::Read(ReadCase {
            access: Access::Deep,
            ..case
        })
        .max_latency_observations()?
            == 1,
        "deep bound must exclude cursor priming",
    )?;
    check(
        Case::Retirement(RetirementCase {
            shape,
            terminal: Terminal::EmptyTwice,
        })
        .max_latency_observations()?
            == 8,
        "retirement bound must count per-scope calls",
    )?;
    Ok(())
}
