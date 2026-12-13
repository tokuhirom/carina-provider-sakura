//! Resolve SAKURA Cloud service principal credentials the way SAKURA
//! Cloud's own tools do, for `carina-sakura` to pass to `carina`.
//!
//! Sources, highest precedence first (`docs/sacloud-conventions.md`):
//!
//! 1. `SAKURA_*` environment variables, field by field.
//! 2. The selected SAKURA profile: `<dir>/<name>/config.yaml` (profile v1,
//!    <https://github.com/sacloud/guide/blob/main/profile/README.md>), or
//!    `config.json` (v0) when there is no v1 file.
//!
//! The Carina provider component cannot read files or the environment, so
//! the result is handed to `carina` as environment variables that the
//! `provider sakura` block reads with `env()`.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// The variable carrying the service principal ID.
pub const ENV_SERVICE_PRINCIPAL_ID: &str = "SAKURA_SERVICE_PRINCIPAL_ID";
/// The variable carrying the service principal key ID (`kid`).
pub const ENV_SERVICE_PRINCIPAL_KEY_KID: &str = "SAKURA_SERVICE_PRINCIPAL_KEY_KID";
/// sacloud-sdk-go also accepts this older name for the key ID.
pub const ENV_SERVICE_PRINCIPAL_KEY_ID: &str = "SAKURA_SERVICE_PRINCIPAL_KEY_ID";
/// The variable carrying the PEM-encoded private key itself.
pub const ENV_PRIVATE_KEY: &str = "SAKURA_PRIVATE_KEY";
/// The variable naming a file that holds the PEM-encoded private key.
pub const ENV_PRIVATE_KEY_PATH: &str = "SAKURA_PRIVATE_KEY_PATH";

/// Service principal credentials, ready to export.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub service_principal_id: String,
    pub service_principal_key_kid: String,
    pub private_key: String,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("service_principal_id", &self.service_principal_id)
            .field("service_principal_key_kid", &self.service_principal_key_kid)
            .finish_non_exhaustive()
    }
}

impl Credentials {
    /// The variables to set for `carina`.
    pub fn env(&self) -> [(&'static str, &str); 3] {
        [
            (ENV_SERVICE_PRINCIPAL_ID, &self.service_principal_id),
            (
                ENV_SERVICE_PRINCIPAL_KEY_KID,
                &self.service_principal_key_kid,
            ),
            (ENV_PRIVATE_KEY, &self.private_key),
        ]
    }
}

/// What resolution found.
#[derive(Debug, PartialEq, Eq)]
pub enum Resolution {
    /// A complete service principal key.
    Found {
        credentials: Credentials,
        /// The profile file that contributed, if any.
        profile: Option<PathBuf>,
    },
    /// Neither the environment nor a profile has any credentials.
    Nothing,
}

/// Why credentials could not be resolved.
#[derive(Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// The environment and file system that resolution reads.
pub trait Host {
    fn var(&self, name: &str) -> Option<String>;
    fn home(&self) -> Option<PathBuf>;
    fn read(&self, path: &Path) -> std::io::Result<String>;
    fn is_dir(&self, path: &Path) -> bool;
}

/// The real process environment and file system.
#[derive(Clone, Copy, Debug, Default)]
pub struct Process;

impl Host for Process {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|value| !value.is_empty())
    }

    fn home(&self) -> Option<PathBuf> {
        std::env::home_dir()
    }

    fn read(&self, path: &Path) -> std::io::Result<String> {
        std::fs::read_to_string(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }
}

/// One credential field per source, before merging.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Fields {
    service_principal_id: Option<String>,
    service_principal_key_kid: Option<String>,
    private_key: Option<String>,
    private_key_path: Option<String>,
    has_api_key: bool,
}

impl Fields {
    fn is_empty(&self) -> bool {
        self.service_principal_id.is_none()
            && self.service_principal_key_kid.is_none()
            && self.private_key.is_none()
            && self.private_key_path.is_none()
    }

