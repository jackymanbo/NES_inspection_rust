"""Exercise a package upgrade with a committed record and a browser's pending work."""
import argparse
import base64
import hashlib
import json
import os
import secrets
import socket
import sqlite3
import subprocess
import tempfile
import time
from contextlib import closing, contextmanager
from pathlib import Path
from urllib.request import Request, urlopen
from uuid import uuid4

from playwright.sync_api import expect, sync_playwright

PNG = base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jKXcAAAAASUVORK5CYII=')
IMAGE_URL = 'data:image/png;base64,' + base64.b64encode(PNG).decode()


@contextmanager
def service(exe, env, url):
    with subprocess.Popen([exe], cwd=exe.parent, env=env) as proc:
        try:
            for _ in range(300):
                if proc.poll() is not None:
                    raise AssertionError(f'{exe.name} exited during boot: {proc.returncode}')
                try:
                    with urlopen(url, timeout=.4):
                        break
                except OSError:
                    time.sleep(.1)
            else:
                raise AssertionError('local service timed out')
            yield
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=15)


def run(previous, current, expect_department_upgrade=False, expect_daily_identity=False, expect_maintenance_identity=False):
    with tempfile.TemporaryDirectory(prefix='nes-upgrade-') as directory, sync_playwright() as pw:
        home = Path(directory)
        data, backup, rollback = [home / name for name in ('test-data', 'verified-backup', 'rollback-data')]
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            port = sock.getsockname()[1]
        url = f'http://127.0.0.1:{port}'
        passwords = {role: secrets.token_urlsafe(18) for role in ('operator', 'supervisor', 'admin')}
        env = dict(os.environ, NES_TEST_DATA=str(data), NES_TEST_PORT=str(port),
                   **{f'NES_{role.upper()}_PASSWORD': pwd for role, pwd in passwords.items()})
        def cli(exe, *args):
            subprocess.run([exe, *args], check=True, cwd=exe.parent, env=env, timeout=30)
        def login(page, role):
            page.goto(url, wait_until='domcontentloaded')
            page.locator('#loginButton').click()
            page.locator('#loginAccount').fill(role)
            page.locator('#loginPassword').fill(passwords[role])
            page.locator('#loginForm button').click()
            expect(page.locator('[data-check=eq]')).to_be_visible()
        def start_form(page, shift, inspector, note):
            page.locator('#shift').select_option(shift)
            page.locator('#inspector').fill(inspector)
            page.locator('[data-check=eq]').click()
            page.locator('#check [data-value=normal]').click()
            page.locator('#check [data-note]').fill(note)
            page.locator('#check [data-photo]').set_input_files(dict(name='fixture.png',mimeType='image/png',buffer=PNG))
            expect(page.locator('#check .record-photo')).to_have_attribute('src',IMAGE_URL)
        def persisted(root):
            with closing(sqlite3.connect(root/'inspection-test.sqlite3')) as db:
                schema = db.execute('PRAGMA user_version').fetchone()[0]
                assert db.execute('PRAGMA quick_check').fetchone()==('ok',)
                assert not db.execute('PRAGMA foreign_key_check').fetchall()
                rows=db.execute('SELECT r.id,r.shift,r.status,r.reviewer,r.reviewed,r.inspector_name,a.note,a.photo FROM records r JOIN record_answers a ON a.record_id=r.id ORDER BY r.shift').fetchall()
            return schema, [(row, (root/'photos'/row[-1]).read_bytes()) for row in rows]
        db_path = data/'inspection-test.sqlite3'
        def save_maintenance(year, seed=False):
            def api(action, token=None, **body):
                headers = {'Content-Type': 'application/json'}
                if token:
                    headers['Authorization'] = f'Bearer {token}'
                request = Request(url+'/api', json.dumps(dict(action=action, country_code='TW', **body)).encode(), headers)
                with urlopen(request, timeout=8) as response:
                    return json.load(response)
            if seed:
                with closing(sqlite3.connect(db_path)) as db, db:
                    db.execute('PRAGMA foreign_keys=ON')
                    for dep, country in [('upgrade-pm-dept','TW'), ('upgrade-oil-dept','TW'), ('upgrade-other-dept','VM')]:
                        db.execute('INSERT INTO departments VALUES(?,?,?)', (dep,country,json.dumps(dict(id=dep,name_zh=dep,is_active=True))))
                    for kind, number in [('pm','QR18-04'), ('oil','QR158-03')]:
                        eq, form, dep = f'upgrade-{kind}-eq', f'upgrade-{kind}-form', f'upgrade-{kind}-dept'
                        db.execute("INSERT INTO equipment VALUES(?,'TW',?,?,?)", (eq,dep,eq,json.dumps(dict(id=eq,department_id=dep,equipment_code=eq,name_zh=eq))))
                        db.execute("INSERT INTO forms VALUES(?,'TW','maintenance')",(form,))
                        item = dict(name={'zh':'Fixture'}, standard={'zh':'OK'}, method={'zh':'Observe'},
                                    cycle={'zh':'Monthly'}, schedule=[dict(month=2,cycle_code='M')])
                        doc = dict(id=form,kind='maintenance',form_name=number,updated_at='v1',items=[item])
                        db.execute("INSERT INTO form_versions VALUES(?,'v1',?,1)",(form,json.dumps(doc)))
                        db.execute("INSERT INTO assignments VALUES(?,?,'TW','maintenance')",(eq,form))
            token = api('login',account_code='admin',password=passwords['admin'])['token']
            for kind in ('pm','oil'):
                day = f'{year}-02-01'
                result = api('maintenance_save',token,id=str(uuid4()),equipment_id=f'upgrade-{kind}-eq',
                             form_id=f'upgrade-{kind}-form',form_updated_at='v1',year=year,status='draft',performer_name=kind,
                             rows=[dict(item_index=0,cycle_code='M',cycle_text='Monthly',planned_start=day,
                                        planned_end=f'{year}-02-28',completed_date=day,note=f'{kind}-{year}')])
                assert result['record']['year']==year
        def maintenance_snapshot(root, year):
            with closing(sqlite3.connect(root/'inspection-test.sqlite3')) as db:
                return db.execute('SELECT id,equipment_id,form_id,form_version,status,created_by,updated_at,payload FROM maintenance_records WHERE year=? ORDER BY equipment_id',(year,)).fetchall()
        def assert_owners(root, day_shifts, maintenance_years):
            with closing(sqlite3.connect(root/'inspection-test.sqlite3')) as db:
                assert db.execute('SELECT shift,owning_department_id FROM records ORDER BY shift').fetchall()==[(shift,'dept') for shift in day_shifts]
                assert db.execute('SELECT year,owning_department_id FROM maintenance_records ORDER BY year,owning_department_id').fetchall()==[
                    (year,dep) for year in maintenance_years for dep in ('upgrade-oil-dept','upgrade-pm-dept')]
        def check_department_constraints():
            def rejected(db, sql, message):
                try:
                    db.execute(sql)
                except sqlite3.IntegrityError as error:
                    assert str(error)==message,(sql,str(error))
                else:
                    raise AssertionError(f'unexpected write: {sql}')
            with closing(sqlite3.connect(db_path)) as db:
                db.execute('PRAGMA foreign_keys=ON')
                for table in ('records','maintenance_records'):
                    columns = [x[1] for x in db.execute(f'PRAGMA table_info({table})')]
                    # Clone a valid row: use a different date for the daily slot so uniqueness cannot mask the owner check.
                    values = {'id': "'rejected-test'", 'day': "'2099-01-01'", 'owning_department_id': "'upgrade-other-dept'"}
                    rejected(db, f"INSERT INTO {table} SELECT {','.join(values.get(c,c) for c in columns)} FROM {table} LIMIT 1",
                             'invalid record department')
                    for change in ("owning_department_id=NULL", "owning_department_id='upgrade-other-dept'",
                                   "owning_department_id=CASE WHEN owning_department_id='upgrade-pm-dept' THEN 'dept' ELSE 'upgrade-pm-dept' END",
                                   "equipment_id='upgrade-oil-eq'", "country_id='VM'"):
                        rejected(db,f'UPDATE {table} SET {change}','record department or identity cannot be changed')
        def open_day_history(page, record_id):
            page.locator('[data-view=history]').click()
            page.locator(f'[data-record="{record_id}"]').click()
            expect(page.locator('#detail .record-photo')).to_have_attribute('src',IMAGE_URL)
            page.wait_for_function("() => document.querySelector('#detail .record-photo')?.naturalWidth > 0")
        errors, external = [], []
        def watch(page):
            page.on('pageerror', lambda error: errors.append(str(error)))
            page.on('request', lambda req: external.append(req.url) if not req.url.startswith(url+'/') else None)
            return page
        with pw.chromium.launch(channel='chrome') as browser:
            field = browser.new_context(service_workers='allow')
            op = watch(field.new_page())
            with service(previous,env,url):
                login(op,'operator')
                op.wait_for_function('() => navigator.serviceWorker.controller !== null')
                start_form(op,'day','Before upgrade inspector','Signed before replacing package')
                op.locator('#submitCheck').click()
                expect(op.locator('#check')).to_have_count(0)
                lead=watch(browser.new_page(service_workers='block')); login(lead,'supervisor')
                lead.locator('[data-view=approval]').click(); lead.locator('[data-approve]').click()
                lead.locator('#reviewName').fill('Upgrade fixture supervisor')
                lead.locator('#reviewNote').fill('Approved in previous executable')
                lead.locator('#reviewChecked').check(); lead.locator('#reviewApprove').click()
                expect(lead.locator('#dailyReview')).to_have_count(0)
                lead.close()
                if expect_department_upgrade or expect_maintenance_identity:
                    save_maintenance(2024, seed=True)
                    old_maintenance = maintenance_snapshot(data, 2024)
                    assert len(old_maintenance)==2
                schema_before, before=persisted(data)
                if expect_department_upgrade:
                    assert schema_before==29
                if expect_daily_identity:
                    assert schema_before==30
                if expect_maintenance_identity:
                    assert schema_before==31
                (old_row, old_photo),=before
                assert old_row[1:4]==('day','approved','supervisor') and old_row[4] and old_photo==PNG
                field.set_offline(True)
                start_form(op,'night','Offline upgrade inspector','Prepared offline in previous executable')
                op.locator('#submitCheck').click(); expect(op.locator('#check')).to_have_count(0)
                expect(op.locator('#localQueue details')).to_have_count(1)
            cli(previous,'backup',data,backup)
            cli(current,'verify-backup',backup)
            cli(current,'restore',backup,rollback)
            assert persisted(rollback)==(schema_before,before)
            assert persisted(data)==(schema_before,before)
            replay_payloads = []
            def trace_queued(req):
                if req.url==url+'/api' and req.method=='POST':
                    body=req.post_data_json
                    if body.get('action')=='record_save' and body.get('inspector_name')=='Offline upgrade inspector':
                        replay_payloads.append(body)
            op.on('request',trace_queued)
            with service(current,env,url):
                field.set_offline(False)
                expect(op.locator('[data-check=eq]')).to_have_count(0)
                booted_schema, booted=persisted(data)
                assert booted_schema>=schema_before and booted==before, 'an expired session must not upload pending work'
                if expect_daily_identity:
                    assert booted_schema==31
                    with closing(sqlite3.connect(data/'inspection-test.sqlite3')) as db:
                        assert db.execute("SELECT record_id,json_extract(identity,'$.equipment_code') FROM daily_equipment_identity").fetchall()==[(old_row[0],'TEST-01')]

                if expect_maintenance_identity:
                    assert booted_schema==32
                    assert maintenance_snapshot(data,2024)==old_maintenance
                    save_maintenance(2025)
                    with closing(sqlite3.connect(data/'inspection-test.sqlite3')) as db:
                        labels = db.execute("SELECT r.year,i.record_id,json_extract(i.identity,'$.equipment_code') FROM maintenance_records r JOIN maintenance_equipment_identity i ON i.record_id=r.id ORDER BY r.year,r.equipment_id").fetchall()
                        assert labels[:2]==[(2024,row[0],row[1]) for row in old_maintenance]
                        assert [(year,code) for year,_,code in labels[2:]]==[(2025,'upgrade-oil-eq'),(2025,'upgrade-pm-eq')]
                        try:
                            db.execute("UPDATE maintenance_equipment_identity SET identity='{}'")
                        except sqlite3.IntegrityError as error:
                            assert str(error)=='record equipment identity cannot be changed'
                        else:
                            raise AssertionError('maintenance equipment identity changed')
                if expect_department_upgrade:
                    assert booted_schema==30
                    assert maintenance_snapshot(data, 2024)==old_maintenance
                    assert_owners(data, ['day'], [2024])
                    save_maintenance(2025)
                login(op,'operator')
                deadline = time.monotonic()+30
                while len(persisted(data)[1])!=2 and time.monotonic()<deadline:
                    op.wait_for_timeout(100)
                expect(op.locator('#localQueue')).to_be_hidden()
                schema_after, after=persisted(data)
                assert schema_after>=schema_before and len(after)==2 and after[0]==before[0],after
                queued, photo=after[1]
                assert queued[1:3]==('night','pending') and queued[5:7]==('Offline upgrade inspector','Prepared offline in previous executable') and photo==PNG
                assert replay_payloads and replay_payloads[-1]['client_request_id']
                replay=replay_payloads[-1]
                op.remove_listener('request',trace_queued)
                result=op.evaluate("""async body => {
                    const response=await fetch('/api',{method:'POST',headers:{'Content-Type':'application/json',
                        Authorization:'Bearer '+localStorage.getItem('inspection_token')},body:JSON.stringify(body)});
                    return [response.status,(await response.json()).id];
                }""",replay)
                assert result==[200,queued[0]],result
                op.reload(wait_until='domcontentloaded')
                expect(op.locator('[data-check=eq]')).to_be_visible()
                expect(op.locator('#localQueue')).to_be_hidden()
                assert persisted(data)==(schema_after,after)
                with closing(sqlite3.connect(data/'inspection-test.sqlite3')) as db:
                    assert db.execute("SELECT count(*) FROM daily_receipts WHERE action='record_save' AND request_id=?",(replay['client_request_id'],)).fetchone()==(1,)
                assert len(list((data/'photos').iterdir()))==2
                if expect_daily_identity:
                    with closing(sqlite3.connect(data/'inspection-test.sqlite3')) as db:
                        entries = db.execute("SELECT r.shift,r.owning_department_id,i.record_id,json_extract(i.identity,'$.equipment_code') FROM records r JOIN daily_equipment_identity i ON i.record_id=r.id ORDER BY r.shift").fetchall()
                        assert entries==[('day','dept',old_row[0],'TEST-01'),('night','dept',queued[0],'TEST-01')]
                        try:
                            db.execute("UPDATE daily_equipment_identity SET identity=json_object('equipment_code','wrong')")
                        except sqlite3.IntegrityError as error:
                            assert str(error)=='record equipment identity cannot be changed'
                        else:
                            raise AssertionError('daily equipment identity changed')

                if expect_department_upgrade:
                    check_department_constraints()
                    assert_owners(data, ['day','night'], [2024,2025])
                    assert maintenance_snapshot(data,2024)==old_maintenance
                lead=watch(browser.new_page(service_workers='block')); login(lead,'supervisor')
                open_day_history(lead,old_row[0])
                lead.close()
            with service(previous,dict(env,NES_TEST_DATA=str(rollback)),url):
                rollback_reviewer=watch(browser.new_page(service_workers='block')); login(rollback_reviewer,'supervisor')
                open_day_history(rollback_reviewer,old_row[0])
                assert persisted(rollback)==(schema_before,before)
                if expect_department_upgrade or expect_maintenance_identity:
                    assert maintenance_snapshot(rollback,2024)==old_maintenance
                    assert maintenance_snapshot(rollback,2025)==[]
            assert not errors and not external,(errors,external)
        if expect_department_upgrade:
            print('PASS: old and new daily, preventive-maintenance and oil records retain their original department; invalid SQL writes rejected; rollback preserved old specialty records')
        if expect_daily_identity:
            print('PASS: schema 30 to 31 retained the old equipment identity and captured one immutable identity for the queued record')
        if expect_maintenance_identity:
            print('PASS: schema 31 to 32 preserved annual maintenance and oil records and backfilled immutable equipment labels')
        print(f'PASS: old/new SQLite schema {schema_before}/{schema_after}; signed history, photo bytes, one queued write, verified backup and old executable on restored data')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('previous', type=Path)
    parser.add_argument('current', type=Path)
    parser.add_argument('--expect-department-upgrade', action='store_true', help='Verify the schema 29 to 30 record-owner transition')
    parser.add_argument('--expect-daily-identity', action='store_true', help='Verify schema 30 to 31 daily equipment labels')
    parser.add_argument('--expect-maintenance-identity', action='store_true', help='Verify schema 31 to 32 annual-maintenance and oil equipment labels')
    args=parser.parse_args()
    previous,current=[p.resolve(strict=True) for p in (args.previous,args.current)]
    for p in (previous,current):
        print(f'{p}: {hashlib.sha256(p.read_bytes()).hexdigest()}')
    assert previous!=current,'provide separate executables'
    run(previous,current,args.expect_department_upgrade,args.expect_daily_identity,args.expect_maintenance_identity)
