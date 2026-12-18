use std::collections::HashMap;
use std::env;
use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::http1;

pub const DEFAULT_REFRESH_MARGIN: Duration = Duration::from_secs(300);

const MAX_CONFIG_FILE_BYTES: u64 = 1_048_576;

const MAX_RESPONSE_BYTES: usize = 65_536;

const MAX_RAW_HTTP_BYTES: u64 = 69_632;

const MAX_INI_LINES: usize = 65_536;

const MAX_HTTP_HEADERS: usize = 128;

const MAX_CHUNKS: usize = 4_096;

const MAX_JSON_FIELDS: usize = 256;

const MAX_JSON_DEPTH: usize = 32;

const DEFAULT_HTTP_TIMEOUT: Duration = Duration::from_secs(2);

const IMDS_TOKEN_TTL_SECS: u32 = 21_600;

/// Upper bound on `AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE`. EKS Pod Identity
/// tokens are a few KiB; anything near this is not a token.
const MAX_AUTH_TOKEN_FILE_BYTES: u64 = 65_536;

/// IAM role names are at most 64 characters (IAM `RoleName` constraint).
const MAX_IAM_ROLE_NAME_BYTES: usize = 64;

/// Addresses the AWS SDKs accept for `AWS_CONTAINER_CREDENTIALS_FULL_URI` in
/// addition to loopback: the ECS task metadata endpoint and the EKS Pod
/// Identity agent (IPv4 and IPv6).
const CONTAINER_LINK_LOCAL_ADDRS: [IpAddr; 3] = [
    IpAddr::V4(std::net::Ipv4Addr::new(169, 254, 170, 2)),
    IpAddr::V4(std::net::Ipv4Addr::new(169, 254, 170, 23)),
    IpAddr::V6(std::net::Ipv6Addr::new(0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x23)),
];

/// Which resolved peer addresses a metadata request may connect to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AddrPolicy {
    /// Endpoint configured by the operator (ECS base, IMDS endpoint override).
    Any,
    /// Host named by `AWS_CONTAINER_CREDENTIALS_FULL_URI` as a hostname: every
    /// resolved address must be loopback, matching the AWS SDKs.
    LoopbackOnly,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub access_key_id: String,
    pub secret_access_key: String,
    pub session_token: Option<String>,
    pub expires_at: Option<SystemTime>,
}

impl Credentials {
    pub fn new(
        access_key_id: impl Into<String>,
        secret_access_key: impl Into<String>,
        session_token: Option<String>,
    ) -> Self {
        Self {
            access_key_id: access_key_id.into(),
            secret_access_key: secret_access_key.into(),
            session_token,
            expires_at: None,
        }
    }

    pub fn with_expiry(
        access_key_id: impl Into<String>,
        secret_access_key: impl Into<String>,
        session_token: Option<String>,
        expires_at: Option<SystemTime>,
    ) -> Self {
        Self {
            access_key_id: access_key_id.into(),
            secret_access_key: secret_access_key.into(),
            session_token,
            expires_at,
        }
    }

    pub fn is_expired_at(&self, now: SystemTime) -> bool {
        match self.expires_at {
            Some(exp) => now >= exp,
            None => false,
        }
    }

    pub fn needs_refresh_at(&self, now: SystemTime, margin: Duration) -> bool {
        match self.expires_at {
            Some(exp) => match exp.checked_sub(margin) {
                Some(refresh_at) => now >= refresh_at,
                None => true,
            },
            None => false,
        }
    }

    pub fn needs_refresh(&self, margin: Duration) -> bool {
        self.needs_refresh_at(SystemTime::now(), margin)
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("access_key_id", &self.access_key_id)
            .field("secret_access_key", &"[REDACTED]")
            .field(
                "session_token",
                &self.session_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CredentialSource {
    Static,
    Environment,
    SharedFiles { profile: String },
    CredentialProcess { profile: String },
    Container,
    Imds,
}

impl fmt::Display for CredentialSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Static => write!(f, "static"),
            Self::Environment => write!(f, "environment"),
            Self::SharedFiles { profile } => write!(f, "shared files (profile {profile})"),
            Self::CredentialProcess { profile } => {
                write!(f, "credential_process (profile {profile})")
            }
            Self::Container => write!(f, "container credentials"),
            Self::Imds => write!(f, "ec2 instance metadata"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CredsError {
    NotFound(String),
    InvalidFormat(String),
    Io(String),
    Http(String),
    Process(String),
    LockPoisoned,
}

impl fmt::Display for CredsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(msg) => write!(f, "credentials not found: {msg}"),
            Self::InvalidFormat(msg) => write!(f, "invalid credential format: {msg}"),
            Self::Io(msg) => write!(f, "credential I/O error: {msg}"),
            Self::Http(msg) => write!(f, "credential metadata HTTP error: {msg}"),
            Self::Process(msg) => write!(f, "credential_process error: {msg}"),
            Self::LockPoisoned => write!(f, "credential cache lock poisoned"),
        }
    }
}

impl std::error::Error for CredsError {}

#[derive(Clone)]
struct CachedCredentials {
    credentials: Arc<Credentials>,
    source: CredentialSource,
}

#[derive(Clone, Debug)]
pub struct CredentialProviderConfig {
    pub profile: Option<String>,
    pub credentials_file: Option<PathBuf>,
    pub config_file: Option<PathBuf>,
    pub ecs_endpoint_base: String,
    pub imds_endpoint_base: String,
    pub refresh_margin: Duration,
    pub http_timeout: Duration,
    pub allow_env: bool,
    pub allow_shared_files: bool,
    pub allow_container: bool,
    pub allow_imds: bool,
}

impl Default for CredentialProviderConfig {
    fn default() -> Self {
        Self {
            profile: None,
            credentials_file: None,
            config_file: None,
            ecs_endpoint_base: "http://169.254.170.2".to_owned(),
            imds_endpoint_base: "http://169.254.169.254".to_owned(),
            refresh_margin: DEFAULT_REFRESH_MARGIN,
            http_timeout: DEFAULT_HTTP_TIMEOUT,
            allow_env: true,
            allow_shared_files: true,
            allow_container: true,
            allow_imds: true,
        }
    }
}

pub struct CredentialProvider {
    static_creds: Option<Arc<Credentials>>,
    config: CredentialProviderConfig,
    cache: RwLock<Option<CachedCredentials>>,
}

impl Default for CredentialProvider {
    fn default() -> Self {
        Self::default_chain()
    }
}

impl CredentialProvider {
    pub fn default_chain() -> Self {
        Self::with_config(CredentialProviderConfig::default())
    }

    pub fn with_profile(profile: impl Into<String>) -> Self {
        let config = CredentialProviderConfig {
            profile: Some(profile.into()),
            ..CredentialProviderConfig::default()
        };
        Self::with_config(config)
    }

    pub fn with_config(config: CredentialProviderConfig) -> Self {
        Self {
            static_creds: None,
            config,
            cache: RwLock::new(None),
        }
    }

    pub fn from_static_arc(creds: Arc<Credentials>) -> Self {
        let cached = CachedCredentials {
            credentials: Arc::clone(&creds),
            source: CredentialSource::Static,
        };
        Self {
            static_creds: Some(creds),
            config: CredentialProviderConfig::default(),
            cache: RwLock::new(Some(cached)),
        }
    }

    pub fn from_static(creds: Credentials) -> Self {
        Self::from_static_arc(Arc::new(creds))
    }

    pub fn static_creds(creds: Credentials) -> Self {
        Self::from_static(creds)
    }

    pub fn get_arc(&self) -> Result<Arc<Credentials>, CredsError> {
        let now = SystemTime::now();
        {
            let guard = self.cache.read().map_err(|_| CredsError::LockPoisoned)?;
            if let Some(cached) = guard.as_ref() {
                if !cached
                    .credentials
                    .needs_refresh_at(now, self.config.refresh_margin)
                {
                    return Ok(Arc::clone(&cached.credentials));
                }
            }
        }
        self.force_refresh_arc()
    }

    pub fn get(&self) -> Result<Credentials, CredsError> {
        self.get_arc().map(|arc| (*arc).clone())
    }

    pub fn force_refresh_arc(&self) -> Result<Arc<Credentials>, CredsError> {
        let (credentials, source) = if let Some(creds) = &self.static_creds {
            (Arc::clone(creds), CredentialSource::Static)
        } else {
            let (resolved, src) = self.resolve_once()?;
            (Arc::new(resolved), src)
        };
        let mut guard = self.cache.write().map_err(|_| CredsError::LockPoisoned)?;
        *guard = Some(CachedCredentials {
            credentials: Arc::clone(&credentials),
            source,
        });
        Ok(credentials)
    }

