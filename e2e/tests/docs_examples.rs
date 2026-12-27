//! Every `.crn` snippet users will copy, run through the real Carina CLI.
//!
//! Each ```crn block in `docs/registry/` and each file under `examples/` is
//! put in a fresh directory with the release-built component and run
//! through `carina init`, `carina validate` and `carina plan`. Any error or
//! warning (other than the unused `let` hint) fails the test, so a doc example that Carina rejects (such as a
//! quoted enum value) cannot ship.
//!
//! `carina apply` is not run: Carina cannot pass SAKURA Cloud credentials
//! to the provider yet. `carina_host.rs` covers create/read/update/delete.
//!
//! Needs `CARINA_BIN` (the Carina CLI at the pinned revision) and
//! `SAKURA_RELEASE_WASM` (the component built without test features).
//! `mise run e2e` provides both.

use std::path::{Path, PathBuf};
use std::process::Command;

const PROVIDER_BLOCK: &str = "provider sakura {\n  source = 'file://provider.wasm'\n}\n";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn env_path(name: &str) -> PathBuf {
    std::env::var_os(name)
        .map(PathBuf::from)
        .unwrap_or_else(|| panic!("set {name}; `mise run e2e` does this"))
}

/// ```crn blocks of a Markdown file, with their starting line numbers.
fn crn_blocks(markdown: &str) -> Vec<(usize, String)> {
    let mut blocks = Vec::new();
    let mut current: Option<(usize, String)> = None;
    for (index, line) in markdown.lines().enumerate() {
        match &mut current {
            None if line.trim() == "```crn" => current = Some((index + 1, String::new())),
            Some(_) if line.trim() == "```" => blocks.push(current.take().unwrap()),
            Some((_, body)) => {
                body.push_str(line);
                body.push('\n');
            }
            None => {}
        }
    }
    blocks
}

/// Point any `provider sakura { … }` block at the local component, keeping
/// its other attributes (such as `bearer_token = env(...)`).
fn with_local_provider(source: &str) -> String {
    let Some(start) = source.find("provider sakura {") else {
        return format!("{PROVIDER_BLOCK}\n{source}");
    };
    let end = start + source[start..].find("\n}").expect("closed provider block") + 2;
    let kept: String = source[start..end]
        .lines()
        .skip(1)
        .filter(|line| {
            let key = line.trim_start();
            !(key.starts_with("source") || key.starts_with("version") || key == "}")
        })
        .map(|line| format!("{line}\n"))
        .collect();
    format!(
        "{}provider sakura {{\n  source = 'file://provider.wasm'\n{kept}}}{}",
        &source[..start],
        &source[end..]
    )
}

struct Snippet {
    origin: String,
    source: String,
}

fn snippets() -> Vec<Snippet> {
    let root = repo_root();
    let mut snippets = Vec::new();
    let mut markdown = vec![root.join("docs/registry/index.md")];
    let mut pages: Vec<PathBuf> = std::fs::read_dir(root.join("docs/registry/resources"))
        .expect("docs/registry/resources")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    pages.sort();
    markdown.extend(pages);
    for path in markdown {
        let text = std::fs::read_to_string(&path).unwrap();
        for (line, block) in crn_blocks(&text) {
            // The installing section shows the provider block on its own.
            if !block.contains("sakura.") {
                continue;
            }
            snippets.push(Snippet {
                origin: format!("{}:{line}", path.strip_prefix(&root).unwrap().display()),
                source: block,
            });
        }
    }
    let mut examples: Vec<PathBuf> = walk(&root.join("examples"));
    examples.retain(|path| path.extension().is_some_and(|ext| ext == "crn"));
    examples.sort();
    for path in examples {
        snippets.push(Snippet {
            origin: path.strip_prefix(&root).unwrap().display().to_string(),
            source: std::fs::read_to_string(&path).unwrap(),
        });
    }
    snippets
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(walk(&path));
        } else {
            files.push(path);
        }
    }
    files
}

/// The access token the provider gets in these tests.
const ACCESS_TOKEN: &str = "docs-access-token";

