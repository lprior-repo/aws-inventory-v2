use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
pub(in crate::control::tests) struct Fanout {
    children: AtomicUsize,
    arrived: tokio::sync::Notify,
    pub(in crate::control::tests) release: CancellationToken,
}

impl Fanout {
    pub(in crate::control::tests) async fn all_children(&self) -> TestResult {
        for _ in 0..5 {
            if self.children.load(Ordering::Acquire) == 4 {
                return Ok(());
            }
            self.arrived.notified().await;
        }
        Err("fanout exceeded child request notification budget".into())
    }

    pub(super) async fn response(
        &self,
        request: &str,
        operation: &str,
    ) -> TestResult<Option<&'static str>> {
        if operation == "ListQueues" {
            return Ok(Some(
                r#"{"QueueUrls":["https://sqs.us-east-1.amazonaws.com/123456789012/p1","https://sqs.us-east-1.amazonaws.com/123456789012/p2","https://sqs.us-east-1.amazonaws.com/123456789012/p3","https://sqs.us-east-1.amazonaws.com/123456789012/p4"]}"#,
            ));
        }
        if operation != "GetQueueAttributes" {
            return Ok(None);
        }
        let body = request.split_once("\r\n\r\n").map_or("", |(_, body)| body);
        let value = serde_json::from_str::<serde_json::Value>(body)?;
        let queue = value
            .get("QueueUrl")
            .and_then(serde_json::Value::as_str)
            .and_then(|url| url.rsplit('/').next())
            .ok_or("child request queue URL absent")?;
        self.children.fetch_add(1, Ordering::Release);
        self.arrived.notify_one();
        self.release.cancelled().await;
        match queue {
            "p1" => Ok(Some(
                r#"{"Attributes":{"QueueArn":"arn:aws:sqs:us-east-1:123456789012:p1","VisibilityTimeout":"30"}}"#,
            )),
            "p2" => Ok(Some(
                r#"{"Attributes":{"QueueArn":"arn:aws:sqs:us-east-1:123456789012:p2","VisibilityTimeout":"30"}}"#,
            )),
            "p3" => Ok(Some(
                r#"{"Attributes":{"QueueArn":"arn:aws:sqs:us-east-1:123456789012:p3","VisibilityTimeout":"30"}}"#,
            )),
            "p4" => Ok(Some(
                r#"{"Attributes":{"QueueArn":"arn:aws:sqs:us-east-1:123456789012:p4","VisibilityTimeout":"30"}}"#,
            )),
            _ => Err("unexpected child queue".into()),
        }
    }
}

pub(super) async fn serve(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    stop: CancellationToken,
    state: Arc<Fanout>,
) -> TestResult {
    let mut tasks = JoinSet::new();
    for _ in 0..32 {
        tokio::select! {
            biased;
            () = stop.cancelled() => {
                tasks.abort_all();
                while let Some(result) = tasks.join_next().await {
                    match result {
                        Ok(resolved_result) => resolved_result?,
                        Err(error) if error.is_cancelled() => {},
                        Err(error) => return Err(error.into()),
                    }
                }
                return Ok(());
            },
            Some(result) = tasks.join_next(), if !tasks.is_empty() => result??,
            accepted = listener.accept(), if tasks.len() < 8 => {
                let (socket, _) = accepted?;
                let acceptor_copy = acceptor.clone();
                let mode = Mode::Fanout(Arc::clone(&state));
                tasks.spawn(async move {
                    tokio::time::timeout(Duration::from_secs(10), handle(socket, &acceptor_copy, &mode)).await?
                });
            },
        }
    }
    Err("fanout peer exceeded its event budget".into())
}