    pub fn force_refresh(&self) -> Result<Credentials, CredsError> {
        self.force_refresh_arc().map(|arc| (*arc).clone())
    }

    pub fn source(&self) -> Result<Option<CredentialSource>, CredsError> {
        let guard = self.cache.read().map_err(|_| CredsError::LockPoisoned)?;
        Ok(guard.as_ref().map(|c| c.source.clone()))
    }

    pub fn resolve_once(&self) -> Result<(Credentials, CredentialSource), CredsError> {
        if let Some(creds) = &self.static_creds {
            return Ok(((**creds).clone(), CredentialSource::Static));
        }

        let env_lookup = |k: &str| env::var(k).ok().filter(|v| !v.is_empty());
        self.resolve_with_env(&env_lookup)
    }

    fn resolve_with_env<F>(
        &self,
        get_env: &F,
    ) -> Result<(Credentials, CredentialSource), CredsError>
    where
        F: Fn(&str) -> Option<String>,
    {
        if let Some(creds) = &self.static_creds {
            return Ok(((**creds).clone(), CredentialSource::Static));
        }

        let mut errors: Vec<String> = Vec::new();

        if self.config.allow_env {
            match load_from_env(get_env) {
                Ok(Some(creds)) => return Ok((creds, CredentialSource::Environment)),
                Ok(None) => {}
                Err(e) => errors.push(format!("env: {e}")),
            }
        }

        if self.config.allow_shared_files {
            match self.load_from_shared_files(get_env) {
                Ok(Some(res)) => return Ok(res),
                Ok(None) => {}
                Err(e) => errors.push(format!("shared files: {e}")),
            }
        }

        if self.config.allow_container {
            match self.load_from_container(get_env) {
                Ok(Some(creds)) => return Ok((creds, CredentialSource::Container)),
                Ok(None) => {}
                Err(e) => errors.push(format!("container: {e}")),
            }
        }

        if self.config.allow_imds {
            let disabled = get_env("AWS_EC2_METADATA_DISABLED")
                .is_some_and(|v| v.eq_ignore_ascii_case("true"));
            if !disabled {
                match self.load_from_imds(get_env) {
                    Ok(Some(creds)) => return Ok((creds, CredentialSource::Imds)),
                    Ok(None) => {}
                    Err(e) => errors.push(format!("imds: {e}")),
                }
            }
        }

        let detail = if errors.is_empty() {
            "no credentials configured in environment, shared files, container endpoint, or IMDS"
                .to_owned()
        } else {
            errors.join("; ")
        };
        Err(CredsError::NotFound(detail))
    }

    fn load_from_shared_files<F>(
        &self,
        get_env: &F,
    ) -> Result<Option<(Credentials, CredentialSource)>, CredsError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let profile = self
            .config
            .profile
            .clone()
            .or_else(|| get_env("AWS_PROFILE"))
            .or_else(|| get_env("AWS_DEFAULT_PROFILE"))
            .unwrap_or_else(|| "default".to_owned());

        let home = get_env("HOME").or_else(|| get_env("USERPROFILE"));
        let creds_path = self
            .config
            .credentials_file
            .clone()
            .or_else(|| get_env("AWS_SHARED_CREDENTIALS_FILE").map(PathBuf::from))
            .or_else(|| {
                home.as_ref()
                    .map(|h| PathBuf::from(h).join(".aws/credentials"))
            });

        let config_path = self
            .config
            .config_file
            .clone()
            .or_else(|| get_env("AWS_CONFIG_FILE").map(PathBuf::from))
            .or_else(|| home.as_ref().map(|h| PathBuf::from(h).join(".aws/config")));

        if let Some(path) = &creds_path {
            if let Some(sections) = read_ini_if_exists(path)? {
                if let Some(section) = sections.get(&profile) {
                    if let Some(creds) = extract_static_from_section(section, &profile)? {
                        return Ok(Some((creds, CredentialSource::SharedFiles { profile })));
                    }
                }
            }
        }

        if let Some(path) = &config_path {
            if let Some(sections) = read_ini_if_exists(path)? {
                let config_key = if profile == "default" {
                    "default".to_owned()
                } else {
                    format!("profile {profile}")
                };
                let section = sections.get(&config_key).or_else(|| sections.get(&profile));
                if let Some(section) = section {
                    if let Some(creds) = extract_static_from_section(section, &profile)? {
                        return Ok(Some((creds, CredentialSource::SharedFiles { profile })));
                    }
                    if let Some(cmd) = section.get("credential_process") {
                        let creds = run_credential_process(cmd)?;
                        return Ok(Some((
                            creds,
                            CredentialSource::CredentialProcess { profile },
                        )));
                    }
                }
            }
        }

        Ok(None)
    }

    fn load_from_container<F>(&self, get_env: &F) -> Result<Option<Credentials>, CredsError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let (url, policy) = if let Some(rel) = get_env("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI") {
            let base = self.config.ecs_endpoint_base.trim_end_matches('/');
            let url = if rel.starts_with('/') {
                format!("{base}{rel}")
            } else {
                format!("{base}/{rel}")
            };
            (url, AddrPolicy::Any)
        } else if let Some(full) = get_env("AWS_CONTAINER_CREDENTIALS_FULL_URI") {
            let policy = validate_container_full_uri(&full)?;
            (full, policy)
        } else {
            return Ok(None);
        };

        let auth_token = if let Some(token) = get_env("AWS_CONTAINER_AUTHORIZATION_TOKEN") {
            Some(token)
        } else if let Some(token_file) = get_env("AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE") {
            let raw = read_auth_token_file(Path::new(&token_file))?;
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        } else {
            None
        };

        let mut headers: Vec<(&str, &str)> = Vec::new();
        if let Some(ref token) = auth_token {
            headers.push(("Authorization", token.as_str()));
        }

        let resp = http_request("GET", &url, &headers, self.config.http_timeout, policy)?;
        if resp.status != 200 {
            return Err(CredsError::Http(format!(
                "container credentials endpoint returned HTTP {}",
                resp.status
            )));
        }
        let creds = parse_json_credentials(&resp.body)?;
        Ok(Some(creds))
    }

    fn load_from_imds<F>(&self, get_env: &F) -> Result<Option<Credentials>, CredsError>
    where
        F: Fn(&str) -> Option<String>,
    {
        // AWS_EC2_METADATA_SERVICE_ENDPOINT is an operator-supplied override,
        // honoured verbatim as the AWS SDKs do (e.g. IMDS over IPv6 or a local
        // emulator). Its bytes still pass the request-head validation in
        // `http_request`, so it cannot inject headers.
        let base = get_env("AWS_EC2_METADATA_SERVICE_ENDPOINT")
            .unwrap_or_else(|| self.config.imds_endpoint_base.clone());
        let base = base.trim_end_matches('/');

        let token = fetch_imds_token(base, self.config.http_timeout)?;
        let mut auth_headers: Vec<(&str, &str)> = Vec::new();
        if let Some(ref t) = token {
            auth_headers.push(("X-aws-ec2-metadata-token", t.as_str()));
        }

        let roles_url = format!("{base}/latest/meta-data/iam/security-credentials/");
        let roles_resp = http_request(
            "GET",
            &roles_url,
            &auth_headers,
            self.config.http_timeout,
            AddrPolicy::Any,
        )?;
        if roles_resp.status == 404 {
            return Ok(None);
        }
        if roles_resp.status != 200 {
            return Err(CredsError::Http(format!(
                "IMDS role list returned HTTP {}",
                roles_resp.status
            )));
        }

        let role = roles_resp
            .body
            .lines()
            .take(MAX_HTTP_HEADERS)
            .map(str::trim)
            .find(|line| !line.is_empty())
            .ok_or_else(|| CredsError::NotFound("no IAM role attached to instance".to_owned()))?;
        validate_imds_role_name(role)?;

        let creds_url = format!("{base}/latest/meta-data/iam/security-credentials/{role}");
        let creds_resp = http_request(
            "GET",
            &creds_url,
            &auth_headers,
            self.config.http_timeout,
            AddrPolicy::Any,
        )?;
        if creds_resp.status != 200 {
            return Err(CredsError::Http(format!(
                "IMDS credentials for role {role} returned HTTP {}",
                creds_resp.status
            )));
        }

        let creds = parse_json_credentials(&creds_resp.body)?;
        Ok(Some(creds))
    }
}

