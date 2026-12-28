//! Tauri shell. All logic lives in `api::dispatch`; the frontend calls it
//! through the single `call` command.

pub mod api;
mod explorer;
mod scene;
pub mod session;
mod theme;

use api::AppState;
use serde_json::Value;
use tauri::State;

#[tauri::command(async)]
fn call(cmd: String, args: Option<Value>, state: State<AppState>) -> Result<Value, String> {
    api::dispatch(&state, &cmd, args.unwrap_or(Value::Null))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("error while running Themeloom");
}
