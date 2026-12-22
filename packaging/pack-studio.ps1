param([string]$Version="0.4.0-preview.5",[string]$Vpk="vpk")
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
Push-Location "$PSScriptRoot/.."
try{
 if(!(Test-Path 'artifacts/studio/Studio.Editor.exe')){throw 'Run packaging/build-studio.ps1 first'}
 $stage=Get-Item artifacts/studio
 if(Get-ChildItem $stage.FullName -File -Include '*.log','*.png' -Recurse){throw 'Unexpected diagnostic files in build folder'}
 & $Vpk pack --runtime win-x64 --packId GoXlrControlStudio --packVersion $Version --packDir $stage.FullName --mainExe GoXlrControlStudio.exe --packTitle 'GoXLR Control Studio' --packAuthors 'GoXLR Control Studio Contributors' --icon src/GoXlrControl.App/Assets/app.ico --outputDir artifacts/preview
}finally{Pop-Location}
