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
        pool: 1,
        layout: SweepLayout::PerScope,
        tagged: true,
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
        pool: 4,
        layout: SweepLayout::PerScope,
        tagged: true,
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
fn one_sweep_matrix_holds_pool_and_lanes_constant_for_grouping_and_flush_sweeps() -> SuiteResult {
    let cases = super::super::matrix::cases(crate::suite::Profile::Standard);
    let writes: Vec<_> = cases
        .iter()
        .filter_map(|case| match case {
            Case::Write(write) if write.layout == SweepLayout::OneSweep => Some(write),
            _ => None,
        })
        .collect();
    check(!writes.is_empty(), "single-sweep scenarios missing")?;
    check(
        writes
            .iter()
            .all(|case| case.pool == 8 && case.phase == Phase::Insert),
        "single-sweep comparison changed the fixed pool or phase",
    )?;
    for size in [1, 8, 32] {
        check(
            writes.iter().any(|case| {
                matches!(case.strategy, Strategy::Batch { batch_pages } if batch_pages == size)
                    && !case.tagged
            }),
            "eligible group-commit batch size missing",
        )?;
        check(
            writes.iter().any(|case| {
                matches!(case.strategy, Strategy::Batch { batch_pages } if batch_pages == size)
                    && case.tagged
            }),
            "tag barrier fallback case missing",
        )?;
        check(
            writes.iter().any(|case| {
                matches!(case.strategy, Strategy::Buffered { batch_pages, lanes: 2, .. } if batch_pages == size)
                    && !case.tagged
            }),
            "writer adapter batch size missing",
        )?;
    }
    for flush_us in [0, 500, 1_000, 5_000] {
        check(
            writes.iter().any(|case| {
                matches!(case.strategy, Strategy::Buffered { batch_pages: 32, flush_us: actual, .. } if actual == flush_us)
                    && !case.tagged
            }),
            "writer flush interval measurement missing",
        )?;
    }
    let totals: std::collections::BTreeSet<_> = writes
        .iter()
        .filter(|case| {
            case.shape.pages == 1 && !case.tagged && matches!(case.strategy, Strategy::Batch { .. })
        })
        .map(|case| case.shape.resources())
        .collect::<SuiteResult<_>>()?;
    for observations in [255, 256, 257, 264] {
        check(
            totals.contains(&observations),
            "grouped batch ceiling fixture missing",
        )?;
    }
    check(
        writes
            .iter()
            .any(|case| case.shape.scopes == 1 && case.shape.pages == 4 && !case.tagged),
        "dependent continuation-chain case missing",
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

#[test]
fn current_schema_grouped_and_scheduled_cases_are_complete() -> SuiteResult {
    let cases = super::super::matrix::cases(crate::suite::Profile::Standard);
    for case in &cases {
        if let Case::Ready(shape) = case {
            check(
                cases.contains(&Case::ReadyCurrent(*shape)),
                "unpaired ready scenario",
            )?;
        }
    }
    for rows in 255..=257 {
        for barrier in [Barrier::None, Barrier::Tags, Barrier::Fanout] {
            check(
                cases.contains(&Case::Grouped { rows, barrier }),
                "missing grouped scenario",
            )?;
        }
    }
    for us in [0, 2_000] {
        for flush_us in [0, 500, 1_000, 5_000] {
            let strategy = Strategy::Buffered {
                concurrency: 32,
                lanes: 2,
                batch_pages: 32,
                flush_us,
                arrival_us: Some(us),
            };
            check(
                cases.iter().any(|case| {
                    matches!(case, Case::Write(write) if
                write.pool == 8 && write.strategy == strategy && write.shape.scopes == 32 &&
                write.layout == SweepLayout::OneSweep && !write.tagged)
                }),
                "missing controlled schedule",
            )?;
            check(
                strategy
                    .validate(Shape {
                        rows: 8,
                        pages: 1,
                        scopes: 33,
                    })
                    .is_err(),
                "scheduled futures would be gated by previous acknowledgements",
            )?;
        }
    }
    Ok(())
}
