#[cfg(all(target_arch = "wasm32", not(feature = "sakumock-e2e")))]
use carina_provider_sakura::SakuraProvider;

#[cfg(all(target_arch = "wasm32", not(feature = "sakumock-e2e")))]
carina_plugin_sdk::export_provider!(SakuraProvider, http, egress: ["secure.sakura.ad.jp"]);

// Test-only component for tests/e2e_carina_host.rs; see `transport.rs`.
#[cfg(all(target_arch = "wasm32", feature = "sakumock-e2e"))]
carina_plugin_sdk::export_provider!(
    carina_provider_sakura::SakumockE2eProvider,
    http,
    egress: ["secure.sakura.ad.jp"]
);

// The host calls the component exports. Native builds exist for tests.
fn main() {}
