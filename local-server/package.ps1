param([Parameter(Mandatory=$true)] [string] $Destination)
$ErrorActionPreference = 'Stop'
$destinationPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
if (Test-Path -LiteralPath $destinationPath) { throw 'Choose a new output directory. Existing files are not overwritten.' }
$cargo = if (Get-Command cargo -ErrorAction SilentlyContinue) { (Get-Command cargo).Source } else { Join-Path $HOME '.cargo/bin/cargo.exe' }
Push-Location $PSScriptRoot
try {
    & $cargo +stable-x86_64-pc-windows-msvc build --release --locked
    if ($LASTEXITCODE) { throw 'Release build failed.' }
    [void](New-Item -Path $destinationPath -ItemType Directory)
    Copy-Item -LiteralPath './target/release/inspection-local.exe','./start-local.ps1','./WINDOWS.md','../docs/legacy-export-preflight.md','../docs/legacy-form-import.md' -Destination $destinationPath
    Write-Output $destinationPath
} finally { Pop-Location }
