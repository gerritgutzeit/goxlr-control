param([int]$Seconds=60,[int]$Warmup=5,[int]$Interval=5)
$ErrorActionPreference='Stop'
if($Seconds -lt 1 -or $Interval -lt 1){throw 'Use positive durations'}
$exe=(Resolve-Path "$PSScriptRoot/../controller/target/release/GoXlrControlStudio.exe").Path
$proc=Start-Process -FilePath $exe -ArgumentList '--simulate','--headless' -WindowStyle Hidden -PassThru
try {
 Start-Sleep -Seconds $Warmup
 $proc.Refresh()
 if($proc.HasExited){throw "Simulation unavailable"}
 $cpu=$proc.TotalProcessorTime.TotalSeconds
 $timer=[Diagnostics.Stopwatch]::StartNew()
 $samples=while($timer.Elapsed.TotalSeconds -lt $Seconds){
   Start-Sleep -Seconds $Interval
   $proc.Refresh()
   if($proc.HasExited){throw "Controller stopped"}
   [PSCustomObject]@{
     Seconds=[math]::Round($timer.Elapsed.TotalSeconds,2)
     WorkingSetMiB=[math]::Round($proc.WorkingSet64/1MB,2)
     PrivateBytesMiB=[math]::Round($proc.PrivateMemorySize64/1MB,2)
     Handles=$proc.HandleCount
     Threads=$proc.Threads.Count
     CPUPercent=[math]::Round(100*($proc.TotalProcessorTime.TotalSeconds-$cpu)/($timer.Elapsed.TotalSeconds*[Environment]::ProcessorCount),5)
   }
 }
 $samples | Export-Csv "$PSScriptRoot/../artifacts/simulation-$($proc.Id).csv" -NoTypeInformation
 $samples | Select-Object -First 1 -Last 1 | Format-Table
}finally{
 if(!$proc.HasExited){Stop-Process -Id $proc.Id}
}
