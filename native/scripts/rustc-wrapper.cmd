@echo off
setlocal
for %%I in ("%~dp0..") do set "PROJECT_ROOT=%%~fI"
if not defined CARGO_HOME set "CARGO_HOME=%USERPROFILE%\.cargo"
if not defined RUSTUP_HOME set "RUSTUP_HOME=%USERPROFILE%\.rustup"
%* --remap-path-prefix "%USERPROFILE%=/build/home" --remap-path-prefix "%CARGO_HOME%=/build/cargo" --remap-path-prefix "%RUSTUP_HOME%=/build/rustup" --remap-path-prefix "%PROJECT_ROOT%=/build/insomnia"
exit /b %ERRORLEVEL%
