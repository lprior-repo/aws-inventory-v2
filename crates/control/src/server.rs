use std::{path::Path, sync::Arc};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::Notify,
    task::JoinSet,
};
use tokio_util::sync::CancellationToken;

use crate::{
    AuthToken, ControlStore, Endpoint, Error, Id, Lease, ReportHeader, Request, Response, Result,
    endpoint::{Listener, Stream},
    protocol,
};

#[derive(Clone, Default)]
pub struct ServerSignals {
    /// Stops new jobs and exits after the current job. Does not cancel it.
    pub draining: CancellationToken,
    /// Stops socket tasks after the worker has finalized its current job.
    pub stop: CancellationToken,
    pub wake: Arc<Notify>,
}

pub struct Server {
    listener: Listener,
    auth: Option<AuthToken>,
    store: ControlStore,
    lease: Lease,
    signals: ServerSignals,
}

impl Server {
    #[cfg(unix)]
    pub async fn bind(
        path: &Path,
        store: ControlStore,
        lease: Lease,
        signals: ServerSignals,
    ) -> Result<Self> {
        Self::bind_endpoint(&Endpoint::unix(path)?, store, lease, signals).await
    }

    pub async fn bind_endpoint(
        endpoint: &Endpoint,
        store: ControlStore,
        lease: Lease,
        signals: ServerSignals,
    ) -> Result<Self> {
        let listener = endpoint.bind().await?;
        Ok(Self {
            listener,
            auth: endpoint.token(),
            store,
            lease,
            signals,
        })
    }

    pub fn local_address(&self) -> Result<Option<std::net::SocketAddr>> {
        self.listener.local_address()
    }

