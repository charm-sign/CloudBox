# Implementation Plan: 云匣 (Cloud Box)

## Overview

基于Tauri 2.x框架实现云匣文件共享应用。采用增量开发方式，从核心数据层开始，逐步构建文件注册、分享服务、HTTP服务器，最后完成前端界面和打包配置。

## Tasks

- [x] 1. 项目初始化和基础架构
  - [x] 1.1 创建Tauri项目结构
    - 使用 `npm create tauri-app@latest` 初始化项目
    - 配置React + TypeScript前端
    - 添加Tailwind CSS
    - _Requirements: 5.1, 5.2_
  - [x] 1.2 配置Rust依赖
    - 添加 rusqlite, serde, nanoid, actix-web, tokio 等依赖
    - 配置 Cargo.toml
    - _Requirements: 7.4_
  - [x] 1.3 定义核心数据结构
    - 实现 FileEntry, ShareLink, ShareOptions 结构体
    - 添加 serde 序列化支持
    - _Requirements: 1.3, 3.1_
  - [x] 1.4 编写JSON序列化round-trip属性测试
    - **Property 19: JSON Serialization Round-Trip**
    - **Validates: Requirements 7.5**

- [x] 2. 数据库层实现
  - [x] 2.1 实现数据库初始化
    - 创建 SQLite 数据库连接
    - 实现表结构创建 (files, shares, settings)
    - _Requirements: 7.4_
  - [x] 2.2 实现文件表CRUD操作
    - insert_file, get_file, list_files, delete_file, update_availability
    - _Requirements: 7.1, 7.2_
  - [x] 2.3 实现分享表CRUD操作
    - insert_share, get_share, update_share, delete_shares_by_file
    - _Requirements: 7.3_
  - [x] 2.4 编写文件持久化round-trip属性测试
    - **Property 17: File Registration Persistence Round-Trip**
    - **Validates: Requirements 7.1**
  - [x] 2.5 编写分享持久化属性测试
    - **Property 18: Share Persistence**
    - **Validates: Requirements 7.3**

- [x] 3. Checkpoint - 数据层验证
  - 确保所有测试通过，如有问题请询问用户

- [x] 4. File Registry 模块实现
  - [x] 4.1 实现文件注册功能
    - 验证路径存在性
    - 提取文件元数据 (name, size, modified_at)
    - 存储路径引用到数据库
    - _Requirements: 1.1, 1.2, 1.3_
  - [x] 4.2 编写路径验证和元数据提取属性测试
    - **Property 2: Path Validation and Metadata Extraction**
    - **Validates: Requirements 1.2, 1.3**
  - [x] 4.3 实现文件移除功能
    - 从数据库删除文件记录
    - 级联删除关联的分享链接
    - 不删除原始文件
    - _Requirements: 2.3_
  - [x] 4.4 编写文件移除保留原文件属性测试
    - **Property 4: File Removal Preserves Original**
    - **Validates: Requirements 2.3**
  - [x] 4.5 实现文件搜索功能
    - 按文件名模糊匹配
    - 返回匹配的文件列表
    - _Requirements: 2.4_
  - [x] 4.6 编写搜索返回匹配文件名属性测试
    - **Property 5: Search Returns Matching Filenames**
    - **Validates: Requirements 2.4**
  - [x] 4.7 实现可用性检查功能
    - 检查单个文件路径是否存在
    - 批量刷新所有文件可用性状态
    - _Requirements: 1.4, 2.5_
  - [x] 4.8 编写可用性检测属性测试
    - **Property 3: Unavailable File Detection**
    - **Property 6: Availability Verification Consistency**
    - **Validates: Requirements 1.4, 2.5**

- [x] 5. Share Service 模块实现
  - [x] 5.1 实现分享链接生成
    - 使用 nanoid 生成安全标识符
    - 支持过期时间和下载限制选项
    - 存储分享记录到数据库
    - _Requirements: 3.1, 3.3, 3.4, 3.6_
  - [x] 5.2 编写分享ID唯一性属性测试
    - **Property 7: Share ID Uniqueness**
    - **Validates: Requirements 3.1**
  - [x] 5.3 实现分享有效性验证
    - 检查过期时间
    - 检查下载次数限制
    - 检查是否已撤销
    - _Requirements: 3.3, 3.4, 3.5_
  - [x] 5.4 编写分享过期和下载限制属性测试
    - **Property 8: Share Expiration Enforcement**
    - **Property 9: Download Limit Enforcement**
    - **Validates: Requirements 3.3, 3.4**
  - [x] 5.5 实现分享撤销功能
    - 将分享标记为inactive
    - _Requirements: 3.5_
  - [x] 5.6 编写分享撤销属性测试
    - **Property 10: Share Revocation**
    - **Validates: Requirements 3.5**
  - [x] 5.7 实现下载计数功能
    - 下载完成后递增计数
    - _Requirements: 4.6_
  - [x] 5.8 编写下载计数递增属性测试
    - **Property 15: Download Count Increment**
    - **Validates: Requirements 4.6**