fn fetch_imds_token(base: &str, timeout: Duration) -> Result<Option<String>, CredsError> {
    let ttl_str = IMDS_TOKEN_TTL_SECS.to_string();
    let token_url = format!("{base}/latest/api/token");
    let token_resp = http_request(
        "PUT",
        &token_url,
        &[("X-aws-ec2-metadata-token-ttl-seconds", ttl_str.as_str())],
        timeout,
        AddrPolicy::Any,
    )?;

    match token_resp.status {
        200 => {
            let t = token_resp.body.trim().to_owned();
            if t.is_empty() {
                return Err(CredsError::Http("empty IMDSv2 token response".to_owned()));
            }
            Ok(Some(t))
        }
        403..=405 => Ok(None),
        code => Err(CredsError::Http(format!(
            "IMDSv2 token request returned HTTP {code}"
        ))),
    }
}

/// The role name comes from the metadata service and is spliced into the next
/// request path, so restrict it to the IAM role-name alphabet
/// (`[\w+=,.@-]{1,64}`) and refuse the dot segments that would walk the path.
fn validate_imds_role_name(role: &str) -> Result<(), CredsError> {
    let valid_chars = role.bytes().all(|b| {
        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'=' | b',' | b'.' | b'@' | b'-')
    });
    if role.is_empty()
        || role.len() > MAX_IAM_ROLE_NAME_BYTES
        || !valid_chars
        || role == "."
        || role == ".."
    {
        return Err(CredsError::InvalidFormat(
            "IMDS returned an invalid IAM role name".to_owned(),
        ));
    }
    Ok(())
}

fn read_auth_token_file(path: &Path) -> Result<String, CredsError> {
    let file = fs::File::open(path)
        .map_err(|e| CredsError::Io(format!("failed reading auth token file: {e}")))?;
    let mut raw = Vec::new();
    file.take(MAX_AUTH_TOKEN_FILE_BYTES.saturating_add(1))
        .read_to_end(&mut raw)
        .map_err(|e| CredsError::Io(format!("failed reading auth token file: {e}")))?;
    if u64::try_from(raw.len()).unwrap_or(u64::MAX) > MAX_AUTH_TOKEN_FILE_BYTES {
        return Err(CredsError::InvalidFormat(format!(
            "auth token file exceeds maximum size of {MAX_AUTH_TOKEN_FILE_BYTES} bytes"
        )));
    }
    String::from_utf8(raw)
        .map_err(|_| CredsError::InvalidFormat("auth token file is not UTF-8".to_owned()))
}

pub fn load_from_env<F>(get_env: &F) -> Result<Option<Credentials>, CredsError>
where
    F: Fn(&str) -> Option<String>,
{
    let access = get_env("AWS_ACCESS_KEY_ID");
    let secret = get_env("AWS_SECRET_ACCESS_KEY");
    let token = get_env("AWS_SESSION_TOKEN");

    match (access, secret) {
        (Some(ak), Some(sk)) => Ok(Some(Credentials::new(ak, sk, token))),
        (None, None) => Ok(None),
        (Some(_), None) => Err(CredsError::InvalidFormat(
            "AWS_ACCESS_KEY_ID is set without AWS_SECRET_ACCESS_KEY".to_owned(),
        )),
        (None, Some(_)) => Err(CredsError::InvalidFormat(
            "AWS_SECRET_ACCESS_KEY is set without AWS_ACCESS_KEY_ID".to_owned(),
        )),
    }
}

type IniSections = HashMap<String, HashMap<String, String>>;

fn read_ini_if_exists(path: &Path) -> Result<Option<IniSections>, CredsError> {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(CredsError::Io(format!(
                "cannot stat {}: {e}",
                path.display()
            )));
        }
    };
    if meta.len() > MAX_CONFIG_FILE_BYTES {
        return Err(CredsError::InvalidFormat(format!(
            "{} exceeds maximum size of {MAX_CONFIG_FILE_BYTES} bytes",
            path.display()
        )));
    }
    let content = fs::read_to_string(path)
        .map_err(|e| CredsError::Io(format!("cannot read {}: {e}", path.display())))?;
    Ok(Some(parse_ini(&content)))
}

pub fn parse_ini(input: &str) -> HashMap<String, HashMap<String, String>> {
    let mut sections: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut current_section: Option<String> = None;

    for raw_line in input.lines().take(MAX_INI_LINES) {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let name = inner.trim().to_owned();
            if !name.is_empty() {
                sections.entry(name.clone()).or_default();
                current_section = Some(name);
            }
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if let Some(ref sec) = current_section {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim().to_owned();
                if !key.is_empty() {
                    if let Some(map) = sections.get_mut(sec) {
                        map.insert(key, val);
                    }
                }
            }
        }
    }

    sections
}

fn extract_static_from_section(
    section: &HashMap<String, String>,
    profile: &str,
) -> Result<Option<Credentials>, CredsError> {
    let ak = section.get("aws_access_key_id").filter(|s| !s.is_empty());
    let sk = section
        .get("aws_secret_access_key")
        .filter(|s| !s.is_empty());
    let token = section
        .get("aws_session_token")
        .filter(|s| !s.is_empty())
        .cloned();

    match (ak, sk) {
        (Some(a), Some(s)) => Ok(Some(Credentials::new(a.clone(), s.clone(), token))),
        (None, None) => Ok(None),
        _ => Err(CredsError::InvalidFormat(format!(
            "profile {profile} has incomplete static credentials"
        ))),
    }
}

/// Split a `credential_process` command line into argv the way a POSIX shell
/// would for plain words: whitespace separates words, `'...'` is literal,
/// `"..."` is literal except for backslash-escapes of `$`, `` ` ``, `"`,
/// backslash and newline, and an unquoted backslash escapes the next character. No expansion,
/// globbing or redirection is performed (the command is not run via a shell).
fn split_command_line(input: &str) -> Result<Vec<String>, CredsError> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Quote {
        None,
        Single,
        Double,
    }
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote = Quote::None;
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        match quote {
            Quote::Single => {
                if c == '\'' {
                    quote = Quote::None;
                } else {
                    word.push(c);
                }
            }
            Quote::Double => match c {
                '"' => quote = Quote::None,
                '\\' => match chars.next() {
                    Some('\n') => {}
                    Some(n @ ('$' | '`' | '"' | '\\')) => word.push(n),
                    Some(n) => {
                        word.push('\\');
                        word.push(n);
                    }
                    None => break,
                },
                _ => word.push(c),
            },
            Quote::None => match c {
                '\'' => {
                    quote = Quote::Single;
                    in_word = true;
                }
                '"' => {
                    quote = Quote::Double;
                    in_word = true;
                }
                '\\' => match chars.next() {
                    Some('\n') => {}
                    Some(n) => {
                        word.push(n);
                        in_word = true;
                    }
                    None => {
                        return Err(CredsError::Process(
                            "credential_process ends with a dangling backslash".to_owned(),
                        ));
                    }
                },
                c if c.is_whitespace() => {
                    if in_word {
                        words.push(std::mem::take(&mut word));
                        in_word = false;
                    }
                }
                c => {
                    word.push(c);
                    in_word = true;
                }
            },
        }
    }
    if quote != Quote::None {
        return Err(CredsError::Process(
            "credential_process has an unterminated quote".to_owned(),
        ));
    }
    if in_word {
        words.push(word);
    }
    Ok(words)
}

fn run_credential_process(cmd_str: &str) -> Result<Credentials, CredsError> {
    let parts = split_command_line(cmd_str)?;
    let Some((program, args)) = parts.split_first() else {
        return Err(CredsError::Process("empty credential_process".to_owned()));
    };

    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| CredsError::Process(format!("failed to spawn credential_process: {e}")))?;

    if !output.status.success() {
        return Err(CredsError::Process(format!(
            "credential_process exited with status {}",
            output.status
        )));
    }
    if output.stdout.len() > MAX_RESPONSE_BYTES {
        return Err(CredsError::Process(
            "credential_process output exceeded 64 KiB limit".to_owned(),
        ));
    }
    let stdout = String::from_utf8(output.stdout)
        .map_err(|_| CredsError::Process("credential_process output was not UTF-8".to_owned()))?;
    parse_json_credentials(&stdout)
}

fn validate_container_full_uri(url: &str) -> Result<AddrPolicy, CredsError> {
    let parsed = parse_http_url(url)?;
    if parsed.scheme == "https" {
        return Err(CredsError::Http(
            "HTTPS AWS_CONTAINER_CREDENTIALS_FULL_URI is not supported by lightweight HTTP client"
                .to_owned(),
        ));
    }
    let host_no_brackets = parsed
        .host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&parsed.host);

    if host_no_brackets.eq_ignore_ascii_case("localhost") {
        // The name is only a promise; `http_request` checks that every address
        // it resolves to is loopback before connecting.
        return Ok(AddrPolicy::LoopbackOnly);
    }
    if let Ok(ip) = host_no_brackets.parse::<IpAddr>()
        && (ip.is_loopback() || CONTAINER_LINK_LOCAL_ADDRS.contains(&ip))
    {
        return Ok(AddrPolicy::Any);
    }
    Err(CredsError::Http(format!(
        "disallowed container credentials host: {}",
        parsed.host
    )))
}

