#![expect(
    clippy::panic_in_result_fn,
    reason = "assertions after fallible snapshot traces"
)]

use super::*;
use crate::topology_worker::{Job, TraceSource, Worker};
use makepad_widgets::makepad_platform::thread::SignalToUI;
use std::time::Duration;

const LIMITS: Limits = Limits {
    hops: 3,
    branch: 64,
    reached: 120,
};
type TestResult = Result<(), Box<dyn std::error::Error>>;

fn resource(kind: &str, id: &str) -> Row {
    Row {
        account: "111111111111".into(),
        region: if kind.starts_with("AWS::IAM::") {
            "global"
        } else {
            "us-west-2"
        }
        .into(),
        kind: kind.into(),
        id: id.into(),
        key: format!("key-{id}"),
        name: format!("display-{id}"),
        ..Row::default()
    }
}

fn link(from: &str, to: &str, label: &str, provenance: &str) -> Edge {
    Edge {
        from: format!("key-{from}"),
        to: format!("key-{to}"),
        label: label.into(),
        provenance: provenance.into(),
    }
}

fn fixture() -> Estate {
    Estate {
        nodes: vec![
            resource("AWS::EC2::Instance", "i-1"),
            resource("AWS::IAM::InstanceProfile", "profile"),
            resource("AWS::IAM::Role", "role"),
            resource("AWS::IAM::ManagedPolicy", "policy"),
            resource("AWS::Lambda::Function", "lambda"),
        ]
        .into(),
        edges: vec![
            link(
                "i-1",
                "profile",
                "USES_INSTANCE_PROFILE",
                "record:IamInstanceProfile.Arn",
            ),
            link("profile", "role", "HAS_ROLE", "stored"),
            link("policy", "role", "ATTACHED_TO", "iam:ListEntitiesForPolicy"),
            link("lambda", "role", "ASSUMES_ROLE", "record:Function.Role"),
            link("role", "hidden", "UNAVAILABLE", "hidden"),
            link("hidden", "lambda", "UNAVAILABLE", "hidden"),
        ],
        ..Estate::default()
    }
}

fn node(kind: &str, id: &str) -> GraphNode {
    crate::topology_path::Endpoint::from(resource(kind, id)).node
}

#[tokio::test]
async fn deployment_trace_uses_only_visible_rows_and_keeps_original_keys_and_provenance()
-> TestResult {
    let mut estate = fixture();
    let snapshot = Deployments::capture(&estate).ok_or(INVALID)?;
    let role = node("AWS::IAM::Role", "role");
    let start = node("AWS::EC2::Instance", "i-1");
    let target = node("AWS::Lambda::Function", "lambda");
    let trace = snapshot.trace(&start, Some(&role), LIMITS).await?;
    let graph = trace.graph()?;
    assert_eq!(
        graph.edges.as_slice(),
        estate.edges.get(..2).ok_or(INVALID)?
    );
    assert_eq!(
        graph.nodes.as_slice(),
        estate.nodes.get(..3).ok_or(INVALID)?
    );
    estate.edges.clear();
    assert!(
        snapshot
            .trace(&role, Some(&target), LIMITS)
            .await?
            .graph()?
            .edges
            .is_empty()
    );
    let incoming = snapshot.trace(&role, None, LIMITS).await?;
    let evidence = incoming.witnesses()?;
    assert_eq!(evidence.len(), 5);
    assert!(evidence.iter().any(|(hop, edge)| *hop == 1
        && edge.to == role
        && edge.relation == "ATTACHED_TO"
        && edge.provenance == "iam:ListEntitiesForPolicy"));
    assert!(evidence.iter().any(|(hop, edge)| *hop == 2
        && edge.from == start
        && edge.relation == "USES_INSTANCE_PROFILE"));
    assert!(
        evidence
            .iter()
            .any(|(hop, edge)| *hop == 1 && edge.from == role && edge.relation == "UNAVAILABLE")
    );
    assert!(!incoming.limited());
    Ok(())
}

#[tokio::test]
async fn bidirectional_trace_includes_outgoing_neighbors_in_the_graph() -> TestResult {
    let estate = fixture();
    let snapshot = Deployments::capture(&estate).ok_or(INVALID)?;
    let role = node("AWS::IAM::Role", "role");
    let trace = snapshot.trace(&role, None, LIMITS).await?;
    let graph = trace.graph()?;
    assert!(graph.nodes.iter().any(|row| row.id == "lambda"));
    assert!(graph.edges.iter().any(|edge| edge.label == "UNAVAILABLE"));
    Ok(())
}

#[tokio::test]
async fn missing_or_ambiguous_endpoints_and_partial_graphs_cannot_widen_the_scope() -> TestResult {
    let mut estate = fixture();
    let role = node("AWS::IAM::Role", "role");
    let other = GraphNode {
        account: "222222222222".into(),
        ..role.clone()
    };
    let snapshot = Deployments::capture(&estate).ok_or(INVALID)?;
    assert!(snapshot.trace(&other, None, LIMITS).await.is_err());
    assert!(snapshot.trace(&role, Some(&other), LIMITS).await.is_err());
    let limited = snapshot
        .trace(
            &role,
            None,
            Limits {
                reached: 1,
                ..LIMITS
            },
        )
        .await?;
    assert!(limited.graph()?.truncated);
    let mut duplicate = resource("AWS::IAM::Role", "role");
    duplicate.key = "ambiguous".into();
    Arc::make_mut(&mut estate.nodes).push(duplicate);
    assert!(
        Deployments::capture(&estate)
            .ok_or(INVALID)?
            .trace(&role, None, LIMITS)
            .await
            .is_err()
    );
    estate.edges_truncated = true;
    assert!(Deployments::capture(&estate).is_none());
    Ok(())
}

#[test]
fn queued_deployment_traces_require_no_database_connection() -> TestResult {
    let mut worker = Worker::default();
    let estate = fixture();
    worker.set_deployments(Some(&estate));
    worker.set_deployment_count(Some(u64::try_from(estate.nodes.len())?));
    assert!(matches!(
        worker.trace_source(false)?,
        TraceSource::Database(Some(_))
    ));
    let snapshot = worker.trace_source(true)?;
    let role = node("AWS::IAM::Role", "role");
    let policy = node("AWS::IAM::ManagedPolicy", "policy");
    let path = worker.submit("offline", SignalToUI::default(), |ticket| {
        Job::Path(policy, role.clone(), snapshot.clone(), ticket)
    })?;
    let incoming = worker.submit("offline", SignalToUI::default(), |ticket| {
        Job::Impact(role, snapshot, ticket)
    })?;
    worker.set_deployments(None);
    path.receiver.recv_timeout(Duration::from_secs(3))??;
    incoming.receiver.recv_timeout(Duration::from_secs(3))??;
    Ok(())
}
