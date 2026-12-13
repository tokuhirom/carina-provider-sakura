#[cfg(target_arch = "wasm32")]
use carina_provider_sakura::SakuraProvider;

#[cfg(target_arch = "wasm32")]
carina_plugin_sdk::export_provider!(SakuraProvider, http, egress: ["secure.sakura.ad.jp"]);

// The host calls the component exports. Native builds exist for tests.
fn main() {}
