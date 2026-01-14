@echo off
REM 云匣 - 运行测试脚本
REM 运行所有 Rust 测试

cd /d "%~dp0..\src-tauri"
echo 正在运行测试...
echo.
cargo test --all
echo.
pause
