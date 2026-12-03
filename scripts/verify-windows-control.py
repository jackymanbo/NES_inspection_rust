"""Exercise the Windows launcher from a disposable copy with a path containing spaces."""
import base64
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import subprocess
import tempfile
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parent.parent
EXE = 'inspection-local.exe'
BAT = 'NES_inspection_rust.bat'
URL = 'http://127.0.0.1:8790'
PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jKXcAAAAASUVORK5CYII='


def run():
    with tempfile.TemporaryDirectory(prefix='nes handoff ') as temp:
        root = Path(temp)
        for directory in ('runtime', 'scripts'):
            (root / directory).mkdir()
        for file in (BAT, f'runtime/{EXE}', 'scripts/control.ps1'):
            shutil.copy2(ROOT / file, root / file)
        exe = root / 'runtime' / EXE
        env = {**os.environ, 'NES_NO_BROWSER': '1'}
        for key in ('NES_LOCAL_STOP_FILE', 'NES_TEST_PORT', 'NES_TEST_DATA'):
            env.pop(key, None)

        def bat(*args, expected=0):
            output = root / 'test-bat-output.txt'
            with output.open('wb') as capture:
                result = subprocess.run([str(root / BAT), *args], cwd=root.parent,
                                        env=env, stdin=subprocess.DEVNULL, stdout=capture,
                                        stderr=subprocess.STDOUT, timeout=40)
            text = output.read_text(encoding='utf-8', errors='replace')
            assert result.returncode == expected, (args, text)
            return text

        with socket.socket() as other:
            other.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
            other.bind(('127.0.0.1', 8790))
            other.listen()
            assert 'already has a listener' in bat('start', expected=1)
            assert not (root / 'data').exists()

        password = secrets.token_urlsafe(4)[:4]
        try:
            assert 'Stopped.' in bat('status')
            # Substitute secure input only. Exercise the same fresh startup branch as the BAT.
            setup = """
                function Read-Host ($Prompt, [switch]$AsSecureString) {
                    if (!$AsSecureString) { throw 'expected secure input' }
                    ConvertTo-SecureString $env:NES_QA_PASSWORD -AsPlainText -Force
                }
                & .\\scripts\\control.ps1
            """
            encoded = base64.b64encode(setup.encode('utf-16-le')).decode('ascii')
            output = root / 'test-setup-output.txt'
            with output.open('wb') as capture:
                result = subprocess.run(['powershell.exe', '-NoProfile', '-EncodedCommand', encoded],
                                        cwd=root, stdin=subprocess.DEVNULL, stdout=capture,
                                        stderr=subprocess.STDOUT, timeout=40,
                                        env={**env, 'NES_QA_PASSWORD': password})
            assert result.returncode == 0, output.read_text(encoding='utf-8', errors='replace')
            assert 'Running:' in bat('status')
            state = (root / '.run/service.json').read_bytes()
            assert URL in bat('start')
            assert (root / '.run/service.json').read_bytes() == state
            def api(action, token=None, **fields):
                body = json.dumps(dict(action=action, country_code='TW', **fields)).encode()
                headers = {'Content-Type': 'application/json'}
                if token:
                    headers['Authorization'] = 'Bearer ' + token
                with urlopen(Request(URL + '/api', body, headers), timeout=5) as response:
                    return json.load(response)

            assert api('login', account_code='admin', password=password)['token']
            operator = api('login', account_code='operator', password=password)['token']
            photo = 'data:image/png;base64,' + PNG
            record = api('record_save', operator, equipment_id='eq', form_id='daily',
                         form_updated_at='v1', shift='day', inspector_name='Handoff test',
                         is_draft=False, answers=[dict(value='normal', note='', photo=photo)])
            assert 'stopped' in bat()
            assert 'Local server stopped.' in (root / '.run/service.out.log').read_text()
            assert 'Stopped.' in bat('status')
            assert 'Already stopped.' in bat('stop')
            with socket.socket() as check:
                assert check.connect_ex(('127.0.0.1', 8790)) != 0
            assert URL in bat('start')
            operator = api('login', account_code='operator', password=password)['token']
            assert api('record_answer_photo', operator, record_id=record['id'], position=0)['photo']['url'] == photo
        finally:
            bat('stop')
        for args in (('backup', 'data', 'backup'), ('verify-backup', 'backup'),
                     ('restore', 'backup', 'restored')):
            subprocess.run([str(exe), *args], cwd=root, check=True, timeout=20)
        assert (root / 'restored/inspection-test.sqlite3').is_file()
        assert [photo.read_bytes() for photo in (root / 'restored/photos').iterdir()] == [base64.b64decode(PNG)]
        print('PASS: BAT toggle, explicit commands, port collision, first setup, 4-character login, restart, graceful stop, backup and restore')


if __name__ == '__main__':
    run()
