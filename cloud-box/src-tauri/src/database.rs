//! 数据库层实现
//!
//! 使用SQLite存储文件元数据和分享链接信息

use crate::errors::{RegistryError, ShareError};
use crate::models::{FileEntry, ShareLink};
use parking_lot::Mutex;
use rusqlite::{params, Connection, Result as SqliteResult};
use std::path::Path;
use std::sync::Arc;

/// 数据库管理器
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    /// 创建新的数据库连接
    pub fn new(db_path: &Path) -> Result<Self, RegistryError> {
        // 确保父目录存在
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(db_path)
            .map_err(|e| RegistryError::DatabaseError(e.to_string()))?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };

        db.init_tables()?;
        Ok(db)
    }

    /// 创建内存数据库(用于测试)
    pub fn new_in_memory() -> Result<Self, RegistryError> {
        let conn = Connection::open_in_memory()
            .map_err(|e| RegistryError::DatabaseError(e.to_string()))?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };

        db.init_tables()?;
        Ok(db)
    }

    /// 初始化数据库表
    fn init_tables(&self) -> Result<(), RegistryError> {
        let conn = self.conn.lock();

        // 创建文件表
        conn.execute(
            "CREATE TABLE IF NOT EXISTS files (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                path TEXT NOT NULL UNIQUE,
                size INTEGER NOT NULL,
                modified_at INTEGER NOT NULL,
                created_at INTEGER NOT NULL,
                available INTEGER NOT NULL DEFAULT 1
            )",
            [],
        )?;

        // 创建分享表
        conn.execute(
            "CREATE TABLE IF NOT EXISTS shares (
                id TEXT PRIMARY KEY,
                file_id TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                expires_at INTEGER,
                download_limit INTEGER,
                download_count INTEGER NOT NULL DEFAULT 0,
                active INTEGER NOT NULL DEFAULT 1,
                FOREIGN KEY (file_id) REFERENCES files(id) ON DELETE CASCADE
            )",
            [],
        )?;

        // 创建设置表
        conn.execute(
            "CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )",
            [],
        )?;

        // 创建索引
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_files_name ON files(name)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_shares_file_id ON shares(file_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_shares_active ON shares(active)",
            [],
        )?;

        // 启用外键约束
        conn.execute("PRAGMA foreign_keys = ON", [])?;

        Ok(())
    }


    // ==================== 文件操作 ====================

    /// 插入文件记录
    pub fn insert_file(&self, entry: &FileEntry) -> Result<(), RegistryError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO files (id, name, path, size, modified_at, created_at, available)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                entry.id,
                entry.name,
                entry.path,
                entry.size as i64,
                entry.modified_at,
                entry.created_at,
                entry.available as i32
            ],
        ).map_err(|e| {
            if e.to_string().contains("UNIQUE constraint failed") {
                RegistryError::PathAlreadyExists(entry.path.clone())
            } else {
                RegistryError::DatabaseError(e.to_string())
            }
        })?;
        Ok(())
    }

    /// 获取单个文件记录
    pub fn get_file(&self, id: &str) -> Result<FileEntry, RegistryError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, path, size, modified_at, created_at, available
             FROM files WHERE id = ?1"
        )?;

        stmt.query_row(params![id], |row| {
            Ok(FileEntry {
                id: row.get(0)?,
                name: row.get(1)?,
                path: row.get(2)?,
                size: row.get::<_, i64>(3)? as u64,
                modified_at: row.get(4)?,
                created_at: row.get(5)?,
                available: row.get::<_, i32>(6)? != 0,
            })
        }).map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => RegistryError::EntryNotFound(id.to_string()),
            _ => RegistryError::DatabaseError(e.to_string()),
        })
    }

    /// 获取所有文件记录
    pub fn list_files(&self) -> Result<Vec<FileEntry>, RegistryError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, path, size, modified_at, created_at, available
             FROM files ORDER BY created_at DESC"
        )?;

        let files = stmt.query_map([], |row| {
            Ok(FileEntry {
                id: row.get(0)?,
                name: row.get(1)?,
                path: row.get(2)?,
                size: row.get::<_, i64>(3)? as u64,
                modified_at: row.get(4)?,
                created_at: row.get(5)?,
                available: row.get::<_, i32>(6)? != 0,
            })
        })?.collect::<SqliteResult<Vec<_>>>()?;

        Ok(files)
    }

    /// 搜索文件(按文件名模糊匹配)
    pub fn search_files(&self, query: &str) -> Result<Vec<FileEntry>, RegistryError> {
        let conn = self.conn.lock();
        let pattern = format!("%{}%", query);
        let mut stmt = conn.prepare(
            "SELECT id, name, path, size, modified_at, created_at, available
             FROM files WHERE name LIKE ?1 COLLATE NOCASE ORDER BY created_at DESC"
        )?;

        let files = stmt.query_map(params![pattern], |row| {
            Ok(FileEntry {
                id: row.get(0)?,
                name: row.get(1)?,
                path: row.get(2)?,
                size: row.get::<_, i64>(3)? as u64,
                modified_at: row.get(4)?,
                created_at: row.get(5)?,
                available: row.get::<_, i32>(6)? != 0,
            })
        })?.collect::<SqliteResult<Vec<_>>>()?;

        Ok(files)
    }

    /// 删除文件记录(级联删除关联的分享)
    pub fn delete_file(&self, id: &str) -> Result<(), RegistryError> {
        let conn = self.conn.lock();
        
        // 先删除关联的分享
        conn.execute("DELETE FROM shares WHERE file_id = ?1", params![id])?;
        
        // 再删除文件记录
        let affected = conn.execute("DELETE FROM files WHERE id = ?1", params![id])?;
        
        if affected == 0 {
            return Err(RegistryError::EntryNotFound(id.to_string()));
        }
        
        Ok(())
    }

    /// 更新文件可用性状态
    pub fn update_availability(&self, id: &str, available: bool) -> Result<(), RegistryError> {
        let conn = self.conn.lock();
        let affected = conn.execute(
            "UPDATE files SET available = ?1 WHERE id = ?2",
            params![available as i32, id],
        )?;

        if affected == 0 {
            return Err(RegistryError::EntryNotFound(id.to_string()));
        }

        Ok(())
    }

    /// 检查路径是否已注册
    pub fn path_exists(&self, path: &str) -> Result<bool, RegistryError> {
        let conn = self.conn.lock();
        let count: i32 = conn.query_row(
            "SELECT COUNT(*) FROM files WHERE path = ?1",
            params![path],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }


    // ==================== 分享操作 ====================

    /// 插入分享记录
    pub fn insert_share(&self, share: &ShareLink) -> Result<(), ShareError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO shares (id, file_id, created_at, expires_at, download_limit, download_count, active)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                share.id,
                share.file_id,
                share.created_at,
                share.expires_at,
                share.download_limit.map(|v| v as i32),
                share.download_count as i32,
                share.active as i32
            ],
        )?;
        Ok(())
    }

    /// 获取单个分享记录
    pub fn get_share(&self, id: &str) -> Result<ShareLink, ShareError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, file_id, created_at, expires_at, download_limit, download_count, active
             FROM shares WHERE id = ?1"
        )?;

        stmt.query_row(params![id], |row| {
            Ok(ShareLink {
                id: row.get(0)?,
                file_id: row.get(1)?,
                created_at: row.get(2)?,
                expires_at: row.get(3)?,
                download_limit: row.get::<_, Option<i32>>(4)?.map(|v| v as u32),
                download_count: row.get::<_, i32>(5)? as u32,
                active: row.get::<_, i32>(6)? != 0,
            })
        }).map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => ShareError::ShareNotFound(id.to_string()),
            _ => ShareError::DatabaseError(e.to_string()),
        })
    }

    /// 获取文件的所有分享
    pub fn get_shares_by_file(&self, file_id: &str) -> Result<Vec<ShareLink>, ShareError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, file_id, created_at, expires_at, download_limit, download_count, active
             FROM shares WHERE file_id = ?1 ORDER BY created_at DESC"
        )?;

        let shares = stmt.query_map(params![file_id], |row| {
            Ok(ShareLink {
                id: row.get(0)?,
                file_id: row.get(1)?,
                created_at: row.get(2)?,
                expires_at: row.get(3)?,
                download_limit: row.get::<_, Option<i32>>(4)?.map(|v| v as u32),
                download_count: row.get::<_, i32>(5)? as u32,
                active: row.get::<_, i32>(6)? != 0,
            })
        })?.collect::<SqliteResult<Vec<_>>>()?;

        Ok(shares)
    }

    /// 更新分享状态(撤销)
    pub fn update_share_active(&self, id: &str, active: bool) -> Result<(), ShareError> {
        let conn = self.conn.lock();
        let affected = conn.execute(
            "UPDATE shares SET active = ?1 WHERE id = ?2",
            params![active as i32, id],
        )?;

        if affected == 0 {
            return Err(ShareError::ShareNotFound(id.to_string()));
        }

        Ok(())
    }

    /// 增加下载计数
    pub fn increment_download_count(&self, id: &str) -> Result<u32, ShareError> {
        let conn = self.conn.lock();
        
        conn.execute(
            "UPDATE shares SET download_count = download_count + 1 WHERE id = ?1",
            params![id],
        )?;

        let count: i32 = conn.query_row(
            "SELECT download_count FROM shares WHERE id = ?1",
            params![id],
            |row| row.get(0),
        ).map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => ShareError::ShareNotFound(id.to_string()),
            _ => ShareError::DatabaseError(e.to_string()),
        })?;

        Ok(count as u32)
    }

    /// 删除文件的所有分享
    pub fn delete_shares_by_file(&self, file_id: &str) -> Result<usize, ShareError> {
        let conn = self.conn.lock();
        let affected = conn.execute(
            "DELETE FROM shares WHERE file_id = ?1",
            params![file_id],
        )?;
        Ok(affected)
    }
}

