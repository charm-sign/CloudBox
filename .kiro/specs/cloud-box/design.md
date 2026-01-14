# Design Document: 云匣 (Cloud Box)

## Overview

云匣是一个高性能跨平台桌面文件共享应用，采用Tauri框架构建。核心设计理念是"零拷贝分享"——用户只需注册本地文件路径，系统直接从原始位置流式传输文件，无需上传或复制文件。

### 技术栈选择

- **桌面框架**: Tauri 2.x (Rust后端 + WebView前端)
- **前端**: React + TypeScript + Tailwind CSS
- **后端服务**: Rust (Actix-web 内嵌HTTP服务器)
- **数据库**: SQLite (通过rusqlite)
- **打包工具**: Tauri bundler

### 设计原则

1. **零拷贝**: 文件不复制，直接从原路径读取
2. **流式传输**: 大文件分块传输，内存占用恒定
3. **高并发**: Rust异步运行时支持大量并发连接
4. **轻量级**: 安装包小于10MB

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Cloud Box Application                     │
├─────────────────────────────────────────────────────────────┤
│  ┌─────────────────────────────────────────────────────┐   │
│  │                   Frontend (WebView)                 │   │
│  │  ┌───────────┐ ┌───────────┐ ┌───────────────────┐  │   │
│  │  │  File     │ │  Share    │ │    Settings       │  │   │
│  │  │  List     │ │  Dialog   │ │    Panel          │  │   │
│  │  └───────────┘ └───────────┘ └───────────────────┘  │   │
│  └─────────────────────────────────────────────────────┘   │
│                           │ Tauri IPC                       │
│  ┌─────────────────────────────────────────────────────┐   │
│  │                   Rust Backend                       │   │
│  │  ┌───────────┐ ┌───────────┐ ┌───────────────────┐  │   │
│  │  │  File     │ │  Share    │ │    File           │  │   │
│  │  │  Registry │ │  Service  │ │    Server         │  │   │
│  │  └─────┬─────┘ └─────┬─────┘ └─────────┬─────────┘  │   │
│  │        │             │                 │             │   │
│  │  ┌─────┴─────────────┴─────────────────┴─────────┐  │   │
│  │  │              SQLite Database                   │  │   │
│  │  └───────────────────────────────────────────────┘  │   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
                              │
                    HTTP (configurable port)
                              │
                    ┌─────────┴─────────┐
                    │  External Clients  │
                    │  (Download files)  │
                    └───────────────────┘
```

## Components and Interfaces

### 1. File Registry (文件注册模块)

负责管理文件路径注册和元数据。

```rust
// 文件条目结构
struct FileEntry {
    id: String,           // UUID
    name: String,         // 文件名
    path: String,         // 绝对路径
    size: u64,            // 文件大小(字节)
    modified_at: i64,     // 修改时间戳
    created_at: i64,      // 注册时间戳
    available: bool,      // 文件是否可用
}

// File Registry 接口
trait FileRegistry {
    fn register_file(path: &str) -> Result<FileEntry, RegistryError>;
    fn remove_file(id: &str) -> Result<(), RegistryError>;
    fn get_file(id: &str) -> Result<FileEntry, RegistryError>;
    fn list_files() -> Result<Vec<FileEntry>, RegistryError>;
    fn search_files(query: &str) -> Result<Vec<FileEntry>, RegistryError>;
    fn verify_availability(id: &str) -> Result<bool, RegistryError>;
    fn refresh_all_availability() -> Result<(), RegistryError>;
}
```

### 2. Share Service (分享服务模块)

负责生成和管理分享链接。

```rust
// 分享链接结构
struct ShareLink {
    id: String,              // 安全标识符 (nanoid)
    file_id: String,         // 关联的文件ID
    created_at: i64,         // 创建时间戳
    expires_at: Option<i64>, // 过期时间戳
    download_limit: Option<u32>, // 下载次数限制
    download_count: u32,     // 已下载次数
    active: bool,            // 是否有效
}

// Share Service 接口
trait ShareService {
    fn create_share(file_id: &str, options: ShareOptions) -> Result<ShareLink, ShareError>;
    fn get_share(share_id: &str) -> Result<ShareLink, ShareError>;
    fn revoke_share(share_id: &str) -> Result<(), ShareError>;
    fn increment_download(share_id: &str) -> Result<(), ShareError>;
    fn is_valid(share_id: &str) -> Result<bool, ShareError>;
    fn get_shares_for_file(file_id: &str) -> Result<Vec<ShareLink>, ShareError>;
}

struct ShareOptions {
    expires_in_seconds: Option<u64>,
    download_limit: Option<u32>,
}
```

### 3. File Server (文件服务器)

高性能HTTP服务器，处理文件下载请求。

```rust
// File Server 配置
struct ServerConfig {
    port: u16,
    host: String,
}

