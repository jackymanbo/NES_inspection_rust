param(
    [string] $Data = (Join-Path $PSScriptRoot 'local-test-data'),
    [ValidateRange(1,65535)] [int] $Port = 8787,
    [switch] $Seed,
    [switch] $AdminSeed
)
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot 'inspection-local.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'inspection-local.exe is missing.' }
$names = @('NES_TEST_DATA','NES_TEST_PORT','NES_OPERATOR_PASSWORD','NES_SUPERVISOR_PASSWORD','NES_ADMIN_PASSWORD')
$before = @{}
foreach ($name in $names) { $before[$name] = [Environment]::GetEnvironmentVariable($name,'Process') }
try {
    $env:NES_TEST_DATA = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Data)
    $env:NES_TEST_PORT = [string]$Port
    if ($Seed -or !(Test-Path -LiteralPath (Join-Path $env:NES_TEST_DATA 'inspection-test.sqlite3'))) {
        foreach ($role in 'operator','supervisor') {
            $key = "NES_$($role.ToUpperInvariant())_PASSWORD"
            $value = Read-Host "Set the local $role password (min 4 characters, max 72 UTF-8 bytes)" -AsSecureString
            [Environment]::SetEnvironmentVariable($key,([Net.NetworkCredential]::new('',$value)).Password,'Process')
        }
    }
    if ($AdminSeed) {
        $admin = Read-Host "Set the local admin password (min 4 characters, max 72 UTF-8 bytes)" -AsSecureString
        [Environment]::SetEnvironmentVariable('NES_ADMIN_PASSWORD',([Net.NetworkCredential]::new('',$admin)).Password,'Process')
    } else { [Environment]::SetEnvironmentVariable('NES_ADMIN_PASSWORD',$null,'Process') }
    & $exe
    if ($LASTEXITCODE) { throw 'Startup failed. If first setup was interrupted, rerun with -Seed.' }
} finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name,$before[$name],'Process') }
}
