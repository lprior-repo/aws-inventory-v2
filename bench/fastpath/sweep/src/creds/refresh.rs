//! Credentials that expire are renewed before they lapse.
//!
//! The sweep-bound opener loads the chain once. If the credentials expire, it starts one background
//! thread (a blocking thread, since the chain makes blocking HTTPS calls) that reloads
//! the whole chain `refresh_margin_secs` before expiry, or at once when a caller reports
//! that the credentials were refused as expired. Readers call
//! [`CredentialsHandle::current`] per request and never wait for a refresh.

use super::{Error, Loaded, Result, now_unix};
use super::{Options, Paths, Source, load_with_options, run_process};
use fastpath::sigv4::Credentials;
use std::sync::{Arc, OnceLock, mpsc};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// Authenticates a credential set and returns its AWS account ID. The caller owns the
/// transport and should enforce its own bounded deadline; refresh invokes it only on the
/// dedicated blocking refresher thread, before publishing a generation.
pub type AccountValidator = Arc<dyn Fn(&Credentials) -> Result<String> + Send + Sync>;

fn account_matches(
    credentials: &Credentials,
    expected: Option<&str>,
    validator: Option<&AccountValidator>,
) -> bool {
    match (expected, validator) {
        (Some(expected), Some(validate)) => {
            validate(credentials).is_ok_and(|actual| actual == expected)
        }
        _ => expected.is_none() && validator.is_none(),
    }
}

/// Shortest wait between two refreshes.
const MIN_REFRESH_WAIT: Duration = Duration::from_secs(1);
/// Consecutive failed refreshes before the refresher stops. The last credentials stay in
/// place, and a caller waiting for a refresh gets `None`.
const MAX_REFRESH_FAILURES: u32 = 10;
/// Wait after the first failed refresh; it grows by this much per failure, up to the cap.
const RETRY_STEP: Duration = Duration::from_secs(5);
const RETRY_CAP: Duration = Duration::from_secs(60);

/// One set of credentials and where they came from.
pub struct Current {
    pub credentials: Arc<Credentials>,
    pub source: Source,
    /// Unix time the credentials expire, when the source says so.
    pub expires_at: Option<i64>,
    /// 0 for the first load, then one more for each refresh.
    pub generation: u64,
}

impl Current {
    fn new(loaded: Loaded, generation: u64) -> Self {
        Self {
            credentials: Arc::new(loaded.credentials),
            source: loaded.source,
            expires_at: loaded.expires_at,
            generation,
        }
    }
}

/// The current credentials. Share it behind an `Arc`; reading it is a lock and an `Arc`
/// clone, so it can be called per request.
pub struct CredentialsHandle {
    rx: watch::Receiver<Arc<Current>>,
    /// Sends the generation a caller saw expire. `None` when no refresher runs.
    nudge: Option<mpsc::SyncSender<u64>>,
}

impl CredentialsHandle {
    /// The current credentials.
    pub fn current(&self) -> Arc<Credentials> {
        Arc::clone(&self.rx.borrow().credentials)
    }

    /// The current set, with its source, expiry and generation.
    pub fn snapshot(&self) -> Arc<Current> {
        self.rx.borrow().clone()
    }

    /// The generation of the current credentials.
    pub fn generation(&self) -> u64 {
        self.rx.borrow().generation
    }

    /// Reports that the credentials of `generation` were refused as expired. The refresher
    /// reloads at once, unless it has already replaced them. Does nothing when no refresher runs.
    pub fn report_expired(&self, generation: u64) {
        if let Some(nudge) = &self.nudge {
            let _ = nudge.try_send(generation);
        }
    }

    /// Waits until a generation newer than `seen` is in place, and returns it. Returns
    /// `None` when no refresh can come: nothing expires, or the refresher stopped.
    /// Callers should wrap this in a timeout.
    pub async fn refreshed_after(&self, seen: u64) -> Option<Arc<Current>> {
        let mut rx = self.rx.clone();
        match rx.wait_for(|c| c.generation > seen).await {
            Ok(current) => Some(Arc::clone(&*current)),
            Err(_) => None,
        }
    }
}

