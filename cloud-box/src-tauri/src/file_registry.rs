//! 文件注册模块
//!
//! 负责管理文件路径注册和元数据，不复制文件，只存储路径引用

use crate::database::Database;
use crate::errors::RegistryError;
use crate::models::FileEntry;
use std::fs;
use std::path::Path;

/// 文件注册管理器
pub struct FileRegistry {
    db: Database,
}

impl FileRegistry {
    /// 创建新的文件注册管理器
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// 注册文件路径
    /// 
    /// 验证路径存在性，提取文件元数据，存储到数据库
    /// 不复制文件，只存储路径引用
    pub fn register_file(&self, path: &str) -> Result<FileEntry, RegistryError> {
        let path_obj = Path::new(path);

        // 验证路径存在
        if !path_obj.exists() {
            return Err(RegistryError::FileNotFound(path.to_string()));
        }

        // 验证是文件而非目录
        if !path_obj.is_file() {
            return Err(RegistryError::InvalidPath(format!(
                "路径不是文件: {}",
                path
            )));
        }

        // 获取规范化的绝对路径
        let canonical_path = path_obj
            .canonicalize()
            .map_err(|e| RegistryError::IoError(e))?;
        let mut canonical_str = canonical_path.to_string_lossy().to_string();
        
        // Windows 上移除扩展路径前缀 \\?\
        if canonical_str.starts_with(r"\\?\") {
            canonical_str = canonical_str[4..].to_string();
        }

        // 检查路径是否已注册
        if self.db.path_exists(&canonical_str)? {
            return Err(RegistryError::PathAlreadyExists(canonical_str));
        }

        // 提取文件元数据
        let metadata = fs::metadata(&canonical_path)?;
        let file_name = path_obj
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        let size = metadata.len();
        let modified_at = metadata
            .modified()
            .map(|t| {
                t.duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0)
            })
            .unwrap_or(0);

        // 生成唯一ID
        let id = uuid::Uuid::new_v4().to_string();

        // 创建文件条目
        let entry = FileEntry::new(id, file_name, canonical_str, size, modified_at);

        // 存储到数据库
        self.db.insert_file(&entry)?;

        Ok(entry)
    }

    /// 移除文件注册(不删除原始文件)
    pub fn remove_file(&self, id: &str) -> Result<(), RegistryError> {
        self.db.delete_file(id)
    }

    /// 获取单个文件信息
    pub fn get_file(&self, id: &str) -> Result<FileEntry, RegistryError> {
        self.db.get_file(id)
    }

    /// 获取所有已注册文件
    pub fn list_files(&self) -> Result<Vec<FileEntry>, RegistryError> {
        self.db.list_files()
    }

    /// 搜索文件(按文件名模糊匹配)
    pub fn search_files(&self, query: &str) -> Result<Vec<FileEntry>, RegistryError> {
        self.db.search_files(query)
    }

    /// 检查单个文件的可用性
    pub fn check_availability(&self, id: &str) -> Result<bool, RegistryError> {
        let entry = self.db.get_file(id)?;
        let available = Path::new(&entry.path).exists();

        // 如果状态变化，更新数据库
        if available != entry.available {
            self.db.update_availability(id, available)?;
        }

        Ok(available)
    }

    /// 刷新所有文件的可用性状态
    pub fn refresh_all_availability(&self) -> Result<Vec<(String, bool)>, RegistryError> {
        let files = self.db.list_files()?;
        let mut results = Vec::new();

        for file in files {
            let available = Path::new(&file.path).exists();
            if available != file.available {
                self.db.update_availability(&file.id, available)?;
            }
            results.push((file.id, available));
        }

        Ok(results)
    }

    /// 验证路径是否有效(存在且是文件)
    pub fn validate_path(path: &str) -> Result<bool, RegistryError> {
        let path_obj = Path::new(path);
        Ok(path_obj.exists() && path_obj.is_file())
    }

    /// 获取文件元数据(不注册)
    pub fn get_file_metadata(path: &str) -> Result<(String, u64, i64), RegistryError> {
        let path_obj = Path::new(path);

        if !path_obj.exists() {
            return Err(RegistryError::FileNotFound(path.to_string()));
        }

        if !path_obj.is_file() {
            return Err(RegistryError::InvalidPath(format!(
                "路径不是文件: {}",
                path
            )));
        }

        let metadata = fs::metadata(path_obj)?;
        let file_name = path_obj
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        let size = metadata.len();
        let modified_at = metadata
            .modified()
            .map(|t| {
                t.duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0)
            })
            .unwrap_or(0);

        Ok((file_name, size, modified_at))
    }
}

