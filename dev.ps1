# Build and run from source. Extra arguments go to the app, e.g. dev.ps1 --selftest
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
if (-not (Test-Path onnxruntime.dll)) { throw "Copy onnxruntime.dll from the release package into this folder first." }
cargo build --release -p aircontrol
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Copy-Item onnxruntime.dll target\release\ -Force
Copy-Item models target\release\ -Recurse -Force
& target\release\aircontrol.exe @args