fn run(carina: &Path, dir: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new(carina)
        .args(args)
        .current_dir(dir)
        .env("CARINA_ACCEPT_EGRESS", "file://provider.wasm")
        .env("CARINA_ACCEPT_CREDENTIALS", "file://provider.wasm")
        // What `carina-sakura` exports; the provider declares it as the default
        // of `bearer_token`.
        .env("SAKURA_BEARER_TOKEN", ACCESS_TOKEN)
        .env("NO_COLOR", "1")
        // Snippets read secrets with `secret(env('...'))`; Carina
        // rejects an unset variable at validate time.
        .env("DB_PASSWORD", "example-password")
        .env("EVENTBUS_ACCESS_TOKEN", "example-token")
        .env("EVENTBUS_ACCESS_TOKEN_SECRET", "example-token-secret")
        .env("ALICE_PASSWORD", "example-password")
        .env("APIGW_TLS_CERT", "example-certificate")
        .env("APIGW_TLS_KEY", "example-key")
        .env("OIDC_CLIENT_SECRET", "example-client-secret")
        .env("CLOUDHSM_CLIENT_CERT", "example-certificate")
        .env("CLOUDHSM_PEER_SECRET", "example-secret")
        .output()
        .expect("run carina");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    // Docs bind resources with `let` for readability, so the unused-binding
    // hint is expected; any other warning fails.
    let warned = text
        .lines()
        .any(|line| line.contains('⚠') && !line.contains("Unused let binding"));
    if output.status.success() && !warned {
        Ok(text)
    } else {
        Err(text)
    }
}

#[test]
fn docs_and_examples_validate_and_plan_with_the_carina_cli() {
    let carina = env_path("CARINA_BIN");
    let wasm = env_path("SAKURA_RELEASE_WASM");
    let snippets = snippets();
    assert!(
        snippets.len() >= 5,
        "found only {} snippets",
        snippets.len()
    );

    let mut failures = Vec::new();
    for snippet in &snippets {
        let dir = tempfile::tempdir().unwrap();
        std::fs::copy(&wasm, dir.path().join("provider.wasm")).unwrap();
        std::fs::write(
            dir.path().join("main.crn"),
            with_local_provider(&snippet.source),
        )
        .unwrap();
        let result = run(&carina, dir.path(), &["init"])
            .and_then(|_| run(&carina, dir.path(), &["validate"]))
            .and_then(|_| run(&carina, dir.path(), &["plan"]));
        match result {
            Ok(plan) => eprintln!("ok: {}\n{plan}", snippet.origin),
            Err(output) => failures.push(format!("{}:\n{output}", snippet.origin)),
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} snippets failed:\n\n{}",
        failures.len(),
        snippets.len(),
        failures.join("\n\n")
    );
}

/// The access token is a secret provider attribute, so neither the JSON
/// plan nor a saved plan may contain it, and it must come from `env()`.
#[test]
fn plans_do_not_contain_the_access_token() {
    let carina = env_path("CARINA_BIN");
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(
        env_path("SAKURA_RELEASE_WASM"),
        dir.path().join("provider.wasm"),
    )
    .unwrap();
    let write = |bearer_token: &str| {
        let source = format!(
            "provider sakura {{\n  source       = 'file://provider.wasm'\n{bearer_token}}}\n\n\
             sakura.security_control.Activation {{\n  service_principal_id = '113700000000'\n}}\n"
        );
        std::fs::write(dir.path().join("main.crn"), source).unwrap();
    };

    // Omitted (the declared default variable), then named explicitly.
    for bearer_token in ["", "  bearer_token = env('SAKURA_BEARER_TOKEN')\n"] {
        write(bearer_token);
        run(&carina, dir.path(), &["init"]).unwrap();
        let json = run(&carina, dir.path(), &["plan", "--json"]).unwrap();
        assert!(json.contains("SAKURA_BEARER_TOKEN"), "{json}");
        assert!(!json.contains(ACCESS_TOKEN), "{json}");
        run(&carina, dir.path(), &["plan", "--out", "saved.plan"]).unwrap();
        let saved = std::fs::read(dir.path().join("saved.plan")).unwrap();
        assert!(!String::from_utf8_lossy(&saved).contains(ACCESS_TOKEN));
    }

    write("  bearer_token = 'a-literal-token'\n");
    let error = run(&carina, dir.path(), &["validate"]).unwrap_err();
    assert!(error.contains("provider-secret-form"), "{error}");
}