    /// `self` wins field by field.
    fn or(self, lower: Fields) -> Fields {
        // A key given at a higher level, inline or by path, replaces both
        // forms below it.
        let (private_key, private_key_path) =
            if self.private_key.is_some() || self.private_key_path.is_some() {
                (self.private_key, self.private_key_path)
            } else {
                (lower.private_key, lower.private_key_path)
            };
        Fields {
            service_principal_id: self.service_principal_id.or(lower.service_principal_id),
            service_principal_key_kid: self
                .service_principal_key_kid
                .or(lower.service_principal_key_kid),
            private_key,
            private_key_path,
            has_api_key: self.has_api_key || lower.has_api_key,
        }
    }
}

/// Resolve credentials from `host`.
pub fn resolve(host: &impl Host) -> Result<Resolution, Error> {
    let env = Fields {
        service_principal_id: host.var(ENV_SERVICE_PRINCIPAL_ID),
        service_principal_key_kid: host
            .var(ENV_SERVICE_PRINCIPAL_KEY_KID)
            .or_else(|| host.var(ENV_SERVICE_PRINCIPAL_KEY_ID)),
        private_key: host.var(ENV_PRIVATE_KEY),
        private_key_path: host.var(ENV_PRIVATE_KEY_PATH),
        has_api_key: host.var("SAKURA_ACCESS_TOKEN").is_some(),
    };
    let (profile_fields, profile) = match load_profile(host)? {
        Some((fields, path)) => (fields, Some(path)),
        None => (Fields::default(), None),
    };
    let merged = env.or(profile_fields);
    if merged.is_empty() {
        if merged.has_api_key {
            return Err(Error(
                "only an API key (access token) is configured; the SAKURA Cloud provider \
                 for Carina supports service principal keys only (service_principal_id, \
                 service_principal_key_kid and private_key or private_key_path)"
                    .into(),
            ));
        }
        return Ok(Resolution::Nothing);
    }
    let missing: Vec<&str> = [
        (
            "service_principal_id",
            merged.service_principal_id.is_none(),
        ),
        (
            "service_principal_key_kid",
            merged.service_principal_key_kid.is_none(),
        ),
        (
            "private_key or private_key_path",
            merged.private_key.is_none() && merged.private_key_path.is_none(),
        ),
    ]
    .into_iter()
    .filter(|(_, missing)| *missing)
    .map(|(name, _)| name)
    .collect();
    if !missing.is_empty() {
        return Err(Error(format!(
            "the service principal key is incomplete{}; missing {}",
            profile
                .as_ref()
                .map(|path| format!(" (environment and {})", path.display()))
                .unwrap_or_default(),
            missing.join(", ")
        )));
    }
    let private_key = match (merged.private_key, merged.private_key_path) {
        (Some(key), _) => key,
        (None, Some(path)) => {
            let path = expand_home(host, &path);
            host.read(&path).map_err(|error| {
                Error(format!(
                    "cannot read the private key file {}: {error}",
                    path.display()
                ))
            })?
        }
        (None, None) => unreachable!("checked above"),
    };
    Ok(Resolution::Found {
        credentials: Credentials {
            service_principal_id: merged.service_principal_id.unwrap(),
            service_principal_key_kid: merged.service_principal_key_kid.unwrap(),
            private_key,
        },
        profile,
    })
}

/// The profile directory, as sacloud-sdk-go `lookupProfileDir` finds it.
pub fn profile_dir(host: &impl Host) -> Result<PathBuf, Error> {
    for name in [
        "SAKURA_PROFILE_DIR",
        "SAKURACLOUD_PROFILE_DIR",
        "USACLOUD_PROFILE_DIR",
    ] {
        if let Some(dir) = host.var(name) {
            return Ok(PathBuf::from(dir));
        }
    }
    let home = host.home();
    let legacy = home.as_ref().map(|home| home.join(".usacloud"));
    if let Some(xdg) = host.var("XDG_CONFIG_HOME") {
        let xdg = PathBuf::from(xdg);
        for name in ["sakura", "usacloud"] {
            if host.is_dir(&xdg.join(name)) {
                return Ok(xdg.join(name));
            }
        }
        if let Some(legacy) = legacy.filter(|dir| host.is_dir(dir)) {
            return Ok(legacy);
        }
        return Ok(xdg.join("sakura"));
    }
    let home = home.ok_or_else(|| Error("cannot determine the home directory".into()))?;
    let config = home.join(".config").join("sakura");
    if host.is_dir(&config) {
        return Ok(config);
    }
    if let Some(legacy) = legacy.filter(|dir| host.is_dir(dir)) {
        return Ok(legacy);
    }
    Ok(config)
}

