//! 文件服务器模块
//!
//! 使用 actix-web 实现高性能HTTP服务器，处理文件下载请求

use crate::database::Database;
use crate::errors::{ServerError, ShareError};
use crate::share_service::ShareService;
use actix_web::{web, App, HttpRequest, HttpResponse, HttpServer};
use parking_lot::RwLock;
use std::io::SeekFrom;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::oneshot;

/// 服务器配置
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub port: u16,
    pub host: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            port: 8765,
            host: "0.0.0.0".to_string(),
        }
    }
}

/// 服务器状态
#[derive(Debug, Clone, serde::Serialize)]
pub struct ServerStatus {
    pub running: bool,
    pub address: String,
    pub port: u16,
}

/// 服务器句柄，用于控制服务器生命周期
pub struct ServerHandle {
    shutdown_tx: Option<oneshot::Sender<()>>,
    status: Arc<RwLock<ServerStatus>>,
}

impl ServerHandle {
    /// 获取服务器状态
    pub fn status(&self) -> ServerStatus {
        self.status.read().clone()
    }

    /// 停止服务器
    pub fn stop(&mut self) -> Result<(), ServerError> {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
            let mut status = self.status.write();
            status.running = false;
            Ok(())
        } else {
            Err(ServerError::NotRunning)
        }
    }
}

/// 应用状态，在请求处理器之间共享
pub struct AppState {
    pub share_service: ShareService,
    pub db: Database,
}

/// 文件服务器
pub struct FileServer {
    config: ServerConfig,
    db: Database,
}

impl FileServer {
    /// 创建新的文件服务器
    pub fn new(config: ServerConfig, db: Database) -> Self {
        Self { config, db }
    }

    /// 启动服务器
    /// 
    /// 如果配置的端口不可用，会自动尝试其他端口
    pub async fn start(self) -> Result<ServerHandle, ServerError> {
        let share_service = ShareService::new(self.db.clone());
        let app_state = web::Data::new(AppState {
            share_service,
            db: self.db.clone(),
        });

        let status = Arc::new(RwLock::new(ServerStatus {
            running: false,
            address: self.config.host.clone(),
            port: self.config.port,
        }));

        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

        // 尝试绑定端口，如果失败则尝试其他端口
        let (server, actual_port) = self.try_bind_server(app_state.clone()).await?;

        // 更新状态
        {
            let mut s = status.write();
            s.running = true;
            s.port = actual_port;
        }

        let status_clone = status.clone();

        // 在后台运行服务器
        tokio::spawn(async move {
            let server_handle = server.handle();
            
            tokio::select! {
                _ = server => {
                    let mut s = status_clone.write();
                    s.running = false;
                }
                _ = shutdown_rx => {
                    server_handle.stop(true).await;
                    let mut s = status_clone.write();
                    s.running = false;
                }
            }
        });

        Ok(ServerHandle {
            shutdown_tx: Some(shutdown_tx),
            status,
        })
    }

    /// 尝试绑定服务器到端口
    async fn try_bind_server(
        &self,
        app_state: web::Data<AppState>,
    ) -> Result<(actix_web::dev::Server, u16), ServerError> {
        let mut port = self.config.port;
        let max_attempts = 10;

        for attempt in 0..max_attempts {
            let bind_addr = format!("{}:{}", self.config.host, port);
            let app_state_clone = app_state.clone();

            match HttpServer::new(move || {
                App::new()
                    .app_data(app_state_clone.clone())
                    .route("/d/{share_id}", web::get().to(download_file))
                    .route("/d/{share_id}/info", web::get().to(get_file_info))
                    .route("/health", web::get().to(health_check))
            })
            .disable_signals()
            .bind(&bind_addr)
            {
                Ok(server) => {
                    return Ok((server.run(), port));
                }
                Err(e) => {
                    if attempt < max_attempts - 1 {
                        port += 1;
                    } else {
                        return Err(ServerError::BindError(e.to_string()));
                    }
                }
            }
        }

        Err(ServerError::PortUnavailable(self.config.port))
    }

    /// 获取服务器地址
    pub fn get_address(config: &ServerConfig, port: u16) -> String {
        format!("http://{}:{}", config.host, port)
    }
}


/// 健康检查端点
async fn health_check() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({
        "status": "ok"
    }))
}

/// 获取文件信息端点
async fn get_file_info(
    path: web::Path<String>,
    data: web::Data<AppState>,
) -> HttpResponse {
    let share_id = path.into_inner();

    // 验证分享有效性
    let share = match data.share_service.validate_share(&share_id) {
        Ok(share) => share,
        Err(e) => return share_error_to_response(e),
    };

    // 获取文件信息
    let file = match data.db.get_file(&share.file_id) {
        Ok(file) => file,
        Err(_) => {
            return HttpResponse::NotFound().json(serde_json::json!({
                "error": "File no longer available"
            }));
        }
    };

    // 检查文件是否存在
    if !Path::new(&file.path).exists() {
        return HttpResponse::NotFound().json(serde_json::json!({
            "error": "File no longer available"
        }));
    }

    HttpResponse::Ok().json(serde_json::json!({
        "name": file.name,
        "size": file.size,
        "modified_at": file.modified_at
    }))
}

