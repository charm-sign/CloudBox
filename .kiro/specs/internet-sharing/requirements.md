# Requirements Document

## Introduction

云匣互联网分享功能扩展。在现有局域网分享基础上，增加 Cloudflare Tunnel 和 Tailscale 两种互联网分享方式，让用户可以将文件分享给任何地方的人下载。

## Glossary

- **Cloud_Box_App**: 云匣桌面客户端应用程序
- **Cloudflare_Tunnel**: Cloudflare 提供的免费隧道服务，可将本地服务暴露到公网
- **Tailscale_Network**: 基于 WireGuard 的虚拟局域网服务
- **Share_Mode**: 分享模式，包括局域网、Cloudflare Tunnel、Tailscale 三种
- **Tunnel_Service**: 隧道服务模块，负责管理 Cloudflare Tunnel 连接
- **User**: 使用云匣应用的用户

## Requirements

### Requirement 1: Cloudflare Tunnel 集成

**User Story:** As a user, I want to share files via Cloudflare Tunnel, so that anyone on the internet can download without installing any software.

#### Acceptance Criteria

1. WHEN a user enables Cloudflare Tunnel mode, THE Tunnel_Service SHALL create a secure tunnel to Cloudflare's network
2. WHEN the tunnel is established, THE Cloud_Box_App SHALL display a public URL (e.g., https://xxx.trycloudflare.com)
3. WHEN a share link is created in Tunnel mode, THE Share_Service SHALL generate a URL using the Cloudflare domain
4. IF the tunnel connection fails, THEN THE Cloud_Box_App SHALL display an error message and offer retry option
5. WHEN the user disables Tunnel mode, THE Tunnel_Service SHALL gracefully close the tunnel connection
6. THE Tunnel_Service SHALL automatically reconnect if the tunnel connection is interrupted

### Requirement 2: Tailscale 网络集成

**User Story:** As a user, I want to share files via Tailscale network, so that I can securely share with other Tailscale users at high speed.

#### Acceptance Criteria

1. WHEN the application starts, THE Cloud_Box_App SHALL detect if Tailscale is installed and connected
2. WHEN Tailscale is detected, THE Cloud_Box_App SHALL retrieve the Tailscale IP address
3. WHEN a user selects Tailscale share mode, THE Share_Service SHALL generate a URL using the Tailscale IP
4. IF Tailscale is not installed or not connected, THEN THE Cloud_Box_App SHALL display a message with installation instructions
5. WHEN displaying Tailscale share option, THE Cloud_Box_App SHALL show the current Tailscale network status

### Requirement 3: 分享模式选择界面

**User Story:** As a user, I want to choose between different sharing modes, so that I can select the best option for my situation.

#### Acceptance Criteria

1. WHEN a user clicks share button, THE Cloud_Box_App SHALL display a dialog with three sharing mode tabs
2. THE Cloud_Box_App SHALL display "局域网" tab showing local network URL
3. THE Cloud_Box_App SHALL display "公网分享" tab for Cloudflare Tunnel with enable/disable toggle
4. THE Cloud_Box_App SHALL display "Tailscale" tab showing Tailscale network status and URL
5. WHEN a share URL is displayed, THE Cloud_Box_App SHALL provide a copy button for each URL
6. THE Cloud_Box_App SHALL remember the user's last selected sharing mode

### Requirement 4: 隧道状态管理

**User Story:** As a user, I want to see the tunnel connection status, so that I know if my files are accessible from the internet.

#### Acceptance Criteria

1. WHEN Cloudflare Tunnel is active, THE Cloud_Box_App SHALL display a status indicator in the main interface
2. THE Cloud_Box_App SHALL show the public URL when tunnel is connected
3. WHEN the tunnel status changes, THE Cloud_Box_App SHALL update the UI immediately
4. THE Cloud_Box_App SHALL persist tunnel settings between application restarts
5. IF the user enables "auto-start tunnel", THEN THE Tunnel_Service SHALL automatically establish tunnel on application start
