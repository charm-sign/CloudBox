@echo off
REM 云匣 - 开发模式启动脚本
REM 启动前端开发服务器和 Tauri 应用

cd /d "%~dp0.."
echo 正在启动云匣开发模式...
npm run tauri dev