// File Server 接口
trait FileServer {
    fn start(config: ServerConfig) -> Result<ServerHandle, ServerError>;
    fn stop(handle: ServerHandle) -> Result<(), ServerError>;
    fn get_address() -> String;
}

// HTTP 端点
// GET /d/{share_id} - 下载文件
// GET /d/{share_id}/info - 获取文件信息(名称、大小)
```

### 4. Database Layer (数据库层)

SQLite数据库管理。

```rust
// 数据库表结构
// files 表
CREATE TABLE files (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE,
    size INTEGER NOT NULL,
    modified_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    available INTEGER NOT NULL DEFAULT 1
);

// shares 表
CREATE TABLE shares (
    id TEXT PRIMARY KEY,
    file_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    expires_at INTEGER,
    download_limit INTEGER,
    download_count INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1,
    FOREIGN KEY (file_id) REFERENCES files(id) ON DELETE CASCADE
);

// 索引
CREATE INDEX idx_files_name ON files(name);
CREATE INDEX idx_shares_file_id ON shares(file_id);
CREATE INDEX idx_shares_active ON shares(active);
```

### 5. Tauri Commands (前后端通信)

```rust
// Tauri 命令接口
#[tauri::command]
fn register_file(path: String) -> Result<FileEntry, String>;

#[tauri::command]
fn remove_file(id: String) -> Result<(), String>;

#[tauri::command]
fn list_files() -> Result<Vec<FileEntry>, String>;

#[tauri::command]
fn search_files(query: String) -> Result<Vec<FileEntry>, String>;

#[tauri::command]
fn create_share(file_id: String, options: ShareOptions) -> Result<ShareLink, String>;

#[tauri::command]
fn revoke_share(share_id: String) -> Result<(), String>;

#[tauri::command]
fn get_server_address() -> Result<String, String>;

#[tauri::command]
fn get_file_shares(file_id: String) -> Result<Vec<ShareLink>, String>;
```

## Data Models

### Frontend Types (TypeScript)

```typescript
interface FileEntry {
  id: string;
  name: string;
  path: string;
  size: number;
  modifiedAt: number;
  createdAt: number;
  available: boolean;
}

interface ShareLink {
  id: string;
  fileId: string;
  createdAt: number;
  expiresAt: number | null;
  downloadLimit: number | null;
  downloadCount: number;
  active: boolean;
  url: string; // 完整的分享URL
}

interface ShareOptions {
  expiresInSeconds?: number;
  downloadLimit?: number;
}

interface AppState {
  files: FileEntry[];
  serverAddress: string;
  serverPort: number;
  isServerRunning: boolean;
}
```

### Database Schema

```sql
-- 文件注册表
CREATE TABLE IF NOT EXISTS files (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE,
    size INTEGER NOT NULL,
    modified_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    available INTEGER NOT NULL DEFAULT 1
);

-- 分享链接表
CREATE TABLE IF NOT EXISTS shares (
    id TEXT PRIMARY KEY,
    file_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    expires_at INTEGER,
    download_limit INTEGER,
    download_count INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1,
    FOREIGN KEY (file_id) REFERENCES files(id) ON DELETE CASCADE
);

