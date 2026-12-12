$ErrorActionPreference = 'Stop'
$command = {
    $ErrorActionPreference = 'Stop'
    $drivers = @(Get-CimInstance Win32_Service | Where-Object { $_.PathName -match '\\spacedeskService\.exe"?(\s|$)' })
    if ($drivers.Count -ne 1) { exit 2 }
    $service = Get-Service -Name $drivers[0].Name
    Set-Service -InputObject $service -StartupType Manual
    #ACTION
    $service.WaitForStatus($state, [TimeSpan]::FromSeconds(15))
}
$encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($command.ToString()))
$child = Start-Process -FilePath "$PSHOME\powershell.exe" -ArgumentList "-NoProfile -NonInteractive -EncodedCommand $encoded" -WindowStyle Hidden -Verb RunAs -Wait -PassThru
exit $child.ExitCode
