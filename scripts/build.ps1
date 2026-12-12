#Requires -Version 5.1
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$project = Split-Path -Parent $PSScriptRoot
$cache = Join-Path $env:LOCALAPPDATA 'SmokeGlassBuild'
$triple = 'x86_64-pc-windows-gnu'
$channel = "stable-$triple"

function Invoke-Checked([string]$Program, [string[]]$Arguments) {
    Write-Host "> $Program $Arguments"
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "Falha em $Program $Arguments (codigo $LASTEXITCODE)." }
}

function Get-VerifiedFile([string]$Url, [string]$Hash, [string]$Destination) {
    if ($Hash -notmatch '^[a-f0-9]{64}$') { throw "SHA-256 indisponivel para $Url." }
    Write-Host "Baixando $Url"
    Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Destination
    if ((Get-FileHash -LiteralPath $Destination -Algorithm SHA256).Hash -ne $Hash) {
        throw "SHA-256 incorreto. Download recusado: $Url"
    }
}

function Test-RustCompiler {
    # A half-installed rustup proxy may write to stderr on Windows PowerShell.
    $ErrorActionPreference = 'Continue'
    if (!(Get-Command cargo.exe -ErrorAction SilentlyContinue) -or
        !(Get-Command rustc.exe -ErrorAction SilentlyContinue)) { return $false }
    & cargo.exe fmt --version *> $null
    if ($LASTEXITCODE -ne 0) { return $false }
    $version = & rustc.exe -vV 2>$null
    if ($LASTEXITCODE -ne 0 -or !($version -match '^host: x86_64-pc-windows-(msvc|gnu)$')) { return $false }
    if (($version -join ' ') -notmatch 'rustc (\d+\.\d+\.\d+)' -or [version]$Matches[1] -lt [version]'1.88.0') { return $false }
    if ($version -match '^host: x86_64-pc-windows-gnu$') {
        if (!$env:CARGO_ENCODED_RUSTFLAGS -and !(Get-Command dlltool.exe -ErrorAction SilentlyContinue)) { return $false }
        if (!$env:CC_x86_64_pc_windows_gnu -and !(Get-Command gcc.exe -ErrorAction SilentlyContinue)) {
            return $false
        }
    }
    # A working rustc alone does not guarantee the linker and SDK are present.
    $probe = Join-Path $scratch 'probe.rs'
    Set-Content -LiteralPath $probe -Encoding Ascii -Value 'fn main() {}'
    & rustc.exe $probe --out-dir $scratch *> $null
    return ($LASTEXITCODE -eq 0)
}

function Enable-PrivateRust {
    $env:CARGO_HOME = Join-Path $cache 'cargo'
    $env:RUSTUP_HOME = Join-Path $cache 'rustup'
    $env:RUSTUP_DIST_SERVER = 'https://static.rust-lang.org'
    [void][IO.Directory]::CreateDirectory($env:CARGO_HOME)
    $bin = Join-Path $env:RUSTUP_HOME "toolchains\$channel\bin"
    if (!(Test-Path -LiteralPath "$bin\cargo-fmt.exe") -or !(Test-Path -LiteralPath "$bin\rustc.exe")) {
        $url = "https://static.rust-lang.org/rustup/dist/$triple/rustup-init.exe"
        $checksum = Join-Path $scratch 'rustup.sha256'
        Invoke-WebRequest -UseBasicParsing -Uri "$url.sha256" -OutFile $checksum
        # This binary dispatches by filename. Run the toolchain manager directly,
        # skipping rustup's user-wide installer, shell setup and uninstall entry.
        $manager = Join-Path $scratch 'rustup.exe'
        $hash = ((Get-Content -Raw -LiteralPath $checksum).Trim() -split '\s+')[0]
        Get-VerifiedFile $url $hash $manager
        Invoke-Checked $manager @('toolchain','install',$channel,'--profile','minimal','--component','rustfmt','--no-self-update')
    }
    $env:Path = "$bin;$env:Path"

    # rust-mingw supplies a linker. The ring crate also compiles C and assembly.
    $compiler = Join-Path $cache 'llvm\bin'
    if (!(Test-Path -LiteralPath "$compiler\clang.exe") -or !(Test-Path -LiteralPath "$compiler\llvm-ar.exe")) {
        $release = Invoke-RestMethod -Uri 'https://api.github.com/repos/mstorsjo/llvm-mingw/releases/latest'
        $asset = $release.assets | Where-Object { $_.name -match '^llvm-mingw-\d+-(msvcrt|ucrt)-x86_64\.zip$' } |
            Sort-Object name | Select-Object -First 1
        if (!$asset -or $asset.browser_download_url -notlike 'https://github.com/mstorsjo/llvm-mingw/releases/download/*') {
            throw 'Pacote LLVM-MinGW para Windows x64 indisponivel.'
        }
        $archive = Join-Path $scratch 'llvm.zip'
        Get-VerifiedFile $asset.browser_download_url ($asset.digest -replace '^sha256:', '') $archive
        $folder = Join-Path $scratch 'extract'
        Expand-Archive -LiteralPath $archive -DestinationPath $folder
        $extracted = Join-Path $folder ([IO.Path]::GetFileNameWithoutExtension($asset.name))
        if (!(Test-Path -LiteralPath "$extracted\bin\clang.exe")) { throw 'LLVM-MinGW incompleto.' }
        [void][IO.Directory]::CreateDirectory("$cache\llvm")
        Get-ChildItem -LiteralPath $extracted -Force | Copy-Item -Destination "$cache\llvm" -Recurse -Force
    }
    # Keep Rust's GCC linker. LLVM-MinGW also ships a gcc wrapper without libgcc.
    $dlltool = Join-Path $compiler 'llvm-dlltool.exe'
    if (!(Test-Path -LiteralPath $dlltool)) { throw 'LLVM-MinGW sem llvm-dlltool.exe.' }
    $env:CARGO_ENCODED_RUSTFLAGS = "-Cdlltool=$dlltool"
    $env:CC_x86_64_pc_windows_gnu = "$compiler\clang.exe"
    $env:AR_x86_64_pc_windows_gnu = "$compiler\llvm-ar.exe"
    if (!(Test-RustCompiler)) { throw 'Nao foi possivel compilar e vincular o programa de teste.' }
}

