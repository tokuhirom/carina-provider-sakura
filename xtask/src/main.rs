//! Repository automation. `cargo run -p xtask -- codegen` regenerates the
//! API clients under `carina-provider-sakura/src/generated/` from the
//! vendored OpenAPI documents in `openapi/`.

mod codegen;

use anyhow::{Result, bail};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("codegen") => codegen::run(),
        Some(other) => bail!("unknown command {other:?}; expected `codegen`"),
        None => bail!("usage: cargo run -p xtask -- codegen"),
    }
}
