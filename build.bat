@echo off
setlocal enabledelayedexpansion

cd /d "%~dp0"

echo ========================================================
echo   Building OuTube + Custom Animated Installer
echo ========================================================

:: Auto-locate Visual Studio Build Tools vcvars64.bat
set "VCVARS="
if exist "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" (
    set "VCVARS=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
) else if exist "C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat" (
    set "VCVARS=C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
) else if exist "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" (
    set "VCVARS=C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"
)

if defined VCVARS (
    echo [1/4] Initializing MSVC environment...
    call "%VCVARS%" >nul
) else (
    echo [1/4] Using existing environment (vcvars64.bat not found in default paths^)...
)

echo [2/4] Building OuTube.exe (release)...
cargo build --release
if errorlevel 1 (
    echo ERROR: Failed to build OuTube.exe
    pause
    exit /b 1
)

echo [3/4] Staging OuTube.exe payload and building OuTube-Setup.exe...
if not exist "installer\payload" mkdir "installer\payload"
copy /Y "target\release\OuTube.exe" "installer\payload\OuTube.exe" >nul
if errorlevel 1 (
    echo ERROR: Failed to copy OuTube.exe into installer\payload\
    pause
    exit /b 1
)

cargo build --release --manifest-path installer\Cargo.toml
if errorlevel 1 (
    echo ERROR: Failed to build OuTube-Setup.exe
    pause
    exit /b 1
)

echo [4/4] Copying release artifacts to dist\...
if not exist "dist" mkdir "dist"
copy /Y "target\release\OuTube.exe" "dist\OuTube.exe" >nul
copy /Y "installer\target\release\OuTube-Setup.exe" "dist\OuTube-Setup.exe" >nul

echo ========================================================
echo   Build Complete!
echo     App:       dist\OuTube.exe
echo     Installer: dist\OuTube-Setup.exe
echo ========================================================
pause
endlocal
