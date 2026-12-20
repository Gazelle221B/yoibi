@echo off
cd /d "%~dp0"
node tools/harbour.mjs %*
if errorlevel 1 pause
