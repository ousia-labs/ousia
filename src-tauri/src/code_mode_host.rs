// Codex discovers this sibling executable by name. Its JS and transport
// implementation remain entirely upstream; this is the desktop entry point.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> anyhow::Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args == ["--codex-ui-plugin-process"] {
        return codex_code_mode_runtime::run_ui_sandbox().map_err(Into::into);
    }
    let listen = match args.as_slice() {
        [] => codex_code_mode_host::DEFAULT_LISTEN_URL,
        [flag, endpoint] if flag == "--listen" => endpoint,
        _ => anyhow::bail!("Unsupported Codex helper arguments"),
    };
    // Computation needs no executable-memory entitlement in the App Store sandbox.
    codex_code_mode_runtime::initialize_v8(codex_code_mode_runtime::V8JitMode::Disabled)
        .map_err(anyhow::Error::msg)?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(codex_code_mode_host::run_main(listen))
}
