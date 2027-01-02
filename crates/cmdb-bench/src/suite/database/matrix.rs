use super::{
    Profile,
    types::{
        Access, Barrier, Case, ExportCase, Filter, OverlapCase, Phase, ReadCase, RetirementCase,
        Shape, State, Strategy, SweepLayout, Terminal, WriteCase,
    },
};

pub(crate) fn cases(profile: Profile) -> Vec<Case> {
    if profile == Profile::Smoke {
        return smoke();
    }
    let mut cases = Vec::new();
    writes(profile, &mut cases);
    single_sweep_measurements(&mut cases);
    reads(profile, &mut cases);
    exports(profile, &mut cases);
    lifecycle(profile, &mut cases);
    cases.extend(read_shapes(profile).into_iter().map(Case::Ready));
    cases.extend(read_shapes(profile).into_iter().map(Case::ReadyCurrent));
    cases
}

fn single_sweep_measurements(output: &mut Vec<Case>) {
    append_grouped_measurements(output);
    for (shape, batch_pages) in [
        (
            Shape {
                rows: 257,
                pages: 1,
                scopes: 1,
            },
            1,
        ),
        (
            Shape {
                rows: 17,
                pages: 1,
                scopes: 15,
            },
            15,
        ),
        (
            Shape {
                rows: 8,
                pages: 1,
                scopes: 33,
            },
            33,
        ),
    ] {
        append_batch_tag_variants(shape, batch_pages, output);
    }
    let independent = Shape {
        rows: 8,
        pages: 1,
        scopes: 32,
    };
    append_independent_batches(independent, output);
    append_flush_measurements(independent, output);
    append_dependent_measurements(
        Shape {
            rows: 8,
            pages: 4,
            scopes: 1,
        },
        output,
    );
}

fn append_grouped_measurements(output: &mut Vec<Case>) {
    for rows in 255..=257 {
        for barrier in [Barrier::None, Barrier::Tags, Barrier::Fanout] {
            output.push(Case::Grouped { rows, barrier });
        }
    }
}

fn one_sweep_write(shape: Shape, strategy: &Strategy, tagged: bool) -> Case {
    Case::Write(WriteCase {
        shape,
        phase: Phase::Insert,
        strategy: *strategy,
        copy_min_rows: 256,
        pool: 8,
        layout: SweepLayout::OneSweep,
        tagged,
    })
}

fn append_batch_tag_variants(shape: Shape, batch_pages: u16, output: &mut Vec<Case>) {
    let strategy = Strategy::Batch { batch_pages };
    for tagged in [false, true] {
        output.push(one_sweep_write(shape, &strategy, tagged));
    }
}

fn append_independent_batches(shape: Shape, output: &mut Vec<Case>) {
    for batch_pages in [1, 8, 32] {
        append_batch_tag_variants(shape, batch_pages, output);
        output.push(one_sweep_write(
            shape,
            &Strategy::Buffered {
                arrival_us: None,
                concurrency: 32,
                lanes: 2,
                batch_pages,
                flush_us: 500,
            },
            false,
        ));
    }
}

fn append_flush_measurements(shape: Shape, output: &mut Vec<Case>) {
    for flush_us in [0, 500, 1_000, 5_000] {
        append_arrival_measurements(shape, flush_us, output);
        output.push(one_sweep_write(
            shape,
            &Strategy::Buffered {
                arrival_us: None,
                concurrency: 2,
                lanes: 2,
                batch_pages: 32,
                flush_us,
            },
            false,
        ));
    }
}

fn append_arrival_measurements(shape: Shape, flush_us: u64, output: &mut Vec<Case>) {
    for arrival_us in [0, 2_000] {
        output.push(one_sweep_write(
            shape,
            &Strategy::Buffered {
                concurrency: shape.scopes,
                lanes: 2,
                batch_pages: 32,
                flush_us,
                arrival_us: Some(arrival_us),
            },
            false,
        ));
    }
}