impl Clone for FileRegistry {
    fn clone(&self) -> Self {
        Self {
            db: self.db.clone(),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    fn create_test_registry() -> FileRegistry {
        let db = Database::new_in_memory().unwrap();
        FileRegistry::new(db)
    }

    #[test]
    fn test_register_file() {
        let registry = create_test_registry();

        // 创建临时文件
        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path().to_string_lossy().to_string();

        // 注册文件
        let entry = registry.register_file(&path).unwrap();

        assert!(!entry.id.is_empty());
        assert!(entry.available);
        assert!(entry.size >= 0);
    }

    #[test]
    fn test_register_nonexistent_file() {
        let registry = create_test_registry();

        let result = registry.register_file("/nonexistent/path/file.txt");
        assert!(matches!(result, Err(RegistryError::FileNotFound(_))));
    }

    #[test]
    fn test_register_duplicate_path() {
        let registry = create_test_registry();

        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path().to_string_lossy().to_string();

        // 第一次注册成功
        registry.register_file(&path).unwrap();

        // 第二次注册应该失败
        let result = registry.register_file(&path);
        assert!(matches!(result, Err(RegistryError::PathAlreadyExists(_))));
    }

    #[test]
    fn test_remove_file() {
        let registry = create_test_registry();

        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path().to_string_lossy().to_string();

        let entry = registry.register_file(&path).unwrap();

        // 移除注册
        registry.remove_file(&entry.id).unwrap();

        // 验证已移除
        let result = registry.get_file(&entry.id);
        assert!(matches!(result, Err(RegistryError::EntryNotFound(_))));

        // 验证原始文件仍然存在
        assert!(Path::new(&path).exists());
    }

    #[test]
    fn test_search_files() {
        let registry = create_test_registry();

        // 创建多个临时文件
        let temp1 = tempfile::Builder::new()
            .prefix("test_search_")
            .suffix(".txt")
            .tempfile()
            .unwrap();
        let temp2 = tempfile::Builder::new()
            .prefix("other_")
            .suffix(".txt")
            .tempfile()
            .unwrap();

        registry
            .register_file(&temp1.path().to_string_lossy())
            .unwrap();
        registry
            .register_file(&temp2.path().to_string_lossy())
            .unwrap();

        // 搜索包含"search"的文件
        let results = registry.search_files("search").unwrap();
        assert_eq!(results.len(), 1);
        assert!(results[0].name.contains("search"));
    }

    #[test]
    fn test_check_availability() {
        let registry = create_test_registry();

        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path().to_string_lossy().to_string();

        let entry = registry.register_file(&path).unwrap();

        // 文件存在时应该可用
        let available = registry.check_availability(&entry.id).unwrap();
        assert!(available);

        // 删除临时文件
        drop(temp_file);

        // 文件不存在时应该不可用
        let available = registry.check_availability(&entry.id).unwrap();
        assert!(!available);

        // 验证数据库中的状态已更新
        let updated_entry = registry.get_file(&entry.id).unwrap();
        assert!(!updated_entry.available);
    }

    #[test]
    fn test_validate_path() {
        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path().to_string_lossy().to_string();

        // 有效路径
        assert!(FileRegistry::validate_path(&path).unwrap());

        // 无效路径
        assert!(!FileRegistry::validate_path("/nonexistent/path").unwrap());
    }

    #[test]
    fn test_get_file_metadata() {
        let temp_file = NamedTempFile::new().unwrap();
        let path = temp_file.path().to_string_lossy().to_string();

        let (name, size, modified_at) = FileRegistry::get_file_metadata(&path).unwrap();

        assert!(!name.is_empty());
        assert!(size >= 0);
        assert!(modified_at > 0);
    }
}


#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn create_test_registry() -> FileRegistry {
        let db = Database::new_in_memory().unwrap();
        FileRegistry::new(db)
    }

