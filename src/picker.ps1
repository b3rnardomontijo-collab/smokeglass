$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName System.Windows.Forms
$picker=New-Object System.Windows.Forms.OpenFileDialog
try {
    $picker.DereferenceLinks=$false
    $picker.Title='Smoke Glass - Escolha um aplicativo ou arquivo'
    $picker.Filter='Programas e atalhos|*.exe;*.lnk;*.url|Todos os arquivos|*.*'
    if($picker.ShowDialog() -eq 'OK'){[Console]::Write($picker.FileName)}
} finally {$picker.Dispose()}
