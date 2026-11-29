use sha2::{Digest, Sha256};
use std::{path::Path, time::Duration};
use tokio::io::{AsyncWrite, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

use crate::{
    Endpoint, Error, Id, Job, Request, Response, Result, endpoint::Stream, model, protocol,
};

#[derive(Clone, Copy, Debug)]
pub struct ClientOptions {
    pub timeout: Duration,
    pub maximum_report_bytes: u32,
    pub poll_interval: Duration,
}

impl Default for ClientOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(10),
            maximum_report_bytes: 134_217_728,
            poll_interval: Duration::from_millis(250),
        }
    }
}

pub struct Client {
    endpoint: Endpoint,
    options: ClientOptions,
}

impl Client {
    #[cfg(unix)]
    pub fn new(path: &Path, options: ClientOptions) -> Result<Self> {
        Self::with_endpoint(Endpoint::unix(path)?, options)
    }
    pub fn with_endpoint(endpoint: Endpoint, options: ClientOptions) -> Result<Self> {
        if options.timeout < Duration::from_millis(10)
            || options.timeout > Duration::from_secs(3600)
            || options.maximum_report_bytes > 134_217_728
            || options.poll_interval < Duration::from_millis(10)
            || options.poll_interval > Duration::from_secs(60)
        {
            return Err(Error::Invalid("control client options"));
        }
        Ok(Self { endpoint, options })
    }

    pub async fn request(&self, request: &Request, cancel: &CancellationToken) -> Result<Response> {
        request.validate()?;
        if matches!(request, Request::Report { .. }) {
            return Err(Error::Invalid("use report_to for streaming reports"));
        }
        let work = async {
            let mut stream = self.endpoint.connect().await?;
            protocol::write_json(&mut stream, request).await?;
            let response = protocol::read_json(&mut stream).await?;
            match response {
                Response::Error { code } => Err(Error::Remote(code)),
                response => Ok(response),
            }
        };
        tokio::select! {
            biased;
            ()=cancel.cancelled()=>Err(Error::Cancelled),
            result=tokio::time::timeout(self.options.timeout,work)=>result.map_err(|_|Error::Deadline)?,
        }
    }

    pub async fn wait(
        &self,
        id: &Id,
        maximum: Duration,
        cancel: &CancellationToken,
    ) -> Result<Job> {
        if maximum.is_zero() || maximum > Duration::from_secs(604_800) {
            return Err(Error::Invalid("wait duration"));
        }
        let work = async {
            loop {
                let Response::Job(job) = self
                    .request(&Request::Job { id: id.clone() }, cancel)
                    .await?
                else {
                    return Err(Error::Protocol("job response"));
                };
                if job.state.terminal() {
                    return Ok(job);
                }
                tokio::select! {biased;()=cancel.cancelled()=>return Err(Error::Cancelled),()=tokio::time::sleep(self.options.poll_interval)=>{}}
            }
        };
        tokio::time::timeout(maximum, work)
            .await
            .map_err(|_| Error::Deadline)?
    }

    /// Caller owns publication: on any failure the destination may contain a
    /// prefix and must not be exposed as a complete report. No whole-report Vec.
    pub async fn report_to(
        &self,
        id: &Id,
        writer: &mut (impl AsyncWrite + Unpin),
        cancel: &CancellationToken,
    ) -> Result<(u32, String)> {
        let work = async {
            let mut stream = self.endpoint.connect().await?;
            protocol::write_json(&mut stream, &Request::Report { id: id.clone() }).await?;
            let response: Response = protocol::read_json(&mut stream).await?;
            let (bytes, hash) = match response {
                Response::Report { bytes, sha256 } => (bytes, sha256),
                Response::Error { code } => return Err(Error::Remote(code)),
                _ => return Err(Error::Protocol("report header")),
            };
            if bytes == 0 || bytes > self.options.maximum_report_bytes || hash.len() != 64 {
                return Err(Error::ReportLimit);
            }
            receive_report(&mut stream, writer, bytes, &hash).await?;
            Ok((bytes, hash))
        };
        tokio::select! {
            biased;
            ()=cancel.cancelled()=>Err(Error::Cancelled),
            result=tokio::time::timeout(self.options.timeout,work)=>result.map_err(|_|Error::Deadline)?,
        }
    }
}

async fn receive_report(
    stream: &mut Stream,
    writer: &mut (impl AsyncWrite + Unpin),
    bytes: u32,
    hash: &str,
) -> Result<()> {
    let mut actual = 0_u32;
    let mut digest = Sha256::new();
    while actual < bytes {
        let frame = protocol::read(stream).await?;
        if frame.kind != protocol::Kind::Data || frame.body.is_empty() {
            return Err(Error::Protocol("report data"));
        }
        let length = u32::try_from(frame.body.len()).map_err(|_| Error::ReportLimit)?;
        actual = actual.checked_add(length).ok_or(Error::ReportLimit)?;
        if actual > bytes {
            return Err(Error::Protocol("report exceeds header length"));
        }
        digest.update(&frame.body);
        writer.write_all(&frame.body).await?;
    }
    let end = protocol::read(stream).await?;
    if end.kind != protocol::Kind::End
        || !end.body.is_empty()
        || model::hex(&digest.finalize()) != hash
    {
        return Err(Error::Protocol("report digest or terminator"));
    }
    writer.flush().await?;
    Ok(())
}
