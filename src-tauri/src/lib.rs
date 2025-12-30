// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
mod chat;
use chat::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            chat::save_config,
            chat::load_config,
            chat::save_cookie_import,
            chat::load_cookie_imports,
            chat::send_webview_chat_message,
            chat::import_cookies_from_text,
            chat::wipe_all_memory,
            chat::send_message,
            chat::get_baidu_suggestions,
            chat::create_webview,      // 添加新命令
            chat::handle_new_window,   // 添加新命令
            chat::log_user_action      // 添加新命令
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
