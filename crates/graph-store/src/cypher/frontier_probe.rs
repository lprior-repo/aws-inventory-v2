use super::{Direction, layer};
use crate::falkor::FalkorDb;
use crate::{EdgeRow, GraphBackend, NodeKey, NodeRow, Provenance, response};
use inventory_core::inventory::{AccountId, Kind, Region, Relation, ResourceId};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const WARMUP: usize = 5;
const SAMPLES: usize = 30;
const COUNTS: [usize; 3] = [1, 100, 499];

#[tokio::test]
#[ignore = "requires loopback INVENTORY_GRAPH_URL; native frontier query benchmark"]
async fn native_frontier_probe() -> TestResult {
    let endpoint = std::env::var("INVENTORY_GRAPH_URL")?;
    let client = loopback_client(&endpoint)?;
    let name = format!(
        "inventory_frontier_probe_{}_{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let mut connection = client.get_multiplexed_async_connection().await?;
    let graphs: Vec<String> = redis::cmd("GRAPH.LIST")
        .query_async(&mut connection)
        .await?;
    assert!(!graphs.contains(&name), "fresh probe graph already exists");
    let graph = FalkorDb::connect(&endpoint, &name)?;
    let result = run(&graph, &mut connection, &name).await;
    let cleanup = cleanup(&mut connection, &name).await;
    match (result, cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
        (Err(error), Err(failed_cleanup)) => {
            Err(format!("{error}; cleanup failed: {failed_cleanup}").into())
        }
    }
}

fn loopback_client(endpoint: &str) -> TestResult<redis::Client> {
    let client = redis::Client::open(endpoint)?;
    match client.get_connection_info().addr() {
        redis::ConnectionAddr::Tcp(host, _)
            if matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1") => {}
        _ => return Err("probe requires an explicit loopback TCP endpoint".into()),
    }
    Ok(client)
}

async fn run(
    graph: &FalkorDb,
    connection: &mut redis::aio::MultiplexedConnection,
    name: &str,
) -> TestResult {
    let fixture = Fixture::new()?;
    fixture.seed(graph).await?;
    for phase in [Phase::Absent, Phase::Present, Phase::OrderedControl] {
        run_phase(&fixture, graph, connection, name, phase).await?;
    }
    Ok(())
}

async fn run_phase(
    fixture: &Fixture,
    graph: &FalkorDb,
    connection: &mut redis::aio::MultiplexedConnection,
    name: &str,
    phase: Phase,
) -> TestResult {
    fixture.configure(graph, phase).await?;
    for count in COUNTS {
        for direction in [Direction::Both, Direction::Incoming] {
            let case = Case::new(fixture, count, phase, direction)?;
            case.measure(graph).await?;
            if count == 499 {
                case.explain(connection, name).await?;
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Absent,
    Present,
    OrderedControl,
}

struct Fixture {
    root: NodeKey,
    outside: NodeKey,
    frontier: Vec<NodeKey>,
}

impl Fixture {
    fn new() -> TestResult<Self> {
        let mut ranked = (0..499)
            .map(|index| {
                let key = key(&format!("frontier-{index:03}"))?;
                Ok((crate::encoding::digest(&key)?, key))
            })
            .collect::<TestResult<Vec<_>>>()?;
        ranked.sort_by(|left, right| right.0.cmp(&left.0));
        Ok(Self {
            root: key("root")?,
            outside: key("outside")?,
            frontier: ranked.into_iter().map(|(_, key)| key).collect(),
        })
    }

    async fn seed(&self, graph: &FalkorDb) -> TestResult {
        graph.claim_projection(1).await?;
        for key in self.frontier.iter().chain([&self.root, &self.outside]) {
            graph
                .upsert_node(&NodeRow {
                    key: key.clone(),
                    name: None,
                    content_hash: [0; 32],
                })
                .await?;
        }
        let edges = self
            .frontier
            .iter()
            .map(|key| edge(&self.root, key))
            .collect::<TestResult<Vec<_>>>()?;
        graph.replace_edges(&self.root, &edges).await?;
        Ok(())
    }

    async fn configure(&self, graph: &FalkorDb, phase: Phase) -> TestResult {
        let count = match phase {
            Phase::Absent => 0,
            Phase::Present => 1,
            Phase::OrderedControl => self.frontier.len(),
        };
        let edges = self
            .frontier
            .iter()
            .take(count)
            .map(|key| edge(&self.outside, key))
            .collect::<TestResult<Vec<_>>>()?;
        graph.replace_edges(&self.outside, &edges).await?;
        Ok(())
    }
}

struct Case {
    query: String,
    expected: Vec<EdgeRow>,
    count: usize,
    limit: usize,
    phase: Phase,
    incoming: bool,
}

impl Case {
    fn new(
        fixture: &Fixture,
        count: usize,
        phase: Phase,
        direction: Direction,
    ) -> TestResult<Self> {
        let frontier = fixture.frontier.get(..count).ok_or("missing frontier")?;
        let mut visited = frontier.to_vec();
        visited.push(fixture.root.clone());
        let limit = if matches!(phase, Phase::OrderedControl) {
            2
        } else {
            1
        };
        let expected_count = if matches!(phase, Phase::Absent) {
            0
        } else {
            limit
        };
        let expected = frontier
            .iter()
            .take(expected_count)
            .map(|key| edge(&fixture.outside, key))
            .collect::<TestResult<Vec<_>>>()?;
        Ok(Self {
            query: layer(frontier, &visited, limit, direction)?,
            expected,
            count,
            limit,
            phase,
            incoming: matches!(direction, Direction::Incoming),
        })
    }

    async fn measure(&self, graph: &FalkorDb) -> TestResult {
        let mut session = graph.read_session().await?;
        for _ in 0..WARMUP {
            self.check(&session.request(&self.query).await?)?;
        }
        let mut samples = [0_u128; SAMPLES];
        for elapsed in &mut samples {
            let started = Instant::now();
            let response = std::hint::black_box(session.request(&self.query).await?);
            *elapsed = started.elapsed().as_nanos();
            self.check(&response)?;
        }
        println!(
            "FRONTIER_PROBE phase={:?} count={} incoming={} limit={} warmup={WARMUP} sample_ns={samples:?}",
            self.phase, self.count, self.incoming, self.limit
        );
        Ok(())
    }

    fn check(&self, value: &redis::Value) -> TestResult {
        let edges = response::edges(value, self.limit)?;
        let stable = if self.limit == 1 {
            edges.is_empty() == self.expected.is_empty()
        } else {
            edges == self.expected
        };
        if !stable {
            return Err("query changed existence or admitted edge order".into());
        }
        Ok(())
    }

    async fn explain(
        &self,
        connection: &mut redis::aio::MultiplexedConnection,
        name: &str,
    ) -> TestResult {
        for command in ["GRAPH.EXPLAIN", "GRAPH.PROFILE"] {
            let lines: Vec<String> = redis::cmd(command)
                .arg(name)
                .arg(&self.query)
                .query_async(connection)
                .await?;
            println!(
                "FRONTIER_PLAN command={command} phase={:?} count={} incoming={} limit={} lines={lines:?}",
                self.phase, self.count, self.incoming, self.limit
            );
        }
        Ok(())
    }
}

fn key(id: &str) -> TestResult<NodeKey> {
    Ok(NodeKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Vpc")?,
        id: ResourceId::parse(id)?,
    })
}

fn edge(from: &NodeKey, to: &NodeKey) -> TestResult<EdgeRow> {
    Ok(EdgeRow {
        from: from.clone(),
        to: to.clone(),
        relation: Relation::parse("REFERS_TO")?,
        provenance: Provenance::parse("frontier-probe")?,
    })
}

async fn cleanup(connection: &mut redis::aio::MultiplexedConnection, name: &str) -> TestResult {
    let deleted = redis::cmd("GRAPH.DELETE")
        .arg(name)
        .query_async::<String>(connection)
        .await;
    let removed = redis::cmd("DEL")
        .arg(format!("aws-inventory:projection-owner:{name}"))
        .query_async::<u64>(connection)
        .await;
    deleted?;
    assert_eq!(removed?, 1, "probe projection fence was not removed");
    Ok(())
}

#[path = "frontier_probe/singleton.rs"]
mod singleton;