struct ParsedHttpUrl {
    scheme: String,
    host: String,
    port: u16,
    path_and_query: String,
}

fn parse_http_url(url: &str) -> Result<ParsedHttpUrl, CredsError> {
    let (scheme, default_port, rest) = if let Some(r) = url.strip_prefix("http://") {
        ("http".to_owned(), 80u16, r)
    } else if let Some(r) = url.strip_prefix("https://") {
        ("https".to_owned(), 443u16, r)
    } else {
        return Err(CredsError::Http(
            "URL must start with http:// or https://".to_owned(),
        ));
    };

    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => {
            let auth = rest
                .get(..idx)
                .ok_or_else(|| CredsError::Http("malformed URL authority".to_owned()))?;
            let pq = rest
                .get(idx..)
                .ok_or_else(|| CredsError::Http("malformed URL path".to_owned()))?;
            (auth, pq.to_owned())
        }
        None => (rest, "/".to_owned()),
    };

    if authority.is_empty() {
        return Err(CredsError::Http("empty host in URL".to_owned()));
    }

    let (host, port) = parse_authority(authority, default_port)?;

    Ok(ParsedHttpUrl {
        scheme,
        host,
        port,
        path_and_query,
    })
}

fn parse_authority(authority: &str, default_port: u16) -> Result<(String, u16), CredsError> {
    if authority.starts_with('[') {
        let Some(end) = authority.find(']') else {
            return Err(CredsError::Http("unclosed IPv6 literal in URL".to_owned()));
        };
        let after_start = end
            .checked_add(1)
            .ok_or_else(|| CredsError::Http("malformed IPv6 authority".to_owned()))?;
        let host_part = authority
            .get(..after_start)
            .ok_or_else(|| CredsError::Http("malformed IPv6 authority".to_owned()))?;
        let after = authority
            .get(after_start..)
            .ok_or_else(|| CredsError::Http("malformed IPv6 authority".to_owned()))?;
        if after.is_empty() {
            Ok((host_part.to_owned(), default_port))
        } else if let Some(port_str) = after.strip_prefix(':') {
            let p = port_str
                .parse::<u16>()
                .map_err(|_| CredsError::Http("invalid port in URL".to_owned()))?;
            Ok((host_part.to_owned(), p))
        } else {
            Err(CredsError::Http("malformed IPv6 authority".to_owned()))
        }
    } else if let Some((h, p_str)) = authority.rsplit_once(':') {
        let p = p_str
            .parse::<u16>()
            .map_err(|_| CredsError::Http("invalid port in URL".to_owned()))?;
        Ok((h.to_owned(), p))
    } else {
        Ok((authority.to_owned(), default_port))
    }
}

struct HttpResponse {
    status: u16,
    body: String,
}

fn enforce_addr_policy(policy: AddrPolicy, addrs: &[SocketAddr]) -> Result<(), CredsError> {
    if policy == AddrPolicy::LoopbackOnly && !addrs.iter().all(|a| a.ip().is_loopback()) {
        return Err(CredsError::Http(
            "container credentials host did not resolve only to loopback addresses".to_owned(),
        ));
    }
    Ok(())
}

/// Build the request head, refusing anything that could split or extend it:
/// the method and header names must be RFC 9110 tokens, the target and host a
/// single whitespace/control-free word, and header values free of CR/LF/NUL.
fn build_request_head(
    method: &str,
    parsed: &ParsedHttpUrl,
    headers: &[(&str, &str)],
) -> Result<String, CredsError> {
    let invalid = |what: &str| CredsError::Http(format!("refusing metadata request: {what}"));
    if !http1::is_http_token(method.as_bytes()) {
        return Err(invalid("method is not an HTTP token"));
    }
    if !http1::is_safe_request_word(parsed.path_and_query.as_bytes()) {
        return Err(invalid("path contains whitespace or control bytes"));
    }
    if !http1::is_safe_request_word(parsed.host.as_bytes()) {
        return Err(invalid("host contains whitespace or control bytes"));
    }
    if headers.len() > MAX_HTTP_HEADERS {
        return Err(invalid("too many headers"));
    }
    for (k, v) in headers {
        if !http1::is_http_token(k.as_bytes()) {
            return Err(invalid("header name is not an HTTP token"));
        }
        if !http1::is_safe_field_value(v.as_bytes()) {
            return Err(invalid("header value contains CR, LF or NUL"));
        }
    }

    let host_header = if parsed.port == 80 {
        parsed.host.clone()
    } else {
        format!("{}:{}", parsed.host, parsed.port)
    };

    let mut req = format!(
        "{method} {} HTTP/1.1\r\nHost: {host_header}\r\nConnection: close\r\n",
        parsed.path_and_query
    );
    for (k, v) in headers {
        req.push_str(k);
        req.push_str(": ");
        req.push_str(v);
        req.push_str("\r\n");
    }
    req.push_str("\r\n");
    Ok(req)
}

fn http_request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    timeout: Duration,
    policy: AddrPolicy,
) -> Result<HttpResponse, CredsError> {
    let parsed = parse_http_url(url)?;
    if parsed.scheme != "http" {
        return Err(CredsError::Http(
            "only plain http:// metadata endpoints are supported".to_owned(),
        ));
    }
    // Validate before any network activity so a rejected request never
    // reaches the endpoint, even partially.
    let req = build_request_head(method, &parsed, headers)?;

    let host_for_socket = parsed
        .host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&parsed.host);

    let addrs: Vec<SocketAddr> = (host_for_socket, parsed.port)
        .to_socket_addrs()
        .map_err(|e| CredsError::Http(format!("DNS/address resolution failed: {e}")))?
        .collect();
    enforce_addr_policy(policy, &addrs)?;

    let first_addr = addrs
        .first()
        .copied()
        .ok_or_else(|| CredsError::Http("no socket addresses resolved".to_owned()))?;

    let mut stream = TcpStream::connect_timeout(&first_addr, timeout)
        .map_err(|e| CredsError::Http(format!("connect failed: {e}")))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|e| CredsError::Http(format!("set read timeout failed: {e}")))?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|e| CredsError::Http(format!("set write timeout failed: {e}")))?;

    stream
        .write_all(req.as_bytes())
        .map_err(|e| CredsError::Http(format!("write failed: {e}")))?;

    let mut raw = Vec::new();
    let mut limited = stream.take(MAX_RAW_HTTP_BYTES);
    limited
        .read_to_end(&mut raw)
        .map_err(|e| CredsError::Http(format!("read failed: {e}")))?;

    parse_http_response(&raw)
}

fn parse_http_response(raw: &[u8]) -> Result<HttpResponse, CredsError> {
    let Some(header_end) = find_subslice(raw, b"\r\n\r\n") else {
        return Err(CredsError::Http(
            "malformed HTTP response (missing header terminator)".to_owned(),
        ));
    };

    let head_bytes = raw
        .get(..header_end)
        .ok_or_else(|| CredsError::Http("malformed HTTP response headers".to_owned()))?;
    let head = std::str::from_utf8(head_bytes)
        .map_err(|_| CredsError::Http("non-UTF-8 HTTP response headers".to_owned()))?;
    let mut lines = head.split("\r\n");
    let status_line = lines
        .next()
        .ok_or_else(|| CredsError::Http("missing HTTP status line".to_owned()))?;
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| CredsError::Http("invalid HTTP status code".to_owned()))?;

    let mut is_chunked = false;
    for line in lines.take(MAX_HTTP_HEADERS) {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("transfer-encoding")
                && v.to_ascii_lowercase().contains("chunked")
            {
                is_chunked = true;
            }
        }
    }

    let body_start = header_end
        .checked_add(4)
        .ok_or_else(|| CredsError::Http("HTTP header length overflow".to_owned()))?;
    let body_bytes = raw
        .get(body_start..)
        .ok_or_else(|| CredsError::Http("malformed HTTP response body".to_owned()))?;
    let decoded = if is_chunked {
        decode_chunked(body_bytes)?
    } else {
        body_bytes.to_vec()
    };

    if decoded.len() > MAX_RESPONSE_BYTES {
        return Err(CredsError::Http(
            "HTTP response body exceeded 64 KiB limit".to_owned(),
        ));
    }

    let body = String::from_utf8(decoded)
        .map_err(|_| CredsError::Http("non-UTF-8 HTTP response body".to_owned()))?;

    Ok(HttpResponse {
        status: status_code,
        body,
    })
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn decode_chunked(mut input: &[u8]) -> Result<Vec<u8>, CredsError> {
    let mut out = Vec::new();
    for _ in 0..MAX_CHUNKS {
        let Some(crlf) = find_subslice(input, b"\r\n") else {
            return Err(CredsError::Http("truncated chunked response".to_owned()));
        };
        let size_bytes = input
            .get(..crlf)
            .ok_or_else(|| CredsError::Http("invalid chunk size line".to_owned()))?;
        let size_line = std::str::from_utf8(size_bytes)
            .map_err(|_| CredsError::Http("invalid chunk size line".to_owned()))?;
        let hex_size = size_line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(hex_size, 16)
            .map_err(|_| CredsError::Http("invalid hex chunk size".to_owned()))?;
        let after_size = crlf
            .checked_add(2)
            .ok_or_else(|| CredsError::Http("chunk offset overflow".to_owned()))?;
        input = input
            .get(after_size..)
            .ok_or_else(|| CredsError::Http("truncated chunked response".to_owned()))?;
        if size == 0 {
            return Ok(out);
        }
        let chunk_with_crlf = size
            .checked_add(2)
            .ok_or_else(|| CredsError::Http("chunk size overflow".to_owned()))?;
        if input.len() < chunk_with_crlf {
            return Err(CredsError::Http("truncated chunk payload".to_owned()));
        }
        if out.len().saturating_add(size) > MAX_RESPONSE_BYTES {
            return Err(CredsError::Http("chunked response too large".to_owned()));
        }
        let chunk = input
            .get(..size)
            .ok_or_else(|| CredsError::Http("truncated chunk payload".to_owned()))?;
        out.extend_from_slice(chunk);
        input = input
            .get(chunk_with_crlf..)
            .ok_or_else(|| CredsError::Http("truncated chunk payload".to_owned()))?;
    }
    Err(CredsError::Http(
        "chunked response exceeded maximum chunk count".to_owned(),
    ))
}