/// Test-only opener with the environment and files injected.
#[cfg(test)]
pub(super) fn open_with(
    profile: Option<String>,
    get: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>,
    paths: Paths,
    opts: Options,
) -> Result<CredentialsHandle> {
    open_with_account_validator(profile, get, paths, opts, None, None, None)
}

/// Open with shared sweep identity state. The refresher remains unable to publish a
/// generation until the initial GetCallerIdentity chain binds the account.
pub(super) fn open_with_identity_state(
    profile: Option<String>,
    get: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>,
    paths: Paths,
    opts: Options,
    identity: Arc<OnceLock<String>>,
    validator: AccountValidator,
) -> Result<CredentialsHandle> {
    open_with_account_validator(
        profile,
        get,
        paths,
        opts,
        None,
        Some(validator),
        Some(identity),
    )
}

/// Open with an established account and an injectable authenticated identity check. A
/// refreshed set is never published unless the validator returns the established account.
pub(super) fn open_with_account_validator(
    profile: Option<String>,
    get: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>,
    paths: Paths,
    opts: Options,
    expected_account: Option<String>,
    validator: Option<AccountValidator>,
    identity: Option<Arc<OnceLock<String>>>,
) -> Result<CredentialsHandle> {
    let loaded = load_with_options(profile.as_deref(), &*get, &paths, &run_process, &opts)?;
    let Some(expires) = loaded.expires_at else {
        // Nothing expires. Dropping the sender lets waiters return at once.
        let (_tx, rx) = watch::channel(Arc::new(Current::new(loaded, 0)));
        return Ok(CredentialsHandle { rx, nudge: None });
    };
    let (tx, rx) = watch::channel(Arc::new(Current::new(loaded, 0)));
    let (nudge_tx, nudge_rx) = mpsc::sync_channel(1);
    let refresher = Refresher {
        profile,
        get,
        paths,
        opts,
        tx,
        expires,
        expected_account,
        validator,
        identity,
    };
    std::thread::Builder::new()
        .name("fastsweep-creds".into())
        .spawn(move || refresher.run(&nudge_rx))
        .map_err(|e| {
            Error::Credentials(format!(
                "cannot start the credential refresher: {}",
                e.kind()
            ))
        })?;
    Ok(CredentialsHandle {
        rx,
        nudge: Some(nudge_tx),
    })
}

/// The thread's state. It ends when the handle is dropped (the nudge channel closes),
/// after too many failures, or when refreshed credentials no longer expire.
struct Refresher {
    profile: Option<String>,
    get: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>,
    paths: Paths,
    opts: Options,
    tx: watch::Sender<Arc<Current>>,
    /// Expiry of the credentials in place when the thread started.
    expires: i64,
    expected_account: Option<String>,
    validator: Option<AccountValidator>,
    identity: Option<Arc<OnceLock<String>>>,
}