fn append_dependent_measurements(shape: Shape, output: &mut Vec<Case>) {
    output.push(one_sweep_write(
        shape,
        &Strategy::Batch { batch_pages: 1 },
        false,
    ));
    output.push(one_sweep_write(
        shape,
        &Strategy::Buffered {
            arrival_us: None,
            concurrency: 1,
            lanes: 2,
            batch_pages: 1,
            flush_us: 500,
        },
        false,
    ));
}

fn smoke() -> Vec<Case> {
    let shape = Shape {
        rows: 4,
        pages: 2,
        scopes: 2,
    };
    let mut cases = Vec::new();
    cases.extend(smoke_writes(shape));
    cases.extend(smoke_reads(shape));
    cases.extend(smoke_exports(shape));
    cases.extend(smoke_lifecycle(shape));
    cases
}

fn smoke_writes(shape: Shape) -> [Case; 3] {
    [
        Case::Write(WriteCase {
            shape,
            phase: Phase::Insert,
            strategy: Strategy::Direct {
                concurrency: 2,
                pool: 2,
            },
            copy_min_rows: 256,
            pool: 2,
            layout: SweepLayout::PerScope,
            tagged: true,
        }),
        Case::Write(WriteCase {
            shape,
            phase: Phase::Replay,
            strategy: Strategy::Batch { batch_pages: 2 },
            copy_min_rows: 1,
            pool: 1,
            layout: SweepLayout::PerScope,
            tagged: true,
        }),
        Case::Write(WriteCase {
            shape,
            phase: Phase::TagUpdate,
            strategy: Strategy::Buffered {
                arrival_us: None,
                concurrency: 2,
                lanes: 1,
                batch_pages: 2,
                flush_us: 500,
            },
            copy_min_rows: 256,
            pool: 3,
            layout: SweepLayout::PerScope,
            tagged: true,
        }),
    ]
}

fn smoke_reads(shape: Shape) -> [Case; 2] {
    [
        Case::Read(ReadCase {
            shape,
            page_rows: 3,
            state: State::Loaded,
            filter: Filter::All,
            access: Access::All,
        }),
        Case::Read(ReadCase {
            shape,
            page_rows: 3,
            state: State::Analyzed,
            filter: Filter::Account,
            access: Access::Deep,
        }),
    ]
}

fn smoke_exports(shape: Shape) -> [Case; 2] {
    [
        Case::Export(ExportCase {
            shape,
            page_rows: 3,
            state: State::Vacuumed,
            records: true,
            live: false,
        }),
        Case::Export(ExportCase {
            shape,
            page_rows: 3,
            state: State::Loaded,
            records: false,
            live: true,
        }),
    ]
}

fn smoke_lifecycle(shape: Shape) -> [Case; 4] {
    [
        Case::Ready(shape),
        Case::Retirement(RetirementCase {
            shape,
            terminal: Terminal::EmptyTwice,
        }),
        Case::Retirement(RetirementCase {
            shape,
            terminal: Terminal::Failed,
        }),
        Case::Overlap(OverlapCase {
            shape,
            readers: 2,
            page_rows: 3,
            writer_concurrency: 2,
        }),
    ]
}

fn write_dimensions(profile: Profile) -> (&'static [u16], &'static [u16], &'static [u16]) {
    let rows: &[u16] = match profile {
        Profile::Standard => &[0, 1, 16, 256],
        Profile::Full => &[0, 1, 16, 64, 256],
        Profile::Soak => &[0, 1, 16, 64, 256, 1_000],
        Profile::Smoke => &[],
    };
    let depths: &[u16] = if profile == Profile::Standard {
        &[1]
    } else if profile == Profile::Soak {
        &[1, 4, 16]
    } else {
        &[1, 4]
    };
    let scopes: &[u16] = if profile == Profile::Standard {
        &[1, 8]
    } else {
        &[1, 8, 32]
    };
    (rows, depths, scopes)
}

fn append_write_depths(rows: u16, depths: &[u16], scopes: &[u16], output: &mut Vec<Case>) {
    for pages in depths {
        for current_scopes in scopes {
            append_writes(
                Shape {
                    rows,
                    pages: *pages,
                    scopes: *current_scopes,
                },
                output,
            );
        }
    }
}

