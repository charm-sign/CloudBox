# Design Document: 互联网分享功能

## Overview

在云匣现有局域网分享功能基础上，增加 Cloudflare Tunnel 和 Tailscale 两种互联网分享方式。用户可以根据场景选择最合适的分享方式。

### 技术选型

- **Cloudflare Tunnel**: 使用 `cloudflared` CLI 工具（Cloudflare 官方客户端）
- **Tailscale**: 检测系统已安装的 Tailscale 客户端状态

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Cloud Box Application                     │
├─────────────────────────────────────────────────────────────┤
│  ┌─────────────────────────────────────────────────────┐   │
│  │                   Share Dialog                       │   │
│  │  ┌───────────┐ ┌───────────┐ ┌───────────────────┐  │   │
│  │  │  局域网   │ │  公网分享  │ │    Tailscale     │  │   │
│  │  │   Tab     │ │   Tab     │ │      Tab          │  │   │
│  │  └───────────┘ └───────────┘ └───────────────────┘  │   │
│  └─────────────────────────────────────────────────────┘   │
│                           │                                 │
│  ┌─────────────────────────────────────────────────────┐   │
│  │                   Rust Backend                       │   │
│  │  ┌───────────────┐ ┌───────────────────────────────┐│   │
│  │  │ Tunnel        │ │  Tailscale                    ││   │
│  │  │ Service       │ │  Detector                     ││   │
│  │  │ (cloudflared) │ │  (CLI integration)            ││   │
│  │  └───────┬───────┘ └───────────────┬───────────────┘│   │
│  │          │                         │                 │   │
│  │  ┌───────┴─────────────────────────┴───────────────┐│   │
│  │  │              File Server (:8765)                 ││   │
│  │  └─────────────────────────────────────────────────┘│   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
         │                              │
         │ Cloudflare Tunnel            │ Tailscale Network
         ▼                              ▼
┌─────────────────┐            ┌─────────────────┐
│  Cloudflare     │            │  Tailscale      │
│  Edge Network   │            │  Coordination   │
│                 │            │  Server         │
│  xxx.trycloudflare.com       │  100.x.x.x      │
└─────────────────┘            └─────────────────┘
         │                              │
         ▼                              ▼
┌─────────────────────────────────────────────────┐
│              Internet Users (Browser)            │
└─────────────────────────────────────────────────┘
```

## Components and Interfaces

### 1. Tunnel Service (Cloudflare Tunnel 管理)

```rust
/// 隧道状态
#[derive(Debug, Clone, Serialize)]
pub enum TunnelStatus {
    Disconnected,
    Connecting,
    Connected { url: String },
    Error { message: String },
}

/// 隧道服务配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TunnelConfig {
    pub auto_start: bool,
    pub port: u16,
}

/// Tunnel Service 接口
trait TunnelService {
    fn start_tunnel(port: u16) -> Result<(), TunnelError>;
    fn stop_tunnel() -> Result<(), TunnelError>;
    fn get_status() -> TunnelStatus;
    fn get_public_url() -> Option<String>;
}
```

### 2. Tailscale Detector (Tailscale 状态检测)

```rust
/// Tailscale 状态
#[derive(Debug, Clone, Serialize)]
pub struct TailscaleStatus {
    pub installed: bool,
    pub connected: bool,
    pub ip_address: Option<String>,
    pub hostname: Option<String>,
}

/// Tailscale Detector 接口
trait TailscaleDetector {
    fn check_status() -> TailscaleStatus;
    fn get_ip() -> Option<String>;
    fn is_available() -> bool;
}
```

### 3. Share Mode (分享模式)

```rust
/// 分享模式枚举
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ShareMode {
    Local,           // 局域网
    CloudflareTunnel, // Cloudflare Tunnel
    Tailscale,       // Tailscale 网络
}

/// 分享URL生成
impl ShareService {
    fn get_share_url(&self, share_id: &str, mode: ShareMode) -> Result<String, ShareError>;
}
```

### 4. Tauri Commands (新增命令)

```rust
// Cloudflare Tunnel 命令
#[tauri::command]
fn start_tunnel() -> Result<(), String>;

#[tauri::command]
fn stop_tunnel() -> Result<(), String>;

#[tauri::command]
fn get_tunnel_status() -> Result<TunnelStatus, String>;

// Tailscale 命令
#[tauri::command]
fn get_tailscale_status() -> Result<TailscaleStatus, String>;

// 分享URL命令
#[tauri::command]
fn get_share_urls(share_id: String) -> Result<ShareUrls, String>;
```

## Data Models

### Frontend Types (TypeScript)

```typescript
// 隧道状态
interface TunnelStatus {
  status: 'disconnected' | 'connecting' | 'connected' | 'error';
  url?: string;
  error?: string;
}

// Tailscale 状态
interface TailscaleStatus {
  installed: boolean;
  connected: boolean;
  ipAddress?: string;
  hostname?: string;
}

// 分享URLs
interface ShareUrls {
  local: string;
  tunnel?: string;
  tailscale?: string;
}

// 分享模式
type ShareMode = 'local' | 'tunnel' | 'tailscale';
```

## Implementation Details

### Cloudflare Tunnel 实现

使用 `cloudflared` 的 Quick Tunnel 功能（无需账号）：

```bash
# 启动隧道命令
cloudflared tunnel --url http://localhost:8765

# 输出示例
# Your quick Tunnel has been created! Visit it at:
# https://random-name.trycloudflare.com
```

Rust 实现：
1. 检测 `cloudflared` 是否已安装
2. 如未安装，提供下载链接或自动下载
3. 启动子进程运行 `cloudflared tunnel`
4. 解析输出获取公网 URL
5. 监控进程状态，断线自动重连

### Tailscale 检测实现

```bash
# 检测 Tailscale 状态
tailscale status --json

# 获取 IP
tailscale ip -4
```

Rust 实现：
1. 执行 `tailscale status --json` 获取状态
2. 解析 JSON 获取连接状态和 IP
3. 如果命令失败，说明未安装或未运行

## Correctness Properties

### Property 1: Tunnel URL Validity
*For any* established Cloudflare Tunnel, the generated public URL SHALL be accessible from the internet and correctly route to the local file server.
**Validates: Requirements 1.2, 1.3**

### Property 2: Tailscale IP Accuracy
*For any* connected Tailscale network, the detected IP address SHALL match the actual Tailscale interface IP.
**Validates: Requirements 2.2, 2.3**

### Property 3: Share URL Consistency
*For any* share link and share mode combination, the generated URL SHALL correctly map to the same file content.
**Validates: Requirements 3.2, 3.3, 3.4**

## Error Handling

### Cloudflare Tunnel Errors

| 错误场景 | 处理方式 |
|----------|----------|
| cloudflared 未安装 | 显示下载链接，提供安装指引 |
| 网络连接失败 | 显示错误，提供重试按钮 |
| 隧道意外断开 | 自动重连，最多3次 |

### Tailscale Errors

| 错误场景 | 处理方式 |
|----------|----------|
| Tailscale 未安装 | 显示安装指引链接 |
| Tailscale 未登录 | 提示用户登录 Tailscale |
| 网络未连接 | 显示当前状态，提示检查网络 |

## Testing Strategy

### Unit Tests
- Tunnel URL 解析测试
- Tailscale 状态解析测试
- Share URL 生成测试

### Integration Tests
- Cloudflared 进程管理测试
- Tailscale CLI 调用测试

### Manual Tests
- 实际网络环境下的隧道连接测试
- 跨网络文件下载测试
