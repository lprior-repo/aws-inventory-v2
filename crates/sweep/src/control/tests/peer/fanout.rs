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

    pub(super) async fn response(&self, target: &http::Uri) -> TestResult<Option<&'static str>> {
        if target.path() == "/items" && target.query().is_none() {
            return Ok(Some(
                r#"{"Items":[{"Arn":"p1"},{"Arn":"p2"},{"Arn":"p3"},{"Arn":"p4"}]}"#,
            ));
        }
        if target.path() != "/unused" {
            return Ok(None);
        }
        let body = match target.query() {
            Some("arn=p1") => r#"{"Items":[{"Arn":"c1"}]}"#,
            Some("arn=p2") => r#"{"Items":[{"Arn":"c2"}]}"#,
            Some("arn=p3") => r#"{"Items":[{"Arn":"c3"}]}"#,
            Some("arn=p4") => r#"{"Items":[{"Arn":"c4"}]}"#,
            _ => return Err("unexpected child binding".into()),
        };
        self.children.fetch_add(1, Ordering::Release);
        self.arrived.notify_one();
        self.release.cancelled().await;
        Ok(Some(body))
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
                        Ok(result) => result?,
                        Err(error) if error.is_cancelled() => {},
                        Err(error) => return Err(error.into()),
                    }
                }
                return Ok(());
            },
            Some(result) = tasks.join_next(), if !tasks.is_empty() => result??,
            accepted = listener.accept(), if tasks.len() < 8 => {
                let (socket, _) = accepted?;
                let acceptor = acceptor.clone();
                let mode = Mode::Fanout(Arc::clone(&state));
                tasks.spawn(async move {
                    tokio::time::timeout(Duration::from_secs(10), handle(socket, &acceptor, &mode)).await?
                });
            },
        }
    }
    Err("fanout peer exceeded its event budget".into())
}