- [x] 6. Checkpoint - 核心服务验证
  - 确保所有测试通过，如有问题请询问用户

- [-] 7. File Server 模块实现
  - [x] 7.1 实现HTTP服务器启动
    - 使用 actix-web 创建服务器
    - 支持配置端口
    - 端口占用时自动选择可用端口
    - _Requirements: 6.1, 6.3_
  - [x] 7.2 实现文件下载端点
    - GET /d/{share_id} 路由
    - 验证分享有效性
    - 流式传输文件内容
    - _Requirements: 4.1, 4.3, 4.4_
  - [x] 7.3 编写分享-文件映射正确性属性测试
    - **Property 11: Share-to-File Mapping Correctness**
    - **Validates: Requirements 3.6, 4.1**
  - [x] 7.4 实现HTTP Range请求支持
    - 解析Range头
    - 返回部分内容 (206 Partial Content)
    - _Requirements: 4.2_
  - [x] 7.5 编写Range请求正确性属性测试
    - **Property 12: HTTP Range Request Correctness**
    - **Validates: Requirements 4.2**
  - [x] 7.6 实现错误响应处理
    - 分享不存在/过期/撤销返回适当错误
    - 文件不可用返回404
    - _Requirements: 4.3, 4.4_
  - [x] 7.7 编写错误处理属性测试
    - **Property 13: Invalid Share Error Handling**
    - **Property 14: Missing File Error Handling**
    - **Validates: Requirements 4.3, 4.4**
  - [x] 7.8 实现HTTP响应头设置
    - Content-Type 根据文件类型设置
    - Content-Disposition 包含文件名
    - _Requirements: 6.6_
  - [x] 7.9 编写HTTP头正确性属性测试
    - **Property 16: HTTP Headers Correctness**
    - **Validates: Requirements 6.6**
  - [x] 7.10 实现服务器优雅关闭
    - 应用退出时关闭服务器
    - 释放端口
    - _Requirements: 6.4_

- [x] 8. Checkpoint - 服务器验证
  - 确保所有测试通过，如有问题请询问用户

- [x] 9. Tauri Commands 集成
  - [x] 9.1 实现文件管理命令
    - register_file, remove_file, list_files, search_files
    - _Requirements: 1.1, 1.2, 2.3, 2.4_
  - [x] 9.2 实现分享管理命令
    - create_share, revoke_share, get_file_shares
    - _Requirements: 3.1, 3.5_
  - [x] 9.3 实现服务器状态命令
    - get_server_address, get_server_status
    - _Requirements: 6.2_
  - [x] 9.4 实现应用生命周期管理
    - 启动时初始化数据库和服务器
    - 关闭时清理资源
    - _Requirements: 6.1, 6.4, 7.2_

- [x] 10. 前端界面实现
  - [x] 10.1 实现文件列表组件
    - 显示已注册文件列表
    - 显示文件名、大小、路径、分享状态
    - _Requirements: 2.1_
  - [x] 10.2 实现文件添加功能
    - 文件选择器
    - 拖拽添加
    - 路径粘贴
    - _Requirements: 1.1, 1.2, 1.5_
  - [x] 10.3 实现文件详情面板
    - 显示文件详细信息
    - 显示下载次数和分享链接
    - _Requirements: 2.2_
  - [x] 10.4 实现分享对话框
    - 设置过期时间
    - 设置下载限制
    - 复制链接到剪贴板
    - _Requirements: 3.2, 3.3, 3.4_
  - [x] 10.5 实现搜索功能
    - 搜索输入框
    - 实时过滤文件列表
    - _Requirements: 2.4_
  - [x] 10.6 实现系统托盘
    - 托盘图标
    - 右键菜单
    - _Requirements: 5.4_
  - [x] 10.7 实现服务器状态显示
    - 显示服务器地址和端口
    - _Requirements: 6.2_

- [x] 11. 应用打包配置
  - [x] 11.1 配置Windows打包
    - 配置 tauri.conf.json
    - 设置应用图标
    - 生成 .exe 安装包
    - _Requirements: 5.1, 5.3_
  - [x] 11.2 配置Mac打包
    - 配置 .dmg 生成
    - 设置应用签名 (可选)
    - _Requirements: 5.2_

- [x] 12. Final Checkpoint - 完整功能验证
  - 确保所有测试通过
  - 验证Windows打包成功
  - 如有问题请询问用户

## Notes

- 所有任务均为必选，确保完整的测试覆盖
- 每个任务引用具体需求以确保可追溯性
- Checkpoint任务用于阶段性验证
- 属性测试验证核心正确性属性
- 单元测试验证具体示例和边界情况

