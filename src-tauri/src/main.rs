// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let _codex_arg0_guard = codex_arg0::arg0_dispatch();
    let runtime =
        ousia_inference::async_runtime().expect("failed to initialize Ousia async runtime");
    tauri::async_runtime::set(runtime.handle().clone());
    ousia_lib::run()
}
