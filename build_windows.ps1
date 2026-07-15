$ErrorActionPreference = "Stop"

cargo build --release

New-Item -ItemType Directory -Force -Path "dist" | Out-Null
Copy-Item "target/release/acc_server_rust_ui.exe" "dist/ACCServer.exe" -Force

Write-Host "Creato dist/ACCServer.exe"
