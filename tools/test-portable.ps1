param([string]$ReleaseDir='artifacts/preview')
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/..").Path
$zip=Join-Path $root "$ReleaseDir/GoXlrControlStudio-win-Portable.zip"
$target=Join-Path $root "artifacts/portable-test-$([Guid]::NewGuid().ToString('N'))"
[IO.Compression.ZipFile]::ExtractToDirectory($zip,$target)
$editor=Get-ChildItem $target -Recurse -Filter Studio.Editor.exe | Select-Object -First 1
if(!$editor){throw 'Missing editor'}
$dir=$editor.DirectoryName
foreach($file in @('GoXlrControlStudio.exe','GoXLR-Utility-LICENSE.txt','LICENSE.txt')){
 if(!(Test-Path (Join-Path $dir $file))){throw "Missing $file"}
}
& "$PSScriptRoot/test-editor.ps1" -Folder $dir
& "$PSScriptRoot/test-editor.ps1" -Folder $dir
Get-FileHash $zip | Select-Object Algorithm,Hash
