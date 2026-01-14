//! 错误类型定义
//!
//! 包含文件注册、分享服务、服务器等模块的错误类型

use serde::Serialize;
use thiserror::Error;

/// 文件注册错误
#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("文件不存在: {0}")]
    FileNotFound(String),

    #[error("路径已注册: {0}")]
    PathAlreadyExists(String),

    #[error("无效路径: {0}")]
    InvalidPath(String),

    #[error("数据库错误: {0}")]
    DatabaseError(String),

    #[error("IO错误: {0}")]
    IoError(#[from] std::io::Error),

    #[error("文件条目不存在: {0}")]
    EntryNotFound(String),
}

/// 分享服务错误
#[derive(Debug, Error)]
pub enum ShareError {
    #[error("分享不存在: {0}")]
    ShareNotFound(String),

    #[error("分享已过期")]
    ShareExpired,

    #[error("下载次数已达上限")]
    DownloadLimitReached,

    #[error("分享已撤销")]
    ShareRevoked,

    #[error("文件不可用")]
    FileUnavailable,

    #[error("数据库错误: {0}")]
    DatabaseError(String),
}

/// 服务器错误
#[derive(Debug, Error)]
pub enum ServerError {
    #[error("端口不可用: {0}")]
    PortUnavailable(u16),

    #[error("服务器已在运行")]
    AlreadyRunning,

    #[error("服务器未运行")]
    NotRunning,

    #[error("绑定错误: {0}")]
    BindError(String),
}

/// 可序列化的错误响应
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
    pub code: String,
}

impl ErrorResponse {
    pub fn new(error: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            error: error.into(),
            code: code.into(),
        }
    }
}

// 实现从错误类型到字符串的转换，用于Tauri命令
impl From<RegistryError> for String {
    fn from(err: RegistryError) -> Self {
        err.to_string()
    }
}

impl From<ShareError> for String {
    fn from(err: ShareError) -> Self {
        err.to_string()
    }
}

impl From<ServerError> for String {
    fn from(err: ServerError) -> Self {
        err.to_string()
    }
}

impl From<rusqlite::Error> for RegistryError {
    fn from(err: rusqlite::Error) -> Self {
        RegistryError::DatabaseError(err.to_string())
    }
}

impl From<rusqlite::Error> for ShareError {
    fn from(err: rusqlite::Error) -> Self {
        ShareError::DatabaseError(err.to_string())
    }
}
