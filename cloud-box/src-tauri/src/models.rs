//! 核心数据模型定义
//! 
//! 包含文件条目、分享链接等核心数据结构

use serde::{Deserialize, Serialize};

/// 文件条目 - 表示一个已注册的文件
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileEntry {
    /// 唯一标识符 (UUID)
    pub id: String,
    /// 文件名
    pub name: String,
    /// 文件绝对路径
    pub path: String,
    /// 文件大小(字节)
    pub size: u64,
    /// 文件修改时间戳(Unix时间戳,秒)
    pub modified_at: i64,
    /// 注册时间戳(Unix时间戳,秒)
    pub created_at: i64,
    /// 文件是否可用(路径是否存在)
    pub available: bool,
}

/// 分享链接 - 表示一个文件的分享
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShareLink {
    /// 安全标识符 (nanoid, 21字符)
    pub id: String,
    /// 关联的文件ID
    pub file_id: String,
    /// 创建时间戳(Unix时间戳,秒)
    pub created_at: i64,
    /// 过期时间戳(Unix时间戳,秒), None表示永不过期
    pub expires_at: Option<i64>,
    /// 下载次数限制, None表示无限制
    pub download_limit: Option<u32>,
    /// 已下载次数
    pub download_count: u32,
    /// 是否有效(未被撤销)
    pub active: bool,
}

/// 分享选项 - 创建分享时的配置
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShareOptions {
    /// 过期时间(秒), None表示永不过期
    pub expires_in_seconds: Option<u64>,
    /// 下载次数限制, None表示无限制
    pub download_limit: Option<u32>,
}

/// 应用设置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// 服务器端口
    pub server_port: u16,
    /// 服务器主机地址
    pub server_host: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            server_port: 8765,
            server_host: "0.0.0.0".to_string(),
        }
    }
}

impl FileEntry {
    /// 创建新的文件条目
    pub fn new(id: String, name: String, path: String, size: u64, modified_at: i64) -> Self {
        let now = chrono::Utc::now().timestamp();
        Self {
            id,
            name,
            path,
            size,
            modified_at,
            created_at: now,
            available: true,
        }
    }
}

impl ShareLink {
    /// 创建新的分享链接
    pub fn new(id: String, file_id: String, options: &ShareOptions) -> Self {
        let now = chrono::Utc::now().timestamp();
        let expires_at = options
            .expires_in_seconds
            .map(|secs| now + secs as i64);
        
        Self {
            id,
            file_id,
            created_at: now,
            expires_at,
            download_limit: options.download_limit,
            download_count: 0,
            active: true,
        }
    }

    /// 检查分享是否有效
    pub fn is_valid(&self) -> bool {
        if !self.active {
            return false;
        }
        
        // 检查过期时间
        if let Some(expires_at) = self.expires_at {
            let now = chrono::Utc::now().timestamp();
            if now > expires_at {
                return false;
            }
        }
        
        // 检查下载次数限制
        if let Some(limit) = self.download_limit {
            if self.download_count >= limit {
                return false;
            }
        }
        
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_entry_creation() {
        let entry = FileEntry::new(
            "test-id".to_string(),
            "test.txt".to_string(),
            "/path/to/test.txt".to_string(),
            1024,
            1234567890,
        );
        
        assert_eq!(entry.id, "test-id");
        assert_eq!(entry.name, "test.txt");
        assert!(entry.available);
    }

    #[test]
    fn test_share_link_validity() {
        let options = ShareOptions::default();
        let share = ShareLink::new("share-id".to_string(), "file-id".to_string(), &options);
        
        assert!(share.is_valid());
        assert!(share.active);
        assert_eq!(share.download_count, 0);
    }

    #[test]
    fn test_share_link_with_limit() {
        let options = ShareOptions {
            expires_in_seconds: None,
            download_limit: Some(5),
        };
        let mut share = ShareLink::new("share-id".to_string(), "file-id".to_string(), &options);
        
        assert!(share.is_valid());
        
        // 模拟达到下载限制
        share.download_count = 5;
        assert!(!share.is_valid());
    }

    #[test]
    fn test_share_link_revoked() {
        let options = ShareOptions::default();
        let mut share = ShareLink::new("share-id".to_string(), "file-id".to_string(), &options);
        
        share.active = false;
        assert!(!share.is_valid());
    }
}


#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    // 生成任意FileEntry的策略
    fn file_entry_strategy() -> impl Strategy<Value = FileEntry> {
        (
            "[a-zA-Z0-9-]{8,36}",           // id
            "[a-zA-Z0-9_.-]{1,255}",        // name
            "/[a-zA-Z0-9/_.-]{1,500}",      // path
            0u64..=u64::MAX,                // size
            0i64..=i64::MAX,                // modified_at
            0i64..=i64::MAX,                // created_at
            any::<bool>(),                  // available
        )
            .prop_map(|(id, name, path, size, modified_at, created_at, available)| {
                FileEntry {
                    id,
                    name,
                    path,
                    size,
                    modified_at,
                    created_at,
                    available,
                }
            })
    }

