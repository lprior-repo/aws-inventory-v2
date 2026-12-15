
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
        let url = if let Some(rel) = get_env("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI") {
            let base = self.config.ecs_endpoint_base.trim_end_matches('/');
            if rel.starts_with('/') {
                format!("{base}{rel}")
            } else {
                format!("{base}/{rel}")
            }
        } else if let Some(full) = get_env("AWS_CONTAINER_CREDENTIALS_FULL_URI") {
            validate_container_full_uri(&full)?;
            full
        } else {
            return Ok(None);
        };

        let auth_token = if let Some(token) = get_env("AWS_CONTAINER_AUTHORIZATION_TOKEN") {
            Some(token)
        } else if let Some(token_file) = get_env("AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE") {
            let raw = fs::read_to_string(&token_file)
                .map_err(|e| CredsError::Io(format!("failed reading auth token file: {e}")))?;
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

        let resp = http_request("GET", &url, &headers, self.config.http_timeout)?;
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
        let base = get_env("AWS_EC2_METADATA_SERVICE_ENDPOINT")
            .unwrap_or_else(|| self.config.imds_endpoint_base.clone());
        let base = base.trim_end_matches('/');

        let token = fetch_imds_token(base, self.config.http_timeout)?;
        let mut auth_headers: Vec<(&str, &str)> = Vec::new();
        if let Some(ref t) = token {
            auth_headers.push(("X-aws-ec2-metadata-token", t.as_str()));
        }

        let roles_url = format!("{base}/latest/meta-data/iam/security-credentials/");
        let roles_resp = http_request("GET", &roles_url, &auth_headers, self.config.http_timeout)?;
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

        let creds_url = format!("{base}/latest/meta-data/iam/security-credentials/{role}");
        let creds_resp = http_request("GET", &creds_url, &auth_headers, self.config.http_timeout)?;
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

fn run_credential_process(cmd_str: &str) -> Result<Credentials, CredsError> {
    let parts: Vec<&str> = cmd_str.split_whitespace().collect();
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

fn validate_container_full_uri(url: &str) -> Result<(), CredsError> {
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
        return Ok(());
    }
    if let Ok(ip) = host_no_brackets.parse::<IpAddr>() {
        if ip.is_loopback()
            || ip.to_string() == "169.254.170.2"
            || ip.to_string() == "169.254.170.23"
        {
            return Ok(());
        }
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

fn http_request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    timeout: Duration,
) -> Result<HttpResponse, CredsError> {
    let parsed = parse_http_url(url)?;
    if parsed.scheme != "http" {
        return Err(CredsError::Http(
            "only plain http:// metadata endpoints are supported".to_owned(),
        ));
    }

    let host_for_socket = parsed
        .host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&parsed.host);

    let addrs: Vec<SocketAddr> = (host_for_socket, parsed.port)
        .to_socket_addrs()
        .map_err(|e| CredsError::Http(format!("DNS/address resolution failed: {e}")))?
        .collect();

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

    let host_header = if parsed.port == 80 {
        parsed.host.clone()
    } else {
        format!("{}:{}", parsed.host, parsed.port)
    };

    let mut req = format!(
        "{method} {} HTTP/1.1\r\nHost: {host_header}\r\nConnection: close\r\n",
        parsed.path_and_query
    );
    for (k, v) in headers.iter().take(MAX_HTTP_HEADERS) {
        req.push_str(k);
        req.push_str(": ");
        req.push_str(v);
        req.push_str("\r\n");
    }
    req.push_str("\r\n");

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
}
