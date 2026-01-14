//! 分享服务模块
//!
//! 负责生成和管理分享链接，包括过期时间、下载限制等功能

use crate::database::Database;
use crate::errors::ShareError;
use crate::models::{ShareLink, ShareOptions};
use chrono::Utc;

/// 分享服务管理器
pub struct ShareService {
    db: Database,
}

impl ShareService {
    /// 创建新的分享服务
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// 创建分享链接
    ///
    /// 使用 nanoid 生成安全标识符，支持过期时间和下载限制选项
    pub fn create_share(
        &self,
        file_id: &str,
        options: ShareOptions,
    ) -> Result<ShareLink, ShareError> {
        // 验证文件存在
        self.db
            .get_file(file_id)
            .map_err(|_| ShareError::FileUnavailable)?;

        // 使用 nanoid 生成21字符的安全标识符
        let share_id = nanoid::nanoid!(21);

        // 创建分享链接
        let share = ShareLink::new(share_id, file_id.to_string(), &options);

        // 存储到数据库
        self.db.insert_share(&share)?;

        Ok(share)
    }

    /// 获取分享链接
    pub fn get_share(&self, share_id: &str) -> Result<ShareLink, ShareError> {
        self.db.get_share(share_id)
    }


    /// 验证分享是否有效
    ///
    /// 检查过期时间、下载次数限制、是否已撤销
    pub fn validate_share(&self, share_id: &str) -> Result<ShareLink, ShareError> {
        let share = self.db.get_share(share_id)?;

        // 检查是否已撤销
        if !share.active {
            return Err(ShareError::ShareRevoked);
        }

        // 检查过期时间
        if let Some(expires_at) = share.expires_at {
            let now = Utc::now().timestamp();
            if now > expires_at {
                return Err(ShareError::ShareExpired);
            }
        }

        // 检查下载次数限制
        if let Some(limit) = share.download_limit {
            if share.download_count >= limit {
                return Err(ShareError::DownloadLimitReached);
            }
        }

        Ok(share)
    }

    /// 撤销分享链接
    ///
    /// 将分享标记为inactive
    pub fn revoke_share(&self, share_id: &str) -> Result<(), ShareError> {
        self.db.update_share_active(share_id, false)
    }

    /// 增加下载计数
    ///
    /// 下载完成后递增计数
    pub fn increment_download(&self, share_id: &str) -> Result<u32, ShareError> {
        self.db.increment_download_count(share_id)
    }

    /// 获取文件的所有分享
    pub fn get_shares_for_file(&self, file_id: &str) -> Result<Vec<ShareLink>, ShareError> {
        self.db.get_shares_by_file(file_id)
    }

    /// 检查分享是否有效(不返回详细错误)
    pub fn is_valid(&self, share_id: &str) -> bool {
        self.validate_share(share_id).is_ok()
    }

    /// 生成分享ID
    ///
    /// 使用 nanoid 生成21字符的安全标识符
    pub fn generate_share_id() -> String {
        nanoid::nanoid!(21)
    }
}

