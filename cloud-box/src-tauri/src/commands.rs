//! Tauri 命令模块
//!
//! 包含所有前后端通信的命令接口

use crate::database::Database;
use crate::file_registry::FileRegistry;
use crate::file_server::{ServerConfig, ServerHandle, ServerStatus};
use crate::models::{FileEntry, ShareLink, ShareOptions};
use crate::share_service::ShareService;
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;

/// 应用状态，在Tauri命令之间共享
pub struct AppState {
    pub file_registry: FileRegistry,
    pub share_service: ShareService,
    pub db: Database,
    pub server_handle: Arc<Mutex<Option<ServerHandle>>>,
    pub server_config: ServerConfig,
}

impl AppState {
    /// 创建新的应用状态
    pub fn new(db_path: PathBuf) -> Result<Self, String> {
        let db = Database::new(&db_path)
            .map_err(|e| format!("数据库初始化失败: {}", e))?;
        
        let file_registry = FileRegistry::new(db.clone());
        let share_service = ShareService::new(db.clone());
        let server_config = ServerConfig::default();
        
        Ok(Self {
            file_registry,
            share_service,
            db,
            server_handle: Arc::new(Mutex::new(None)),
            server_config,
        })
    }
}

// ==================== 文件管理命令 ====================

/// 注册文件路径
/// 
/// 验证路径存在性，提取文件元数据，存储到数据库
#[tauri::command]
pub fn register_file(path: String, state: State<AppState>) -> Result<FileEntry, String> {
    state.file_registry
        .register_file(&path)
        .map_err(|e| e.to_string())
}

/// 移除文件注册
/// 
/// 从数据库删除文件记录，级联删除关联的分享链接，不删除原始文件
#[tauri::command]
pub fn remove_file(id: String, state: State<AppState>) -> Result<(), String> {
    state.file_registry
        .remove_file(&id)
        .map_err(|e| e.to_string())
}

/// 获取所有已注册文件列表
#[tauri::command]
pub fn list_files(state: State<AppState>) -> Result<Vec<FileEntry>, String> {
    state.file_registry
        .list_files()
        .map_err(|e| e.to_string())
}

/// 搜索文件
/// 
/// 按文件名模糊匹配
#[tauri::command]
pub fn search_files(query: String, state: State<AppState>) -> Result<Vec<FileEntry>, String> {
    state.file_registry
        .search_files(&query)
        .map_err(|e| e.to_string())
}

/// 刷新所有文件的可用性状态
#[tauri::command]
pub fn refresh_availability(state: State<AppState>) -> Result<Vec<(String, bool)>, String> {
    state.file_registry
        .refresh_all_availability()
        .map_err(|e| e.to_string())
}

// ==================== 分享管理命令 ====================

/// 创建分享链接
/// 
/// 使用 nanoid 生成安全标识符，支持过期时间和下载限制选项
#[tauri::command]
pub fn create_share(
    file_id: String,
    expires_in_seconds: Option<u64>,
    download_limit: Option<u32>,
    state: State<AppState>,
) -> Result<ShareLink, String> {
    let options = ShareOptions {
        expires_in_seconds,
        download_limit,
    };
    
    state.share_service
        .create_share(&file_id, options)
        .map_err(|e| e.to_string())
}

/// 撤销分享链接
/// 
/// 将分享标记为inactive
#[tauri::command]
pub fn revoke_share(share_id: String, state: State<AppState>) -> Result<(), String> {
    state.share_service
        .revoke_share(&share_id)
        .map_err(|e| e.to_string())
}

/// 获取文件的所有分享链接
#[tauri::command]
pub fn get_file_shares(file_id: String, state: State<AppState>) -> Result<Vec<ShareLink>, String> {
    state.share_service
        .get_shares_for_file(&file_id)
        .map_err(|e| e.to_string())
}

// ==================== 服务器状态命令 ====================

/// 获取服务器地址
/// 
/// 返回完整的服务器URL，使用本机局域网IP (如 http://192.168.1.100:8765)
#[tauri::command]
pub fn get_server_address(state: State<AppState>) -> Result<String, String> {
    let handle = state.server_handle.lock();
    match handle.as_ref() {
        Some(h) => {
            let status = h.status();
            if status.running {
                // 获取本机局域网IP地址
                let local_ip = get_local_ip().unwrap_or_else(|| "127.0.0.1".to_string());
                Ok(format!("http://{}:{}", local_ip, status.port))
            } else {
                Err("服务器未运行".to_string())
            }
        }
        None => Err("服务器未启动".to_string()),
    }
}

/// 获取本机局域网IP地址
fn get_local_ip() -> Option<String> {
    use std::net::UdpSocket;
    
    // 通过创建一个UDP socket连接到外部地址来获取本机IP
    // 这不会真正发送数据，只是用来确定本机的出口IP
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let local_addr = socket.local_addr().ok()?;
    Some(local_addr.ip().to_string())
}

/// 获取服务器状态
/// 
/// 返回服务器运行状态、地址和端口
#[tauri::command]
pub fn get_server_status(state: State<AppState>) -> Result<ServerStatus, String> {
    let handle = state.server_handle.lock();
    match handle.as_ref() {
        Some(h) => Ok(h.status()),
        None => Ok(ServerStatus {
            running: false,
            address: state.server_config.host.clone(),
            port: state.server_config.port,
        }),
    }
}


// ==================== Tailscale 命令 ====================

use crate::tailscale::{TailscaleDetector, TailscaleStatus};

/// 获取 Tailscale 状态
#[tauri::command]
pub fn get_tailscale_status() -> TailscaleStatus {
    TailscaleDetector::check_status()
}

/// 获取 Tailscale IP 地址
#[tauri::command]
pub fn get_tailscale_ip() -> Option<String> {
    TailscaleDetector::get_ip()
}


// ==================== Cloudflare Tunnel 命令 ====================

use crate::tunnel::{TunnelService, TunnelStatus, TunnelConfig};
use once_cell::sync::Lazy;

// 全局隧道服务实例
static TUNNEL_SERVICE: Lazy<TunnelService> = Lazy::new(|| {
    TunnelService::new(TunnelConfig::default())
});

/// 检查 cloudflared 是否已安装
#[tauri::command]
pub fn is_cloudflared_installed() -> bool {
    TunnelService::is_cloudflared_installed()
}

/// 获取 cloudflared 下载链接
#[tauri::command]
pub fn get_cloudflared_download_url() -> String {
    TunnelService::get_download_url().to_string()
}

/// 启动 Cloudflare Tunnel
#[tauri::command]
pub fn start_tunnel() -> Result<(), String> {
    TUNNEL_SERVICE.start()
}

/// 停止 Cloudflare Tunnel
#[tauri::command]
pub fn stop_tunnel() -> Result<(), String> {
    TUNNEL_SERVICE.stop()
}

/// 获取隧道状态
#[tauri::command]
pub fn get_tunnel_status() -> TunnelStatus {
    TUNNEL_SERVICE.get_status()
}

/// 获取隧道公网 URL
#[tauri::command]
pub fn get_tunnel_url() -> Option<String> {
    TUNNEL_SERVICE.get_public_url()
}