$saved = @{}
foreach ($name in 'Path','CARGO_HOME','RUSTUP_HOME','RUSTUP_DIST_SERVER','CARGO_TARGET_DIR',
    'CC_x86_64_pc_windows_gnu','AR_x86_64_pc_windows_gnu','CARGO_ENCODED_RUSTFLAGS') {
    $saved[$name] = [Environment]::GetEnvironmentVariable($name)
}
$protocol = [Net.ServicePointManager]::SecurityProtocol
$scratch = Join-Path $cache ([guid]::NewGuid().ToString('N'))
Push-Location -LiteralPath $project
try {
    Write-Host 'Smoke Glass | Windows x64'
    Write-Host 'Este processo formata os fontes Rust, executa os testes e gera SmokeGlass.exe.'
    Write-Host 'O Cargo pode baixar dependencias do crates.io. Se necessario, tambem sera baixado'
    Write-Host "Rust (static.rust-lang.org) e LLVM-MinGW (GitHub) em $cache."
    if ((Read-Host 'Permitir downloads e compilar? [s/N]') -notmatch '^(s|sim)$') {
        Write-Host 'Cancelado.'
        exit 1
    }
    [Net.ServicePointManager]::SecurityProtocol = $protocol -bor [Net.SecurityProtocolType]::Tls12
    [void][IO.Directory]::CreateDirectory($scratch)
    if (!(Test-RustCompiler)) { Enable-PrivateRust }
    $env:CARGO_TARGET_DIR = Join-Path $project 'target'
    Invoke-Checked cargo.exe @('fmt')
    Invoke-Checked cargo.exe @('fmt','--check')
    Invoke-Checked cargo.exe @('test')
    if ((Get-Command node.exe -ErrorAction SilentlyContinue) -and (Test-Path -LiteralPath 'tests\panel.mjs')) {
        Invoke-Checked node.exe @('--test','tests/panel.mjs')
    } else { Write-Warning 'Testes do painel ignorados. Node.js ou tests/panel.mjs ausente.' }
    Invoke-Checked cargo.exe @('build','--release','--locked','--bin','SmokeGlass')
    $exe = Join-Path $project 'SmokeGlass.exe'
    Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR\release\SmokeGlass.exe" -Destination $exe -Force
    Write-Host "Pronto: $exe"
    Write-Host "SHA-256: $((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash)"
} finally {
    Pop-Location
    foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process') }
    [Net.ServicePointManager]::SecurityProtocol = $protocol
    if ((Split-Path -Parent $scratch) -eq $cache -and (Split-Path -Leaf $scratch) -match '^[0-9a-f]{32}$' -and
        (Test-Path -LiteralPath $scratch)) { Remove-Item -LiteralPath $scratch -Recurse -Force }
}