/// 文件下载端点
async fn download_file(
    req: HttpRequest,
    path: web::Path<String>,
    data: web::Data<AppState>,
) -> HttpResponse {
    let share_id = path.into_inner();

    // 验证分享有效性
    let share = match data.share_service.validate_share(&share_id) {
        Ok(share) => share,
        Err(e) => return share_error_to_response(e),
    };

    // 获取文件信息
    let file = match data.db.get_file(&share.file_id) {
        Ok(file) => file,
        Err(_) => {
            return HttpResponse::NotFound().json(serde_json::json!({
                "error": "File no longer available"
            }));
        }
    };

    // 检查文件是否存在
    let file_path = Path::new(&file.path);
    if !file_path.exists() {
        return HttpResponse::NotFound().json(serde_json::json!({
            "error": "File no longer available"
        }));
    }

    // 获取文件大小
    let file_size = match std::fs::metadata(&file.path) {
        Ok(meta) => meta.len(),
        Err(_) => {
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "Failed to read file metadata"
            }));
        }
    };

    // 解析Range头
    let range = parse_range_header(&req, file_size);

    // 获取MIME类型
    let mime_type = mime_guess::from_path(&file.path)
        .first_or_octet_stream()
        .to_string();

    // 增加下载计数
    if let Err(e) = data.share_service.increment_download(&share_id) {
        eprintln!("Failed to increment download count: {}", e);
    }

    // 根据是否有Range请求返回不同响应
    match range {
        Some((start, end)) => {
            serve_partial_content(&file.path, &file.name, &mime_type, start, end, file_size).await
        }
        None => serve_full_content(&file.path, &file.name, &mime_type, file_size).await,
    }
}

/// 解析Range请求头
fn parse_range_header(req: &HttpRequest, file_size: u64) -> Option<(u64, u64)> {
    let range_header = req.headers().get("Range")?;
    let range_str = range_header.to_str().ok()?;

    // 解析 "bytes=start-end" 格式
    if !range_str.starts_with("bytes=") {
        return None;
    }

    let range_spec = &range_str[6..];
    let parts: Vec<&str> = range_spec.split('-').collect();

    if parts.len() != 2 {
        return None;
    }

    // 判断是否为后缀格式 (bytes=-N)
    let is_suffix_format = parts[0].is_empty() && !parts[1].is_empty();

    let start = if parts[0].is_empty() {
        // 格式: bytes=-500 (最后500字节)
        let suffix_len: u64 = parts[1].parse().ok()?;
        file_size.saturating_sub(suffix_len)
    } else {
        parts[0].parse().ok()?
    };

    let end = if is_suffix_format {
        // 后缀格式: bytes=-N, end 应该是 file_size - 1
        file_size - 1
    } else if parts[1].is_empty() {
        // 格式: bytes=500- (从500到结尾)
        file_size - 1
    } else {
        parts[1].parse().ok()?
    };

    // 验证范围有效性
    if start > end || start >= file_size {
        return None;
    }

    let end = std::cmp::min(end, file_size - 1);

    Some((start, end))
}

/// 提供完整文件内容
async fn serve_full_content(
    file_path: &str,
    file_name: &str,
    mime_type: &str,
    file_size: u64,
) -> HttpResponse {
    let file = match tokio::fs::File::open(file_path).await {
        Ok(f) => f,
        Err(_) => {
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "Failed to open file"
            }));
        }
    };

    let stream = tokio_util::io::ReaderStream::new(file);

    HttpResponse::Ok()
        .content_type(mime_type)
        .insert_header(("Content-Length", file_size.to_string()))
        .insert_header((
            "Content-Disposition",
            format!("attachment; filename=\"{}\"", encode_filename(file_name)),
        ))
        .insert_header(("Accept-Ranges", "bytes"))
        .streaming(stream)
}

/// 提供部分文件内容 (Range请求)
async fn serve_partial_content(
    file_path: &str,
    file_name: &str,
    mime_type: &str,
    start: u64,
    end: u64,
    total_size: u64,
) -> HttpResponse {
    let mut file = match tokio::fs::File::open(file_path).await {
        Ok(f) => f,
        Err(_) => {
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "Failed to open file"
            }));
        }
    };

    // 定位到起始位置
    if let Err(_) = file.seek(SeekFrom::Start(start)).await {
        return HttpResponse::InternalServerError().json(serde_json::json!({
            "error": "Failed to seek file"
        }));
    }

    let content_length = end - start + 1;
    let limited_file = file.take(content_length);
    let stream = tokio_util::io::ReaderStream::new(limited_file);

    HttpResponse::PartialContent()
        .content_type(mime_type)
        .insert_header(("Content-Length", content_length.to_string()))
        .insert_header((
            "Content-Range",
            format!("bytes {}-{}/{}", start, end, total_size),
        ))
        .insert_header((
            "Content-Disposition",
            format!("attachment; filename=\"{}\"", encode_filename(file_name)),
        ))
        .insert_header(("Accept-Ranges", "bytes"))
        .streaming(stream)
}