fn writes(profile: Profile, output: &mut Vec<Case>) {
    let (rows, depths, scopes) = write_dimensions(profile);
    for current_rows in rows {
        append_write_depths(*current_rows, depths, scopes, output);
    }
}

fn write_phases() -> [Phase; 3] {
    [Phase::Insert, Phase::TagUpdate, Phase::Replay]
}

fn copy_min_rows(shape: Shape, phase: Phase) -> &'static [u16] {
    if shape.rows > 0 && phase == Phase::Insert {
        &[1, 65_535]
    } else {
        &[256]
    }
}

fn append_write_cases(shape: Shape, phase: Phase, strategy: Strategy, output: &mut Vec<Case>) {
    for copy_min_rows in copy_min_rows(shape, phase) {
        if shape.rows == 0 && phase != Phase::Insert {
            continue;
        }
        output.push(Case::Write(WriteCase {
            shape,
            phase,
            strategy,
            copy_min_rows: *copy_min_rows,
            pool: strategy.pool(),
            layout: SweepLayout::PerScope,
            tagged: true,
        }));
    }
}

fn append_writes(shape: Shape, output: &mut Vec<Case>) {
    for strategy in strategies(shape) {
        for phase in write_phases() {
            append_write_cases(shape, phase, strategy, output);
        }
    }
}

fn strategies(shape: Shape) -> Vec<Strategy> {
    [
        Strategy::Direct {
            concurrency: 1,
            pool: 1,
        },
        Strategy::Direct {
            concurrency: 8,
            pool: 8,
        },
        Strategy::Direct {
            concurrency: 32,
            pool: 8,
        },
        Strategy::Direct {
            concurrency: 32,
            pool: 32,
        },
        Strategy::Batch { batch_pages: 8 },
        Strategy::Batch { batch_pages: 32 },
        Strategy::Buffered {
            arrival_us: None,
            concurrency: 8,
            lanes: 1,
            batch_pages: 8,
            flush_us: 500,
        },
        Strategy::Buffered {
            arrival_us: None,
            concurrency: 32,
            lanes: 2,
            batch_pages: 32,
            flush_us: 5_000,
        },
    ]
    .into_iter()
    .filter(|strategy| strategy.validate(shape).is_ok())
    .collect()
}

fn read_shapes(profile: Profile) -> Vec<Shape> {
    let mut shapes = vec![
        Shape {
            rows: 16,
            pages: 1,
            scopes: 1,
        },
        Shape {
            rows: 64,
            pages: 4,
            scopes: 1,
        },
        Shape {
            rows: 256,
            pages: 4,
            scopes: 4,
        },
    ];
    if matches!(profile, Profile::Full | Profile::Soak) {
        shapes.push(Shape {
            rows: 256,
            pages: 4,
            scopes: 32,
        });
    }
    if profile == Profile::Soak {
        shapes.push(Shape {
            rows: 1_000,
            pages: 16,
            scopes: 32,
        });
    }
    shapes
}

fn read_page_sizes(profile: Profile) -> &'static [u16] {
    if profile == Profile::Standard {
        &[16, 256]
    } else {
        &[1, 16, 256, 1_000]
    }
}

fn append_read_states(shape: Shape, page_rows: u16, output: &mut Vec<Case>) {
    for state in [State::Loaded, State::Analyzed, State::Vacuumed] {
        append_reads(shape, page_rows, state, output);
    }
}

fn append_read_page_sizes(shape: Shape, page_sizes: &[u16], output: &mut Vec<Case>) {
    for page_rows in page_sizes {
        if *page_rows == 1 && shape.resources().is_ok_and(|rows| rows > 4_096) {
            continue;
        }
        append_read_states(shape, *page_rows, output);
    }
}

fn reads(profile: Profile, output: &mut Vec<Case>) {
    for shape in read_shapes(profile) {
        append_read_page_sizes(shape, read_page_sizes(profile), output);
    }
}