pub fn parse_json_credentials(json: &str) -> Result<Credentials, CredsError> {
    let fields = parse_flat_json_strings(json)?;
    let access_key_id = fields
        .get("AccessKeyId")
        .filter(|s| !s.is_empty())
        .cloned()
        .ok_or_else(|| CredsError::InvalidFormat("missing AccessKeyId in JSON".to_owned()))?;
    let secret_access_key = fields
        .get("SecretAccessKey")
        .filter(|s| !s.is_empty())
        .cloned()
        .ok_or_else(|| CredsError::InvalidFormat("missing SecretAccessKey in JSON".to_owned()))?;
    let session_token = fields
        .get("Token")
        .or_else(|| fields.get("SessionToken"))
        .filter(|s| !s.is_empty())
        .cloned();
    let expires_at = match fields.get("Expiration").filter(|s| !s.is_empty()) {
        Some(exp) => Some(parse_rfc3339_utc(exp)?),
        None => None,
    };

    Ok(Credentials::with_expiry(
        access_key_id,
        secret_access_key,
        session_token,
        expires_at,
    ))
}

fn skip_json_ws(bytes: &[u8], idx: &mut usize) {
    while let Some(&b) = bytes.get(*idx) {
        if !b.is_ascii_whitespace() {
            break;
        }
        *idx = idx.saturating_add(1);
    }
}

fn parse_flat_json_strings(input: &str) -> Result<HashMap<String, String>, CredsError> {
    let bytes = input.as_bytes();
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(CredsError::InvalidFormat(
            "JSON payload exceeded maximum size".to_owned(),
        ));
    }
    let mut i = 0usize;
    skip_json_ws(bytes, &mut i);
    if bytes.get(i) != Some(&b'{') {
        return Err(CredsError::InvalidFormat("expected JSON object".to_owned()));
    }
    i = i.saturating_add(1);

    let mut map = HashMap::new();
    for _ in 0..MAX_JSON_FIELDS {
        skip_json_ws(bytes, &mut i);
        let Some(&ch) = bytes.get(i) else {
            return Err(CredsError::InvalidFormat(
                "unterminated JSON object".to_owned(),
            ));
        };
        if ch == b'}' {
            return Ok(map);
        }
        let key = parse_json_string(bytes, &mut i)?;
        skip_json_ws(bytes, &mut i);
        if bytes.get(i) != Some(&b':') {
            return Err(CredsError::InvalidFormat("expected ':' in JSON".to_owned()));
        }
        i = i.saturating_add(1);
        skip_json_ws(bytes, &mut i);
        let Some(&val_ch) = bytes.get(i) else {
            return Err(CredsError::InvalidFormat(
                "unexpected EOF in JSON".to_owned(),
            ));
        };
        if val_ch == b'"' {
            let val = parse_json_string(bytes, &mut i)?;
            map.insert(key, val);
        } else {
            skip_json_value(bytes, &mut i)?;
        }
        skip_json_ws(bytes, &mut i);
        match bytes.get(i) {
            Some(&b',') => {
                i = i.saturating_add(1);
            }
            Some(&b'}') => return Ok(map),
            _ => {
                return Err(CredsError::InvalidFormat(
                    "expected ',' or '}' in JSON object".to_owned(),
                ));
            }
        }
    }

    Err(CredsError::InvalidFormat(
        "JSON object exceeded maximum field count".to_owned(),
    ))
}

fn parse_json_string(bytes: &[u8], i: &mut usize) -> Result<String, CredsError> {
    if bytes.get(*i) != Some(&b'"') {
        return Err(CredsError::InvalidFormat("expected JSON string".to_owned()));
    }
    *i = i.saturating_add(1);
    let mut out = String::new();
    while let Some(&b) = bytes.get(*i) {
        let start = *i;
        *i = i.saturating_add(1);
        match b {
            b'"' => return Ok(out),
            b'\\' => parse_json_escape(bytes, i, &mut out)?,
            _ => {
                let tail = bytes
                    .get(start..)
                    .ok_or_else(|| CredsError::InvalidFormat("invalid UTF-8 in JSON".to_owned()))?;
                let rest = std::str::from_utf8(tail)
                    .map_err(|_| CredsError::InvalidFormat("invalid UTF-8 in JSON".to_owned()))?;
                let Some(ch) = rest.chars().next() else {
                    return Err(CredsError::InvalidFormat(
                        "unexpected EOF in JSON string".to_owned(),
                    ));
                };
                out.push(ch);
                *i = start.checked_add(ch.len_utf8()).ok_or_else(|| {
                    CredsError::InvalidFormat("JSON string offset overflow".to_owned())
                })?;
            }
        }
    }
    Err(CredsError::InvalidFormat(
        "unterminated JSON string".to_owned(),
    ))
}

fn parse_json_escape(bytes: &[u8], i: &mut usize, out: &mut String) -> Result<(), CredsError> {
    let Some(&esc) = bytes.get(*i) else {
        return Err(CredsError::InvalidFormat("unterminated escape".to_owned()));
    };
    *i = i.saturating_add(1);
    match esc {
        b'"' => out.push('"'),
        b'\\' => out.push('\\'),
        b'/' => out.push('/'),
        b'b' => out.push('\u{0008}'),
        b'f' => out.push('\u{000C}'),
        b'n' => out.push('\n'),
        b'r' => out.push('\r'),
        b't' => out.push('\t'),
        b'u' => {
            let end = i
                .checked_add(4)
                .ok_or_else(|| CredsError::InvalidFormat("truncated unicode escape".to_owned()))?;
            let hex_bytes = bytes
                .get(*i..end)
                .ok_or_else(|| CredsError::InvalidFormat("truncated unicode escape".to_owned()))?;
            let hex = std::str::from_utf8(hex_bytes)
                .map_err(|_| CredsError::InvalidFormat("invalid unicode escape".to_owned()))?;
            let code = u32::from_str_radix(hex, 16).map_err(|_| {
                CredsError::InvalidFormat("invalid hex in unicode escape".to_owned())
            })?;
            *i = end;
            if let Some(ch) = char::from_u32(code) {
                out.push(ch);
            }
        }
        _ => {
            return Err(CredsError::InvalidFormat(
                "unknown JSON escape sequence".to_owned(),
            ));
        }
    }
    Ok(())
}

fn skip_json_value(bytes: &[u8], i: &mut usize) -> Result<(), CredsError> {
    let mut depth = 0usize;
    while let Some(&b) = bytes.get(*i) {
        match b {
            b'"' => {
                drop(parse_json_string(bytes, i)?);
            }
            b'{' | b'[' => {
                depth = depth
                    .checked_add(1)
                    .ok_or_else(|| CredsError::InvalidFormat("JSON nesting overflow".to_owned()))?;
                if depth > MAX_JSON_DEPTH {
                    return Err(CredsError::InvalidFormat(
                        "JSON nesting exceeded maximum depth".to_owned(),
                    ));
                }
                *i = i.saturating_add(1);
            }
            b'}' | b']' => {
                if depth == 0 {
                    return Ok(());
                }
                depth = depth.saturating_sub(1);
                *i = i.saturating_add(1);
            }
            b',' if depth == 0 => return Ok(()),
            _ => {
                *i = i.saturating_add(1);
            }
        }
    }
    Ok(())
}