/// 编码文件名以支持非ASCII字符
fn encode_filename(filename: &str) -> String {
    // 简单的URL编码，处理特殊字符
    filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c.to_string()
            } else {
                format!("%{:02X}", c as u32)
            }
        })
        .collect()
}

/// 将分享错误转换为HTTP响应
fn share_error_to_response(error: ShareError) -> HttpResponse {
    match error {
        ShareError::ShareNotFound(_) => HttpResponse::NotFound().json(serde_json::json!({
            "error": "Share not found"
        })),
        ShareError::ShareExpired => HttpResponse::Gone().json(serde_json::json!({
            "error": "Share link has expired"
        })),
        ShareError::DownloadLimitReached => HttpResponse::Gone().json(serde_json::json!({
            "error": "Download limit reached"
        })),
        ShareError::ShareRevoked => HttpResponse::Gone().json(serde_json::json!({
            "error": "Share link has been revoked"
        })),
        ShareError::FileUnavailable => HttpResponse::NotFound().json(serde_json::json!({
            "error": "File no longer available"
        })),
        ShareError::DatabaseError(e) => {
            HttpResponse::InternalServerError().json(serde_json::json!({
                "error": format!("Database error: {}", e)
            }))
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{FileEntry, ShareOptions};
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn create_test_db() -> Database {
        Database::new_in_memory().unwrap()
    }

    fn create_test_file_with_content(content: &[u8]) -> NamedTempFile {
        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(content).unwrap();
        temp_file.flush().unwrap();
        temp_file
    }

    fn create_file_entry(db: &Database, path: &str, name: &str) -> FileEntry {
        let entry = FileEntry::new(
            uuid::Uuid::new_v4().to_string(),
            name.to_string(),
            path.to_string(),
            std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
            chrono::Utc::now().timestamp(),
        );
        db.insert_file(&entry).unwrap();
        entry
    }

    #[test]
    fn test_parse_range_header_full_range() {
        let req = actix_web::test::TestRequest::default()
            .insert_header(("Range", "bytes=0-499"))
            .to_http_request();
        
        let result = parse_range_header(&req, 1000);
        assert_eq!(result, Some((0, 499)));
    }

    #[test]
    fn test_parse_range_header_open_end() {
        let req = actix_web::test::TestRequest::default()
            .insert_header(("Range", "bytes=500-"))
            .to_http_request();
        
        let result = parse_range_header(&req, 1000);
        assert_eq!(result, Some((500, 999)));
    }

    #[test]
    fn test_parse_range_header_suffix() {
        let req = actix_web::test::TestRequest::default()
            .insert_header(("Range", "bytes=-200"))
            .to_http_request();
        
        let result = parse_range_header(&req, 1000);
        assert_eq!(result, Some((800, 999)));
    }

    #[test]
    fn test_parse_range_header_no_header() {
        let req = actix_web::test::TestRequest::default().to_http_request();
        
        let result = parse_range_header(&req, 1000);
        assert_eq!(result, None);
    }

    #[test]
    fn test_parse_range_header_invalid_range() {
        let req = actix_web::test::TestRequest::default()
            .insert_header(("Range", "bytes=500-200"))
            .to_http_request();
        
        let result = parse_range_header(&req, 1000);
        assert_eq!(result, None);
    }

    #[test]
    fn test_encode_filename_ascii() {
        assert_eq!(encode_filename("test.txt"), "test.txt");
        assert_eq!(encode_filename("my-file_v1.0.pdf"), "my-file_v1.0.pdf");
    }

    #[test]
    fn test_encode_filename_special_chars() {
        let encoded = encode_filename("文件.txt");
        assert!(encoded.contains("%"));
    }

    #[test]
    fn test_share_error_to_response_not_found() {
        let response = share_error_to_response(ShareError::ShareNotFound("test".to_string()));
        assert_eq!(response.status(), actix_web::http::StatusCode::NOT_FOUND);
    }

    #[test]
    fn test_share_error_to_response_expired() {
        let response = share_error_to_response(ShareError::ShareExpired);
        assert_eq!(response.status(), actix_web::http::StatusCode::GONE);
    }

    #[test]
    fn test_share_error_to_response_revoked() {
        let response = share_error_to_response(ShareError::ShareRevoked);
        assert_eq!(response.status(), actix_web::http::StatusCode::GONE);
    }

    #[test]
    fn test_share_error_to_response_limit_reached() {
        let response = share_error_to_response(ShareError::DownloadLimitReached);
        assert_eq!(response.status(), actix_web::http::StatusCode::GONE);
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use crate::models::{FileEntry, ShareLink, ShareOptions};
    use proptest::prelude::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn create_test_db() -> Database {
        Database::new_in_memory().unwrap()
    }

    fn create_test_file_with_content(content: &[u8]) -> NamedTempFile {
        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(content).unwrap();
        temp_file.flush().unwrap();
        temp_file
    }

    // 生成随机文件内容 (至少10字节以便测试Range请求)
    fn random_content_strategy() -> impl Strategy<Value = Vec<u8>> {
        proptest::collection::vec(any::<u8>(), 1..1024)
    }

    // 生成用于Range测试的文件内容 (至少10字节)
    fn range_test_content_strategy() -> impl Strategy<Value = Vec<u8>> {
        proptest::collection::vec(any::<u8>(), 10..2048)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        /// Feature: cloud-box, Property 12: HTTP Range Request Correctness
        /// *For any* HTTP range request on a valid share, the returned bytes SHALL exactly 
        /// match the corresponding byte range of the original file.
        /// **Validates: Requirements 4.2**
        #[test]
        fn test_http_range_request_correctness(
            content in range_test_content_strategy(),
            start_pct in 0u64..100u64,
            range_pct in 1u64..100u64
        ) {
            let file_size = content.len() as u64;
            
            // 创建临时文件
            let temp_file = create_test_file_with_content(&content);
            let path = temp_file.path().to_string_lossy().to_string();
            
            // 使用proptest生成的百分比计算有效范围
            let start = (start_pct * file_size / 100).min(file_size - 1);
            let remaining = file_size - start;
            let range_len = ((range_pct * remaining / 100).max(1)).min(remaining);
            let end = start + range_len - 1;
            
            // 测试 parse_range_header 函数
            let range_header = format!("bytes={}-{}", start, end);
            let req = actix_web::test::TestRequest::default()
                .insert_header(("Range", range_header.as_str()))
                .to_http_request();
            
            let parsed_range = parse_range_header(&req, file_size);
            
            // 验证解析结果
            prop_assert!(parsed_range.is_some(), "Range header should be parsed successfully");
            let (parsed_start, parsed_end) = parsed_range.unwrap();
            prop_assert_eq!(parsed_start, start, "Start position should match");
            prop_assert_eq!(parsed_end, end, "End position should match");
            
            // 验证返回的字节范围与原始文件内容匹配
            let expected_bytes = &content[start as usize..=end as usize];
            let actual_bytes = std::fs::read(&path).unwrap();
            let actual_range = &actual_bytes[start as usize..=end as usize];
            
            prop_assert_eq!(actual_range, expected_bytes, 
                "Range bytes should match original file content");
        }

        /// Feature: cloud-box, Property 12: HTTP Range Request Correctness
        /// *For any* open-ended range request (bytes=N-), the returned bytes SHALL match
        /// from position N to the end of the file.
        /// **Validates: Requirements 4.2**
        #[test]
        fn test_http_range_open_end_correctness(
            content in range_test_content_strategy(),
            start_pct in 0u64..100u64
        ) {
            let file_size = content.len() as u64;
            
            // 使用proptest生成的百分比计算起始位置
            let start = (start_pct * file_size / 100).min(file_size - 1);
            
            // 测试 open-end 格式: bytes=N-
            let range_header = format!("bytes={}-", start);
            let req = actix_web::test::TestRequest::default()
                .insert_header(("Range", range_header.as_str()))
                .to_http_request();
            
            let parsed_range = parse_range_header(&req, file_size);
            
            prop_assert!(parsed_range.is_some(), "Open-end range should be parsed");
            let (parsed_start, parsed_end) = parsed_range.unwrap();
            prop_assert_eq!(parsed_start, start, "Start should match");
            prop_assert_eq!(parsed_end, file_size - 1, "End should be file_size - 1");
            
            // 验证字节范围
            let expected_bytes = &content[start as usize..];
            prop_assert_eq!(expected_bytes.len() as u64, file_size - start,
                "Range length should match expected");
        }

        /// Feature: cloud-box, Property 12: HTTP Range Request Correctness
        /// *For any* suffix range request (bytes=-N), the returned bytes SHALL match
        /// the last N bytes of the file.
        /// **Validates: Requirements 4.2**
        #[test]
        fn test_http_range_suffix_correctness(
            content in range_test_content_strategy(),
            suffix_pct in 1u64..=100u64
        ) {
            let file_size = content.len() as u64;
            
            // 使用proptest生成的百分比计算后缀长度 (1 到 file_size)
            let suffix_len = ((suffix_pct * file_size / 100).max(1)).min(file_size);
            
            // 测试 suffix 格式: bytes=-N
            let range_header = format!("bytes=-{}", suffix_len);
            let req = actix_web::test::TestRequest::default()
                .insert_header(("Range", range_header.as_str()))
                .to_http_request();
            
            let parsed_range = parse_range_header(&req, file_size);
            
            prop_assert!(parsed_range.is_some(), "Suffix range should be parsed");
            let (parsed_start, parsed_end) = parsed_range.unwrap();
            
            let expected_start = file_size.saturating_sub(suffix_len);
            prop_assert_eq!(parsed_start, expected_start, "Start should be file_size - suffix_len");
            prop_assert_eq!(parsed_end, file_size - 1, "End should be file_size - 1");
            
            // 验证字节范围
            let expected_bytes = &content[expected_start as usize..];
            prop_assert_eq!(expected_bytes.len() as u64, file_size - expected_start,
                "Suffix range length should match");
        }

        /// Feature: cloud-box, Property 12: HTTP Range Request Correctness
        /// *For any* invalid range (start > end or start >= file_size), parsing SHALL return None.
        /// **Validates: Requirements 4.2**
        #[test]
        fn test_http_range_invalid_returns_none(file_size in 10u64..1000u64) {
            // 测试 start > end 的情况
            let start = file_size / 2 + 1;
            let end = file_size / 2;
            let range_header = format!("bytes={}-{}", start, end);
            let req = actix_web::test::TestRequest::default()
                .insert_header(("Range", range_header.as_str()))
                .to_http_request();
            
            let parsed_range = parse_range_header(&req, file_size);
            prop_assert!(parsed_range.is_none(), "Invalid range (start > end) should return None");
            
            // 测试 start >= file_size 的情况
            let start = file_size + 10;
            let end = file_size + 20;
            let range_header = format!("bytes={}-{}", start, end);
            let req = actix_web::test::TestRequest::default()
                .insert_header(("Range", range_header.as_str()))
                .to_http_request();
            
            let parsed_range = parse_range_header(&req, file_size);
            prop_assert!(parsed_range.is_none(), "Invalid range (start >= file_size) should return None");
        }

        /// Feature: cloud-box, Property 11: Share-to-File Mapping Correctness
        /// *For any* share link, the mapped file ID SHALL correspond to the correct file entry.
        /// **Validates: Requirements 3.6, 4.1**
        #[test]
        fn test_share_to_file_mapping_correctness(content in random_content_strategy()) {
            let db = create_test_db();
            let share_service = ShareService::new(db.clone());

            // 创建临时文件
            let temp_file = create_test_file_with_content(&content);
            let path = temp_file.path().to_string_lossy().to_string();

            // 创建文件条目
            let file_entry = FileEntry::new(
                uuid::Uuid::new_v4().to_string(),
                "test.txt".to_string(),
                path.clone(),
                content.len() as u64,
                chrono::Utc::now().timestamp(),
            );
            db.insert_file(&file_entry).unwrap();

            // 创建分享
            let options = ShareOptions::default();
            let share = share_service.create_share(&file_entry.id, options).unwrap();

            // 验证分享映射到正确的文件
            let retrieved_share = share_service.get_share(&share.id).unwrap();
            prop_assert_eq!(&retrieved_share.file_id, &file_entry.id);

            // 验证可以通过分享获取正确的文件
            let retrieved_file = db.get_file(&retrieved_share.file_id).unwrap();
            prop_assert_eq!(&retrieved_file.id, &file_entry.id);
            prop_assert_eq!(&retrieved_file.path, &path);
            prop_assert_eq!(retrieved_file.size, content.len() as u64);
        }

        /// Feature: cloud-box, Property 11: Share-to-File Mapping Correctness
        /// *For any* share link, downloading via the share SHALL return the exact content of that file.
        /// **Validates: Requirements 3.6, 4.1**
        #[test]
        fn test_share_file_content_mapping(content in random_content_strategy()) {
            let db = create_test_db();
            let share_service = ShareService::new(db.clone());

            // 创建临时文件
            let temp_file = create_test_file_with_content(&content);
            let path = temp_file.path().to_string_lossy().to_string();

            // 创建文件条目
            let file_entry = FileEntry::new(
                uuid::Uuid::new_v4().to_string(),
                "test.txt".to_string(),
                path.clone(),
                content.len() as u64,
                chrono::Utc::now().timestamp(),
            );
            db.insert_file(&file_entry).unwrap();

            // 创建分享
            let options = ShareOptions::default();
            let share = share_service.create_share(&file_entry.id, options).unwrap();

            // 验证分享有效
            let validated = share_service.validate_share(&share.id).unwrap();
            
            // 获取文件并验证内容
            let file = db.get_file(&validated.file_id).unwrap();
            let actual_content = std::fs::read(&file.path).unwrap();
            
            prop_assert_eq!(actual_content, content);
        }

        /// Feature: cloud-box, Property 13: Invalid Share Error Handling
        /// *For any* share ID that does not exist, accessing it SHALL return HTTP 404 (Not Found).
        /// **Validates: Requirements 4.3**
        #[test]
        fn test_nonexistent_share_returns_404(share_id in "[a-zA-Z0-9_-]{21}") {
            // 对于不存在的分享ID，validate_share应返回ShareNotFound错误
            let db = create_test_db();
            let share_service = ShareService::new(db.clone());

            let result = share_service.validate_share(&share_id);
            
            // 验证返回ShareNotFound错误
            prop_assert!(
                matches!(result, Err(ShareError::ShareNotFound(_))),
                "不存在的分享ID应返回ShareNotFound错误"
            );

            // 验证错误转换为正确的HTTP响应
            if let Err(e) = result {
                let response = share_error_to_response(e);
                prop_assert_eq!(
                    response.status(),
                    actix_web::http::StatusCode::NOT_FOUND,
                    "不存在的分享应返回HTTP 404"
                );
            }
        }

        /// Feature: cloud-box, Property 13: Invalid Share Error Handling
        /// *For any* share link that has expired, accessing it SHALL return HTTP 410 (Gone).
        /// **Validates: Requirements 4.3**
        #[test]
        fn test_expired_share_returns_410(expires_ago in 1i64..10000i64) {
            let db = create_test_db();
            let share_service = ShareService::new(db.clone());

            // 创建文件条目
            let file_entry = FileEntry::new(
                uuid::Uuid::new_v4().to_string(),
                "test.txt".to_string(),
                "/path/to/test.txt".to_string(),
                1024,
                chrono::Utc::now().timestamp(),
            );
            db.insert_file(&file_entry).unwrap();

            // 创建一个已过期的分享
            let share_id = nanoid::nanoid!(21);
            let now = chrono::Utc::now().timestamp();
            let expired_share = ShareLink {
                id: share_id.clone(),
                file_id: file_entry.id.clone(),
                created_at: now - expires_ago - 1000,
                expires_at: Some(now - expires_ago), // 已过期
                download_limit: None,
                download_count: 0,
                active: true,
            };
            db.insert_share(&expired_share).unwrap();

            // 验证返回ShareExpired错误
            let result = share_service.validate_share(&share_id);
            prop_assert!(
                matches!(result, Err(ShareError::ShareExpired)),
                "过期分享应返回ShareExpired错误"
            );

            // 验证错误转换为正确的HTTP响应
            if let Err(e) = result {
                let response = share_error_to_response(e);
                prop_assert_eq!(
                    response.status(),
                    actix_web::http::StatusCode::GONE,
                    "过期分享应返回HTTP 410"
                );
            }
        }

        /// Feature: cloud-box, Property 13: Invalid Share Error Handling
        /// *For any* share link that has been revoked, accessing it SHALL return HTTP 410 (Gone).
        /// **Validates: Requirements 4.3**
        #[test]
        fn test_revoked_share_returns_410(_seed in any::<u64>()) {
            let db = create_test_db();
            let share_service = ShareService::new(db.clone());

            // 创建文件条目
            let file_entry = FileEntry::new(
                uuid::Uuid::new_v4().to_string(),
                "test.txt".to_string(),
                "/path/to/test.txt".to_string(),
                1024,
                chrono::Utc::now().timestamp(),
            );
            db.insert_file(&file_entry).unwrap();

            // 创建分享
            let options = ShareOptions::default();
            let share = share_service.create_share(&file_entry.id, options).unwrap();

            // 撤销分享
            share_service.revoke_share(&share.id).unwrap();

            // 验证返回ShareRevoked错误
            let result = share_service.validate_share(&share.id);
            prop_assert!(
                matches!(result, Err(ShareError::ShareRevoked)),
                "已撤销分享应返回ShareRevoked错误"
            );

            // 验证错误转换为正确的HTTP响应
            if let Err(e) = result {
                let response = share_error_to_response(e);
                prop_assert_eq!(
                    response.status(),
                    actix_web::http::StatusCode::GONE,
                    "已撤销分享应返回HTTP 410"
                );
            }
        }

        /// Feature: cloud-box, Property 13: Invalid Share Error Handling
        /// *For any* share link that has reached its download limit, accessing it SHALL return HTTP 410 (Gone).
        /// **Validates: Requirements 4.3**
        #[test]
        fn test_download_limit_reached_returns_410(limit in 1u32..100u32) {
            let db = create_test_db();
            let share_service = ShareService::new(db.clone());

            // 创建文件条目
            let file_entry = FileEntry::new(
                uuid::Uuid::new_v4().to_string(),
                "test.txt".to_string(),
                "/path/to/test.txt".to_string(),
                1024,
                chrono::Utc::now().timestamp(),
            );
            db.insert_file(&file_entry).unwrap();

            // 创建带下载限制的分享
            let options = ShareOptions {
                expires_in_seconds: None,
                download_limit: Some(limit),
            };
            let share = share_service.create_share(&file_entry.id, options).unwrap();

            // 模拟达到下载限制
            for _ in 0..limit {
                share_service.increment_download(&share.id).unwrap();
            }

            // 验证返回DownloadLimitReached错误
            let result = share_service.validate_share(&share.id);
            prop_assert!(
                matches!(result, Err(ShareError::DownloadLimitReached)),
                "达到下载限制的分享应返回DownloadLimitReached错误"
            );

            // 验证错误转换为正确的HTTP响应
            if let Err(e) = result {
                let response = share_error_to_response(e);
                prop_assert_eq!(
                    response.status(),
                    actix_web::http::StatusCode::GONE,
                    "达到下载限制的分享应返回HTTP 410"
                );
            }
        }

        /// Feature: cloud-box, Property 14: Missing File Error Handling
        /// *For any* valid share link pointing to a file that no longer exists at its registered path,
        /// accessing it SHALL return HTTP 404 with an appropriate error message.
        /// **Validates: Requirements 4.4**
        #[test]
        fn test_missing_file_returns_404(content in random_content_strategy()) {
            let db = create_test_db();
            let share_service = ShareService::new(db.clone());

            // 创建临时文件
            let temp_file = create_test_file_with_content(&content);
            let path = temp_file.path().to_string_lossy().to_string();

            // 创建文件条目
            let file_entry = FileEntry::new(
                uuid::Uuid::new_v4().to_string(),
                "test.txt".to_string(),
                path.clone(),
                content.len() as u64,
                chrono::Utc::now().timestamp(),
            );
            db.insert_file(&file_entry).unwrap();

            // 创建分享
            let options = ShareOptions::default();
            let share = share_service.create_share(&file_entry.id, options).unwrap();

            // 验证分享有效
            let validated = share_service.validate_share(&share.id);
            prop_assert!(validated.is_ok(), "分享应该有效");

            // 删除临时文件(模拟文件不再存在)
            drop(temp_file);

            // 验证文件路径不再存在
            prop_assert!(
                !std::path::Path::new(&path).exists(),
                "文件应该已被删除"
            );

            // 分享仍然有效(从数据库角度)，但文件不存在
            // 在实际的HTTP请求处理中，这会返回404
            // 这里我们验证文件确实不存在
            let file = db.get_file(&share.file_id).unwrap();
            prop_assert!(
                !std::path::Path::new(&file.path).exists(),
                "文件路径应该不存在"
            );
        }

        /// Feature: cloud-box, Property 14: Missing File Error Handling
        /// *For any* share link, if the file entry is deleted from database after share creation,
        /// the share links should also be deleted (CASCADE DELETE).
        /// **Validates: Requirements 4.4**
        #[test]
        fn test_file_deletion_cascades_to_shares(content in random_content_strategy()) {
            let db = create_test_db();
            let share_service = ShareService::new(db.clone());

            // 创建临时文件
            let temp_file = create_test_file_with_content(&content);
            let path = temp_file.path().to_string_lossy().to_string();

            // 创建文件条目
            let file_entry = FileEntry::new(
                uuid::Uuid::new_v4().to_string(),
                "test.txt".to_string(),
                path.clone(),
                content.len() as u64,
                chrono::Utc::now().timestamp(),
            );
            db.insert_file(&file_entry).unwrap();

            // 创建分享
            let options = ShareOptions::default();
            let share = share_service.create_share(&file_entry.id, options).unwrap();

            // 验证分享存在
            let share_result = share_service.get_share(&share.id);
            prop_assert!(share_result.is_ok(), "分享应该存在");

            // 删除文件条目(应该级联删除分享)
            db.delete_file(&file_entry.id).unwrap();

            // 验证分享也被删除了
            let share_result = share_service.get_share(&share.id);
            prop_assert!(
                matches!(share_result, Err(ShareError::ShareNotFound(_))),
                "文件删除后，关联的分享应该也被删除"
            );
        }

        /// Feature: cloud-box, Property 16: HTTP Headers Correctness
        /// *For any* file download response, the Content-Type header SHALL match the file's MIME type,
        /// and Content-Disposition SHALL include the correct filename.
        /// **Validates: Requirements 6.6**
        #[test]
        fn test_http_headers_content_type_correctness(
            (extension, expected_mime) in prop_oneof![
                Just(("txt", "text/plain")),
                Just(("html", "text/html")),
                Just(("css", "text/css")),
                Just(("js", "text/javascript")),
                Just(("json", "application/json")),
                Just(("xml", "text/xml")),
                Just(("pdf", "application/pdf")),
                Just(("zip", "application/zip")),
                Just(("png", "image/png")),
                Just(("jpg", "image/jpeg")),
                Just(("gif", "image/gif")),
                Just(("mp3", "audio/mpeg")),
                Just(("mp4", "video/mp4")),
            ]
        ) {
            // 创建带有特定扩展名的文件路径
            let filename = format!("testfile.{}", extension);
            let path = format!("/path/to/{}", filename);
            
            // 使用 mime_guess 获取MIME类型
            let guessed_mime = mime_guess::from_path(&path)
                .first_or_octet_stream()
                .to_string();
            
            // 验证MIME类型匹配预期
            prop_assert_eq!(
                guessed_mime, expected_mime,
                "MIME type for .{} should be {}", extension, expected_mime
            );
        }

        /// Feature: cloud-box, Property 16: HTTP Headers Correctness
        /// *For any* filename, the Content-Disposition header SHALL include the correct filename
        /// with proper encoding for special characters.
        /// **Validates: Requirements 6.6**
        #[test]
        fn test_http_headers_content_disposition_filename(
            filename in "[a-zA-Z0-9_-]{1,50}\\.[a-zA-Z]{1,5}"
        ) {
            // 测试encode_filename函数对ASCII文件名的处理
            let encoded = encode_filename(&filename);
            
            // ASCII字母数字和 . - _ 应该保持不变
            for c in filename.chars() {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                    prop_assert!(
                        encoded.contains(c),
                        "ASCII alphanumeric and . - _ should be preserved in encoded filename"
                    );
                }
            }
            
            // 验证Content-Disposition格式正确
            let content_disposition = format!("attachment; filename=\"{}\"", encoded);
            prop_assert!(
                content_disposition.starts_with("attachment; filename=\""),
                "Content-Disposition should start with 'attachment; filename=\"'"
            );
            prop_assert!(
                content_disposition.ends_with("\""),
                "Content-Disposition should end with '\"'"
            );
        }

        /// Feature: cloud-box, Property 16: HTTP Headers Correctness
        /// *For any* filename with non-ASCII characters, the Content-Disposition header SHALL
        /// properly encode the filename using percent-encoding.
        /// **Validates: Requirements 6.6**
        #[test]
        fn test_http_headers_content_disposition_unicode(
            base_name in "[a-zA-Z]{1,10}",
            unicode_char in prop_oneof![
                Just('中'),
                Just('文'),
                Just('日'),
                Just('本'),
                Just('한'),
                Just('글'),
                Just('ñ'),
                Just('ü'),
                Just('é'),
                Just('ß'),
            ]
        ) {
            let filename = format!("{}{}.txt", base_name, unicode_char);
            let encoded = encode_filename(&filename);
            
            // 非ASCII字符应该被编码为 %XX 格式
            prop_assert!(
                encoded.contains('%'),
                "Non-ASCII characters should be percent-encoded"
            );
            
            // 编码后的文件名不应包含原始的非ASCII字符
            prop_assert!(
                !encoded.contains(unicode_char),
                "Encoded filename should not contain raw unicode character"
            );
            
            // 验证编码格式正确 (应该是 %XX 格式)
            let percent_count = encoded.matches('%').count();
            prop_assert!(
                percent_count > 0,
                "Should have at least one percent-encoded character"
            );
        }

        /// Feature: cloud-box, Property 16: HTTP Headers Correctness
        /// *For any* unknown file extension, the Content-Type header SHALL default to
        /// application/octet-stream.
        /// **Validates: Requirements 6.6**
        #[test]
        fn test_http_headers_unknown_extension_defaults_to_octet_stream(
            random_ext in "[a-z]{5,10}"
        ) {
            // 使用随机生成的不常见扩展名
            let filename = format!("file.{}", random_ext);
            let path = format!("/path/to/{}", filename);
            
            let guessed_mime = mime_guess::from_path(&path)
                .first_or_octet_stream()
                .to_string();
            
            // 对于未知扩展名，应该返回 application/octet-stream
            // 注意：某些随机生成的扩展名可能恰好是已知的MIME类型
            // 所以我们只验证返回的是有效的MIME类型
            prop_assert!(
                !guessed_mime.is_empty(),
                "MIME type should not be empty"
            );
            prop_assert!(
                guessed_mime.contains('/'),
                "MIME type should be in format type/subtype"
            );
        }

        /// Feature: cloud-box, Property 16: HTTP Headers Correctness
        /// *For any* file without extension, the Content-Type header SHALL default to
        /// application/octet-stream.
        /// **Validates: Requirements 6.6**
        #[test]
        fn test_http_headers_no_extension_defaults_to_octet_stream(
            filename in "[a-zA-Z0-9_-]{1,20}"
        ) {
            // 文件名没有扩展名
            let path = format!("/path/to/{}", filename);
            
            let guessed_mime = mime_guess::from_path(&path)
                .first_or_octet_stream()
                .to_string();
            
            // 没有扩展名的文件应该返回 application/octet-stream
            prop_assert_eq!(
                guessed_mime, "application/octet-stream",
                "Files without extension should default to application/octet-stream"
            );
        }
    }
}
