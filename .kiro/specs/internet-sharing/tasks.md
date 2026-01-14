# Implementation Plan: 互联网分享功能

## Overview

为云匣添加 Cloudflare Tunnel 和 Tailscale 两种互联网分享方式，让用户可以将文件分享给任何地方的人。

## Tasks

- [x] 1. Tailscale 集成（简单，先实现）
  - [x] 1.1 实现 Tailscale 状态检测
    - 创建 `tailscale.rs` 模块
    - 执行 `tailscale status --json` 检测状态
    - 解析 JSON 获取连接状态和 IP
    - _Requirements: 2.1, 2.2_
  - [x] 1.2 添加 Tauri 命令
    - `get_tailscale_status` 命令
    - _Requirements: 2.1, 2.2_
  - [x] 1.3 更新分享 URL 生成逻辑
    - 支持根据模式生成不同 URL
    - _Requirements: 2.3_

- [x] 2. Cloudflare Tunnel 集成
  - [x] 2.1 实现 cloudflared 检测和下载
    - 检测 cloudflared 是否已安装
    - 提供下载链接（Windows/Mac）
    - _Requirements: 1.1_
  - [x] 2.2 实现隧道进程管理
    - 创建 `tunnel.rs` 模块
    - 启动 cloudflared 子进程
    - 解析输出获取公网 URL
    - 监控进程状态
    - _Requirements: 1.1, 1.2_
  - [x] 2.3 实现自动重连机制
    - 检测连接断开
    - 自动重试（最多3次）
    - _Requirements: 1.6_
  - [x] 2.4 添加 Tauri 命令
    - `start_tunnel` 命令
    - `stop_tunnel` 命令
    - `get_tunnel_status` 命令
    - _Requirements: 1.1, 1.5_

- [x] 3. 前端界面更新
  - [x] 3.1 重构 ShareDialog 组件
    - 添加三个 Tab：局域网、公网分享、Tailscale
    - 每个 Tab 显示对应的分享链接
    - _Requirements: 3.1, 3.2, 3.3, 3.4_
  - [x] 3.2 实现 Cloudflare Tunnel 控制面板
    - 启用/禁用开关
    - 状态显示（连接中/已连接/错误）
    - 公网 URL 显示和复制
    - _Requirements: 1.2, 4.1, 4.2_
  - [x] 3.3 实现 Tailscale 状态面板
    - 显示安装状态
    - 显示连接状态和 IP
    - 未安装时显示安装指引
    - _Requirements: 2.4, 2.5_
  - [x] 3.4 添加主界面状态指示器
    - 显示当前隧道连接状态
    - 快速访问隧道设置
    - _Requirements: 4.1, 4.2_

- [x] 4. 设置持久化
  - [x] 4.1 保存隧道设置到数据库
    - 自动启动隧道选项
    - 上次使用的分享模式
    - _Requirements: 3.6, 4.4_
  - [x] 4.2 应用启动时恢复设置
    - 如果启用了自动启动，则自动建立隧道
    - _Requirements: 4.5_

- [x] 5. Checkpoint - 功能验证
  - 测试 Tailscale 检测功能
  - 测试 Cloudflare Tunnel 连接
  - 测试跨网络文件下载
  - 如有问题请询问用户

## Notes

- Tailscale 集成较简单，只需检测状态，不需要管理进程
- Cloudflare Tunnel 需要管理 cloudflared 子进程
- 两种方式可以同时启用，用户自由选择
- cloudflared 需要用户自行安装，应用提供下载链接