fn slice_str<'a>(s: &'a str, range: Range<usize>, label: &str) -> Result<&'a str, CredsError> {
    s.get(range)
        .ok_or_else(|| CredsError::InvalidFormat(format!("invalid {label}: {s}")))
}

pub fn parse_rfc3339_utc(s: &str) -> Result<SystemTime, CredsError> {
    let b = s.as_bytes();
    let sep_ok = b.len() >= 20
        && b.get(4) == Some(&b'-')
        && b.get(7) == Some(&b'-')
        && matches!(b.get(10), Some(b'T' | b't'))
        && b.get(13) == Some(&b':')
        && b.get(16) == Some(&b':');
    if !sep_ok {
        return Err(CredsError::InvalidFormat(format!(
            "invalid RFC 3339 timestamp: {s}"
        )));
    }
    let year = parse_i64(slice_str(s, 0..4, "RFC 3339 year")?)?;
    let month = parse_u32(slice_str(s, 5..7, "RFC 3339 month")?)?;
    let day = parse_u32(slice_str(s, 8..10, "RFC 3339 day")?)?;
    let hour = parse_u32(slice_str(s, 11..13, "RFC 3339 hour")?)?;
    let minute = parse_u32(slice_str(s, 14..16, "RFC 3339 minute")?)?;
    let second = parse_u32(slice_str(s, 17..19, "RFC 3339 second")?)?;

    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return Err(CredsError::InvalidFormat(format!(
            "out-of-range RFC 3339 timestamp: {s}"
        )));
    }

    let mut rest = s
        .get(19..)
        .ok_or_else(|| CredsError::InvalidFormat(format!("invalid RFC 3339 timestamp: {s}")))?;
    if let Some(after_dot) = rest.strip_prefix('.') {
        let frac_len = after_dot.bytes().take_while(u8::is_ascii_digit).count();
        rest = after_dot
            .get(frac_len..)
            .ok_or_else(|| CredsError::InvalidFormat(format!("invalid RFC 3339 timestamp: {s}")))?;
    }

    let offset_secs = parse_rfc3339_offset(rest, s)?;
    let days = days_from_civil(year, month, day)?;
    let hms_secs = i64::from(hour)
        .checked_mul(3600)
        .and_then(|v| v.checked_add(i64::from(minute).checked_mul(60)?))
        .and_then(|v| v.checked_add(i64::from(second)))
        .ok_or_else(|| CredsError::InvalidFormat("timestamp overflow".to_owned()))?;
    let total_secs = days
        .checked_mul(86_400)
        .and_then(|d| d.checked_add(hms_secs))
        .and_then(|t| t.checked_sub(offset_secs))
        .ok_or_else(|| CredsError::InvalidFormat("timestamp overflow".to_owned()))?;

    if let Ok(secs) = u64::try_from(total_secs) {
        UNIX_EPOCH
            .checked_add(Duration::from_secs(secs))
            .ok_or_else(|| CredsError::InvalidFormat("timestamp overflow".to_owned()))
    } else {
        UNIX_EPOCH
            .checked_sub(Duration::from_secs(total_secs.unsigned_abs()))
            .ok_or_else(|| CredsError::InvalidFormat("timestamp before epoch".to_owned()))
    }
}

fn parse_rfc3339_offset(rest: &str, full: &str) -> Result<i64, CredsError> {
    if rest.eq_ignore_ascii_case("Z") {
        return Ok(0);
    }
    if rest.len() == 6
        && (rest.starts_with('+') || rest.starts_with('-'))
        && rest.as_bytes().get(3) == Some(&b':')
    {
        let sign = if rest.starts_with('+') { 1i64 } else { -1i64 };
        let oh = i64::from(parse_u32(slice_str(rest, 1..3, "RFC 3339 offset hour")?)?);
        let om = i64::from(parse_u32(slice_str(rest, 4..6, "RFC 3339 offset minute")?)?);
        let mag = oh
            .checked_mul(3600)
            .and_then(|v| v.checked_add(om.checked_mul(60)?))
            .ok_or_else(|| CredsError::InvalidFormat("timestamp offset overflow".to_owned()))?;
        return sign
            .checked_mul(mag)
            .ok_or_else(|| CredsError::InvalidFormat("timestamp offset overflow".to_owned()));
    }
    Err(CredsError::InvalidFormat(format!(
        "invalid RFC 3339 timezone suffix: {full}"
    )))
}

fn parse_i64(s: &str) -> Result<i64, CredsError> {
    s.parse::<i64>()
        .map_err(|_| CredsError::InvalidFormat(format!("invalid integer: {s}")))
}

fn parse_u32(s: &str) -> Result<u32, CredsError> {
    s.parse::<u32>()
        .map_err(|_| CredsError::InvalidFormat(format!("invalid integer: {s}")))
}

