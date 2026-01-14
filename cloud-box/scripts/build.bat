@echo off
REM 云匣 - 打包脚本
REM 构建生产版本并生成安装包

cd /d "%~dp0.."
echo 正在构建云匣...
echo.

REM 构建前端
echo [1/2] 构建前端...
call npm run build
if %errorlevel% neq 0 (
    echo 前端构建失败!
    pause
    exit /b 1
)

REM 构建 Tauri 应用
echo [2/2] 构建 Tauri 应用...
call npm run tauri build

if %errorlevel% neq 0 (
    echo Tauri 构建失败!
    pause
    exit /b 1
)

echo.
echo ========================================
echo 构建完成!
echo 可执行文件: src-tauri\target\release\cloud-box.exe
echo 安装包目录: src-tauri\target\release\bundle\
echo ========================================
pause
