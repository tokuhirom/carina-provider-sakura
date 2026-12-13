use super::*;
use std::cell::RefCell;

/// An in-memory environment and file system.
#[derive(Default)]
struct Fake {
    vars: BTreeMap<String, String>,
    files: RefCell<BTreeMap<PathBuf, String>>,
}

impl Fake {
    fn new() -> Self {
        Self::default()
    }
    fn var(mut self, name: &str, value: &str) -> Self {
        self.vars.insert(name.into(), value.into());
        self
    }
    fn file(self, path: &str, text: &str) -> Self {
        self.files.borrow_mut().insert(path.into(), text.into());
        self
    }
}

impl Host for Fake {
    fn var(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }
    fn home(&self) -> Option<PathBuf> {
        Some("/home/u".into())
    }
    fn read(&self, path: &Path) -> std::io::Result<String> {
        self.files
            .borrow()
            .get(path)
            .cloned()
            .ok_or_else(|| std::io::ErrorKind::NotFound.into())
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.files
            .borrow()
            .keys()
            .any(|file| file.starts_with(path) && file != path)
    }
}

const V1: &str = "version: 1\ncredentials:\n  service_principal_id: \"111\"\n  service_principal_key_kid: kid-a\n  private_key_path: ~/keys/sp.pem\n";

fn found(resolution: Resolution) -> (Credentials, Option<PathBuf>) {
    match resolution {
        Resolution::Found {
            credentials,
            profile,
        } => (credentials, profile),
        Resolution::Nothing => panic!("nothing found"),
    }
}

#[test]
fn reads_the_default_v1_profile_and_key_file() {
    let host = Fake::new()
        .file("/home/u/.config/sakura/default/config.yaml", V1)
        .file("/home/u/keys/sp.pem", "PEM");
    let (credentials, profile) = found(resolve(&host).unwrap());
    assert_eq!(credentials.service_principal_id, "111");
    assert_eq!(credentials.service_principal_key_kid, "kid-a");
    assert_eq!(credentials.private_key, "PEM");
    assert_eq!(
        profile.unwrap(),
        PathBuf::from("/home/u/.config/sakura/default/config.yaml")
    );
}

#[test]
fn current_file_and_sakura_profile_select_the_profile() {
    let other = V1.replace("111", "222");
    let host = Fake::new()
        .file("/home/u/.config/sakura/current", "other\n")
        .file("/home/u/.config/sakura/default/config.yaml", V1)
        .file("/home/u/.config/sakura/other/config.yaml", &other)
        .file("/home/u/keys/sp.pem", "PEM");
    assert_eq!(found(resolve(&host).unwrap()).0.service_principal_id, "222");
    let host = host.var("SAKURA_PROFILE", "default");
    assert_eq!(found(resolve(&host).unwrap()).0.service_principal_id, "111");
}

#[test]
fn environment_wins_field_by_field() {
    let host = Fake::new()
        .file("/home/u/.config/sakura/default/config.yaml", V1)
        .var(ENV_SERVICE_PRINCIPAL_KEY_KID, "kid-env")
        .var(ENV_PRIVATE_KEY, "ENV PEM");
    let (credentials, _) = found(resolve(&host).unwrap());
    assert_eq!(credentials.service_principal_id, "111");
    assert_eq!(credentials.service_principal_key_kid, "kid-env");
    // The inline key from the environment replaces the profile's path.
    assert_eq!(credentials.private_key, "ENV PEM");
}

#[test]
fn environment_alone_is_enough() {
    let host = Fake::new()
        .var(ENV_SERVICE_PRINCIPAL_ID, "1")
        .var(ENV_SERVICE_PRINCIPAL_KEY_ID, "k")
        .var(ENV_PRIVATE_KEY_PATH, "/k.pem")
        .file("/k.pem", "PEM");
    let (credentials, profile) = found(resolve(&host).unwrap());
    assert_eq!(credentials.service_principal_key_kid, "k");
    assert_eq!(credentials.private_key, "PEM");
    assert!(profile.is_none());
}

#[test]
fn v0_profiles_are_read_with_either_kid_spelling() {
    let host = Fake::new().file(
        "/home/u/.usacloud/default/config.json",
        r#"{"ServicePrincipalID":"9","ServicePrincipalKeyID":"old","PrivateKey":"PEM"}"#,
    );
    let (credentials, _) = found(resolve(&host).unwrap());
    assert_eq!(credentials.service_principal_id, "9");
    assert_eq!(credentials.service_principal_key_kid, "old");
}

#[test]
fn profile_dir_follows_sacloud_sdk_go() {
    let host = Fake::new().var("SAKURA_PROFILE_DIR", "/p");
    assert_eq!(profile_dir(&host).unwrap(), PathBuf::from("/p"));
    let host = Fake::new().var("XDG_CONFIG_HOME", "/x");
    assert_eq!(profile_dir(&host).unwrap(), PathBuf::from("/x/sakura"));
    let host = Fake::new();
    assert_eq!(
        profile_dir(&host).unwrap(),
        PathBuf::from("/home/u/.config/sakura")
    );
}

#[test]
fn api_key_only_is_rejected() {
    let host = Fake::new().file(
        "/home/u/.config/sakura/default/config.yaml",
        "credentials:\n  access_token: a\n  access_token_secret: b\n",
    );
    let error = resolve(&host).unwrap_err();
    assert!(error.0.contains("service principal keys only"), "{error}");
}

#[test]
fn incomplete_keys_name_what_is_missing() {
    let host = Fake::new().var(ENV_SERVICE_PRINCIPAL_ID, "1");
    let error = resolve(&host).unwrap_err();
    assert!(error.0.contains("service_principal_key_kid"), "{error}");
    assert!(error.0.contains("private_key"), "{error}");
}

#[test]
fn nothing_configured_is_not_an_error() {
    assert_eq!(resolve(&Fake::new()).unwrap(), Resolution::Nothing);
}

#[test]
fn a_missing_selected_profile_is_an_error() {
    let host = Fake::new().var("SAKURA_PROFILE", "nope");
    assert!(resolve(&host).is_err());
}

#[test]
fn debug_never_shows_the_key() {
    let credentials = Credentials {
        service_principal_id: "1".into(),
        service_principal_key_kid: "k".into(),
        private_key: "SECRET PEM".into(),
    };
    assert!(!format!("{credentials:?}").contains("SECRET"));
}
