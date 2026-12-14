@echo off
rem GAMEVAULT: Handy testen - einfach doppelt anklicken.
cd /d "%~dp0"
where adb >nul 2>nul
if errorlevel 1 if not exist "%LOCALAPPDATA%\Microsoft\WinGet\Links\adb.exe" if not exist "%LOCALAPPDATA%\Android\Sdk\platform-tools\adb.exe" (
  echo adb wird installiert ...
  winget install --id Google.PlatformTools -e --accept-source-agreements --accept-package-agreements
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0test-on-phone.ps1" -NoBuild
echo.
pause
