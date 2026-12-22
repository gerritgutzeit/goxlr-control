$ErrorActionPreference="Stop"
$proc=Start-Process -FilePath (Resolve-Path "controller/target/release/GoXlrControlStudio.exe") -WindowStyle Hidden -ArgumentList "--simulate","--headless" -PassThru
try {
 $pipe=[IO.Pipes.NamedPipeClientStream]::new(".", "GoXlrControlStudio.v1.$($proc.SessionId).true",[IO.Pipes.PipeDirection]::InOut)
 $pipe.Connect(5000)
 $writer=[IO.BinaryWriter]::new($pipe)
 $reader=[IO.BinaryReader]::new($pipe)
 function Invoke-StudioCommand($msg){
 $msg.version=1
 $bytes=[Text.Encoding]::UTF8.GetBytes(($msg|ConvertTo-Json -Depth 40 -Compress))
 $writer.Write([int]$bytes.Length)
 $writer.Write($bytes)
 $writer.Flush()
 return [Text.Encoding]::UTF8.GetString($reader.ReadBytes($reader.ReadInt32()))|ConvertFrom-Json
 }
 $first=Invoke-StudioCommand @{op='get'}
 $result=Invoke-StudioCommand @{op='save';config=$first.config;revision=$first.revision}
 if($result.revision -ne 2){throw "Save failed $($result.error)"}
 $stale=Invoke-StudioCommand @{op='save';config=$first.config;revision=1}
 if(!$stale.error){throw "Stale profile accepted"}
 $frame=Invoke-StudioCommand @{op='frame';faders=@(32,64,96,255);pressed=@($false,$false,$false,$false,$false,$true)}
 if($frame.faders[2] -ne 96 -or !$frame.pressed[5]){throw "Frame failed"}
 $pipe.Dispose()
 Start-Sleep -Seconds 4
 $proc.Refresh()
 [PSCustomObject]@{Status=$first.status;Revision=$result.revision;WorkingSet=$proc.WorkingSet64;PrivateBytes=$proc.PrivateMemorySize64;CPU=$proc.CPU}
}finally{
 if(!$proc.HasExited){Stop-Process -Id $proc.Id}
}
