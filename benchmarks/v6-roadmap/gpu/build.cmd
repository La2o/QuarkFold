@echo off
setlocal
pushd "%~dp0"
set "vswhere=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
for /f "tokens=*" %%i in ('"%vswhere%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath') do set "VSROOT=%%i"
if not defined VSROOT exit /b 1
call "%VSROOT%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 -no_logo
if errorlevel 1 exit /b 1
cl /nologo /std:c++17 /EHsc /O2 /W4 /permissive- /DUNICODE /D_UNICODE gpu_probe.cpp /Fe:gpu_probe.exe
set "rc=%errorlevel%"
popd
exit /b %rc%
