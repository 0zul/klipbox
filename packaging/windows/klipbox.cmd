@echo off
setlocal
set "BIN_DIR=%~dp0"
set "APP_DIR=%BIN_DIR%.."
if "%~1"=="" (
    start "" "%APP_DIR%\klipbox.exe"
    exit /b 0
)
"%BIN_DIR%klipbox-cli.exe" %*
exit /b %ERRORLEVEL%
