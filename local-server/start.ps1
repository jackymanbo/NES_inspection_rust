$ErrorActionPreference = 'Stop'
$previousData = [Environment]::GetEnvironmentVariable('NES_TEST_DATA','Process')
Push-Location $PSScriptRoot
try {
    $cargo = if (Get-Command cargo -ErrorAction SilentlyContinue) { (Get-Command cargo).Source } else { Join-Path $HOME '.cargo/bin/cargo.exe' }
    & $cargo +stable-x86_64-pc-windows-msvc build --locked
    if ($LASTEXITCODE) { throw 'Rust build failed' }
    $data = if ($env:NES_TEST_DATA) { $env:NES_TEST_DATA } else { Join-Path $PSScriptRoot 'local-test-data' }
    $env:NES_TEST_DATA = $data
    if (!(Test-Path (Join-Path $data 'inspection-test.sqlite3')) -or $args -contains '-Seed') {
        foreach ($role in 'operator','supervisor') {
            $key = "NES_$($role.ToUpperInvariant())_PASSWORD"
            $secure = Read-Host "設定 $role 的本機測試密碼（至少 4 個字元，最多 72 個 UTF-8 位元組）" -AsSecureString
            [Environment]::SetEnvironmentVariable($key, ([Net.NetworkCredential]::new('', $secure)).Password, 'Process')
        }
    }
    & ./target/debug/inspection-local.exe
    if ($LASTEXITCODE) { throw '啟動失敗；若首次初始化未完成，請用 .\start.ps1 -Seed 重試。' }
} finally {
    Remove-Item Env:NES_OPERATOR_PASSWORD, Env:NES_SUPERVISOR_PASSWORD -ErrorAction SilentlyContinue
    [Environment]::SetEnvironmentVariable('NES_TEST_DATA', $previousData, 'Process')
    Pop-Location
}