/// The selected profile name: `SAKURA_PROFILE`, then the `current` file,
/// then `default`.
pub fn profile_name(host: &impl Host, dir: &Path) -> String {
    host.var("SAKURA_PROFILE")
        .or_else(|| {
            host.read(&dir.join("current"))
                .ok()
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
        })
        .unwrap_or_else(|| "default".into())
}

fn load_profile(host: &impl Host) -> Result<Option<(Fields, PathBuf)>, Error> {
    let dir = profile_dir(host)?;
    let name = profile_name(host, &dir);
    if name.contains(['/', '\\']) || name == ".." || name == "." {
        return Err(Error(format!("invalid profile name {name:?}")));
    }
    let v1 = dir.join(&name).join("config.yaml");
    match host.read(&v1) {
        Ok(text) => {
            return parse_v1(&text)
                .map(|fields| Some((fields, v1.clone())))
                .map_err(|error| Error(format!("cannot parse {}: {error}", v1.display())));
        }
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(Error(format!("cannot read {}: {error}", v1.display())));
        }
        Err(_) => {}
    }
    let v0 = dir.join(&name).join("config.json");
    match host.read(&v0) {
        Ok(text) => parse_v0(&text)
            .map(|fields| Some((fields, v0.clone())))
            .map_err(|error| Error(format!("cannot parse {}: {error}", v0.display()))),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(Error(format!("cannot read {}: {error}", v0.display())))
        }
        Err(_) if host.var("SAKURA_PROFILE").is_some() => Err(Error(format!(
            "profile {name:?} selected by SAKURA_PROFILE has no {} or config.json",
            v1.display()
        ))),
        Err(_) => Ok(None),
    }
}

#[derive(Deserialize)]
struct V1 {
    #[serde(default)]
    version: Option<i64>,
    #[serde(default)]
    credentials: BTreeMap<String, serde_yaml_ng::Value>,
}

fn parse_v1(text: &str) -> Result<Fields, String> {
    let doc: V1 = serde_yaml_ng::from_str(text).map_err(|error| error.to_string())?;
    if let Some(version) = doc.version
        && version != 1
    {
        return Err(format!("unsupported profile version {version}"));
    }
    let get = |key: &str| -> Result<Option<String>, String> {
        match doc.credentials.get(key) {
            None | Some(serde_yaml_ng::Value::Null) => Ok(None),
            Some(serde_yaml_ng::Value::String(value)) if value.is_empty() => Ok(None),
            Some(serde_yaml_ng::Value::String(value)) => Ok(Some(value.clone())),
            Some(serde_yaml_ng::Value::Number(value)) => Ok(Some(value.to_string())),
            Some(_) => Err(format!("credentials.{key} must be a string")),
        }
    };
    Ok(Fields {
        service_principal_id: get("service_principal_id")?,
        service_principal_key_kid: get("service_principal_key_kid")?,
        private_key: get("private_key")?,
        private_key_path: get("private_key_path")?,
        has_api_key: get("access_token")?.is_some(),
    })
}

fn parse_v0(text: &str) -> Result<Fields, String> {
    let doc: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(text).map_err(|error| error.to_string())?;
    let get = |key: &str| -> Option<String> {
        match doc.get(key) {
            Some(serde_json::Value::String(value)) if !value.is_empty() => Some(value.clone()),
            Some(serde_json::Value::Number(value)) => Some(value.to_string()),
            _ => None,
        }
    };
    Ok(Fields {
        service_principal_id: get("ServicePrincipalID"),
        // The guide's table says ServicePrincipalKeyKID; its example and
        // older files use ServicePrincipalKeyID. sacloud-sdk-go reads both.
        service_principal_key_kid: get("ServicePrincipalKeyKID")
            .or_else(|| get("ServicePrincipalKeyID")),
        private_key: get("PrivateKey"),
        private_key_path: get("PrivateKeyPEMPath"),
        has_api_key: get("AccessToken").is_some(),
    })
}

fn expand_home(host: &impl Host, path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), host.home()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(path),
    }
}

#[cfg(test)]
mod tests;
