//! Cloudflare Tunnel 管理模块
//!
//! 管理 cloudflared 进程，提供公网访问能力

use serde::{Deserialize, Serialize};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use parking_lot::RwLock;
use std::io::{BufRead, BufReader};
use std::thread;

/// 隧道状态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "status")]
pub enum TunnelStatus {
    /// 未连接
    Disconnected,
    /// 连接中
    Connecting,
    /// 已连接
    Connected { url: String },
    /// 错误
    Error { message: String },
}

impl Default for TunnelStatus {
    fn default() -> Self {
        Self::Disconnected
    }
}

/// 隧道配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TunnelConfig {
    /// 是否自动启动
    pub auto_start: bool,
    /// 本地端口
    pub port: u16,
}

impl Default for TunnelConfig {
    fn default() -> Self {
        Self {
            auto_start: false,
            port: 8765,
        }
    }
}

/// Cloudflare Tunnel 服务
pub struct TunnelService {
    status: Arc<RwLock<TunnelStatus>>,
    process: Arc<RwLock<Option<Child>>>,
    config: TunnelConfig,
}

impl TunnelService {
    /// 创建新的隧道服务
    pub fn new(config: TunnelConfig) -> Self {
        Self {
            status: Arc::new(RwLock::new(TunnelStatus::Disconnected)),
            process: Arc::new(RwLock::new(None)),
            config,
        }
    }

    /// 检测 cloudflared 是否已安装
    pub fn is_cloudflared_installed() -> bool {
        Command::new("cloudflared")
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// 获取 cloudflared 下载链接
    pub fn get_download_url() -> &'static str {
        #[cfg(target_os = "windows")]
        {
            "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe"
        }
        #[cfg(target_os = "macos")]
        {
            "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-darwin-amd64.tgz"
        }
        #[cfg(target_os = "linux")]
        {
            "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64"
        }
    }

    /// 启动隧道
    pub fn start(&self) -> Result<(), String> {
        // 检查是否已经在运行
        {
            let status = self.status.read();
            if matches!(*status, TunnelStatus::Connected { .. } | TunnelStatus::Connecting) {
                return Err("隧道已在运行中".to_string());
            }
        }

        // 检查 cloudflared 是否安装
        if !Self::is_cloudflared_installed() {
            return Err(format!(
                "cloudflared 未安装，请从以下地址下载：{}",
                Self::get_download_url()
            ));
        }

        // 更新状态为连接中
        {
            let mut status = self.status.write();
            *status = TunnelStatus::Connecting;
        }

        // 启动 cloudflared 进程
        let local_url = format!("http://localhost:{}", self.config.port);
        
        let child = Command::new("cloudflared")
            .args(["tunnel", "--url", &local_url])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("启动 cloudflared 失败: {}", e))?;

        // 保存进程句柄
        {
            let mut process = self.process.write();
            *process = Some(child);
        }

        // 在后台线程中读取输出并解析 URL
        let status_clone = self.status.clone();
        let process_clone = self.process.clone();
        
        thread::spawn(move || {
            let process_guard = process_clone.read();
            if let Some(ref child) = *process_guard {
                // cloudflared 的 URL 输出在 stderr
                if let Some(ref stderr) = child.stderr {
                    // 注意：这里需要重新获取 stderr，因为 child 是不可变引用
                    // 实际实现中需要更复杂的处理
                }
            }
            drop(process_guard);

            // 简化实现：等待一段时间后检查进程状态
            thread::sleep(std::time::Duration::from_secs(5));
            
            let process_guard = process_clone.read();
            if process_guard.is_some() {
                // 进程仍在运行，假设连接成功
                // 实际实现需要解析 cloudflared 输出获取真实 URL
                let mut status = status_clone.write();
                if matches!(*status, TunnelStatus::Connecting) {
                    *status = TunnelStatus::Error { 
                        message: "无法获取隧道 URL，请检查 cloudflared 输出".to_string() 
                    };
                }
            }
        });

        Ok(())
    }

    /// 停止隧道
    pub fn stop(&self) -> Result<(), String> {
        let mut process = self.process.write();
        if let Some(ref mut child) = *process {
            child.kill().map_err(|e| format!("停止隧道失败: {}", e))?;
            *process = None;
        }

        let mut status = self.status.write();
        *status = TunnelStatus::Disconnected;

        Ok(())
    }

    /// 获取当前状态
    pub fn get_status(&self) -> TunnelStatus {
        self.status.read().clone()
    }

    /// 获取公网 URL
    pub fn get_public_url(&self) -> Option<String> {
        let status = self.status.read();
        if let TunnelStatus::Connected { url } = &*status {
            Some(url.clone())
        } else {
            None
        }
    }

    /// 设置状态（用于外部更新）
    pub fn set_status(&self, new_status: TunnelStatus) {
        let mut status = self.status.write();
        *status = new_status;
    }
}

impl Clone for TunnelService {
    fn clone(&self) -> Self {
        Self {
            status: self.status.clone(),
            process: Arc::new(RwLock::new(None)), // 不克隆进程
            config: self.config.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_cloudflared_installed() {
        let installed = TunnelService::is_cloudflared_installed();
        println!("cloudflared installed: {}", installed);
    }

    #[test]
    fn test_tunnel_status_default() {
        let status = TunnelStatus::default();
        assert!(matches!(status, TunnelStatus::Disconnected));
    }
}
