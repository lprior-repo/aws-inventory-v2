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
    for rows in 255..=257 {
        for barrier in [Barrier::None, Barrier::Tags, Barrier::Fanout] {
            output.push(Case::Grouped { rows, barrier });
        }
    }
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
        for tagged in [false, true] {
            output.push(Case::Write(WriteCase {
                shape,
                phase: Phase::Insert,
                strategy: Strategy::Batch { batch_pages },
                copy_min_rows: 256,
                pool: 8,
                layout: SweepLayout::OneSweep,
                tagged,
            }));
        }
    }
    let independent = Shape {
        rows: 8,
        pages: 1,
        scopes: 32,
    };
    for batch_pages in [1, 8, 32] {
        for tagged in [false, true] {
            output.push(Case::Write(WriteCase {
                shape: independent,
                phase: Phase::Insert,
                strategy: Strategy::Batch { batch_pages },
                copy_min_rows: 256,
                pool: 8,
                layout: SweepLayout::OneSweep,
                tagged,
            }));
        }
        output.push(Case::Write(WriteCase {
            shape: independent,
            phase: Phase::Insert,
            strategy: Strategy::Buffered {
                arrival_us: None,
                concurrency: 32,
                lanes: 2,
                batch_pages,
                flush_us: 500,
            },
            copy_min_rows: 256,
            pool: 8,
            layout: SweepLayout::OneSweep,
            tagged: false,
        }));
    }
    for flush_us in [0, 500, 1_000, 5_000] {
        for arrival_us in [0, 2_000] {
            output.push(Case::Write(WriteCase {
                shape: independent,
                phase: Phase::Insert,
                strategy: Strategy::Buffered {
                    concurrency: independent.scopes,
                    lanes: 2,
                    batch_pages: 32,
                    flush_us,
                    arrival_us: Some(arrival_us),
                },
                copy_min_rows: 256,
                pool: 8,
                layout: SweepLayout::OneSweep,
                tagged: false,
            }));
        }
        output.push(Case::Write(WriteCase {
            shape: independent,
            phase: Phase::Insert,
            strategy: Strategy::Buffered {
                arrival_us: None,
                concurrency: 2,
                lanes: 2,
                batch_pages: 32,
                flush_us,
            },
            copy_min_rows: 256,
            pool: 8,
            layout: SweepLayout::OneSweep,
            tagged: false,
        }));
    }
    let dependent = Shape {
        rows: 8,
        pages: 4,
        scopes: 1,
    };
    output.push(Case::Write(WriteCase {
        shape: dependent,
        phase: Phase::Insert,
        strategy: Strategy::Batch { batch_pages: 1 },
        copy_min_rows: 256,
        pool: 8,
        layout: SweepLayout::OneSweep,
        tagged: false,
    }));
    output.push(Case::Write(WriteCase {
        shape: dependent,
        phase: Phase::Insert,
        strategy: Strategy::Buffered {
            arrival_us: None,
            concurrency: 1,
            lanes: 2,
            batch_pages: 1,
            flush_us: 500,
        },
        copy_min_rows: 256,
        pool: 8,
        layout: SweepLayout::OneSweep,
        tagged: false,
    }));
}

fn smoke() -> Vec<Case> {
    let shape = Shape {
        rows: 4,
        pages: 2,
        scopes: 2,
    };
    vec![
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

fn writes(profile: Profile, output: &mut Vec<Case>) {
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
    for current_rows in rows {
        for pages in depths {
            for current_scopes in scopes {
                append_writes(
                    Shape {
                        rows: *current_rows,
                        pages: *pages,
                        scopes: *current_scopes,
                    },
                    output,
                );
            }
        }
    }
}

fn append_writes(shape: Shape, output: &mut Vec<Case>) {
    for strategy in strategies(shape) {
        for phase in [Phase::Insert, Phase::TagUpdate, Phase::Replay] {
            let thresholds: &[u16] = if shape.rows > 0 && phase == Phase::Insert {
                &[1, 65_535]
            } else {
                &[256]
            };
            for copy_min_rows in thresholds {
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

fn reads(profile: Profile, output: &mut Vec<Case>) {
    let page_sizes: &[u16] = if profile == Profile::Standard {
        &[16, 256]
    } else {
        &[1, 16, 256, 1_000]
    };
    for shape in read_shapes(profile) {
        for page_rows in page_sizes {
            if *page_rows == 1 && shape.resources().is_ok_and(|rows| rows > 4_096) {
                continue;
            }
            for state in [State::Loaded, State::Analyzed, State::Vacuumed] {
                append_reads(shape, *page_rows, state, output);
            }
        }
    }
}

fn append_reads(shape: Shape, page_rows: u16, state: State, output: &mut Vec<Case>) {
    for filter in [Filter::All, Filter::Account, Filter::Tag, Filter::Name] {
        if shape.scopes == 1 && filter == Filter::Account {
            continue;
        }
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
}

fn exports(profile: Profile, output: &mut Vec<Case>) {
    let page_sizes: &[u16] = if profile == Profile::Standard {
        &[256]
    } else {
        &[16, 256, 1_000]
    };
    for shape in read_shapes(profile) {
        for page_rows in page_sizes {
            for state in [State::Loaded, State::Analyzed, State::Vacuumed] {
                for records in [false, true] {
                    for live in [false, true] {
                        output.push(Case::Export(ExportCase {
                            shape,
                            page_rows: *page_rows,
                            state,
                            records,
                            live,
                        }));
                    }
                }
            }
        }
    }
}

fn lifecycle(profile: Profile, output: &mut Vec<Case>) {
    for shape in read_shapes(profile) {
        if shape.resources().is_ok_and(|rows| rows <= 32_768) {
            for terminal in [
                Terminal::EmptyOnce,
                Terminal::EmptyTwice,
                Terminal::Failed,
                Terminal::Inaccessible,
            ] {
                output.push(Case::Retirement(RetirementCase { shape, terminal }));
            }
        }
        for readers in [1, 2, 8] {
            for page_rows in [16, 256] {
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