    // 生成任意ShareLink的策略
    fn share_link_strategy() -> impl Strategy<Value = ShareLink> {
        (
            "[a-zA-Z0-9_-]{21}",            // id (nanoid格式)
            "[a-zA-Z0-9-]{8,36}",           // file_id
            0i64..=i64::MAX,                // created_at
            proptest::option::of(0i64..=i64::MAX), // expires_at
            proptest::option::of(0u32..=u32::MAX), // download_limit
            0u32..=u32::MAX,                // download_count
            any::<bool>(),                  // active
        )
            .prop_map(|(id, file_id, created_at, expires_at, download_limit, download_count, active)| {
                ShareLink {
                    id,
                    file_id,
                    created_at,
                    expires_at,
                    download_limit,
                    download_count,
                    active,
                }
            })
    }

    // 生成任意ShareOptions的策略
    fn share_options_strategy() -> impl Strategy<Value = ShareOptions> {
        (
            proptest::option::of(0u64..=u64::MAX), // expires_in_seconds
            proptest::option::of(0u32..=u32::MAX), // download_limit
        )
            .prop_map(|(expires_in_seconds, download_limit)| {
                ShareOptions {
                    expires_in_seconds,
                    download_limit,
                }
            })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        /// Feature: cloud-box, Property 19: JSON Serialization Round-Trip
        /// *For any* file metadata object, serializing to JSON and then deserializing 
        /// SHALL produce an object equivalent to the original.
        /// **Validates: Requirements 7.5**
        #[test]
        fn test_file_entry_json_roundtrip(entry in file_entry_strategy()) {
            let json = serde_json::to_string(&entry).expect("序列化失败");
            let parsed: FileEntry = serde_json::from_str(&json).expect("反序列化失败");
            prop_assert_eq!(entry, parsed);
        }

        /// Feature: cloud-box, Property 19: JSON Serialization Round-Trip
        /// *For any* share link object, serializing to JSON and then deserializing 
        /// SHALL produce an object equivalent to the original.
        /// **Validates: Requirements 7.5**
        #[test]
        fn test_share_link_json_roundtrip(share in share_link_strategy()) {
            let json = serde_json::to_string(&share).expect("序列化失败");
            let parsed: ShareLink = serde_json::from_str(&json).expect("反序列化失败");
            prop_assert_eq!(share, parsed);
        }

        /// Feature: cloud-box, Property 19: JSON Serialization Round-Trip
        /// *For any* share options object, serializing to JSON and then deserializing 
        /// SHALL produce an object equivalent to the original.
        /// **Validates: Requirements 7.5**
        #[test]
        fn test_share_options_json_roundtrip(options in share_options_strategy()) {
            let json = serde_json::to_string(&options).expect("序列化失败");
            let parsed: ShareOptions = serde_json::from_str(&json).expect("反序列化失败");
            prop_assert_eq!(options.expires_in_seconds, parsed.expires_in_seconds);
            prop_assert_eq!(options.download_limit, parsed.download_limit);
        }
    }
}