fn append_read_cases(
    shape: Shape,
    page_rows: u16,
    state: State,
    filter: Filter,
    output: &mut Vec<Case>,
) {
    for access in [Access::First, Access::Deep, Access::All] {
        if access == Access::All
            && filter
                .expected(shape)
                .is_ok_and(|rows| rows <= usize::from(page_rows))
        {
            continue;
        }
        let case = Case::Read(ReadCase {
            shape,
            page_rows,
            state,
            filter,
            access,
        });
        if case.validate().is_ok() {
            output.push(case);
        }
    }
}

fn append_reads(shape: Shape, page_rows: u16, state: State, output: &mut Vec<Case>) {
    for filter in [Filter::All, Filter::Account, Filter::Tag, Filter::Name] {
        if shape.scopes == 1 && filter == Filter::Account {
            continue;
        }
        append_read_cases(shape, page_rows, state, filter, output);
    }
}

fn export_states() -> [State; 3] {
    [State::Loaded, State::Analyzed, State::Vacuumed]
}

fn append_export_variants(shape: Shape, page_rows: u16, state: State, output: &mut Vec<Case>) {
    for records in [false, true] {
        for live in [false, true] {
            output.push(Case::Export(ExportCase {
                shape,
                page_rows,
                state,
                records,
                live,
            }));
        }
    }
}

fn export_page_sizes(profile: Profile) -> &'static [u16] {
    if profile == Profile::Standard {
        &[256]
    } else {
        &[16, 256, 1_000]
    }
}

fn append_export_page_sizes(shape: Shape, page_sizes: &[u16], output: &mut Vec<Case>) {
    for page_rows in page_sizes {
        for state in export_states() {
            append_export_variants(shape, *page_rows, state, output);
        }
    }
}

fn exports(profile: Profile, output: &mut Vec<Case>) {
    for shape in read_shapes(profile) {
        append_export_page_sizes(shape, export_page_sizes(profile), output);
    }
}

fn retirement_terminals() -> [Terminal; 4] {
    [
        Terminal::EmptyOnce,
        Terminal::EmptyTwice,
        Terminal::Failed,
        Terminal::Inaccessible,
    ]
}

fn append_overlap_cases(shape: Shape, readers: u8, output: &mut Vec<Case>) {
    for page_rows in [16, 256] {
        append_overlap_widths(shape, readers, page_rows, output);
    }
}

fn append_overlap_widths(shape: Shape, readers: u8, page_rows: u16, output: &mut Vec<Case>) {
    for writer_concurrency in [1, 8] {
        let case = Case::Overlap(OverlapCase {
            shape,
            readers,
            page_rows,
            writer_concurrency,
        });
        if case.validate().is_ok() {
            output.push(case);
        }
    }
}

fn append_retirements(shape: Shape, output: &mut Vec<Case>) {
    for terminal in retirement_terminals() {
        output.push(Case::Retirement(RetirementCase { shape, terminal }));
    }
}

fn lifecycle(profile: Profile, output: &mut Vec<Case>) {
    for shape in read_shapes(profile) {
        if shape.resources().is_ok_and(|rows| rows <= 32_768) {
            append_retirements(shape, output);
        }
        for readers in [1, 2, 8] {
            append_overlap_cases(shape, readers, output);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suite::check;
    use std::collections::BTreeSet;

    #[test]
    fn every_database_matrix_has_unique_valid_cases() -> super::super::SuiteResult {
        for profile in [
            Profile::Smoke,
            Profile::Standard,
            Profile::Full,
            Profile::Soak,
        ] {
            let cases = cases(profile);
            let mut ids = BTreeSet::new();
            for case in &cases {
                case.validate()?;
                check(
                    case.max_latency_observations()? > 0,
                    "zero database latency bound",
                )?;
                check(
                    ids.insert(case.metadata().id),
                    "duplicate database case identity",
                )?;
            }
            check(!cases.is_empty(), "database profile is empty")?;
        }
        Ok(())
    }

    #[test]
    fn database_matrix_counts_real_operations_separately_from_samples() {
        assert_eq!(cases(Profile::Smoke).len(), 11);
        assert!(cases(Profile::Full).len() > 700);
        assert!(cases(Profile::Soak).len() > cases(Profile::Full).len());
    }
}