impl Refresher {
    fn run(self, nudges: &mpsc::Receiver<u64>) {
        let mut expires = self.expires;
        let mut failures = 0_u32;
        loop {
            let current = self.tx.borrow().clone();
            let wait = match failures {
                0 => refresh_wait(expires, now_unix(), self.opts.refresh_margin_secs),
                n => retry_wait(n),
            };
            let deadline = Instant::now() + wait;
            let due = match nudges.recv_timeout(wait) {
                // A burst of reports for the same generation is one nudge.  Once a
                // refresh has failed, do not let that burst bypass the retry timer.
                Ok(seen) if failures == 0 && seen == current.generation => {
                    while nudges.try_recv().is_ok() {}
                    true
                }
                Ok(_) if failures != 0 => {
                    while nudges.try_recv().is_ok() {}
                    // Keep the failure backoff anchored to its original deadline;
                    // a continuous nudge stream must not starve the retry.
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        true
                    } else {
                        std::thread::sleep(remaining);
                        true
                    }
                }
                Ok(_) => {
                    while nudges.try_recv().is_ok() {}
                    false
                }
                Err(mpsc::RecvTimeoutError::Timeout) => true,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            };
            if !due {
                continue;
            }
            // An expiry refusal can arrive before the identity chain completes. Keep
            // the old generation in place until that chain has authenticated it.
            if let Some(identity) = &self.identity {
                while identity.get().is_none() {
                    match nudges.recv_timeout(Duration::from_millis(100)) {
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                }
            }
            let loaded = load_with_options(
                self.profile.as_deref(),
                &*self.get,
                &self.paths,
                &run_process,
                &self.opts,
            );
            match loaded {
                Ok(loaded) => {
                    // A provider reload must not silently change credential source while
                    // collectors are still scoped to the original identity. Keep the old
                    // generation and enter the normal bounded backoff instead.
                    if loaded.source != current.source {
                        failures += 1;
                        if failures >= MAX_REFRESH_FAILURES {
                            return;
                        }
                        continue;
                    }
                    let expected = self.expected_account.as_deref().or_else(|| {
                        self.identity
                            .as_ref()
                            .and_then(|identity| identity.get().map(String::as_str))
                    });
                    let validation = if self.identity.is_some()
                        || self.expected_account.is_some()
                        || self.validator.is_some()
                    {
                        account_matches(&loaded.credentials, expected, self.validator.as_ref())
                    } else {
                        true
                    };
                    if !validation {
                        failures += 1;
                        if failures >= MAX_REFRESH_FAILURES {
                            return;
                        }
                        continue;
                    }
                    failures = 0;
                    let Some(next) = loaded.expires_at else {
                        self.tx
                            .send_replace(Arc::new(Current::new(loaded, current.generation + 1)));
                        return;
                    };
                    expires = next;
                    self.tx
                        .send_replace(Arc::new(Current::new(loaded, current.generation + 1)));
                }
                Err(_) => {
                    failures += 1;
                    if failures >= MAX_REFRESH_FAILURES {
                        return;
                    }
                }
            }
        }
    }
}

/// How long to wait before the next refresh: until `margin` seconds before `expires`,
/// and never less than [`MIN_REFRESH_WAIT`].
fn refresh_wait(expires: i64, now: i64, margin: i64) -> Duration {
    let secs = expires.saturating_sub(now).saturating_sub(margin);
    Duration::from_secs(u64::try_from(secs).unwrap_or(0)).max(MIN_REFRESH_WAIT)
}

/// Back-off after `failures` failed refreshes in a row.
fn retry_wait(failures: u32) -> Duration {
    RETRY_STEP.saturating_mul(failures).min(RETRY_CAP)
}

#[cfg(test)]
mod tests {
    use super::super::testkit::{Scratch, creds_xml, serve};
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn token_env(dir: &Scratch) -> (Arc<dyn Fn(&str) -> Option<String> + Send + Sync>, Paths) {
        let token = dir.write("token", "web-token-value\n");
        let token = token.display().to_string();
        let get = move |name: &str| match name {
            "AWS_WEB_IDENTITY_TOKEN_FILE" => Some(token.clone()),
            "AWS_ROLE_ARN" => Some("arn:aws:iam::123456789012:role/irsa".to_owned()),
            "AWS_REGION" => Some("us-east-1".to_owned()),
            _ => None,
        };
        let paths = Paths {
            credentials: None,
            config: None,
        };
        let get: Arc<dyn Fn(&str) -> Option<String> + Send + Sync> = Arc::new(get);
        (get, paths)
    }

    fn opts(url: &str, margin: i64) -> Options {
        Options {
            sts_endpoint: Some(url.to_owned()),
            tls: None,
            refresh_margin_secs: margin,
            ..Options::default()
        }
    }

    #[test]
    fn the_refresh_wait_stops_margin_seconds_before_expiry() {
        assert_eq!(refresh_wait(1000, 0, 300), Duration::from_secs(700));
        assert_eq!(refresh_wait(100, 0, 300), MIN_REFRESH_WAIT);
        assert_eq!(refresh_wait(i64::MIN, i64::MAX, 300), MIN_REFRESH_WAIT);
        assert_eq!(retry_wait(1), Duration::from_secs(5));
        assert_eq!(retry_wait(99), RETRY_CAP);
    }