    // 生成随机文件内容
    fn random_content_strategy() -> impl Strategy<Value = Vec<u8>> {
        proptest::collection::vec(any::<u8>(), 0..1024)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(10))]

        /// Feature: cloud-box, Property 2: Path Validation and Metadata Extraction
        /// *For any* valid file path, registration SHALL succeed and the stored metadata
        /// (name, size, modification time) SHALL exactly match the actual file properties.
        /// **Validates: Requirements 1.2, 1.3**
        #[test]
        fn test_path_validation_and_metadata(content in random_content_strategy()) {
            let registry = create_test_registry();

            // 创建临时文件并写入内容
            let mut temp_file = NamedTempFile::new().unwrap();
            temp_file.write_all(&content).unwrap();
            temp_file.flush().unwrap();

            let path = temp_file.path().to_string_lossy().to_string();
            let expected_size = content.len() as u64;

            // 注册文件
            let entry = registry.register_file(&path).unwrap();

            // 验证元数据正确
            prop_assert_eq!(entry.size, expected_size);
            prop_assert!(entry.available);
            prop_assert!(!entry.id.is_empty());
            prop_assert!(!entry.name.is_empty());

            // 验证从数据库读取的数据一致
            let retrieved = registry.get_file(&entry.id).unwrap();
            prop_assert_eq!(entry.size, retrieved.size);
            prop_assert_eq!(entry.name, retrieved.name);
        }

        /// Feature: cloud-box, Property 2: Path Validation and Metadata Extraction
        /// *For any* invalid path, registration SHALL fail with an appropriate error.
        /// **Validates: Requirements 1.2**
        #[test]
        fn test_invalid_path_fails(invalid_suffix in "[a-z]{5,20}") {
            let registry = create_test_registry();

            let invalid_path = format!("/nonexistent/path/{}.txt", invalid_suffix);
            let result = registry.register_file(&invalid_path);

            prop_assert!(result.is_err());
            prop_assert!(matches!(result, Err(RegistryError::FileNotFound(_))));
        }

        /// Feature: cloud-box, Property 4: File Removal Preserves Original
        /// *For any* file entry removed from the File_Registry, the original file at the
        /// registered path SHALL still exist.
        /// **Validates: Requirements 2.3**
        #[test]
        fn test_file_removal_preserves_original(content in random_content_strategy()) {
            let registry = create_test_registry();

            // 创建临时文件
            let mut temp_file = NamedTempFile::new().unwrap();
            temp_file.write_all(&content).unwrap();
            temp_file.flush().unwrap();

            let path = temp_file.path().to_string_lossy().to_string();

            // 注册文件
            let entry = registry.register_file(&path).unwrap();

            // 移除注册
            registry.remove_file(&entry.id).unwrap();

            // 验证原始文件仍然存在
            prop_assert!(std::path::Path::new(&path).exists());

            // 验证注册已被移除
            let result = registry.get_file(&entry.id);
            prop_assert!(result.is_err());
        }

        /// Feature: cloud-box, Property 5: Search Returns Matching Filenames
        /// *For any* search query, all returned file entries SHALL have filenames that
        /// contain the query string (case-insensitive match).
        /// **Validates: Requirements 2.4**
        #[test]
        fn test_search_returns_matching_filenames(
            search_term in "[a-z]{3,8}"
        ) {
            let registry = create_test_registry();

            // 创建包含搜索词的文件
            let matching_file = tempfile::Builder::new()
                .prefix(&format!("match_{}_", search_term))
                .suffix(".txt")
                .tempfile()
                .unwrap();

            // 创建不包含搜索词的文件
            let non_matching_file = tempfile::Builder::new()
                .prefix("other_xyz_")
                .suffix(".txt")
                .tempfile()
                .unwrap();

            registry.register_file(&matching_file.path().to_string_lossy()).unwrap();
            registry.register_file(&non_matching_file.path().to_string_lossy()).unwrap();

            // 搜索
            let results = registry.search_files(&search_term).unwrap();

            // 验证所有结果都包含搜索词(不区分大小写)
            for entry in &results {
                prop_assert!(
                    entry.name.to_lowercase().contains(&search_term.to_lowercase()),
                    "文件名 '{}' 不包含搜索词 '{}'",
                    entry.name,
                    search_term
                );
            }
        }

        /// Feature: cloud-box, Property 3: Unavailable File Detection
        /// *For any* registered file that is subsequently deleted, the File_Registry
        /// SHALL mark the entry as unavailable when availability is checked.
        /// **Validates: Requirements 1.4**
        #[test]
        fn test_unavailable_file_detection(content in random_content_strategy()) {
            let registry = create_test_registry();

            // 创建临时文件
            let temp_file = NamedTempFile::new().unwrap();
            let path = temp_file.path().to_string_lossy().to_string();

            // 注册文件
            let entry = registry.register_file(&path).unwrap();
            prop_assert!(entry.available);

            // 删除文件
            drop(temp_file);

            // 检查可用性
            let available = registry.check_availability(&entry.id).unwrap();
            prop_assert!(!available);

            // 验证数据库中状态已更新
            let updated = registry.get_file(&entry.id).unwrap();
            prop_assert!(!updated.available);
        }

        /// Feature: cloud-box, Property 6: Availability Verification Consistency
        /// *For all* registered files, after availability verification, the `available`
        /// status SHALL accurately reflect whether the file exists at the registered path.
        /// **Validates: Requirements 2.5**
        #[test]
        fn test_availability_verification_consistency(content in random_content_strategy()) {
            let registry = create_test_registry();

            // 创建两个临时文件
            let temp1 = NamedTempFile::new().unwrap();
            let temp2 = NamedTempFile::new().unwrap();

            let path1 = temp1.path().to_string_lossy().to_string();
            let path2 = temp2.path().to_string_lossy().to_string();

            let entry1 = registry.register_file(&path1).unwrap();
            let entry2 = registry.register_file(&path2).unwrap();

            // 删除第一个文件
            drop(temp1);

            // 刷新所有可用性
            let results = registry.refresh_all_availability().unwrap();

            // 验证结果
            for (id, available) in results {
                let entry = registry.get_file(&id).unwrap();
                let actual_exists = std::path::Path::new(&entry.path).exists();
                prop_assert_eq!(available, actual_exists);
                prop_assert_eq!(entry.available, actual_exists);
            }
        }
    }
}
