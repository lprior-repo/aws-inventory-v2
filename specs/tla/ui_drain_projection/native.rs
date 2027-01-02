#[allow(dead_code)]
mod worker {
    use std::io::Write;
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum WorkerEvent {
        GraphStatus { id: usize },
        Graph { id: usize },
        HarnessGraph { id: usize },
        Snapshot { id: usize },
        PageMore { id: usize },
        Estate { id: usize },
    }
    struct Filter;
    struct GraphNode;
    mod protocol {
        include!("exact_protocol.rs");
    }
    use protocol::{Output, Revisions, current_events};

    fn event(kind: usize, id: usize) -> WorkerEvent {
        match kind {
            0 => WorkerEvent::GraphStatus { id },
            1 => WorkerEvent::Graph { id },
            2 => WorkerEvent::HarnessGraph { id },
            3 => WorkerEvent::Snapshot { id },
            4 => WorkerEvent::PageMore { id },
            5 => WorkerEvent::Estate { id },
            _ => unreachable!(),
        }
    }
    const CAP: usize = 64;
    fn latest_in_lane(
        cases: &[(usize, usize)],
        lane: &[usize],
        latest_snapshot: Option<usize>,
    ) -> Option<(usize, usize)> {
        cases
            .iter()
            .enumerate()
            .take(CAP)
            .rfind(|(i, (kind, stamp))| {
                lane.contains(kind)
                    && *stamp != 0
                    && latest_snapshot.is_none_or(|s| *kind != 4 || *i > s)
            })
            .map(|(i, (kind, _))| (i, *kind))
    }

    fn push_latest(
        expected: &mut Vec<WorkerEvent>,
        latest_snapshot: &mut Option<usize>,
        found: Option<(usize, usize)>,
    ) {
        if let Some((i, kind)) = found {
            if kind == 3 {
                *latest_snapshot = Some(i);
            }
            expected.push(event(kind, i));
        }
    }

    fn check(
        cases: &[(usize, usize)],
        revisions: &Revisions,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut expected = Vec::new();
        let mut latest_snapshot = None;
        for lane in [&[0usize][..], &[1, 2][..], &[3][..], &[4][..], &[5][..]] {
            let found = latest_in_lane(cases, lane, latest_snapshot);
            push_latest(&mut expected, &mut latest_snapshot, found);
        }
        let output = cases
            .iter()
            .copied()
            .enumerate()
            .map(|(i, (kind, stamp))| Output {
                revision: match stamp {
                    0 => Some(0),
                    1 => Some(if kind < 3 { 2 } else { 1 }),
                    _ => None,
                },
                event: event(kind, i),
            });
        let actual = current_events(output, revisions);
        assert_eq!(actual, expected, "{cases:?}");
        if cases.len() <= 3 {
            let key = cases
                .iter()
                .fold(0, |key, (kind, stamp)| 19 * key + 1 + 3 * kind + stamp);
            let code = actual.iter().fold(0, |code, item| {
                let id = match item {
                    WorkerEvent::GraphStatus { id }
                    | WorkerEvent::Graph { id }
                    | WorkerEvent::HarnessGraph { id }
                    | WorkerEvent::Snapshot { id }
                    | WorkerEvent::PageMore { id }
                    | WorkerEvent::Estate { id } => id,
                };
                4 * code + id + 1
            });
            writeln!(std::io::stdout().lock(), "{key},{code}")?;
        }
        Ok(())
    }

    fn visit(
        cases: &mut Vec<(usize, usize)>,
        limit: usize,
        rev: &Revisions,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        check(cases, rev)?;
        if cases.len() == limit {
            return Ok(1);
        }
        let mut count = 1;
        let mut stack = vec![(0, 0)];
        while let Some((kind, stamp)) = stack.last_mut() {
            if *kind == 6 {
                stack.pop();
                if !cases.is_empty() {
                    cases.pop();
                }
                continue;
            }
            let child = (*kind, *stamp);
            if *stamp == 2 {
                *stamp = 0;
                *kind += 1;
            } else {
                *stamp += 1;
            }
            cases.push(child);
            count += 1;
            check(cases, rev)?;
            if cases.len() == limit {
                cases.pop();
            } else {
                stack.push((0, 0));
            }
        }
        Ok(count)
    }

    pub(super) fn exercise() -> Result<(), Box<dyn std::error::Error>> {
        let revisions = Revisions::default();
        assert_eq!(revisions.refresh()?, 1);
        assert_eq!(revisions.expand()?, 2);
        assert_eq!(visit(&mut Vec::new(), 3, &revisions)?, 6175);
        let mut prefix = vec![(4, 0); 64];
        prefix.push((3, 1));
        check(&prefix, &revisions)?;
        let slot = prefix.get_mut(63).ok_or("boundary control slot missing")?;
        *slot = (4, 1);
        check(&prefix, &revisions)?;
        writeln!(
            std::io::stdout().lock(),
            "6175 exhaustive short sequences and 2 exact 64/65 boundary controls matched"
        )?;
        Ok(())
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    worker::exercise()
}
