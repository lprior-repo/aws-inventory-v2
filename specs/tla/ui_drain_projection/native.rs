#[allow(dead_code)]
mod worker {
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
    fn check(cases: &[(usize, usize)], revisions: &Revisions) {
        let batch = cases.iter().enumerate().take(CAP);
        let mut expected = Vec::new();
        let mut latest_snapshot = None;
        for lane in [&[0][..], &[1, 2][..], &[3][..], &[4][..], &[5][..]] {
            if let Some((i, &(kind, _))) = batch.clone().rfind(|(i, (kind, stamp))| {
                lane.contains(kind)
                    && *stamp != 0
                    && latest_snapshot.is_none_or(|s| *kind != 4 || *i > s)
            }) {
                if kind == 3 {
                    latest_snapshot = Some(i);
                }
                expected.push(event(kind, i));
            }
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
            println!("{key},{code}");
        }
    }
    fn visit(cases: &mut Vec<(usize, usize)>, limit: usize, rev: &Revisions) -> usize {
        check(cases, rev);
        if cases.len() == limit {
            return 1;
        }
        let mut count = 1;
        for kind in 0..6 {
            for stamp in 0..3 {
                cases.push((kind, stamp));
                count += visit(cases, limit, rev);
                cases.pop();
            }
        }
        count
    }
    pub(super) fn exercise() -> Result<(), String> {
        let revisions = Revisions::default();
        assert_eq!(revisions.refresh()?, 1);
        assert_eq!(revisions.expand()?, 2);
        assert_eq!(visit(&mut Vec::new(), 3, &revisions), 6175);
        let mut prefix = vec![(4, 0); 64];
        prefix.push((3, 1));
        check(&prefix, &revisions);
        prefix[63] = (4, 1);
        check(&prefix, &revisions);
        println!("6175 exhaustive short sequences and 2 exact 64/65 boundary controls matched");
        Ok(())
    }
}
fn main() -> Result<(), String> {
    worker::exercise()
}
