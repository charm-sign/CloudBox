@echo off
REM 云匣 - 运行已构建的应用
REM 直接运行 release 版本

cd /d "%~dp0.."
set EXE_PATH=src-tauri\target\release\cloud-box.exe

if not exist "%EXE_PATH%" (
    echo 未找到可执行文件，请先运行 build.bat 构建应用
    pause
    exit /b 1
)

echo 正在启动云匣...
start "" "%EXE_PATH%"