// 实现Clone以便在多线程环境中使用
impl Clone for Database {
    fn clone(&self) -> Self {
        Self {
            conn: Arc::clone(&self.conn),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ShareOptions;

    #[test]
    fn test_database_init() {
        let db = Database::new_in_memory().unwrap();
        // 验证表已创建
        let files = db.list_files().unwrap();
        assert!(files.is_empty());
    }

    #[test]
    fn test_file_crud() {
        let db = Database::new_in_memory().unwrap();
        
        let entry = FileEntry::new(
            "test-id".to_string(),
            "test.txt".to_string(),
            "/path/to/test.txt".to_string(),
            1024,
            1234567890,
        );

        // 插入
        db.insert_file(&entry).unwrap();

        // 读取
        let retrieved = db.get_file("test-id").unwrap();
        assert_eq!(retrieved.name, "test.txt");
        assert_eq!(retrieved.size, 1024);

        // 列表
        let files = db.list_files().unwrap();
        assert_eq!(files.len(), 1);

        // 搜索
        let found = db.search_files("test").unwrap();
        assert_eq!(found.len(), 1);

        // 更新可用性
        db.update_availability("test-id", false).unwrap();
        let updated = db.get_file("test-id").unwrap();
        assert!(!updated.available);

        // 删除
        db.delete_file("test-id").unwrap();
        let files = db.list_files().unwrap();
        assert!(files.is_empty());
    }

    #[test]
    fn test_share_crud() {
        let db = Database::new_in_memory().unwrap();

        // 先创建文件
        let entry = FileEntry::new(
            "file-id".to_string(),
            "test.txt".to_string(),
            "/path/to/test.txt".to_string(),
            1024,
            1234567890,
        );
        db.insert_file(&entry).unwrap();

        // 创建分享
        let options = ShareOptions {
            expires_in_seconds: Some(3600),
            download_limit: Some(10),
        };
        let share = ShareLink::new("share-id".to_string(), "file-id".to_string(), &options);
        db.insert_share(&share).unwrap();

        // 读取
        let retrieved = db.get_share("share-id").unwrap();
        assert_eq!(retrieved.file_id, "file-id");
        assert_eq!(retrieved.download_limit, Some(10));

        // 获取文件的分享
        let shares = db.get_shares_by_file("file-id").unwrap();
        assert_eq!(shares.len(), 1);

        // 增加下载计数
        let count = db.increment_download_count("share-id").unwrap();
        assert_eq!(count, 1);

        // 撤销分享
        db.update_share_active("share-id", false).unwrap();
        let updated = db.get_share("share-id").unwrap();
        assert!(!updated.active);
    }

    #[test]
    fn test_duplicate_path() {
        let db = Database::new_in_memory().unwrap();

        let entry1 = FileEntry::new(
            "id1".to_string(),
            "test.txt".to_string(),
            "/same/path.txt".to_string(),
            1024,
            1234567890,
        );
        let entry2 = FileEntry::new(
            "id2".to_string(),
            "test2.txt".to_string(),
            "/same/path.txt".to_string(),
            2048,
            1234567890,
        );

        db.insert_file(&entry1).unwrap();
        let result = db.insert_file(&entry2);
        assert!(matches!(result, Err(RegistryError::PathAlreadyExists(_))));
    }
}


#[cfg(test)]
mod property_tests {
    use super::*;
    use crate::models::ShareOptions;
    use proptest::prelude::*;

    // 生成有效的文件路径策略
    fn valid_path_strategy() -> impl Strategy<Value = String> {
        "[a-zA-Z]:/[a-zA-Z0-9_/]{1,100}\\.[a-z]{1,5}"
    }

    // 生成有效的文件名策略
    fn valid_filename_strategy() -> impl Strategy<Value = String> {
        "[a-zA-Z0-9_-]{1,50}\\.[a-z]{1,5}"
    }

    // 生成有效的ID策略
    fn valid_id_strategy() -> impl Strategy<Value = String> {
        "[a-zA-Z0-9-]{8,36}"
    }

    // 生成FileEntry的策略
    fn file_entry_strategy() -> impl Strategy<Value = FileEntry> {
        (
            valid_id_strategy(),
            valid_filename_strategy(),
            valid_path_strategy(),
            1u64..=1_000_000_000u64,
            0i64..=i64::MAX / 2,
        )
            .prop_map(|(id, name, path, size, modified_at)| {
                FileEntry::new(id, name, path, size, modified_at)
            })
    }

    // 生成ShareLink的策略
    fn share_link_strategy(file_id: String) -> impl Strategy<Value = ShareLink> {
        (
            "[a-zA-Z0-9_-]{21}",
            proptest::option::of(1u64..=86400u64 * 365),
            proptest::option::of(1u32..=1000u32),
        )
            .prop_map(move |(id, expires_in, limit)| {
                let options = ShareOptions {
                    expires_in_seconds: expires_in,
                    download_limit: limit,
                };
                ShareLink::new(id, file_id.clone(), &options)
            })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        /// Feature: cloud-box, Property 17: File Registration Persistence Round-Trip
        /// *For any* file registered with the File_Registry, after application restart,
        /// the file entry SHALL be loaded from the database with identical metadata.
        /// **Validates: Requirements 7.1**
        #[test]
        fn test_file_persistence_roundtrip(entry in file_entry_strategy()) {
            let db = Database::new_in_memory().unwrap();
            
            // 插入文件
            db.insert_file(&entry).unwrap();
            
            // 从数据库读取
            let retrieved = db.get_file(&entry.id).unwrap();
            
            // 验证所有字段一致
            prop_assert_eq!(entry.id, retrieved.id);
            prop_assert_eq!(entry.name, retrieved.name);
            prop_assert_eq!(entry.path, retrieved.path);
            prop_assert_eq!(entry.size, retrieved.size);
            prop_assert_eq!(entry.modified_at, retrieved.modified_at);
            prop_assert_eq!(entry.created_at, retrieved.created_at);
            prop_assert_eq!(entry.available, retrieved.available);
        }

        /// Feature: cloud-box, Property 17: File Registration Persistence Round-Trip
        /// *For any* file registered, listing files SHALL include that file with identical metadata.
        /// **Validates: Requirements 7.1**
        #[test]
        fn test_file_list_contains_inserted(entry in file_entry_strategy()) {
            let db = Database::new_in_memory().unwrap();
            
            db.insert_file(&entry).unwrap();
            
            let files = db.list_files().unwrap();
            
            prop_assert_eq!(files.len(), 1);
            prop_assert_eq!(&files[0].id, &entry.id);
            prop_assert_eq!(&files[0].name, &entry.name);
            prop_assert_eq!(&files[0].path, &entry.path);
        }

        /// Feature: cloud-box, Property 18: Share Persistence
        /// *For any* share link created or modified, the changes SHALL be persisted to the database,
        /// and after application restart, the share SHALL have the same state.
        /// **Validates: Requirements 7.3**
        #[test]
        fn test_share_persistence_roundtrip(
            (file_entry, share_id, expires_in, limit) in (
                file_entry_strategy(),
                "[a-zA-Z0-9_-]{21}",
                proptest::option::of(1u64..=86400u64 * 30),
                proptest::option::of(1u32..=100u32),
            )
        ) {
            let db = Database::new_in_memory().unwrap();
            
            // 先插入文件
            db.insert_file(&file_entry).unwrap();
            
            // 创建分享
            let options = ShareOptions {
                expires_in_seconds: expires_in,
                download_limit: limit,
            };
            let share = ShareLink::new(share_id, file_entry.id.clone(), &options);
            
            // 插入分享
            db.insert_share(&share).unwrap();
            
            // 从数据库读取
            let retrieved = db.get_share(&share.id).unwrap();
            
            // 验证所有字段一致
            prop_assert_eq!(&share.id, &retrieved.id);
            prop_assert_eq!(&share.file_id, &retrieved.file_id);
            prop_assert_eq!(share.created_at, retrieved.created_at);
            prop_assert_eq!(share.expires_at, retrieved.expires_at);
            prop_assert_eq!(share.download_limit, retrieved.download_limit);
            prop_assert_eq!(share.download_count, retrieved.download_count);
            prop_assert_eq!(share.active, retrieved.active);
        }

        /// Feature: cloud-box, Property 18: Share Persistence
        /// *For any* share modification (download count increment), the change SHALL persist.
        /// **Validates: Requirements 7.3**
        #[test]
        fn test_share_modification_persists(
            (file_entry, share_id) in (
                file_entry_strategy(),
                "[a-zA-Z0-9_-]{21}",
            )
        ) {
            let db = Database::new_in_memory().unwrap();
            
            db.insert_file(&file_entry).unwrap();
            
            let options = ShareOptions::default();
            let share = ShareLink::new(share_id, file_entry.id.clone(), &options);
            db.insert_share(&share).unwrap();
            
            // 增加下载计数
            let new_count = db.increment_download_count(&share.id).unwrap();
            prop_assert_eq!(new_count, 1);
            
            // 验证持久化
            let retrieved = db.get_share(&share.id).unwrap();
            prop_assert_eq!(retrieved.download_count, 1);
            
            // 撤销分享
            db.update_share_active(&share.id, false).unwrap();
            
            // 验证撤销持久化
            let retrieved = db.get_share(&share.id).unwrap();
            prop_assert!(!retrieved.active);
        }
    }
}
