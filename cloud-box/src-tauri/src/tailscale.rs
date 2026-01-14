//! Tailscale 状态检测模块
//!
//! 检测系统中 Tailscale 的安装和连接状态

use serde::{Deserialize, Serialize};
use std::process::Command;

/// Tailscale 状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TailscaleStatus {
    /// 是否已安装
    pub installed: bool,
    /// 是否已连接
    pub connected: bool,
    /// Tailscale IP 地址
    pub ip_address: Option<String>,
    /// 主机名
    pub hostname: Option<String>,
    /// 错误信息
    pub error: Option<String>,
}

impl Default for TailscaleStatus {
    fn default() -> Self {
        Self {
            installed: false,
            connected: false,
            ip_address: None,
            hostname: None,
            error: None,
        }
    }
}

/// Tailscale CLI 状态输出结构（部分字段）
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct TailscaleCliStatus {
    #[serde(default)]
    backend_state: String,
    #[serde(rename = "Self")]
    self_node: Option<SelfNode>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SelfNode {
    #[serde(rename = "DNSName")]
    dns_name: Option<String>,
    #[serde(rename = "TailscaleIPs")]
    tailscale_ips: Option<Vec<String>>,
}

/// Tailscale 检测器
pub struct TailscaleDetector;

impl TailscaleDetector {
    /// 检测 Tailscale 状态
    pub fn check_status() -> TailscaleStatus {
        let mut status = TailscaleStatus::default();

        // 尝试执行 tailscale status --json
        let output = Command::new("tailscale")
            .args(["status", "--json"])
            .output();

        match output {
            Ok(output) => {
                status.installed = true;

                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    
                    // 解析 JSON 输出
                    match serde_json::from_str::<TailscaleCliStatus>(&stdout) {
                        Ok(cli_status) => {
                            // 检查连接状态
                            status.connected = cli_status.backend_state == "Running";

                            // 获取 IP 和主机名
                            if let Some(self_node) = cli_status.self_node {
                                if let Some(ips) = self_node.tailscale_ips {
                                    // 优先使用 IPv4 地址
                                    status.ip_address = ips.iter()
                                        .find(|ip| !ip.contains(':'))
                                        .cloned()
                                        .or_else(|| ips.first().cloned());
                                }
                                
                                if let Some(dns_name) = self_node.dns_name {
                                    // 移除末尾的点
                                    status.hostname = Some(dns_name.trim_end_matches('.').to_string());
                                }
                            }
                        }
                        Err(e) => {
                            status.error = Some(format!("解析状态失败: {}", e));
                        }
                    }
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    if stderr.contains("not logged in") || stderr.contains("NeedsLogin") {
                        status.error = Some("Tailscale 未登录，请先运行 tailscale login".to_string());
                    } else {
                        status.error = Some(format!("Tailscale 错误: {}", stderr.trim()));
                    }
                }
            }
            Err(_) => {
                status.installed = false;
                status.error = Some("Tailscale 未安装".to_string());
            }
        }

        status
    }

    /// 获取 Tailscale IP 地址
    pub fn get_ip() -> Option<String> {
        // 使用 tailscale ip -4 获取 IPv4 地址
        let output = Command::new("tailscale")
            .args(["ip", "-4"])
            .output()
            .ok()?;

        if output.status.success() {
            let ip = String::from_utf8_lossy(&output.stdout)
                .trim()
                .to_string();
            if !ip.is_empty() {
                return Some(ip);
            }
        }

        None
    }

    /// 检查 Tailscale 是否可用（已安装且已连接）
    pub fn is_available() -> bool {
        let status = Self::check_status();
        status.installed && status.connected && status.ip_address.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_status() {
        // 这个测试依赖于系统是否安装了 Tailscale
        let status = TailscaleDetector::check_status();
        println!("Tailscale status: {:?}", status);
        
        // 基本断言：结构体应该被正确初始化
        // installed 可能是 true 或 false，取决于系统
    }

    #[test]
    fn test_get_ip() {
        let ip = TailscaleDetector::get_ip();
        println!("Tailscale IP: {:?}", ip);
        
        // 如果有 IP，应该是有效的 IPv4 格式
        if let Some(ip) = ip {
            assert!(ip.split('.').count() == 4 || ip.contains(':'));
        }
    }
}