    /// This task must be spawned separately from a collector using block_in_place.
    /// Every connection is owned by this JoinSet and cancelled/drained on exit.
    pub async fn run(self) -> Result<()> {
        let mut tasks = JoinSet::new();
        let mut failure = None;
        loop {
            tokio::select! {
                biased;
                ()=self.signals.stop.cancelled()=>break,
                joined=tasks.join_next(),if !tasks.is_empty()=>{
                    if joined.is_some_and(|joined|joined.is_err()) { failure=Some(Error::Task);break; }
                }
                accepted=self.listener.accept(),if tasks.len()<usize::from(self.store.options().spec().clients)=>{
                    match accepted {
                        Ok(stream)=>{
                            let store=self.store.clone();let lease=self.lease.clone();let signals=self.signals.clone();
                            let auth=self.auth.clone();
                            tasks.spawn(async move {
                                let timeout=store.options().request_timeout();
                                tokio::select! {
                                    biased;
                                    ()=signals.stop.cancelled()=>{},
                                    result=tokio::time::timeout(timeout,connection(stream,&store,&lease,&signals,auth.as_ref()))=>{
                                        match result {
                                            Ok(Ok(()))=>{},
                                            Ok(Err(error))=>tracing::debug!(code=error.code(),"control connection ended"),
                                            Err(_)=>tracing::debug!("control connection deadline"),
                                        }
                                    }
                                }
                            });
                        }
                        Err(Error::Unauthorized)=>{},
                        Err(error)=>{failure=Some(error);break;}
                    }
                }
            }
        }
        self.signals.stop.cancel();
        while let Some(joined) = tasks.join_next().await {
            if joined.is_err() {
                failure = Some(Error::Task);
            }
        }
        match failure {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

async fn stream_report(
    stream: &mut Stream,
    store: &ControlStore,
    id: &Id,
    header: ReportHeader,
    legacy: Option<&[u8]>,
) -> Result<()> {
    protocol::write_json(
        stream,
        &Response::Report {
            bytes: header.bytes,
            sha256: header.sha256,
        },
    )
    .await?;
    let maximum = crate::MAX_FRAME_BYTES;
    if let Some(bytes) = legacy {
        for chunk in bytes.chunks(maximum) {
            protocol::write(stream, protocol::Kind::Data, chunk).await?;
        }
    } else {
        let mut offset = 0_u32;
        while offset < header.bytes {
            let length = header
                .bytes
                .saturating_sub(offset)
                .min(u32::try_from(maximum).map_err(|_| Error::ReportLimit)?);
            let body = store.report_chunk(id, offset, length).await?;
            if body.len() != usize::try_from(length).map_err(|_| Error::ReportLimit)? {
                return Err(Error::Protocol("stored report truncated"));
            }
            protocol::write(stream, protocol::Kind::Data, &body).await?;
            offset = offset.checked_add(length).ok_or(Error::ReportLimit)?;
        }
    }
    protocol::write(stream, protocol::Kind::End, &[]).await
}

async fn connection(
    mut stream: Stream,
    store: &ControlStore,
    lease: &Lease,
    signals: &ServerSignals,
    auth: Option<&AuthToken>,
) -> Result<()> {
    if let Some(auth) = auth {
        auth.accept(&mut stream).await?;
    } else {
        let mut version = [0_u8; 1];
        stream.read_exact(&mut version).await?;
        if version[0] != crate::PROTOCOL_VERSION_BYTE {
            return Err(Error::Unauthorized);
        }
        stream.write_all(&[crate::PROTOCOL_VERSION_BYTE]).await?;
    }
    let request: Request = protocol::read_json(&mut stream).await?;
    if let Err(error) = request.validate() {
        return send_error(&mut stream, &error).await;
    }
    if let Request::Report { id } = request {
        return match store.report_header(&id).await {
            Ok(header) => match store.convert_legacy_report(&id, &header).await {
                Ok(Some(converted)) => {
                    stream_report(
                        &mut stream,
                        store,
                        &id,
                        converted.header,
                        Some(&converted.bytes),
                    )
                    .await
                }
                Ok(None) => stream_report(&mut stream, store, &id, header, None).await,
                Err(error) => send_error(&mut stream, &error).await,
            },
            Err(error) => send_error(&mut stream, &error).await,
        };
    }
    match dispatch(store, lease, signals, request).await {
        Ok(response) => {
            let drained = matches!(response, Response::Draining);
            let result = protocol::write_json(&mut stream, &response).await;
            if drained {
                signals.draining.cancel();
            }
            result
        }
        Err(error) => send_error(&mut stream, &error).await,
    }
}

async fn send_error(stream: &mut Stream, error: &Error) -> Result<()> {
    protocol::write_json(
        stream,
        &Response::Error {
            code: error.code().to_owned(),
        },
    )
    .await
}

async fn dispatch(
    store: &ControlStore,
    lease: &Lease,
    signals: &ServerSignals,
    request: Request,
) -> Result<Response> {
    match request {
        Request::Ping {} => Ok(Response::Status(store.status().await?)),
        Request::Submit {
            idempotency_key,
            label,
        } => {
            let (job, deduplicated) = store.submit(lease, &idempotency_key, &label).await?;
            signals.wake.notify_one();
            Ok(Response::Submitted { job, deduplicated })
        }
        Request::Job { id } => Ok(Response::Job(store.job(&id).await?)),
        Request::List { after, limit } => {
            let (jobs, next) = store.jobs(after, limit).await?;
            Ok(Response::Jobs { jobs, next })
        }
        Request::Cancel { id } => {
            let job = store.cancel(lease, &id).await?;
            signals.wake.notify_waiters();
            Ok(Response::Job(job))
        }
        Request::Events { after, limit } => {
            let (events, next) = store.events(after, limit).await?;
            Ok(Response::Events { events, next })
        }
        Request::Prune { through, limit } => Ok(Response::Pruned {
            removed: store.prune(lease, through, limit).await?,
        }),
        Request::Drain {} => {
            store.drain(lease).await?;
            // notify after sending the acknowledgment in connection() so the
            // idle worker cannot close this stream before the response is sent.
            Ok(Response::Draining)
        }
        Request::Report { .. } => Err(Error::Protocol("report dispatch")),
    }
}
