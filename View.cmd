@echo off
setlocal
if not defined INVENTORY_POSTGRES_URL (
    echo Set INVENTORY_POSTGRES_URL to a read-only PostgreSQL inventory URL before starting the CMDB viewer. 1>&2
    exit /b 2
)
pushd "%~dp0" || exit /b 1
if not defined CARGO_HOME set "CARGO_HOME=%USERPROFILE%\.cargo"
if exist "%CARGO_HOME%\bin\rustup.exe" set "PATH=%CARGO_HOME%\bin;%PATH%"
cargo run --locked -p cmdb-ui -- --database-env INVENTORY_POSTGRES_URL
set "result=%errorlevel%"
popd
exit /b %result%
