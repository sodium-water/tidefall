@echo off
setlocal
cd /d "%~dp0"
title Null Reach

set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

where cargo >nul 2>&1
if errorlevel 1 (
    echo Rust is not installed. Installing it with winget...
    winget install --id Rustlang.Rustup -e --accept-source-agreements --accept-package-agreements
    if errorlevel 1 (
        echo.
        echo Automatic install failed. Get Rust from https://rustup.rs then run this again.
        pause
        exit /b 1
    )
    "%USERPROFILE%\.cargo\bin\rustup.exe" default stable
)

echo Building and starting the game. The first build takes a few minutes...
cargo run --release
if errorlevel 1 (
    echo.
    echo The game failed to build or crashed. See the errors above.
    pause
)
