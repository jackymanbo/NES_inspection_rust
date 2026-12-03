param([ValidateSet('toggle','start','stop','status','setup')] [string] $Action = 'toggle')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'runtime\inspection-local.exe'
$data = Join-Path $root 'data'
$run = Join-Path $root '.run'
$port = 8790
$url = "http://127.0.0.1:$port/"
$stateFile = Join-Path $run 'service.json'
$log = Join-Path $run 'service.out.log'
$errLog = Join-Path $run 'service.err.log'

function Read-Service {
    if (!(Test-Path -LiteralPath $stateFile -PathType Leaf)) { return $null }
    $state = Get-Content -LiteralPath $stateFile -Raw | ConvertFrom-Json
    $process = Get-Process -Id ([int]$state.Pid) -ErrorAction SilentlyContinue
    if ($null -eq $process -or $process.Path -ne $exe -or
        $process.StartTime.ToUniversalTime().Ticks.ToString() -ne $state.StartUtcTicks) {
        return $null
    }
    $null = [guid]::ParseExact($state.Token, 'N')
    return @{ Process = $process; State = $state }
}

function Get-OwnListener($id) {
    Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue |
        Where-Object { $_.OwningProcess -eq $id -and $_.LocalAddress -eq '127.0.0.1' }
}

function Open-Home {
    Write-Host "NES inspection: $url"
    if ($env:NES_NO_BROWSER -eq '1') { return }
    try { Start-Process -FilePath $url } catch { Write-Warning 'Open the printed URL in a browser.' }
}

function Stop-ServiceInstance($service) {
    $marker = Join-Path $run ("stop-" + $service.State.Token)
    [IO.File]::WriteAllText($marker, '')
    if (!$service.Process.WaitForExit(15000)) {
        throw 'Still stopping. Wait for the server to finish the current request, then run stop again.'
    }
    Remove-Item -LiteralPath $marker,$stateFile -ErrorAction SilentlyContinue
    Write-Host 'NES inspection stopped.'
}

function Start-ServiceInstance([bool]$seed) {
    if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Missing executable: $exe" }
    if (Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue) {
        throw "Port $port already has a listener. No existing process was stopped."
    }
    $token = [guid]::NewGuid().ToString('N')
    $settings = @{
        NES_TEST_DATA = $data; NES_TEST_PORT = [string]$port
        NES_LOCAL_STOP_FILE = (Join-Path $run ("stop-" + $token))
        NES_OPERATOR_PASSWORD = $null; NES_SUPERVISOR_PASSWORD = $null; NES_ADMIN_PASSWORD = $null
    }
    $previous = @{}
    foreach ($key in $settings.Keys) { $previous[$key] = [Environment]::GetEnvironmentVariable($key, 'Process') }
    try {
        if ($seed -or !(Test-Path -LiteralPath (Join-Path $data 'inspection-test.sqlite3') -PathType Leaf)) {
            foreach ($role in 'operator','supervisor','admin') {
                $value = Read-Host "Set $role test password (min 4 characters, max 72 UTF-8 bytes)" -AsSecureString
                $settings["NES_$($role.ToUpperInvariant())_PASSWORD"] = [Net.NetworkCredential]::new('', $value).Password
                $value.Dispose()
            }
        }
        foreach ($key in $settings.Keys) { [Environment]::SetEnvironmentVariable($key, $settings[$key], 'Process') }
        $process = Start-Process -FilePath $exe -WorkingDirectory $root -WindowStyle Hidden -RedirectStandardOutput $log -RedirectStandardError $errLog -PassThru
        if (!$process.HasExited) {
            @{Pid=$process.Id;StartUtcTicks=$process.StartTime.ToUniversalTime().Ticks.ToString();Token=$token} |
                ConvertTo-Json -Compress | Set-Content -LiteralPath $stateFile -Encoding ASCII
        }
    } finally {
        foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key, $previous[$key], 'Process') }
    }
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ($timer.Elapsed.TotalSeconds -lt 25 -and !$process.HasExited) {
        if (Get-OwnListener $process.Id) {
            try { $response = Invoke-WebRequest -UseBasicParsing -Uri $url -TimeoutSec 2 }
            catch { $response = $null }
            if ($response -and $response.StatusCode -eq 200) { Open-Home; return }
        }
        Start-Sleep -Milliseconds 250
    }
    if ($process.HasExited -and (Test-Path -LiteralPath $stateFile)) { Remove-Item -LiteralPath $stateFile }
    if (Test-Path -LiteralPath $errLog) { Get-Content -LiteralPath $errLog -Tail 8 | Write-Host }
    throw 'Server did not become ready. For incomplete account initialization, run NES_inspection_rust.bat setup. Check .run logs.'
}

$lock = $null
try {
    [void][IO.Directory]::CreateDirectory($run)
    try { $lock = [IO.File]::Open((Join-Path $run 'control.lock'), 'OpenOrCreate', 'ReadWrite', 'None') }
    catch [IO.IOException] { throw 'Another NES control command is in progress. Wait for it to finish.' }
    $service = Read-Service
    if ($Action -eq 'toggle') { $Action = if ($service) {'stop'} else {'start'} }
    switch ($Action) {
        'status' {
            if ($service -and (Get-OwnListener $service.Process.Id)) { Write-Host "Running: $url" }
            elseif ($service) { Write-Host 'Process exists, but is not listening.' }
            else { Write-Host 'Stopped.' }
        }
        'stop' {
            if ($service) { Stop-ServiceInstance $service } else { Write-Host 'Already stopped.' }
        }
        'start' {
            if ($service -and (Get-OwnListener $service.Process.Id)) { Open-Home }
            elseif ($service) { throw 'Process exists but is not ready. Check the logs or run stop before restarting.' }
            else { Start-ServiceInstance $false }
        }
        'setup' {
            if ($service) { throw 'Stop this instance before running setup.' }
            Start-ServiceInstance $true
        }
    }
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
} finally {
    if ($lock) { $lock.Dispose() }
}
