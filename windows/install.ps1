param([Parameter(Mandatory = $true)][string]$Binary)
$ErrorActionPreference = 'Stop'

$InstallDir = 'C:\Program Files\sth-vitals'
$DataDir = 'C:\ProgramData\sth-vitals'
$Lhm = 'C:\Program Files (x86)\FanControl\LibreHardwareMonitorLib.dll'
$TaskName = 'sth-vitals'

New-Item -ItemType Directory -Force $InstallDir, $DataDir | Out-Null

if (Test-Path $Lhm) {
    $assembly = [Reflection.Assembly]::LoadFile($Lhm)
    $stream = $assembly.GetManifestResourceStream('LibreHardwareMonitor.Resources.PawnIo.AMDFamily17.bin')
    $file = [IO.File]::Create((Join-Path $DataDir 'AMDFamily17.bin'))
    $stream.CopyTo($file)
    $file.Close()
}

Stop-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
Get-Process sth-vitals -ErrorAction SilentlyContinue | Stop-Process -Force
Copy-Item $Binary (Join-Path $InstallDir 'sth-vitals.exe') -Force

$action = New-ScheduledTaskAction -Execute (Join-Path $InstallDir 'sth-vitals.exe')
$trigger = New-ScheduledTaskTrigger -AtStartup
$principal = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 999 `
    -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -Priority 7
Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null
Start-ScheduledTask -TaskName $TaskName
Start-Sleep 3
Get-Process sth-vitals | Select-Object Id, @{ n = 'MB'; e = { [math]::Round($_.WorkingSet64 / 1MB, 1) } }