-- 应用设置表
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
```



## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system—essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*


### Property 1: File Registration Without Copy
*For any* file path registered with the File_Registry, the original file at that path SHALL remain unchanged and no copy of the file SHALL exist in any application-managed directory.
**Validates: Requirements 1.1**

### Property 2: Path Validation and Metadata Extraction
*For any* valid file path, registration SHALL succeed and the stored metadata (name, size, modification time) SHALL exactly match the actual file properties. *For any* invalid path, registration SHALL fail with an appropriate error.
**Validates: Requirements 1.2, 1.3**

### Property 3: Unavailable File Detection
*For any* registered file that is subsequently deleted or moved from its original path, the File_Registry SHALL mark the entry as unavailable when availability is checked.
**Validates: Requirements 1.4**

### Property 4: File Removal Preserves Original
*For any* file entry removed from the File_Registry, the original file at the registered path SHALL still exist, and all associated share links SHALL be invalidated.
**Validates: Requirements 2.3**

### Property 5: Search Returns Matching Filenames
*For any* search query, all returned file entries SHALL have filenames that contain the query string (case-insensitive match).
**Validates: Requirements 2.4**

### Property 6: Availability Verification Consistency
*For all* registered files, after availability verification, the `available` status SHALL accurately reflect whether the file exists at the registered path.
**Validates: Requirements 2.5**

### Property 7: Share ID Uniqueness
*For any* number of share links created, all share IDs SHALL be unique and cryptographically secure (minimum 21 characters using nanoid).
**Validates: Requirements 3.1**

### Property 8: Share Expiration Enforcement
*For any* share link with an expiration time set, accessing the share after the expiration time SHALL return an error indicating the link has expired.
**Validates: Requirements 3.3**

### Property 9: Download Limit Enforcement
*For any* share link with a download limit of N, the first N downloads SHALL succeed, and any subsequent download attempt SHALL be rejected.
**Validates: Requirements 3.4**

### Property 10: Share Revocation
*For any* share link that has been revoked, all subsequent access attempts SHALL fail with an appropriate error.
**Validates: Requirements 3.5**

### Property 11: Share-to-File Mapping Correctness
*For any* share link, the mapped file ID SHALL correspond to the correct file entry, and downloading via the share SHALL return the exact content of that file.
**Validates: Requirements 3.6, 4.1**

### Property 12: HTTP Range Request Correctness
*For any* HTTP range request on a valid share, the returned bytes SHALL exactly match the corresponding byte range of the original file.
**Validates: Requirements 4.2**

### Property 13: Invalid Share Error Handling
*For any* share ID that does not exist, is expired, or has been revoked, accessing it SHALL return an appropriate HTTP error status (404 or 410).
**Validates: Requirements 4.3**

### Property 14: Missing File Error Handling
*For any* valid share link pointing to a file that no longer exists at its registered path, accessing it SHALL return HTTP 404 with an appropriate error message.
**Validates: Requirements 4.4**

### Property 15: Download Count Increment
*For any* successful file download via a share link, the download count for that share SHALL increase by exactly 1.
**Validates: Requirements 4.6**

### Property 16: HTTP Headers Correctness
*For any* file download response, the Content-Type header SHALL match the file's MIME type, and Content-Disposition SHALL include the correct filename.
**Validates: Requirements 6.6**

### Property 17: File Registration Persistence Round-Trip
*For any* file registered with the File_Registry, after application restart, the file entry SHALL be loaded from the database with identical metadata.
**Validates: Requirements 7.1**

### Property 18: Share Persistence
*For any* share link created or modified, the changes SHALL be persisted to the database, and after application restart, the share SHALL have the same state.
**Validates: Requirements 7.3**

### Property 19: JSON Serialization Round-Trip
*For any* file metadata object, serializing to JSON and then deserializing SHALL produce an object equivalent to the original.
**Validates: Requirements 7.5**

## Error Handling

### Error Types

```rust
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("File not found: {0}")]
    FileNotFound(String),
    
    #[error("Path already registered: {0}")]
    PathAlreadyExists(String),
    
    #[error("Invalid path: {0}")]
    InvalidPath(String),
    
    #[error("Database error: {0}")]
    DatabaseError(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum ShareError {
    #[error("Share not found: {0}")]
    ShareNotFound(String),
    
    #[error("Share expired")]
    ShareExpired,
    
    #[error("Download limit reached")]
    DownloadLimitReached,
    
    #[error("Share revoked")]
    ShareRevoked,
    
    #[error("File unavailable")]
    FileUnavailable,
    
    #[error("Database error: {0}")]
    DatabaseError(String),
}

#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error("Port unavailable: {0}")]
    PortUnavailable(u16),
    
    #[error("Server already running")]
    AlreadyRunning,
    
    #[error("Server not running")]
    NotRunning,
    
    #[error("Bind error: {0}")]
    BindError(String),
}
```

### HTTP Error Responses

| Scenario | HTTP Status | Response Body |
|----------|-------------|---------------|
| Share not found | 404 | `{"error": "Share not found"}` |
| Share expired | 410 | `{"error": "Share link has expired"}` |
| Download limit reached | 410 | `{"error": "Download limit reached"}` |
| Share revoked | 410 | `{"error": "Share link has been revoked"}` |
| File unavailable | 404 | `{"error": "File no longer available"}` |
| Invalid range | 416 | `{"error": "Invalid range request"}` |

## Testing Strategy

### Unit Tests
- Test individual functions in isolation
- Focus on edge cases: empty strings, boundary values, special characters in filenames
- Test error conditions: invalid paths, database failures

### Property-Based Tests
使用 `proptest` 库进行属性测试，每个属性测试至少运行100次迭代。

**测试框架配置:**
```rust
// Cargo.toml
[dev-dependencies]
proptest = "1.4"
tempfile = "3.10"
tokio-test = "0.4"
```

**属性测试示例:**
```rust
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    // Feature: cloud-box, Property 19: JSON Serialization Round-Trip
    #[test]
    fn test_json_roundtrip(entry in file_entry_strategy()) {
        let json = serde_json::to_string(&entry).unwrap();
        let parsed: FileEntry = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(entry, parsed);
    }
}
```

### Integration Tests
- Test Tauri commands end-to-end
- Test HTTP server endpoints
- Test database persistence across restarts

### Test Coverage Goals
- Unit tests: Core logic functions
- Property tests: Data integrity and round-trip properties
- Integration tests: Full workflow scenarios

