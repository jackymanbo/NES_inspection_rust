"""Verify old preventive plans/records archive, schema upgrade and restore on loopback."""
import json
import os
import runpy
import secrets
import socket
import sqlite3
import subprocess
import sys
import tempfile
from contextlib import closing
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

from playwright.sync_api import sync_playwright

service = runpy.run_path(str(Path(__file__).with_name('test-windows-upgrade.py')))['service']
PLANS, RECORDS = 'preventive_maintenance_plans', 'preventive_maintenance_records'
STAMP = '2024-03-01T00:00:00Z'


def run(exe, previous=None):
    with tempfile.TemporaryDirectory(prefix='nes-old-maintenance-') as directory:
        root = Path(directory)
        data, backed, restored = (root / n for n in ('data', 'backup', 'restored'))
        export, mapping = root / 'source.json', root / 'mapping.json'
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            port = sock.getsockname()[1]
        url = f'http://127.0.0.1:{port}'
        passwords = {role: secrets.token_urlsafe(24) for role in ('operator', 'supervisor', 'admin')}
        env = dict(os.environ, NES_TEST_PORT=str(port), NES_TEST_DATA=str(data),
                   **{f'NES_{role.upper()}_PASSWORD': password for role, password in passwords.items()})

        def cli(*args, binary=exe, error=None):
            result = subprocess.run([binary, *args], cwd=binary.parent, env=env, capture_output=True,
                                    text=True, encoding='utf-8', timeout=20)
            assert (result.returncode == 0 if error is None else result.returncode != 0 and error in result.stderr), result
            return result.stdout

        def ingest(mode, tables, country='TW', binary=exe, error=None):
            export.write_text(json.dumps(dict(country_code=country, exported_at=STAMP, tables=tables)), encoding='utf-8')
            mapping.write_text(json.dumps(dict(country_code=country, accounts={}, departments={}, equipment={}, forms={})), encoding='utf-8')
            output = cli('import-legacy-forms', mode, data, export, mapping, binary=binary, error=error)
            return json.loads(output) if error is None else None

        def state(folder=data):
            with closing(sqlite3.connect(folder / 'inspection-test.sqlite3')) as db:
                assert db.execute('PRAGMA foreign_key_check').fetchall() == []
                assert db.execute('SELECT count(*) FROM maintenance_records').fetchone() == (0,)
                return db.execute('PRAGMA user_version').fetchone()[0], db.execute(
                    'SELECT seq,country_id,source_table,source_key,body FROM legacy_history ORDER BY seq').fetchall()

        audit = dict(id=1, country_code='TW', action='old-action', entity_type='test', created_at=STAMP)
        old = previous or exe
        with service(old, env, url):
            pass
        ingest('apply', dict(audit_logs=[audit]), binary=old)
        prior_schema, prior_archive = state()
        if previous:
            assert prior_schema in (28, 29)
        with service(exe, env, url):
            pass
        initial = state()
        assert initial == (32, prior_archive), initial
        plan = dict(id=81, country_code='TW', equipment_id=71, assigned_department_id=5, notes='Old plan only')
        record = dict(id=91, country_code='TW', plan_id=81, entered_at=STAMP, details={'note':'Historical evidence'})
        tables = {RECORDS:[record], PLANS:[plan]}  # Deliberately list the child table first.
        check = ingest('check', tables)
        assert check['tables'][PLANS]['new'] == check['tables'][RECORDS]['new'] == 1
        assert state() == initial
        vm_plan = dict(plan, country_code='VM', id=99)
        ingest('apply', {PLANS:[vm_plan]}, country='VM')
        before = state()
        for sample, error in [
            ({RECORDS:[dict(record, plan_id=99)], PLANS:[plan]}, 'missing same-country legacy maintenance plan'),
            ({RECORDS:[dict(record, country_code='VM')], PLANS:[plan]}, 'row belongs to another country'),
            ({RECORDS:[dict(record, details={'password':'SYNTHETIC-REJECT'})], PLANS:[plan]}, 'contains a credential field'),
            ({RECORDS:[dict(record, details={'attachment':'data:image/png;base64,AAAA'})], PLANS:[plan]}, 'contains embedded photos'),
            ({RECORDS:[record, record], PLANS:[plan]}, 'duplicate legacy history ID'),
        ]:
            ingest('apply', sample, error=error)
            assert state() == before
        result = ingest('apply', tables)
        assert all(result['tables'][name]['new'] == 1 for name in (PLANS, RECORDS))
        committed = state()
        replay = ingest('apply', tables)
        assert all(replay['tables'][name]['already_imported'] == 1 for name in (PLANS, RECORDS))
        assert state() == committed
        cli('backup', data, backed)
        cli('verify-backup', backed)
        cli('restore', backed, restored)
        assert state(restored) == committed

        def call(action, token=None, country='TW', **fields):
            req = Request(url+'/api', json.dumps(dict(action=action, country_code=country, **fields)).encode(),
                          {'Content-Type':'application/json', **({'Authorization':'Bearer '+token} if token else {})})
            try:
                with urlopen(req, timeout=8) as r: return r.status, json.load(r)
            except HTTPError as error:
                with error: return error.code, json.load(error)

        with service(exe, dict(env,NES_TEST_DATA=str(restored)), url):
            admin, operator = (call('login',account_code=role,password=passwords[role])[1]['token'] for role in ('admin','operator'))
            for table, expected in ((PLANS,plan),(RECORDS,record)):
                assert call('admin_legacy_history', operator, table=table)[0] == 403
                status, archive = call('admin_legacy_history', admin, table=table)
                assert status == 200 and len(archive['rows']) == 1 and archive['rows'][0]['record'] == expected, archive
                assert archive['rows'][0]['local_account_code'] is None
                status, export_data = call('admin_export', admin, table=table, offset=0, limit=1)
                assert status == 200 and export_data['tables'][table][0]['record'] == expected, export_data
            assert call('admin_legacy_history', admin, country='VM', table=RECORDS)[1]['rows'] == []
            assert call('admin_legacy_history', admin, country='VM', table=PLANS)[1]['rows'][0]['record'] == vm_plan
            assert call('workspace', admin)[1]['maintenanceRecords'] == []
            assert call('admin_legacy_history', admin, table='audit_logs')[1]['rows'][0]['record'] == audit
            with sync_playwright() as pw, pw.chromium.launch(channel='chrome') as browser:
                page = browser.new_page(service_workers='block')
                page.goto(url, wait_until='domcontentloaded')
                page.locator('#loginButton').click()
                page.locator('#loginAccount').fill('admin')
                page.locator('#loginPassword').fill(passwords['admin'])
                page.locator('#loginForm button').click()
                page.locator('[data-view=dataExport]').click()
                for name, expected in ((PLANS,plan),(RECORDS,record)):
                    page.locator('#exportDataset').select_option(name)
                    with page.expect_download() as event:
                        page.locator('#export-json').click()
                    downloaded = json.loads(event.value.path().read_text(encoding='utf-8'))
                    assert downloaded['country_code'] == 'TW' and list(downloaded['tables']) == [name]
                    assert downloaded['tables'][name][0]['record'] == expected
            print('PASS: administrator can download both restored archive tables from the original export UI')
        print('PASS: old maintenance plans/records preserved in SQLite, parent and country verified, no active work orders, replay/rollback/backup and admin export verified')


if __name__ == '__main__':
    run(*(Path(arg).resolve(strict=True) for arg in sys.argv[1:]))
