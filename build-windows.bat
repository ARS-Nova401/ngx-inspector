@echo off
setlocal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build-windows.ps1"
if %ERRORLEVEL% neq 0 (
    echo.
    echo Build failed. Make sure Node.js LTS and Rust are installed:
    echo   winget install OpenJS.NodeJS.LTS
    echo   winget install Rustlang.Rustup
    pause
    exit /b %ERRORLEVEL%
)
echo.
pause
