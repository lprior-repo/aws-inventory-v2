use sha2::{Digest, Sha256};
use std::{future::Future, path::Path, time::Duration};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

use crate::{Endpoint, Error, Id, Job, Request, Response, Result, model, protocol};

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
            || options.maximum_report_bytes == 0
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
                Response::Status(_)
                | Response::Submitted { .. }
                | Response::Job(_)
                | Response::Jobs { .. }
                | Response::Events { .. }
                | Response::Report { .. }
                | Response::Draining
                | Response::Pruned { .. } => Ok(response),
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
        tokio::time::timeout(maximum, self.poll_until_terminal(id, cancel))
            .await
            .map_err(|_| Error::Deadline)?
    }

    async fn poll_until_terminal(&self, id: &Id, cancel: &CancellationToken) -> Result<Job> {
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
    }

    /// Caller owns publication: on any failure the destination may contain a
    /// prefix and must not be exposed as a complete report. No whole-report Vec.
    /// The timeout applies separately to handshake, frames, and sink operations.
    pub async fn report_to(
        &self,
        id: &Id,
        writer: &mut (impl AsyncWrite + Unpin),
        cancel: &CancellationToken,
    ) -> Result<(u32, String)> {
        let deadline = self.options.timeout;
        let work = async {
            let (mut stream, response) = report_step(deadline, async {
                let mut stream = self.endpoint.connect().await?;
                protocol::write_json(&mut stream, &Request::Report { id: id.clone() }).await?;
                let response: Response = protocol::read_json(&mut stream).await?;
                Ok((stream, response))
            })
            .await?;
            let (bytes, hash) = match response {
                Response::Report { bytes, sha256 } => (bytes, sha256),
                Response::Error { code } => return Err(Error::Remote(code)),
                Response::Status(_)
                | Response::Submitted { .. }
                | Response::Job(_)
                | Response::Jobs { .. }
                | Response::Events { .. }
                | Response::Draining
                | Response::Pruned { .. } => return Err(Error::Protocol("report header")),
            };
            if bytes == 0
                || bytes > self.options.maximum_report_bytes
                || hash.len() != 64
                || !hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(Error::ReportLimit);
            }
            receive_report(&mut stream, writer, bytes, &hash, deadline).await?;
            Ok((bytes, hash))
        };
        tokio::select! {
            biased;
            ()=cancel.cancelled()=>Err(Error::Cancelled),
            result=work=>result,
        }
    }
}

async fn report_step<T>(deadline: Duration, work: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(deadline, work)
        .await
        .map_err(|_| Error::Deadline)?
}

async fn receive_report(
    stream: &mut (impl AsyncRead + Unpin),
    writer: &mut (impl AsyncWrite + Unpin),
    bytes: u32,
    hash: &str,
    deadline: Duration,
) -> Result<()> {
    let limit = deadline.saturating_mul(12).min(Duration::from_secs(3600));
    report_step(limit, stream_report(stream, writer, bytes, hash, deadline)).await
}

async fn stream_report(
    stream: &mut (impl AsyncRead + Unpin),
    writer: &mut (impl AsyncWrite + Unpin),
    bytes: u32,
    hash: &str,
    deadline: Duration,
) -> Result<()> {
    let mut actual = 0_u32;
    let mut digest = Sha256::new();
    while actual < bytes {
        let frame = report_step(deadline, protocol::read(stream)).await?;
        if frame.kind != protocol::Kind::Data || frame.body.is_empty() {
            return Err(Error::Protocol("report data"));
        }
        let length = u32::try_from(frame.body.len()).map_err(|_| Error::ReportLimit)?;
        actual = actual.checked_add(length).ok_or(Error::ReportLimit)?;
        if actual > bytes {
            return Err(Error::Protocol("report exceeds header length"));
        }
        digest.update(&frame.body);
        report_step(deadline, async { Ok(writer.write_all(&frame.body).await?) }).await?;
    }
    let end = report_step(deadline, protocol::read(stream)).await?;
    if end.kind != protocol::Kind::End
        || !end.body.is_empty()
        || model::hex(&digest.finalize()) != hash
    {
        return Err(Error::Protocol("report digest or terminator"));
    }
    report_step(deadline, async { Ok(writer.flush().await?) }).await?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::{Duration, Error, Result, model, protocol, receive_report};
    use sha2::{Digest, Sha256};

    #[tokio::test(start_paused = true)]
    async fn progressing_report_can_exceed_one_operation_timeout() -> Result<()> {
        let (mut sender, mut receiver) = tokio::io::duplex(128);
        let mut output = Vec::new();
        let digest = model::hex(&Sha256::digest(b"abcd"));
        let send = async {
            tokio::time::sleep(Duration::from_millis(6)).await;
            protocol::write(&mut sender, protocol::Kind::Data, b"ab").await?;
            tokio::time::sleep(Duration::from_millis(6)).await;
            protocol::write(&mut sender, protocol::Kind::Data, b"cd").await?;
            protocol::write(&mut sender, protocol::Kind::End, b"").await
        };
        let (sent, received) = tokio::join!(
            send,
            receive_report(
                &mut receiver,
                &mut output,
                4,
                &digest,
                Duration::from_millis(10)
            )
        );
        sent?;
        received?;
        assert_eq!(output, b"abcd");
        Ok(())
    }

    async fn trickle(sender: &mut tokio::io::DuplexStream) -> crate::Result<()> {
        for _ in 0..32 {
            tokio::time::sleep(Duration::from_millis(6)).await;
            protocol::write(sender, protocol::Kind::Data, b"a").await?;
        }
        protocol::write(sender, protocol::Kind::End, b"").await
    }

    #[tokio::test(start_paused = true)]
    async fn trickling_frames_hit_the_total_deadline() {
        let (mut sender, mut receiver) = tokio::io::duplex(1024);
        let send = trickle(&mut sender);
        let mut output = Vec::new();
        let (_, received) = tokio::join!(
            send,
            receive_report(
                &mut receiver,
                &mut output,
                32,
                "",
                Duration::from_millis(10)
            )
        );
        assert!(matches!(received, Err(Error::Deadline)));
        assert!(!output.is_empty() && output.len() < 32);
    }

    #[tokio::test(start_paused = true)]
    async fn stalled_report_frame_obeys_operation_timeout() {
        let (_sender, mut receiver) = tokio::io::duplex(128);
        assert!(matches!(
            receive_report(
                &mut receiver,
                &mut tokio::io::sink(),
                4,
                "",
                Duration::from_millis(10),
            )
            .await,
            Err(Error::Deadline)
        ));
    }
}
