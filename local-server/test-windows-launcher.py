"""Verify the packaged PowerShell launcher from a different working directory."""
import argparse
import json
import os
import secrets
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import time
from contextlib import closing, contextmanager
from pathlib import Path
from urllib.request import Request, build_opener, ProxyHandler

LAUNCH = r'''
$ErrorActionPreference = 'Stop'
function Read-Host([string] $Prompt, [switch] $AsSecureString) {
    if (!$AsSecureString -or $env:NES_LAUNCHER_TEST_MODE -ne 'first' -or
        $Prompt -notmatch '^Set the local (operator|supervisor|admin) password') {
        throw 'Unexpected launcher prompt.'
    }
    $role = $Matches[1].ToUpperInvariant()
    [Console]::WriteLine("seed prompt: $role")
    ConvertTo-SecureString ([Environment]::GetEnvironmentVariable("NES_LAUNCHER_TEST_$role")) -AsPlainText -Force
}
$custom = @{Data = '.\custom data'; Port = [int]$env:NES_LAUNCHER_TEST_PORT}
if ($env:NES_LAUNCHER_TEST_MODE -eq 'first') { $custom.AdminSeed = $true }
& (Join-Path $env:NES_LAUNCHER_TEST_PACKAGE 'start-local.ps1') @custom
'''


@contextmanager
def running_launcher(script, cwd, env, url, opener):
    with tempfile.TemporaryFile(mode='w+b') as log, subprocess.Popen(
        ['powershell.exe', '-NoLogo', '-NoProfile', '-NonInteractive', '-File', script],
        cwd=cwd, env=env, stdout=log, stderr=subprocess.STDOUT,
    ) as proc:
        passed = False
        try:
            deadline = time.monotonic() + 30
            while time.monotonic() < deadline and proc.poll() is None:
                try:
                    with opener.open(url, timeout=.5) as response:
                        assert response.status == 200 and b'local.js' in response.read()
                    break
                except OSError:
                    time.sleep(.1)
            else:
                log.seek(0)
                raise AssertionError(f'packaged launcher did not boot (exit={proc.poll()}): {log.read().decode(errors="replace")}')
            yield
            passed = True
        finally:
            if proc.poll() is None:
                stopped = subprocess.run(['taskkill.exe', '/PID', str(proc.pid), '/T', '/F'],
                                         capture_output=True, timeout=15)
                if stopped.returncode and proc.poll() is None:
                    proc.kill()
                    raise AssertionError(f'could not stop isolated launcher tree (exit={stopped.returncode})')
                proc.wait(timeout=15)
            log.seek(0)
            prompts = [line for line in log.read().splitlines() if line.startswith(b'seed prompt: ')]
            expected = ([b'seed prompt: OPERATOR', b'seed prompt: SUPERVISOR', b'seed prompt: ADMIN']
                        if env['NES_LAUNCHER_TEST_MODE'] == 'first' else [])
            if passed:
                assert prompts == expected, prompts


def exercise(executable):
    with tempfile.TemporaryDirectory(prefix='nes-launcher-') as temp:
        root = Path(temp)
        package, cwd = root / 'package \u6e2c\u8a66', root / 'outside package'
        package.mkdir()
        cwd.mkdir()
        shutil.copyfile(executable, package / 'inspection-local.exe')
        shutil.copyfile(executable.with_name('start-local.ps1'), package / 'start-local.ps1')
        script = root / 'invoke-launcher.ps1'
        script.write_text(LAUNCH, encoding='ascii')
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            port = sock.getsockname()[1]
        url = f'http://127.0.0.1:{port}'
        env = {key: value for key, value in os.environ.items() if not key.upper().startswith('NES_')}
        env.update(NES_LAUNCHER_TEST_PACKAGE=str(package), NES_LAUNCHER_TEST_PORT=str(port))
        accounts = ('operator', 'supervisor', 'admin')
        passwords = {role: secrets.token_urlsafe(20) for role in accounts}
        for role, password in passwords.items():
            env['NES_LAUNCHER_TEST_' + role.upper()] = password
        opener = build_opener(ProxyHandler({}))
        data = cwd / 'custom data' / 'inspection-test.sqlite3'
        for mode in ('first', 'restart'):
            with running_launcher(script, cwd, dict(env, NES_LAUNCHER_TEST_MODE=mode), url, opener):
                assert data.is_file() and not (package / 'local-test-data').exists()
                with closing(sqlite3.connect(data)) as db:
                    assert db.execute('PRAGMA quick_check').fetchone() == ('ok',)
                    assert db.execute('SELECT code FROM accounts ORDER BY code').fetchall() == [(name,) for name in sorted(accounts)]
                for role, password in passwords.items():
                    request = Request(url + '/api', json.dumps(dict(action='login', account_code=role,
                                                                   password=password, country_code='TW')).encode(),
                                      {'Content-Type': 'application/json'})
                    with opener.open(request, timeout=8) as response:
                        assert json.load(response).get('token'), f'{role} could not log in'
    print('PASS packaged launch from another directory, custom data and port, three seeded logins, and restart without prompts')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path, help='Packaged executable next to start-local.ps1')
    args = parser.parse_args()
    exercise(args.executable.resolve(strict=True))