fn days_from_civil(year: i64, month: u32, day: u32) -> Result<i64, CredsError> {
    let overflow = || CredsError::InvalidFormat("timestamp overflow".to_owned());
    let y = year
        .checked_sub(i64::from(month <= 2))
        .ok_or_else(overflow)?;
    let era_num = if y >= 0 {
        y
    } else {
        y.checked_sub(399).ok_or_else(overflow)?
    };
    let era = era_num.checked_div(400).ok_or_else(overflow)?;
    let era_years = era.checked_mul(400).ok_or_else(overflow)?;
    let yoe_i64 = y.checked_sub(era_years).ok_or_else(overflow)?;
    let yoe = u64::try_from(yoe_i64).map_err(|_| overflow())?;
    let m = u64::from(month);
    let d = u64::from(day);
    let m_adj = if m > 2 {
        m.checked_sub(3).ok_or_else(overflow)?
    } else {
        m.checked_add(9).ok_or_else(overflow)?
    };
    let doy = m_adj
        .checked_mul(153)
        .and_then(|v| v.checked_add(2))
        .and_then(|v| v.checked_div(5))
        .and_then(|v| v.checked_add(d))
        .and_then(|v| v.checked_sub(1))
        .ok_or_else(overflow)?;
    let doe = yoe
        .checked_mul(365)
        .and_then(|v| v.checked_add(yoe.checked_div(4)?))
        .and_then(|v| v.checked_sub(yoe.checked_div(100)?))
        .and_then(|v| v.checked_add(doy))
        .ok_or_else(overflow)?;
    let doe_i64 = i64::try_from(doe).map_err(|_| overflow())?;
    era.checked_mul(146_097)
        .and_then(|v| v.checked_add(doe_i64))
        .and_then(|v| v.checked_sub(719_468))
        .ok_or_else(overflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn debug_redacts_secrets() {
        let creds = Credentials::new("AKIAEXAMPLE", "super-secret", Some("tok-123".to_owned()));
        let dbg = format!("{creds:?}");
        assert!(dbg.contains("AKIAEXAMPLE"));
        assert!(!dbg.contains("super-secret"));
        assert!(!dbg.contains("tok-123"));
        assert!(dbg.contains("[REDACTED]"));
    }

    #[test]
    fn get_arc_returns_pointer_equal_cached_credentials() {
        let token = "T".repeat(1_140);
        let original = Arc::new(Credentials::new(
            "ASIAEXAMPLE123456789",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            Some(token.clone()),
        ));

        let provider = CredentialProvider::from_static_arc(Arc::clone(&original));
        let first = provider.get_arc().unwrap();
        let second = provider.get_arc().unwrap();
        let refreshed = provider.force_refresh_arc().unwrap();

        assert!(Arc::ptr_eq(&original, &first));
        assert!(Arc::ptr_eq(&first, &second));
        assert!(Arc::ptr_eq(&first, &refreshed));
        assert_eq!(first.session_token.as_deref(), Some(token.as_str()));

        let owned = provider.get().unwrap();
        assert_eq!(owned, *first);

        let from_owned = CredentialProvider::from_static((*original).clone());
        let a = from_owned.get_arc().unwrap();
        let b = from_owned.get_arc().unwrap();
        assert!(Arc::ptr_eq(&a, &b));
    }

    #[test]
    fn loads_from_env_closure() {
        let env_map = HashMap::from([
            ("AWS_ACCESS_KEY_ID", "AKIAENV123"),
            ("AWS_SECRET_ACCESS_KEY", "SECRETENV456"),
            ("AWS_SESSION_TOKEN", "TOKENV789"),
        ]);
        let getter = |k: &str| env_map.get(k).map(|v| (*v).to_owned());
        let creds = load_from_env(&getter).unwrap().unwrap();
        assert_eq!(creds.access_key_id, "AKIAENV123");
        assert_eq!(creds.secret_access_key, "SECRETENV456");
        assert_eq!(creds.session_token.as_deref(), Some("TOKENV789"));
    }

    #[test]
    fn loads_from_shared_files() {
        let dir = std::env::temp_dir().join(format!("aws_wire_creds_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let creds_path = dir.join("credentials");
        let config_path = dir.join("config");

        fs::write(
            &creds_path,
            "[default]\naws_access_key_id = AKIADEF\naws_secret_access_key = SECDEF\n\n[dev]\naws_access_key_id = AKIADEV\naws_secret_access_key = SECDEV\naws_session_token = TOKDEV\n",
        )
        .unwrap();
        fs::write(&config_path, "[profile dev]\nregion = us-west-2\n").unwrap();

        let provider = CredentialProvider::with_config(CredentialProviderConfig {
            profile: Some("dev".to_owned()),
            credentials_file: Some(creds_path.clone()),
            config_file: Some(config_path.clone()),
            allow_env: false,
            allow_container: false,
            allow_imds: false,
            ..CredentialProviderConfig::default()
        });

        let arc1 = provider.get_arc().unwrap();
        let arc2 = provider.get_arc().unwrap();
        assert!(Arc::ptr_eq(&arc1, &arc2));

        let creds = provider.get().unwrap();
        assert_eq!(creds.access_key_id, "AKIADEV");
        assert_eq!(creds.secret_access_key, "SECDEV");
        assert_eq!(creds.session_token.as_deref(), Some("TOKDEV"));
        assert_eq!(
            provider.source().unwrap(),
            Some(CredentialSource::SharedFiles {
                profile: "dev".to_owned()
            })
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_rfc3339_and_expiry() {
        let ts = parse_rfc3339_utc("2015-08-30T12:36:00Z").unwrap();
        let secs = ts.duration_since(UNIX_EPOCH).unwrap().as_secs();
        assert_eq!(secs, 1_440_938_160);

        let creds = Credentials::with_expiry("AK", "SK", None, Some(ts));
        assert!(creds.is_expired_at(ts + Duration::from_secs(1)));
        assert!(creds.needs_refresh_at(ts - Duration::from_secs(100), Duration::from_secs(300)));
        assert!(!creds.needs_refresh_at(ts - Duration::from_secs(600), Duration::from_secs(300)));
    }

    #[test]
    fn loads_from_mock_ecs_and_caches() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let handle = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    if line == "\r\n" {
                        break;
                    }
                    line.clear();
                }
                let body = r#"{"AccessKeyId":"AKIAECS","SecretAccessKey":"SECECS","Token":"TOKECS","Expiration":"2099-01-01T00:00:00Z"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });

        let provider = CredentialProvider::with_config(CredentialProviderConfig {
            ecs_endpoint_base: format!("http://{addr}"),
            allow_env: false,
            allow_shared_files: false,
            allow_container: true,
            allow_imds: false,
            ..CredentialProviderConfig::default()
        });

        let env_map = HashMap::from([(
            "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI",
            "/v2/credentials/abc",
        )]);
        let getter = |k: &str| env_map.get(k).map(|v| (*v).to_owned());
        let (creds, src) = provider.resolve_with_env(&getter).unwrap();
        assert_eq!(src, CredentialSource::Container);
        assert_eq!(creds.access_key_id, "AKIAECS");
        assert_eq!(creds.secret_access_key, "SECECS");
        assert_eq!(creds.session_token.as_deref(), Some("TOKECS"));
        assert!(creds.expires_at.is_some());

        let _ = handle.join();
    }

    #[test]
    fn loads_from_mock_imdsv2() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let handle = thread::spawn(move || {
            for _ in 0..3 {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut reader = BufReader::new(&stream);
                    let mut req_line = String::new();
                    let _ = reader.read_line(&mut req_line);
                    let mut line = String::new();
                    while reader.read_line(&mut line).unwrap_or(0) > 0 {
                        if line == "\r\n" {
                            break;
                        }
                        line.clear();
                    }
                    let resp = if req_line.starts_with("PUT /latest/api/token") {
                        "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nimds-tok1"
                            .to_owned()
                    } else if req_line
                        .starts_with("GET /latest/meta-data/iam/security-credentials/ ")
                    {
                        "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\ntest-role"
                            .to_owned()
                    } else {
                        let body = r#"{"Code":"Success","AccessKeyId":"AKIAIMDS","SecretAccessKey":"SECIMDS","Token":"TOKIMDS","Expiration":"2099-01-01T00:00:00Z"}"#;
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                    };
                    let _ = stream.write_all(resp.as_bytes());
                }
            }
        });

        let provider = CredentialProvider::with_config(CredentialProviderConfig {
            imds_endpoint_base: format!("http://{addr}"),
            allow_env: false,
            allow_shared_files: false,
            allow_container: false,
            allow_imds: true,
            ..CredentialProviderConfig::default()
        });

        let creds = provider.get().unwrap();
        assert_eq!(creds.access_key_id, "AKIAIMDS");
        assert_eq!(creds.secret_access_key, "SECIMDS");
        assert_eq!(creds.session_token.as_deref(), Some("TOKIMDS"));
        assert_eq!(provider.source().unwrap(), Some(CredentialSource::Imds));

        let _ = handle.join();
    }

    /// Regression tests for metadata-request hardening and credential_process.
    mod hardening {
        #![allow(clippy::unwrap_used, clippy::panic, clippy::let_underscore_must_use)]
        use super::*;

        /// Minimal HTTP/1.1 mock that answers up to `max_conns` requests, records
        /// every raw request head, and gives up after `wait` without a client so a
        /// test that expects *no* connection does not hang.
        fn spawn_recording_mock(
            max_conns: usize,
            wait: Duration,
            respond: fn(&str) -> String,
        ) -> (
            SocketAddr,
            Arc<std::sync::Mutex<Vec<String>>>,
            thread::JoinHandle<()>,
        ) {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
            let seen_thread = Arc::clone(&seen);
            let handle = thread::spawn(move || {
                let deadline = std::time::Instant::now() + wait;
                let mut served = 0;
                while served < max_conns && std::time::Instant::now() < deadline {
                    let Ok((mut stream, _)) = listener.accept() else {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    };
                    served += 1;
                    stream.set_nonblocking(false).unwrap();
                    let mut reader = BufReader::new(&stream);
                    let mut head = String::new();
                    let mut line = String::new();
                    while reader.read_line(&mut line).unwrap_or(0) > 0 {
                        head.push_str(&line);
                        if line == "\r\n" {
                            break;
                        }
                        line.clear();
                    }
                    let resp = respond(&head);
                    seen_thread.lock().unwrap().push(head);
                    let _ = stream.write_all(resp.as_bytes());
                }
            });
            (addr, seen, handle)
        }

        fn creds_response(_head: &str) -> String {
            let body = r#"{"AccessKeyId":"AKIAMOCK","SecretAccessKey":"SECMOCK","Token":"TOKMOCK","Expiration":"2099-01-01T00:00:00Z"}"#;
            format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
        }

        fn container_provider(addr: SocketAddr) -> CredentialProvider {
            CredentialProvider::with_config(CredentialProviderConfig {
                ecs_endpoint_base: format!("http://{addr}"),
                allow_env: false,
                allow_shared_files: false,
                allow_container: true,
                allow_imds: false,
                ..CredentialProviderConfig::default()
            })
        }

        #[test]
        fn container_auth_token_with_crlf_is_never_sent() {
            let (addr, seen, handle) =
                spawn_recording_mock(1, Duration::from_millis(500), creds_response);
            let env_map = HashMap::from([
                (
                    "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI",
                    "/v2/credentials/abc",
                ),
                (
                    "AWS_CONTAINER_AUTHORIZATION_TOKEN",
                    "tok\r\nX-Injected: yes",
                ),
            ]);
            let getter = |k: &str| env_map.get(k).map(|v| (*v).to_owned());
            let result = container_provider(addr).resolve_with_env(&getter);
            handle.join().unwrap();
            assert!(result.is_err(), "{result:?}");
            assert!(
                seen.lock()
                    .unwrap()
                    .iter()
                    .all(|h| !h.contains("X-Injected")),
                "injected header reached the wire"
            );
        }

        #[test]
        fn container_relative_uri_with_crlf_is_never_sent() {
            let (addr, seen, handle) =
                spawn_recording_mock(1, Duration::from_millis(500), creds_response);
            let env_map = HashMap::from([(
                "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI",
                "/v2/creds HTTP/1.1\r\nX-Injected: yes\r\n\r\nGET /x",
            )]);
            let getter = |k: &str| env_map.get(k).map(|v| (*v).to_owned());
            let result = container_provider(addr).resolve_with_env(&getter);
            handle.join().unwrap();
            assert!(result.is_err(), "{result:?}");
            assert!(seen.lock().unwrap().is_empty());
        }

        #[test]
        fn container_token_file_is_size_capped() {
            let dir = std::env::temp_dir().join(format!(
                "aws_wire_creds_tokfile_{}_{}",
                std::process::id(),
                line!()
            ));
            fs::create_dir_all(&dir).unwrap();
            let token_path = dir.join("token");
            fs::write(&token_path, "a".repeat(MAX_RESPONSE_BYTES + 1)).unwrap();

            let (addr, seen, handle) =
                spawn_recording_mock(1, Duration::from_millis(500), creds_response);
            let token_file = token_path.to_string_lossy().into_owned();
            let env_map = HashMap::from([
                (
                    "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI".to_owned(),
                    "/v2/credentials/abc".to_owned(),
                ),
                (
                    "AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE".to_owned(),
                    token_file,
                ),
            ]);
            let getter = |k: &str| env_map.get(k).cloned();
            let result = container_provider(addr).resolve_with_env(&getter);
            handle.join().unwrap();
            let _ = fs::remove_dir_all(&dir);
            assert!(result.is_err(), "{result:?}");
            assert!(seen.lock().unwrap().is_empty());
        }

        fn imds_traversal_response(head: &str) -> String {
            if head.starts_with("PUT /latest/api/token") {
                "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nimds-tok1"
                    .to_owned()
            } else if head.starts_with("GET /latest/meta-data/iam/security-credentials/ ") {
                let role = "../../../latest/user-data";
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{role}",
                    role.len()
                )
            } else {
                creds_response(head)
            }
        }

        #[test]
        fn imds_role_name_cannot_traverse_metadata_paths() {
            let (addr, seen, handle) =
                spawn_recording_mock(3, Duration::from_secs(2), imds_traversal_response);
            let provider = CredentialProvider::with_config(CredentialProviderConfig {
                imds_endpoint_base: format!("http://{addr}"),
                allow_env: false,
                allow_shared_files: false,
                allow_container: false,
                allow_imds: true,
                ..CredentialProviderConfig::default()
            });
            let getter = |_: &str| None;
            let result = provider.resolve_with_env(&getter);
            handle.join().unwrap();
            assert!(result.is_err(), "{result:?}");
            assert!(
                seen.lock().unwrap().iter().all(|h| !h.contains("..")),
                "traversing role path was requested"
            );
        }

        #[test]
        fn container_full_uri_allows_eks_ipv6_link_local() {
            validate_container_full_uri("http://[fd00:ec2::23]/v1/credentials").unwrap();
            validate_container_full_uri("http://169.254.170.23/v1/credentials").unwrap();
            validate_container_full_uri("http://169.254.170.2/v1/credentials").unwrap();
            validate_container_full_uri("http://127.0.0.1:8080/creds").unwrap();
            validate_container_full_uri("http://[::1]/creds").unwrap();
            assert!(validate_container_full_uri("http://169.254.169.254/creds").is_err());
            assert!(validate_container_full_uri("http://example.com/creds").is_err());
            assert!(validate_container_full_uri("http://10.0.0.1/creds").is_err());
        }

        #[cfg(unix)]
        #[test]
        fn credential_process_honours_quoted_paths_and_args() {
            use std::os::unix::fs::PermissionsExt;
            let dir = std::env::temp_dir().join(format!(
                "aws wire creds proc {}_{}",
                std::process::id(),
                line!()
            ));
            fs::create_dir_all(&dir).unwrap();
            let script = dir.join("emit creds.sh");
            fs::write(
                &script,
                "#!/bin/sh\n[ \"$1\" = \"--profile\" ] || exit 3\n[ \"$2\" = \"my role\" ] || exit 4\n[ \"$3\" = 'it\"s' ] || exit 5\n[ \"$#\" = 3 ] || exit 6\nprintf '%s' '{\"Version\":1,\"AccessKeyId\":\"AKIAPROC\",\"SecretAccessKey\":\"SECPROC\"}'\n",
            )
            .unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
            let cmd = format!(
                "\"{}\" --profile 'my role' it\\\"s",
                script.to_string_lossy()
            );
            let result = run_credential_process(&cmd);
            let _ = fs::remove_dir_all(&dir);
            let creds = result.unwrap();
            assert_eq!(creds.access_key_id, "AKIAPROC");
        }

        #[test]
        fn split_command_line_follows_posix_quoting() {
            let cases: &[(&str, &[&str])] = &[
                (
                    "aws-vault exec prod --json",
                    &["aws-vault", "exec", "prod", "--json"],
                ),
                ("  a\t b \n c  ", &["a", "b", "c"]),
                ("'/opt/my tools/bin' --x", &["/opt/my tools/bin", "--x"]),
                (
                    "\"/opt/my tools/bin\" \"a b\"",
                    &["/opt/my tools/bin", "a b"],
                ),
                (r#"a\ b c"#, &["a b", "c"]),
                (r#""a\"b" 'c\d'"#, &["a\"b", "c\\d"]),
                (r#""a\xb""#, &["a\\xb"]),
                ("'' x \"\"", &["", "x", ""]),
                ("pre'mid dle'post", &["premid dlepost"]),
                ("", &[]),
            ];
            for (input, want) in cases {
                let got = split_command_line(input).unwrap();
                assert_eq!(&got, want, "{input:?}");
            }
            for bad in ["'open", "\"open", "a\\", "\"a\\"] {
                assert!(split_command_line(bad).is_err(), "{bad:?}");
            }
            assert!(run_credential_process("   ").is_err());
        }

        #[test]
        fn imds_role_names_are_restricted() {
            for ok in ["test-role", "My_Role+=,.@-1", "a", &"r".repeat(64), "a..b"] {
                validate_imds_role_name(ok).unwrap();
            }
            for bad in [
                "",
                ".",
                "..",
                "../x",
                "a/b",
                "a?b",
                "a#b",
                "a b",
                "a\r\nX: y",
                "a%2fb",
                "rôle",
                &"r".repeat(65),
            ] {
                assert!(validate_imds_role_name(bad).is_err(), "{bad:?}");
            }
        }

        #[test]
        fn localhost_full_uri_requires_loopback_resolution() {
            assert_eq!(
                validate_container_full_uri("http://localhost:8080/creds").unwrap(),
                AddrPolicy::LoopbackOnly
            );
            let loopback: Vec<SocketAddr> =
                vec!["127.0.0.1:80".parse().unwrap(), "[::1]:80".parse().unwrap()];
            enforce_addr_policy(AddrPolicy::LoopbackOnly, &loopback).unwrap();
            let mixed: Vec<SocketAddr> = vec![
                "127.0.0.1:80".parse().unwrap(),
                "10.1.2.3:80".parse().unwrap(),
            ];
            assert!(enforce_addr_policy(AddrPolicy::LoopbackOnly, &mixed).is_err());
            let remote: Vec<SocketAddr> = vec!["169.254.169.254:80".parse().unwrap()];
            assert!(enforce_addr_policy(AddrPolicy::LoopbackOnly, &remote).is_err());
            enforce_addr_policy(AddrPolicy::Any, &remote).unwrap();
        }

        #[test]
        fn metadata_request_head_rejects_injection() {
            let parsed = parse_http_url("http://169.254.169.254/latest/api/token").unwrap();
            let ok = build_request_head(
                "PUT",
                &parsed,
                &[("X-aws-ec2-metadata-token-ttl-seconds", "21600")],
            )
            .unwrap();
            assert_eq!(
                ok,
                "PUT /latest/api/token HTTP/1.1\r\nHost: 169.254.169.254\r\nConnection: close\r\nX-aws-ec2-metadata-token-ttl-seconds: 21600\r\n\r\n"
            );
            assert!(build_request_head("GET\r\nX: y", &parsed, &[]).is_err());
            assert!(build_request_head("G T", &parsed, &[]).is_err());
            assert!(build_request_head("GET", &parsed, &[("Authorization", "a\r\nX: y")]).is_err());
            assert!(build_request_head("GET", &parsed, &[("Authorization", "a\0")]).is_err());
            assert!(build_request_head("GET", &parsed, &[("Bad Name", "v")]).is_err());
            assert!(build_request_head("GET", &parsed, &[("Bad:Name", "v")]).is_err());
            let spaced = parse_http_url("http://h/a b").unwrap();
            assert!(build_request_head("GET", &spaced, &[]).is_err());
            let crlf_host = parse_http_url("http://h\r\nX-y/a").unwrap();
            assert!(build_request_head("GET", &crlf_host, &[]).is_err());
        }
    }
}
