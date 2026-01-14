//! 云匣 - Cloud Box
//! 
//! 高性能跨平台文件共享应用

pub mod models;
pub mod errors;
pub mod database;
pub mod file_registry;
pub mod share_service;
pub mod file_server;
pub mod commands;
pub mod tailscale;
pub mod tunnel;

use commands::AppState;
use file_server::FileServer;
use std::path::PathBuf;
use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

/// 获取数据库路径
fn get_db_path(app: &AppHandle) -> PathBuf {
    let app_data_dir = app.path().app_data_dir()
        .expect("无法获取应用数据目录");
    app_data_dir.join("cloud_box.db")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            // 初始化数据库和应用状态
            let db_path = get_db_path(&app.handle());
            let app_state = AppState::new(db_path)
                .expect("应用状态初始化失败");
            
            // 启动文件服务器
            let db = app_state.db.clone();
            let config = app_state.server_config.clone();
            let server_handle = app_state.server_handle.clone();
            
            // 在异步运行时中启动服务器
            tauri::async_runtime::spawn(async move {
                let server = FileServer::new(config, db);
                match server.start().await {
                    Ok(handle) => {
                        let status = handle.status();
                        println!("文件服务器已启动: http://{}:{}", status.address, status.port);
                        *server_handle.lock() = Some(handle);
                    }
                    Err(e) => {
                        eprintln!("文件服务器启动失败: {}", e);
                    }
                }
            });
            
            // 注册应用状态
            app.manage(app_state);
            
            // 创建系统托盘
            let show_item = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;
            
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().expect("无法获取默认图标"))
                .menu(&menu)
                .tooltip("云匣 - Cloud Box")
                .on_menu_event(|app, event| {
                    match event.id.as_ref() {
                        "show" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                        "quit" => {
                            // 关闭服务器
                            let app_state: tauri::State<AppState> = app.state();
                            let mut handle = app_state.server_handle.lock();
                            if let Some(ref mut h) = *handle {
                                let _ = h.stop();
                            }
                            app.exit(0);
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;
            
            Ok(())
        })
        .on_window_event(|window, event| {
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    // 最小化到托盘而不是关闭
                    let _ = window.hide();
                    api.prevent_close();
                }
                tauri::WindowEvent::Destroyed => {
                    // 窗口销毁时关闭服务器
                    let app_state: tauri::State<AppState> = window.state();
                    let mut handle = app_state.server_handle.lock();
                    if let Some(ref mut h) = *handle {
                        if let Err(e) = h.stop() {
                            eprintln!("服务器关闭失败: {}", e);
                        } else {
                            println!("文件服务器已关闭");
                        }
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            // 文件管理命令
            commands::register_file,
            commands::remove_file,
            commands::list_files,
            commands::search_files,
            commands::refresh_availability,
            // 分享管理命令
            commands::create_share,
            commands::revoke_share,
            commands::get_file_shares,
            // 服务器状态命令
            commands::get_server_address,
            commands::get_server_status,
            // Tailscale 命令
            commands::get_tailscale_status,
            commands::get_tailscale_ip,
            // Cloudflare Tunnel 命令
            commands::is_cloudflared_installed,
            commands::get_cloudflared_download_url,
            commands::start_tunnel,
            commands::stop_tunnel,
            commands::get_tunnel_status,
            commands::get_tunnel_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
