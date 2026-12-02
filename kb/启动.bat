@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"
title Knowledge Base Web UI

echo ============================================================
echo   Knowledge Base Web UI
echo ============================================================
echo.

rem ---------- 1. locate python ----------
set "PY="
if exist "C:/Users/60518/AppData/Local/Programs/Python/Python312/python.exe" (
    set "PY=C:/Users/60518/AppData/Local/Programs/Python/Python312/python.exe"
)
if not defined PY (
    for /f "delims=" %%i in ('where python 2^>nul') do (
        if not defined PY set "PY=%%i"
    )
)
if not defined PY (
    echo [ERROR] Python not found.
    echo         Install Python 3.12, then run this again.
    echo.
    pause
    exit /b 1
)
echo [ok] python : %PY%

rem ---------- 2. ollama service ----------
curl -s -m 3 http://127.0.0.1:11434/api/tags >nul 2>&1
if errorlevel 1 (
    echo [ERROR] Ollama is not responding on 127.0.0.1:11434
    echo.
    echo         Start Ollama first ^(double-click the desktop shortcut^),
    echo         wait for the tray icon, then run this script again.
    echo.
    pause
    exit /b 1
)
echo [ok] ollama : running

rem ---------- 3. data ----------
if not exist "data\docs" (
    echo [ERROR] Folder data\docs not found.
    echo         Put your .doc / .docx / .md files in data\docs
    echo.
    pause
    exit /b 1
)
if not exist "data\assets" mkdir "data\assets" 2>nul

set "HAS_DB="
if exist "data\kbdb" (
    set "HAS_DB=1"
    echo [ok] vectordb: data\kbdb
) else (
    echo [warn] data\kbdb not found - QA tab disabled, document preview only.
    echo        Run ingest.py first to build the index.
)

echo.
echo ------------------------------------------------------------
echo   URL : http://127.0.0.1:8899
echo   Stop: close this window or press Ctrl+C
echo ------------------------------------------------------------
echo.

if defined HAS_DB (
    "%PY%" preview.py --src ./data/docs --assets ./data/assets --db ./data/kbdb --port 8899 --open
) else (
    "%PY%" preview.py --src ./data/docs --assets ./data/assets --port 8899 --open
)

echo.
echo Server stopped.
pause
