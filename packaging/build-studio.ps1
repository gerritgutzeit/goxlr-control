param([string]$Dotnet='dotnet',[string]$Version='0.4.0',[switch]$SkipRust)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
Push-Location "$PSScriptRoot/.."
try {
 if(!$SkipRust){cargo build --manifest-path controller/Cargo.toml --release --locked}
 & $Dotnet publish editor/Studio.Editor.csproj -c Release -r win-x64 --self-contained true "-p:Version=$Version" -o artifacts/studio
 Copy-Item controller/target/release/GoXlrControlStudio.exe artifacts/studio/GoXlrControlStudio.exe
 Copy-Item LICENSE artifacts/studio/LICENSE.txt
 $metadata=cargo metadata --manifest-path controller/Cargo.toml --locked --format-version 1 | ConvertFrom-Json
 $usb=($metadata.packages | Where-Object name -eq 'goxlr-usb').manifest_path
 Copy-Item (Join-Path (Split-Path $usb) '../LICENSE') artifacts/studio/GoXLR-Utility-LICENSE.txt
} finally { Pop-Location }
