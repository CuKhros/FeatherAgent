@echo off
chcp 65001 >nul
setlocal enabledelayedexpansion
cd /d "%~dp0"
title FeatherAgent Web

echo.
echo  ============================================================
echo    FeatherAgent  .  Web Edition
echo  ============================================================
echo.

rem ============ 1. locate python ============
set "PY="
for %%P in (
    "C:/Users/60518/AppData/Local/Programs/Python/Python312/python.exe"
    "C:/Python312/python.exe"
) do if not defined PY if exist %%P set "PY=%%~P"

if not defined PY (
    for /f "delims=" %%i in ('where python 2^>nul') do (
        if not defined PY set "PY=%%i"
    )
)
if not defined PY (
    echo  [X] Python not found.
    echo.
    echo      Install Python 3.12 from https://www.python.org/downloads/
    echo      Remember to check "Add python.exe to PATH" during setup.
    echo.
    pause
    exit /b 1
)

for /f "tokens=2 delims= " %%v in ('"%PY%" --version 2^>^&1') do set "PYVER=%%v"
echo  [ok] Python %PYVER%
echo       %PY%

rem ============ 2. check dependencies ============
"%PY%" -c "import sys; sys.exit(0 if sys.version_info >= (3,10) else 1)" 2>nul
if errorlevel 1 (
    echo  [X] Python 3.10 or newer is required. Found %PYVER%.
    echo.
    pause
    exit /b 1
)

"%PY%" -c "import json,urllib.request,http.server" 2>nul
if errorlevel 1 (
    echo  [X] Standard library incomplete. Reinstall Python.
    pause
    exit /b 1
)
echo  [ok] standard library

rem optional deps for knowledge base
"%PY%" -c "import lancedb" 2>nul
if errorlevel 1 (
    echo  [!] lancedb not installed - KB tab will be disabled.
    echo      Install with: "%PY%" -m pip install -r requirements.txt
) else (
    echo  [ok] lancedb
)

rem ============ 3. config ============
if not exist "config.json" (
    if exist "config.example.json" (
        copy /y "config.example.json" "config.json" >nul
        echo  [ok] config.json created from example
    )
) else (
    echo  [ok] config.json
)

rem ============ 4. ollama ============
curl -s -m 3 http://127.0.0.1:11434/api/tags >nul 2>&1
if errorlevel 1 (
    echo.
    echo  [!] Ollama is not responding on 127.0.0.1:11434
    echo.
    echo      The UI will start, but sending messages will fail.
    echo      Start Ollama ^(desktop shortcut^), wait for the tray icon,
    echo      then refresh the page.
    echo.
) else (
    echo  [ok] Ollama online
)

rem ============ 5. start ============
set "MODE=%~1"
if /i "%MODE%"=="prod" (
    echo  [i] production mode ^(no file watcher^)
    echo.
    "%PY%" -u -m webapp --port 8800
) else (
    echo  [i] dev mode ^(front-end edits reload automatically^)
    echo      pass "prod" as argument to disable the watcher
    echo.
    "%PY%" -u -m webapp --port 8800 --dev
)

echo.
echo  Server stopped.
pause
