param([string]$Folder)
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/..").Path
if(!$Folder){$Folder=Join-Path $root 'artifacts/studio'}
$proc=Start-Process -FilePath "$folder/GoXlrControlStudio.exe" -WindowStyle Hidden -ArgumentList '--simulate','--headless' -PassThru
try {
 $ui=Start-Process -FilePath "$folder/Studio.Editor.exe" -WorkingDirectory (Join-Path $root 'artifacts') -WindowStyle Hidden -ArgumentList '--simulate','--smoke' -PassThru
 if(!$ui.WaitForExit(20000)){Stop-Process -Id $ui.Id;throw 'Editor timeout'}
 if($ui.ExitCode -ne 0){if(Test-Path "$root/artifacts/editor-smoke.log"){Get-Content "$root/artifacts/editor-smoke.log"};throw "Editor failed $($ui.ExitCode)"}
 Get-Item "$root/artifacts/editor-smoke.png" | Select-Object Name,Length
} finally {
 if(!$proc.HasExited){Stop-Process -Id $proc.Id}
}
