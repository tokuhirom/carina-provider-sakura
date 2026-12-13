//! `carina-sakura`: run `carina` with SAKURA Cloud credentials.
//!
//! Resolves the service principal key from `SAKURA_*` variables and the
//! SAKURA profile, exports it as `SAKURA_SERVICE_PRINCIPAL_ID`,
//! `SAKURA_SERVICE_PRINCIPAL_KEY_KID` and `SAKURA_PRIVATE_KEY`, and runs
//! `carina` (or `$CARINA_BIN`) with every argument unchanged. See
//! `docs/registry/index.md`.

use carina_sakura::{Process, Resolution, resolve};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if matches!(
        args.first().and_then(|a| a.to_str()),
        Some("--carina-sakura-help")
    ) {
        println!(
            "usage: carina-sakura <carina arguments...>\n\n\
             Runs carina with SAKURA Cloud service principal credentials taken from\n\
             SAKURA_* environment variables, then the SAKURA profile\n\
             (SAKURA_PROFILE, the `current` file, or `default`).\n\
             Set CARINA_BIN to choose the carina binary."
        );
        return ExitCode::SUCCESS;
    }
    let mut command =
        Command::new(std::env::var_os("CARINA_BIN").unwrap_or_else(|| "carina".into()));
    command.args(&args);
    match resolve(&Process) {
        Ok(Resolution::Found { credentials, .. }) => {
            for (name, value) in credentials.env() {
                command.env(name, value);
            }
        }
        Ok(Resolution::Nothing) => {
            eprintln!(
                "carina-sakura: no SAKURA Cloud service principal key in the environment \
                 or the SAKURA profile; running carina without credentials"
            );
        }
        Err(error) => {
            eprintln!("carina-sakura: {error}");
            return ExitCode::from(2);
        }
    }
    run(command)
}

#[cfg(unix)]
fn run(mut command: Command) -> ExitCode {
    use std::os::unix::process::CommandExt;
    // `exec` only returns on failure.
    let error = command.exec();
    eprintln!(
        "carina-sakura: cannot run {:?}: {error}",
        command.get_program()
    );
    ExitCode::from(127)
}

#[cfg(not(unix))]
fn run(mut command: Command) -> ExitCode {
    match command.status() {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1).clamp(0, 255) as u8),
        Err(error) => {
            eprintln!(
                "carina-sakura: cannot run {:?}: {error}",
                command.get_program()
            );
            ExitCode::from(127)
        }
    }
}
