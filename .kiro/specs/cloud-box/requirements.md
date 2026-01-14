# Requirements Document

## Introduction

云匣（Cloud Box）是一个高性能跨平台桌面文件共享应用。用户可直接指定本地文件路径进行分享，无需上传文件，下载时直接从原始路径读取文件流式传输。系统优先支持Windows平台，后续扩展至Mac平台。采用Tauri（Rust + Web前端）技术栈构建，以获得更高性能和更小的安装包体积。

## Glossary

- **Cloud_Box_App**: 云匣桌面客户端应用程序
- **File_Registry**: 文件注册模块，负责管理已注册分享的文件路径映射
- **Share_Service**: 分享服务模块，负责生成和管理分享链接
- **File_Server**: 文件服务器，负责根据路径直接流式传输文件
- **Download_Handler**: 下载处理器，负责处理文件下载请求
- **Share_Link**: 分享链接，包含唯一标识符的URL，用于访问共享文件
- **File_Path**: 本地文件的绝对路径
- **User**: 使用云匣应用的用户

## Requirements

### Requirement 1: 文件路径注册

**User Story:** As a user, I want to register local file paths for sharing, so that I can share files without uploading them.

#### Acceptance Criteria

1. WHEN a user selects files through the file picker or drag-and-drop, THE File_Registry SHALL register the file paths without copying the files
2. WHEN a user pastes a file path directly, THE File_Registry SHALL validate the path exists and register it
3. WHEN a file path is registered, THE File_Registry SHALL store only the path reference and file metadata (name, size, modification time)
4. IF a registered file path no longer exists, THEN THE File_Registry SHALL mark the entry as unavailable
5. WHEN registering a file, THE Cloud_Box_App SHALL display the file information immediately without any upload delay

### Requirement 2: 文件管理

**User Story:** As a user, I want to manage my registered files, so that I can organize and control my shared content.

#### Acceptance Criteria

1. WHEN the application starts, THE File_Registry SHALL display a list of all registered files with name, size, path, and share status
2. WHEN a user selects a file entry, THE Cloud_Box_App SHALL display file details including original path, download count, and share link if exists
3. WHEN a user requests to remove a file entry, THE File_Registry SHALL remove the path reference and invalidate any associated share links without deleting the original file
4. WHEN a user searches for files, THE File_Registry SHALL filter the file list based on filename matching the search query
5. WHEN the application starts, THE File_Registry SHALL verify all registered paths still exist and update availability status

### Requirement 3: 分享链接生成

**User Story:** As a user, I want to generate share links for my registered files, so that others can download them.

#### Acceptance Criteria

1. WHEN a user requests to share a file, THE Share_Service SHALL generate a unique share link containing a cryptographically secure identifier
2. WHEN a share link is generated, THE Cloud_Box_App SHALL copy the link to clipboard and display it to the user
3. WHERE a user sets an expiration time, THE Share_Service SHALL create a share link that becomes invalid after the specified duration
4. WHERE a user sets a download limit, THE Share_Service SHALL create a share link that becomes invalid after the specified number of downloads
5. WHEN a user requests to revoke a share link, THE Share_Service SHALL immediately invalidate the link
6. WHEN generating a share link, THE Share_Service SHALL map the secure identifier to the original file path

### Requirement 4: 高性能文件下载

**User Story:** As a recipient, I want to download shared files efficiently, so that I can access large files quickly.

#### Acceptance Criteria

1. WHEN a valid share link is accessed, THE File_Server SHALL stream the file directly from the original path without intermediate copying
2. WHEN serving a file, THE File_Server SHALL support HTTP range requests for resumable downloads
3. IF an expired or invalid share link is accessed, THEN THE Download_Handler SHALL return an appropriate error message
4. IF the original file path is unavailable, THEN THE Download_Handler SHALL return a file not found error
5. IF a share link with download limit is accessed after reaching the limit, THEN THE Download_Handler SHALL reject the download request
6. WHEN a file download completes, THE Share_Service SHALL increment the download count for that share link
7. WHEN serving large files, THE File_Server SHALL use chunked transfer encoding to minimize memory usage

### Requirement 5: 桌面应用打包

**User Story:** As a user, I want to install Cloud Box as a native desktop application, so that I can use it conveniently on my computer.

#### Acceptance Criteria

1. THE Cloud_Box_App SHALL be packaged as an installable executable (.exe) for Windows platform using Tauri
2. THE Cloud_Box_App SHALL be packaged as an installable application (.dmg) for Mac platform using Tauri
3. WHEN the application is installed, THE Cloud_Box_App SHALL create appropriate shortcuts
4. WHEN the application starts, THE Cloud_Box_App SHALL display a system tray icon for quick access
5. THE Cloud_Box_App SHALL have an installation package size under 10MB

### Requirement 6: 本地文件服务器

**User Story:** As a user, I want the application to run a high-performance local server, so that share links can be accessed by others on the network.

#### Acceptance Criteria

1. WHEN the application starts, THE File_Server SHALL start a local HTTP server on a configurable port
2. WHEN the local server starts, THE Cloud_Box_App SHALL display the server address and port to the user
3. IF the configured port is unavailable, THEN THE File_Server SHALL automatically select an available port
4. WHEN the application closes, THE File_Server SHALL gracefully shutdown the local server
5. THE File_Server SHALL handle multiple concurrent download requests efficiently
6. WHEN serving files, THE File_Server SHALL set appropriate Content-Type and Content-Disposition headers

### Requirement 7: 数据持久化

**User Story:** As a user, I want my file registrations and settings to persist between sessions, so that I don't lose my configuration.

#### Acceptance Criteria

1. WHEN a file path is registered, THE File_Registry SHALL persist the path and metadata to a local database
2. WHEN the application starts, THE File_Registry SHALL load file path mappings from the local database
3. WHEN share link metadata changes, THE Share_Service SHALL persist the changes to the local database immediately
4. THE File_Registry SHALL store file metadata and share information using SQLite database
5. WHEN serializing file metadata to database, THE File_Registry SHALL encode data as JSON
6. WHEN deserializing file metadata from database, THE File_Registry SHALL parse JSON back to structured objects