impl Clone for ShareService {
    fn clone(&self) -> Self {
        Self {
            db: self.db.clone(),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::FileEntry;

    fn create_test_service() -> (ShareService, Database) {
        let db = Database::new_in_memory().unwrap();
        let service = ShareService::new(db.clone());
        (service, db)
    }

    fn create_test_file(db: &Database) -> FileEntry {
        let entry = FileEntry::new(
            uuid::Uuid::new_v4().to_string(),
            "test.txt".to_string(),
            "/path/to/test.txt".to_string(),
            1024,
            Utc::now().timestamp(),
        );
        db.insert_file(&entry).unwrap();
        entry
    }

    #[test]
    fn test_create_share() {
        let (service, db) = create_test_service();
        let file = create_test_file(&db);

        let options = ShareOptions::default();
        let share = service.create_share(&file.id, options).unwrap();

        assert_eq!(share.id.len(), 21);
        assert_eq!(share.file_id, file.id);
        assert!(share.active);
        assert_eq!(share.download_count, 0);
    }

    #[test]
    fn test_create_share_with_expiration() {
        let (service, db) = create_test_service();
        let file = create_test_file(&db);

        let options = ShareOptions {
            expires_in_seconds: Some(3600),
            download_limit: None,
        };
        let share = service.create_share(&file.id, options).unwrap();

        assert!(share.expires_at.is_some());
        let expires_at = share.expires_at.unwrap();
        let now = Utc::now().timestamp();
        assert!(expires_at > now);
        assert!(expires_at <= now + 3600);
    }

    #[test]
    fn test_create_share_with_download_limit() {
        let (service, db) = create_test_service();
        let file = create_test_file(&db);

        let options = ShareOptions {
            expires_in_seconds: None,
            download_limit: Some(5),
        };
        let share = service.create_share(&file.id, options).unwrap();

        assert_eq!(share.download_limit, Some(5));
    }

    #[test]
    fn test_create_share_nonexistent_file() {
        let (service, _db) = create_test_service();

        let options = ShareOptions::default();
        let result = service.create_share("nonexistent-id", options);

        assert!(matches!(result, Err(ShareError::FileUnavailable)));
    }

    #[test]
    fn test_validate_share_valid() {
        let (service, db) = create_test_service();
        let file = create_test_file(&db);

        let options = ShareOptions::default();
        let share = service.create_share(&file.id, options).unwrap();

        let validated = service.validate_share(&share.id).unwrap();
        assert_eq!(validated.id, share.id);
    }

    #[test]
    fn test_validate_share_revoked() {
        let (service, db) = create_test_service();
        let file = create_test_file(&db);

        let options = ShareOptions::default();
        let share = service.create_share(&file.id, options).unwrap();

        // 撤销分享
        service.revoke_share(&share.id).unwrap();

        let result = service.validate_share(&share.id);
        assert!(matches!(result, Err(ShareError::ShareRevoked)));
    }

    #[test]
    fn test_validate_share_download_limit_reached() {
        let (service, db) = create_test_service();
        let file = create_test_file(&db);

        let options = ShareOptions {
            expires_in_seconds: None,
            download_limit: Some(2),
        };
        let share = service.create_share(&file.id, options).unwrap();

        // 模拟两次下载
        service.increment_download(&share.id).unwrap();
        service.increment_download(&share.id).unwrap();

        let result = service.validate_share(&share.id);
        assert!(matches!(result, Err(ShareError::DownloadLimitReached)));
    }

    #[test]
    fn test_revoke_share() {
        let (service, db) = create_test_service();
        let file = create_test_file(&db);

        let options = ShareOptions::default();
        let share = service.create_share(&file.id, options).unwrap();

        service.revoke_share(&share.id).unwrap();

        let retrieved = service.get_share(&share.id).unwrap();
        assert!(!retrieved.active);
    }

    #[test]
    fn test_increment_download() {
        let (service, db) = create_test_service();
        let file = create_test_file(&db);

        let options = ShareOptions::default();
        let share = service.create_share(&file.id, options).unwrap();

        let count1 = service.increment_download(&share.id).unwrap();
        assert_eq!(count1, 1);

        let count2 = service.increment_download(&share.id).unwrap();
        assert_eq!(count2, 2);

        let retrieved = service.get_share(&share.id).unwrap();
        assert_eq!(retrieved.download_count, 2);
    }

    #[test]
    fn test_get_shares_for_file() {
        let (service, db) = create_test_service();
        let file = create_test_file(&db);

        // 创建多个分享
        let options = ShareOptions::default();
        service.create_share(&file.id, options.clone()).unwrap();
        service.create_share(&file.id, options).unwrap();

        let shares = service.get_shares_for_file(&file.id).unwrap();
        assert_eq!(shares.len(), 2);
    }

    #[test]
    fn test_generate_share_id_uniqueness() {
        let mut ids = std::collections::HashSet::new();
        for _ in 0..100 {
            let id = ShareService::generate_share_id();
            assert_eq!(id.len(), 21);
            assert!(ids.insert(id), "生成了重复的ID");
        }
    }

    #[test]
    fn test_is_valid() {
        let (service, db) = create_test_service();
        let file = create_test_file(&db);

        let options = ShareOptions::default();
        let share = service.create_share(&file.id, options).unwrap();

        assert!(service.is_valid(&share.id));

        service.revoke_share(&share.id).unwrap();
        assert!(!service.is_valid(&share.id));
    }
}


#[cfg(test)]
mod property_tests {
    use super::*;
    use crate::models::FileEntry;
    use proptest::prelude::*;
    use std::collections::HashSet;

    fn create_test_service() -> (ShareService, Database) {
        let db = Database::new_in_memory().unwrap();
        let service = ShareService::new(db.clone());
        (service, db)
    }

    fn create_test_file(db: &Database, id: &str) -> FileEntry {
        let entry = FileEntry::new(
            id.to_string(),
            "test.txt".to_string(),
            format!("/path/to/{}.txt", id),
            1024,
            Utc::now().timestamp(),
        );
        db.insert_file(&entry).unwrap();
        entry
    }

    // 生成有效的文件ID策略
    fn valid_file_id_strategy() -> impl Strategy<Value = String> {
        "[a-zA-Z0-9-]{8,36}"
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        /// Feature: cloud-box, Property 7: Share ID Uniqueness
        /// *For any* number of share links created, all share IDs SHALL be unique
        /// and cryptographically secure (minimum 21 characters using nanoid).
        /// **Validates: Requirements 3.1**
        #[test]
        fn test_share_id_uniqueness(count in 10usize..50usize) {
            let (service, db) = create_test_service();
            let file = create_test_file(&db, &uuid::Uuid::new_v4().to_string());

            let mut ids = HashSet::new();
            let options = ShareOptions::default();

            for _ in 0..count {
                let share = service.create_share(&file.id, options.clone()).unwrap();
                
                // 验证ID长度为21字符
                prop_assert_eq!(share.id.len(), 21, "分享ID长度应为21字符");
                
                // 验证ID唯一性
                prop_assert!(
                    ids.insert(share.id.clone()),
                    "生成了重复的分享ID: {}",
                    share.id
                );
            }
        }

        /// Feature: cloud-box, Property 7: Share ID Uniqueness
        /// *For any* generated share ID, it SHALL be cryptographically secure
        /// (using nanoid alphabet: A-Za-z0-9_-).
        /// **Validates: Requirements 3.1**
        #[test]
        fn test_share_id_format(_seed in any::<u64>()) {
            let id = ShareService::generate_share_id();
            
            // 验证长度
            prop_assert_eq!(id.len(), 21, "分享ID长度应为21字符");
            
            // 验证字符集 (nanoid默认使用 A-Za-z0-9_-)
            for c in id.chars() {
                prop_assert!(
                    c.is_ascii_alphanumeric() || c == '_' || c == '-',
                    "分享ID包含无效字符: {}",
                    c
                );
            }
        }

        /// Feature: cloud-box, Property 8: Share Expiration Enforcement
        /// *For any* share link with an expiration time set, accessing the share
        /// after the expiration time SHALL return an error indicating the link has expired.
        /// **Validates: Requirements 3.3**
        #[test]
        fn test_share_expiration_enforcement(expires_in in 1u64..100u64) {
            let (service, db) = create_test_service();
            let file = create_test_file(&db, &uuid::Uuid::new_v4().to_string());

            // 创建一个已经过期的分享(过期时间设为过去)
            let share_id = nanoid::nanoid!(21);
            let now = Utc::now().timestamp();
            let expired_share = ShareLink {
                id: share_id.clone(),
                file_id: file.id.clone(),
                created_at: now - 1000,
                expires_at: Some(now - (expires_in as i64)), // 已过期
                download_limit: None,
                download_count: 0,
                active: true,
            };
            db.insert_share(&expired_share).unwrap();

            // 验证访问过期分享返回错误
            let result = service.validate_share(&share_id);
            prop_assert!(
                matches!(result, Err(ShareError::ShareExpired)),
                "过期分享应返回ShareExpired错误"
            );
        }

        /// Feature: cloud-box, Property 8: Share Expiration Enforcement
        /// *For any* share link with an expiration time in the future,
        /// accessing the share SHALL succeed.
        /// **Validates: Requirements 3.3**
        #[test]
        fn test_share_not_expired_yet(expires_in in 100u64..10000u64) {
            let (service, db) = create_test_service();
            let file = create_test_file(&db, &uuid::Uuid::new_v4().to_string());

            // 创建一个未过期的分享
            let options = ShareOptions {
                expires_in_seconds: Some(expires_in),
                download_limit: None,
            };
            let share = service.create_share(&file.id, options).unwrap();

            // 验证访问未过期分享成功
            let result = service.validate_share(&share.id);
            prop_assert!(result.is_ok(), "未过期分享应该可以访问");
        }

        /// Feature: cloud-box, Property 9: Download Limit Enforcement
        /// *For any* share link with a download limit of N, the first N downloads
        /// SHALL succeed, and any subsequent download attempt SHALL be rejected.
        /// **Validates: Requirements 3.4**
        #[test]
        fn test_download_limit_enforcement(limit in 1u32..20u32) {
            let (service, db) = create_test_service();
            let file = create_test_file(&db, &uuid::Uuid::new_v4().to_string());

            let options = ShareOptions {
                expires_in_seconds: None,
                download_limit: Some(limit),
            };
            let share = service.create_share(&file.id, options).unwrap();

            // 前N次下载应该成功
            for i in 0..limit {
                let result = service.validate_share(&share.id);
                prop_assert!(
                    result.is_ok(),
                    "第{}次下载应该成功(限制为{})",
                    i + 1,
                    limit
                );
                service.increment_download(&share.id).unwrap();
            }

            // 第N+1次下载应该失败
            let result = service.validate_share(&share.id);
            prop_assert!(
                matches!(result, Err(ShareError::DownloadLimitReached)),
                "超过下载限制后应返回DownloadLimitReached错误"
            );
        }

        /// Feature: cloud-box, Property 9: Download Limit Enforcement
        /// *For any* share link without download limit, downloads SHALL always succeed.
        /// **Validates: Requirements 3.4**
        #[test]
        fn test_no_download_limit(download_count in 1u32..100u32) {
            let (service, db) = create_test_service();
            let file = create_test_file(&db, &uuid::Uuid::new_v4().to_string());

            let options = ShareOptions {
                expires_in_seconds: None,
                download_limit: None, // 无限制
            };
            let share = service.create_share(&file.id, options).unwrap();

            // 多次下载都应该成功
            for _ in 0..download_count {
                service.increment_download(&share.id).unwrap();
                let result = service.validate_share(&share.id);
                prop_assert!(result.is_ok(), "无下载限制的分享应该始终可以访问");
            }
        }

        /// Feature: cloud-box, Property 10: Share Revocation
        /// *For any* share link that has been revoked, all subsequent access
        /// attempts SHALL fail with an appropriate error.
        /// **Validates: Requirements 3.5**
        #[test]
        fn test_share_revocation(_seed in any::<u64>()) {
            let (service, db) = create_test_service();
            let file = create_test_file(&db, &uuid::Uuid::new_v4().to_string());

            let options = ShareOptions::default();
            let share = service.create_share(&file.id, options).unwrap();

            // 撤销前应该可以访问
            let result = service.validate_share(&share.id);
            prop_assert!(result.is_ok(), "撤销前分享应该可以访问");

            // 撤销分享
            service.revoke_share(&share.id).unwrap();

            // 撤销后应该返回错误
            let result = service.validate_share(&share.id);
            prop_assert!(
                matches!(result, Err(ShareError::ShareRevoked)),
                "撤销后分享应返回ShareRevoked错误"
            );
        }

        /// Feature: cloud-box, Property 10: Share Revocation
        /// *For any* revoked share, the is_valid method SHALL return false.
        /// **Validates: Requirements 3.5**
        #[test]
        fn test_share_revocation_is_valid(_seed in any::<u64>()) {
            let (service, db) = create_test_service();
            let file = create_test_file(&db, &uuid::Uuid::new_v4().to_string());

            let options = ShareOptions::default();
            let share = service.create_share(&file.id, options).unwrap();

            // 撤销前is_valid应该返回true
            prop_assert!(service.is_valid(&share.id), "撤销前is_valid应返回true");

            // 撤销分享
            service.revoke_share(&share.id).unwrap();

            // 撤销后is_valid应该返回false
            prop_assert!(!service.is_valid(&share.id), "撤销后is_valid应返回false");
        }

        /// Feature: cloud-box, Property 15: Download Count Increment
        /// *For any* successful file download via a share link, the download count
        /// for that share SHALL increase by exactly 1.
        /// **Validates: Requirements 4.6**
        #[test]
        fn test_download_count_increment(increment_times in 1u32..50u32) {
            let (service, db) = create_test_service();
            let file = create_test_file(&db, &uuid::Uuid::new_v4().to_string());

            let options = ShareOptions::default();
            let share = service.create_share(&file.id, options).unwrap();

            // 初始下载计数应为0
            let initial_share = service.get_share(&share.id).unwrap();
            prop_assert_eq!(initial_share.download_count, 0, "初始下载计数应为0");

            // 每次递增后计数应增加1
            for i in 1..=increment_times {
                let new_count = service.increment_download(&share.id).unwrap();
                prop_assert_eq!(
                    new_count,
                    i,
                    "第{}次递增后计数应为{}",
                    i,
                    i
                );

                // 验证数据库中的值也正确
                let updated_share = service.get_share(&share.id).unwrap();
                prop_assert_eq!(
                    updated_share.download_count,
                    i,
                    "数据库中的下载计数应为{}",
                    i
                );
            }
        }

        /// Feature: cloud-box, Property 15: Download Count Increment
        /// *For any* share link, the download count SHALL be monotonically increasing.
        /// **Validates: Requirements 4.6**
        #[test]
        fn test_download_count_monotonic(increment_times in 1u32..30u32) {
            let (service, db) = create_test_service();
            let file = create_test_file(&db, &uuid::Uuid::new_v4().to_string());

            let options = ShareOptions::default();
            let share = service.create_share(&file.id, options).unwrap();

            let mut prev_count = 0u32;
            for _ in 0..increment_times {
                let new_count = service.increment_download(&share.id).unwrap();
                prop_assert!(
                    new_count > prev_count,
                    "下载计数应单调递增: {} > {}",
                    new_count,
                    prev_count
                );
                prev_count = new_count;
            }
        }
    }
}
