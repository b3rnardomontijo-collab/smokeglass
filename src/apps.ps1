[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$apps = @(Get-StartApps | Where-Object { $_.AppID -match '^[a-zA-Z0-9._-]+![a-zA-Z0-9._-]+$' } | ForEach-Object {
    @{name=$_.Name;target=('shell:AppsFolder\' + $_.AppID)}
})
$windows = @(Get-Process | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { $_.ProcessName + '.exe' } | Sort-Object -Unique)
@{apps=$apps;windows=$windows} | ConvertTo-Json -Depth 4 -Compress