    #[tokio::test]
    async fn credentials_are_renewed_before_they_expire() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let stub = serve(move |_| {
            // First answer expires within the margin, so the refresher renews soon.
            let n = counter.fetch_add(1, Ordering::SeqCst);
            let body = if n == 0 {
                creds_xml("ASIAFIRST", "s1", "t1", 62)
            } else {
                creds_xml("ASIASECOND", "s2", "t2", 3600)
            };
            (200, body)
        });
        let dir = Scratch::new("renew");
        let (get, paths) = token_env(&dir);
        // Margin 61 s: the first credentials (62 s left) are due after about one second.
        let handle = open_with(None, get, paths, opts(&stub.url, 61)).expect("open");
        assert_eq!(handle.current().access_key_id, "ASIAFIRST");
        let renewed = tokio::time::timeout(Duration::from_secs(10), handle.refreshed_after(0))
            .await
            .expect("renewed in time")
            .expect("a refresh is coming");
        assert_eq!(renewed.generation, 1);
        assert_eq!(handle.current().access_key_id, "ASIASECOND");
        assert!(calls.load(Ordering::SeqCst) >= 2);
    }

    #[test]
    fn account_checker_rejects_credentials_from_another_account() {
        let credentials = Credentials {
            access_key_id: "ASIAREFRESH".into(),
            secret_access_key: "secret".into(),
            session_token: None,
        };
        let validator: AccountValidator = Arc::new(|_| Ok("999999999999".to_owned()));
        assert!(!account_matches(
            &credentials,
            Some("123456789012"),
            Some(&validator)
        ));
        let validator: AccountValidator = Arc::new(|_| Ok("123456789012".to_owned()));
        assert!(account_matches(
            &credentials,
            Some("123456789012"),
            Some(&validator)
        ));
        assert!(!account_matches(&credentials, Some("123456789012"), None));
    }

    #[tokio::test]
    async fn bound_refresh_waits_for_identity_then_verifies_with_signed_sts() {
        let assume_calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&assume_calls);
        let provider = serve(move |request| match request.param("Action").as_deref() {
            Some("AssumeRoleWithWebIdentity") => {
                let n = counter.fetch_add(1, Ordering::SeqCst);
                let key = if n == 0 { "ASIAFIRST" } else { "ASIASECOND" };
                (200, creds_xml(key, "secret", "session", 3600))
            }
            _ => (400, String::new()),
        });
        let verifier = serve(|request| {
            if request.param("Action").as_deref() == Some("GetCallerIdentity") {
                (
                    200,
                    "<GetCallerIdentityResponse><GetCallerIdentityResult><Account>123456789012</Account></GetCallerIdentityResult></GetCallerIdentityResponse>".to_owned(),
                )
            } else {
                (400, String::new())
            }
        });
        let dir = Scratch::new("bound-refresh");
        let (get, paths) = token_env(&dir);
        let identity = Arc::new(OnceLock::new());
        let validator_calls = Arc::new(AtomicUsize::new(0));
        let calls = Arc::clone(&validator_calls);
        let verifier_url = verifier.url.clone();
        let validator: AccountValidator = Arc::new(move |credentials| {
            assert_eq!(credentials.access_key_id, "ASIASECOND");
            calls.fetch_add(1, Ordering::SeqCst);
            super::super::sts::caller_identity(&opts(&verifier_url, 300), "us-east-1", credentials)
        });
        let handle = open_with_identity_state(
            None,
            get,
            paths,
            opts(&provider.url, 300),
            Arc::clone(&identity),
            validator,
        )
        .expect("open");
        handle.report_expired(0);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            handle.generation(),
            0,
            "unbound identity must block refresh"
        );
        assert_eq!(assume_calls.load(Ordering::SeqCst), 1);

        identity
            .set("123456789012".to_owned())
            .expect("bind account");
        let next = tokio::time::timeout(Duration::from_secs(5), handle.refreshed_after(0))
            .await
            .expect("refresh deadline")
            .expect("validated generation");
        assert_eq!(next.credentials.access_key_id, "ASIASECOND");
        assert_eq!(validator_calls.load(Ordering::SeqCst), 1);
        let identity_request = verifier
            .requests()
            .into_iter()
            .find(|r| r.param("Action").as_deref() == Some("GetCallerIdentity"))
            .expect("STS identity request");
        assert!(identity_request.header("authorization").is_some());
        assert_eq!(
            identity_request.header("x-amz-security-token"),
            Some("session")
        );
    }

    #[tokio::test]
    async fn bound_refresh_rejects_an_account_mismatch() {
        let assume_calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&assume_calls);
        let provider = serve(move |request| match request.param("Action").as_deref() {
            Some("AssumeRoleWithWebIdentity") => {
                let n = counter.fetch_add(1, Ordering::SeqCst);
                let key = if n == 0 { "ASIAFIRST" } else { "ASIASECOND" };
                (200, creds_xml(key, "secret", "session", 3600))
            }
            _ => (400, String::new()),
        });
        let verifier = serve(|request| {
            if request.param("Action").as_deref() == Some("GetCallerIdentity") {
                (
                    200,
                    "<GetCallerIdentityResponse><GetCallerIdentityResult><Account>999999999999</Account></GetCallerIdentityResult></GetCallerIdentityResponse>".to_owned(),
                )
            } else {
                (400, String::new())
            }
        });
        let dir = Scratch::new("wrong-account-refresh");
        let (get, paths) = token_env(&dir);
        let identity = Arc::new(OnceLock::new());
        identity
            .set("123456789012".to_owned())
            .expect("bind account");
        let validator_url = verifier.url.clone();
        let validator: AccountValidator = Arc::new(move |credentials| {
            super::super::sts::caller_identity(&opts(&validator_url, 300), "us-east-1", credentials)
        });
        let handle = open_with_identity_state(
            None,
            get,
            paths,
            opts(&provider.url, 300),
            identity,
            validator,
        )
        .expect("open");
        handle.report_expired(0);
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(handle.generation(), 0);
        assert_eq!(handle.current().access_key_id, "ASIAFIRST");
        assert_eq!(assume_calls.load(Ordering::SeqCst), 2);
        let identity_request = verifier
            .requests()
            .into_iter()
            .find(|r| r.param("Action").as_deref() == Some("GetCallerIdentity"))
            .expect("STS identity request");
        assert!(identity_request.header("authorization").is_some());
    }

    #[tokio::test]
    async fn an_expired_refusal_reported_by_a_caller_renews_at_once() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let stub = serve(move |_| {
            let n = counter.fetch_add(1, Ordering::SeqCst);
            let key = if n == 0 { "ASIAOLD" } else { "ASIANEW" };
            (200, creds_xml(key, "s", "t", 3600))
        });
        let dir = Scratch::new("nudge");
        let (get, paths) = token_env(&dir);
        let handle = open_with(None, get, paths, opts(&stub.url, 300)).expect("open");
        // Nothing is due for about an hour, so only the report can renew.
        let seen = handle.generation();
        handle.report_expired(seen);
        let renewed = tokio::time::timeout(Duration::from_secs(10), handle.refreshed_after(seen))
            .await
            .expect("renewed at once")
            .expect("a refresh is coming");
        assert_eq!(renewed.credentials.access_key_id, "ASIANEW");
        // A report about a generation already replaced does nothing more.
        handle.report_expired(0);
        let before = calls.load(Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(calls.load(Ordering::SeqCst), before);
    }

    #[tokio::test]
    async fn credentials_that_never_expire_have_no_refresher() {
        let stub = serve(|_| (500, String::new()));
        let get: Arc<dyn Fn(&str) -> Option<String> + Send + Sync> =
            Arc::new(|name: &str| match name {
                "AWS_ACCESS_KEY_ID" => Some("AKIASTATIC".to_owned()),
                "AWS_SECRET_ACCESS_KEY" => Some("secret".to_owned()),
                _ => None,
            });
        let paths = Paths {
            credentials: None,
            config: None,
        };
        let handle = open_with(None, get, paths, opts(&stub.url, 300)).expect("open");
        assert_eq!(handle.current().access_key_id, "AKIASTATIC");
        let waited = tokio::time::timeout(Duration::from_secs(5), handle.refreshed_after(0))
            .await
            .expect("no wait for a refresh that cannot come");
        assert!(waited.is_none());
        assert!(stub.requests().is_empty());
    }
}
