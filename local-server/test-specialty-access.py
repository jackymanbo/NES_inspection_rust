"""Verify managed specialty-form data isolation against the packaged HTTP service."""
import json
import os
import secrets
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
from contextlib import closing
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen
from uuid import uuid4

MONTH, DAY = '2024-02', '2024-02-01'
PHOTO = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jKXcAAAAASUVORK5CYII='
SHARED, HIDDEN, FOREIGN = 'qc-shared', 'qc-hidden', 'qc-foreign'
RESOURCES = ('cadre', 'maintenance', 'crane_daily', 'crane_monthly', 'crane_settings',
             'environment', 'environment_settings', 'scale', 'scrap')


def run(exe):
    with tempfile.TemporaryDirectory(prefix='nes-specialty-access-') as directory:
        data = Path(directory)
        passwords = {role: secrets.token_urlsafe(18) for role in ('admin', 'supervisor', 'operator')}
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            port = sock.getsockname()[1]
        url = f'http://127.0.0.1:{port}'
        env = dict(os.environ, NES_TEST_DATA=str(data), NES_TEST_PORT=str(port),
                   **{f'NES_{k.upper()}_PASSWORD': v for k, v in passwords.items()})
        with subprocess.Popen([exe], cwd=exe.parent, env=env) as proc:
            try:
                for _ in range(200):
                    if proc.poll() is not None:
                        raise AssertionError('service exited during boot')
                    try:
                        with urlopen(url, timeout=.5):
                            break
                    except (URLError, TimeoutError):
                        time.sleep(.1)
                else:
                    raise AssertionError('local service timed out')
                exercise(url, data/'inspection-test.sqlite3', passwords)
            finally:
                proc.terminate()
                proc.wait(timeout=10)


def exercise(url, db_path, passwords):
    def call(action, token=None, country='TW', **body):
        headers = {'Content-Type': 'application/json'}
        if token:
            headers['Authorization'] = f'Bearer {token}'
        req = Request(url+'/api', json.dumps(dict(action=action, country_code=country, **body)).encode(), headers)
        try:
            with urlopen(req, timeout=8) as r:
                return r.status, json.load(r)
        except HTTPError as error:
            with error:
                return error.code, json.load(error)

    def ok(action, token=None, country='TW', **body):
        status, result = call(action, token, country, **body)
        assert status == 200, (action, status, result.get('error'))
        return result

    def deny(action, token, country='TW', **body):
        status, result = call(action, token, country, **body)
        assert status == 403, (action, status, result.get('error'))

    with closing(sqlite3.connect(db_path)) as db, db:
        db.execute('PRAGMA foreign_keys=ON')
        db.execute("UPDATE country_grants SET department_id='dept' WHERE country_id='TW' AND account_code='supervisor'")
        for country, dep in [('TW', SHARED), ('TW', HIDDEN), ('VM', FOREIGN)]:
            db.execute('INSERT INTO departments VALUES(?,?,?)', (dep, country, json.dumps(dict(id=dep, name_zh=dep, is_active=True))))
            eq, form = f'{dep}-crane', f'{dep}-pm'
            db.execute('INSERT INTO equipment VALUES(?,?,?,?,?)', (eq, country, dep, eq, json.dumps(dict(
                id=eq, department_id=dep, equipment_code=eq, name_zh='Fixture \u8d77\u91cd\u6a5f', machine_no=eq))))
            pm_eq = f'{dep}-pump'
            db.execute('INSERT INTO equipment VALUES(?,?,?,?,?)',(pm_eq,country,dep,pm_eq,json.dumps(dict(
                id=pm_eq,department_id=dep,equipment_code=pm_eq,name_zh='Maintenance fixture pump'))))
            db.execute("INSERT INTO forms VALUES(?,?,'maintenance')", (form, country))
            doc = dict(id=form, kind='maintenance', form_name='QR18-04 QA', updated_at='v1', items=[dict(name={'zh': 'Fixture'})])
            db.execute("INSERT INTO form_versions VALUES(?,'v1',?,1)", (form, json.dumps(doc)))
            db.execute("INSERT INTO assignments VALUES(?,?,?,'maintenance')", (pm_eq, form, country))
            for kind in ('daily', 'monthly'):
                record = dict(id=str(uuid4()), country_code=country, department_id=dep, equipment_id=eq, kind=kind,
                              inspection_date=DAY, revision=1, completed=True, confirmed_at=None, inspector_name=dep, results=[])
                db.execute('INSERT INTO crane_records VALUES(?,?,?,?,?,?,1,?)', (record['id'], country, dep, eq, kind, DAY, json.dumps(record)))
        for dep in (SHARED,HIDDEN):
            eq, form = dep+'-lube', dep+'-oil'
            db.execute('INSERT INTO equipment VALUES(?,?,?,?,?)',(eq,'TW',dep,eq,json.dumps(dict(
                id=eq,department_id=dep,equipment_code=eq,name_zh='Oil replacement equipment'))))
            db.execute("INSERT INTO forms VALUES(?,'TW','maintenance')",(form,))
            doc=dict(id=form,kind='maintenance',updated_at='v1',form_name='QR158-03',items=[dict(
                name={'zh':'Oil filter','en':'Oil filter'},standard={'zh':'OK'},method={'zh':'Observe'},
                cycle={'zh':'Monthly'},schedule=[dict(month=m,cycle_code='M') for m in (2,3)])])
            db.execute("INSERT INTO form_versions VALUES(?,'v1',?,1)",(form,json.dumps(doc)))
            db.execute("INSERT INTO assignments VALUES(?,?,'TW','maintenance')",(eq,form))
        db.execute("UPDATE country_grants SET department_id=? WHERE account_code='supervisor' AND country_id='VM'", (FOREIGN,))
        db.execute("DELETE FROM country_grants WHERE account_code='supervisor' AND country_id='MX'")
    admin, lead = (ok('login', account_code=role, password=passwords[role])['token'] for role in ('admin','supervisor'))
    group = ok('access_group_save', admin, revision=0, name='Cross-department specialist view only',
               department_ids=[SHARED], permissions={r: dict(view=True) for r in RESOURCES}, is_active=True)['result']
    ok('access_membership_save', admin, account_id='supervisor', revision=0, group_ids=[group['id']], managed=True)
    assert ok('workspace', lead, 'VM')['profile']['country_code']=='VM'

    def seed(dep, country):
        eq = dep+'-crane'
        crane_photo=ok('crane_photo_upload',admin,country,equipment_id=eq,photo=PHOTO)['photo']['id']
        crane = ok('crane_template_save', admin, country, equipment_id=eq, revision=0,
                   items=[dict(id=1,name={'zh': 'Fixture'},standard={'zh': 'Verify'},reference_photo_id=crane_photo)])['template']
        with closing(sqlite3.connect(db_path)) as db, db:
            db.execute("UPDATE crane_records SET payload=json_set(payload,'$.template_snapshot',json(?)) WHERE equipment_id=? AND country_id=? AND kind='monthly'",
                       (json.dumps(crane['items']),eq,country))
        scale_body=dict(department_id=dep,month=MONTH,revision=0,document=dict(weightId=dep,minimum='4.8',maximum='5.2',rows=[
            dict(number=dep,days={'1':dict(value='5.0',inspector=dep)})]))
        scale = ok('scale_save',admin,country,**scale_body)['record']
        env_item=dict(id='qa',area_no='1',area={'zh': dep},**{k:{} for k in ('content','frequency','cleaning_time','responsible','note')})
        env_photo=ok('environment_photo_upload',admin,country,department_id=dep,photo=PHOTO)['photo']['id']
        ok('environment_template_save',admin,country,department_id=dep,revision=0,items=[env_item],map_photo_id=env_photo)
        env_body=dict(department_id=dep,inspection_date=DAY,revision=0,template_revision=1,results=[dict(value='O',note=dep)],inspector=dep,confirmed=False)
        environment=ok('environment_record_save',admin,country,**env_body)['record']
        cadre=ok('cadre_bulk_entry',admin,country,department_id=dep,inspection_date=DAY,revision=0,template_revision=0,
                 duty_name=dep,inspection_confirmed=True)['record']
        fire=[]
        for kind in (1,2,3):
            common=dict(id=str(uuid4()),department_id=dep,implementer_name=dep,responsible_area=dep,status='draft')
            if kind==1:
                fields=('fire_use','electrical_wiring','cigarette','shutdown_fire','combustibles')
                payload=dict(common,inspection_month=MONTH,entries=[dict(day=i,note='',**dict.fromkeys(fields,'O')) for i in range(1,30)])
                row=ok('fire_daily_save',admin,country,record=payload)['record']
            else:
                payload=dict(common,form_type=kind,inspection_date=DAY,entries=[dict(item=i,status='NA',note='') for i in range(1,10)])
                row=ok('fire_attachment_save',admin,country,form_type=kind,record=payload)['record']
            fire.append(row)
        pm_body=dict(id=str(uuid4()),equipment_id=dep+'-pump',form_id=dep+'-pm',form_updated_at='v1',year=2024,status='draft',performer_name=dep,rows=[
            dict(item_index=0,cycle_code='M',cycle_text='Monthly',planned_start=DAY,planned_end='2024-02-29',completed_date=DAY,note=dep)])
        pm=ok('maintenance_save',admin,country,**pm_body)['record']
        scrap_body=dict(department_id=dep,month=MONTH,revision=0,quote_revision=0,details=dict(note=dep),
                        quotes=[dict(item='Fixture scrap',price=None)],rows=[dict(id=str(uuid4()),group_name=dep,
                        item='Fixture scrap',barrel_no='1',scrap_no='1',note=dep,gross_weight=2,tare_weight=1)])
        scrap=ok('scrap_save',admin,country,**scrap_body)['record']
        return dict(crane=crane,crane_photo=crane_photo,env_photo=env_photo,scale_body=scale_body,scale=scale,environment=environment,env_body=env_body,
                    cadre=cadre,fire=fire,pm=pm,pm_body=pm_body,scrap=scrap,scrap_body=scrap_body)

    shared, hidden, foreign=(seed(dep,c) for dep,c in [(SHARED,'TW'),(HIDDEN,'TW'),(FOREIGN,'VM')])
    for dep,fixture in ((SHARED,shared),(HIDDEN,hidden)):
        oil_body=dict(fixture['pm_body'],id=str(uuid4()),equipment_id=dep+'-lube',form_id=dep+'-oil')
        fixture['oil']=ok('maintenance_save',admin,**oil_body)['record']
        fixture['oil_body']=oil_body
    def scoped_reads(dep):
        eq=dep+'-crane'
        return [
            ('crane_month',dict(equipment_id=eq,kind='daily',month=MONTH),'records'),
            ('crane_month',dict(equipment_id=eq,kind='monthly',month=MONTH),'records'),
            ('crane_template_get',dict(equipment_id=eq),'template'),
            ('environment_get',dict(department_id=dep,inspection_date=DAY),'record'),
            ('environment_get',dict(department_id=dep,settings=True),'template'),
            ('scale_get',dict(department_id=dep,month=MONTH),'record'),
            ('cadre_month',dict(department_id=dep,month=MONTH),'records'),
            ('scrap_get',dict(department_id=dep,month=MONTH),'record')]
    for action,params,key in scoped_reads(SHARED):
        data=ok(action,lead,**params)[key]
        assert data, (action,key)
        if isinstance(data,list):
            assert {r['department_id'] for r in data}=={SHARED},action
    for dep in (HIDDEN, FOREIGN):
        for action,params,_ in scoped_reads(dep):
            deny(action,lead,**params)
    def isolation():
        workspace=ok('workspace',lead)
        assert {r['id'] for r in workspace['maintenanceRecords']}=={shared['pm']['id'],shared['oil']['id']}
        for kind in (1,2,3):
            action='fire_daily_list' if kind==1 else 'fire_attachment_list'
            args={} if kind==1 else dict(form_type=kind)
            doc=ok(action,lead,month=MONTH,**args)
            assert {r['id'] for r in doc['records']}=={shared['fire'][kind-1]['id']},action
        for kind in (2,3):
            rows=ok('fire_attachment_dashboard_list',lead,form_type=kind,month=MONTH)['records']
            assert [(row['department_id'],row['responsible_area']) for row in rows]==[(SHARED,SHARED)]
            assert all(not ({'implementer_name','manager_signature','situation_report'} & row.keys()) for row in rows)
    isolation()
    assert ok('crane_photo_get',lead,equipment_id=SHARED+'-crane',photo_id=shared['crane_photo'])['photo']['url']==PHOTO
    assert ok('environment_photo_get',lead,department_id=SHARED,photo_id=shared['env_photo'],
              record_id=shared['environment']['id'])['photo']['url']==PHOTO
    for other in (hidden,foreign):
        deny('crane_photo_get',lead,equipment_id=SHARED+'-crane',photo_id=other['crane_photo'])
        deny('environment_photo_get',lead,department_id=SHARED,photo_id=other['env_photo'])
    deny('crane_photo_upload',lead,equipment_id=SHARED+'-crane',photo=PHOTO)
    deny('environment_photo_upload',lead,department_id=SHARED,photo=PHOTO)
    vm=ok('workspace',lead,'VM')['maintenanceRecords']
    assert {r['id'] for r in vm}=={foreign['pm']['id']}
    deny('workspace',lead,'MX')

    # Submit well-shaped updates with the real current revisions. A denied or identical
    # edit must not create a new revision, a replacement record, or an audit row.
    deny('scale_save',lead,**dict(shared['scale_body'],revision=1))
    deny('environment_record_save',lead,**dict(shared['env_body'],revision=1))
    deny('environment_template_save',lead,department_id=SHARED,revision=1,items=[])
    deny('crane_template_save',lead,equipment_id=SHARED+'-crane',revision=1,items=shared['crane']['items'])
    for kind in ('daily','monthly'):
        deny('crane_save',lead,equipment_id=SHARED+'-crane',kind=kind,inspection_date=DAY,revision=1,
             inspector_name=SHARED,leader_name='',supervisor_name='',confirmed=False,completed=True)
    deny('maintenance_save',lead,**dict(shared['pm_body'],updated_at=shared['pm']['updated_at']))
    deny('maintenance_save',lead,**dict(shared['oil_body'],updated_at=shared['oil']['updated_at']))
    for kind,row in enumerate(shared['fire'],1):
        action='fire_daily_save' if kind==1 else 'fire_attachment_save'
        args={} if kind==1 else dict(form_type=kind)
        deny(action,lead,record=row,**args)
    deny('scrap_quotes_save',lead,month=MONTH,currency='TWD',revision=0,details={},quotes=[])
    deny('scrap_save',lead,**dict(shared['scrap_body'],revision=1,details=shared['scrap']['details']))
    assert ok('scrap_get',admin,department_id=SHARED,month=MONTH)['record']['revision']==1
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute("SELECT count(*) FROM scrap_audit WHERE country_id='TW' AND actor='supervisor'").fetchone()==(0,)
    def revoke():
        nonlocal group
        group=ok('access_group_save',admin,id=group['id'],revision=group['revision'],name=group['name'],department_ids=[SHARED],
                 permissions=group['permissions'],is_active=False)['result']
    exercise_readonly_ui(url, passwords['supervisor'], revoke)
    for action,params,_ in scoped_reads(SHARED):
        deny(action,lead,**params)
    deny('crane_photo_get',lead,equipment_id=SHARED+'-crane',photo_id=shared['crane_photo'])
    deny('environment_photo_get',lead,department_id=SHARED,photo_id=shared['env_photo'])
    assert ok('workspace',lead)['maintenanceRecords']==[]
    assert ok('fire_daily_list',lead,month=MONTH)['records']==[]
    assert ok('fire_attachment_dashboard_list',lead,form_type=2,month=MONTH)['records']==[]
    assert ok('workspace',lead,'VM')['maintenanceRecords'][0]['id']==foreign['pm']['id']
    print('PASS: managed specialty view with data, unrelated departments and country isolation, private photos, denied writes, live revocation, VM access unchanged')
    # Promote the same supervisor on the same department, first to editing and
    # then to reviewing only. Both transitions must take effect on the same token.
    def grant(permissions):
        nonlocal group
        group=ok('access_group_save',admin,id=group['id'],revision=group['revision'],name=group['name'],
                 department_ids=[SHARED],permissions=permissions,is_active=True)['result']
    grant(dict(environment=dict(view=True,edit=True),scale=dict(view=True,edit=True)))
    scale=ok('scale_save',lead,**dict(shared['scale_body'],revision=1))['record']
    assert scale['revision']==2
    env_body=dict(shared['env_body'],revision=1,results=[dict(value='O',note='edited by delegated supervisor')])
    for dep in (HIDDEN,FOREIGN):
        deny('environment_record_save',lead,**dict(env_body,department_id=dep))
    deny('environment_record_save',lead,**dict(env_body,confirmed=True))
    env_saved=ok('environment_record_save',lead,**env_body)['record']
    assert env_saved['revision']==2 and env_saved['confirmed_at'] is None and env_saved['updated_by']=='supervisor'
    submissions=[]
    for kind,row in enumerate(shared['fire'],1):
        action='fire_daily_save' if kind==1 else 'fire_attachment_save'
        review='fire_daily_review' if kind==1 else 'fire_attachment_review'
        args={} if kind==1 else dict(form_type=kind)
        body=dict(row,status='submitted')
        if kind==1:body['inspection_month']=MONTH
        submitted=ok(action,lead,record=body,**args)['record']
        assert submitted['status']=='submitted' and submitted['updated_by']=='supervisor'
        decision=dict(args,id=row['id'],updated_at=submitted['updated_at'],decision='confirm',
                      manager_name='QA supervisor',manager_signature='QA signature',manager_disposition='Checked')
        deny(review,lead,**decision)
        submissions.append((action,review,body,decision,args,submitted))
    grant(dict(environment=dict(view=True,approve=True)))
    deny('scale_save',lead,**dict(shared['scale_body'],revision=2))
    approved_body=dict(env_body,revision=2,confirmed=True)
    deny('environment_record_save',lead,**dict(approved_body,inspector='tampered inspector'))
    deny('environment_record_save',lead,**dict(approved_body,results=[dict(value='O',note='changed')]))
    deny('environment_record_save',lead,**dict(approved_body,inspection_date='2024-02-02',revision=0))
    record=ok('environment_record_save',lead,**approved_body)['record']
    assert record['confirmed_by']=='supervisor' and record['revision']==3 and record['results']==env_saved['results']
    for action,review,body,decision,args,submitted in submissions:
        deny(action,lead,record=dict(body,updated_at=submitted['updated_at'],status='draft'),**args)
        confirmed=ok(review,lead,**decision)['record']
        assert confirmed['status']=='confirmed' and confirmed['updated_by']=='supervisor'
        assert confirmed['entries']==submitted['entries'] and confirmed['implementer_name']==submitted['implementer_name']
        assert call(review,lead,**decision)[0]==409
    print('PASS: delegated editing and approval are independent for environment and all three fire forms; review-only preserves the submitted answers')


def exercise_readonly_ui(url, password, revoke):
    from playwright.sync_api import expect, sync_playwright
    expect.set_options(timeout=15000)
    with sync_playwright() as pw, pw.chromium.launch(channel='chrome') as browser:
        page=browser.new_page(service_workers='block')
        errors=[]; external=[]
        page.on('pageerror',lambda error: errors.append(str(error)))
        page.on('request',lambda req: external.append(req.url) if not req.url.startswith(url+'/') else None)
        page.goto(url,wait_until='domcontentloaded')
        page.locator('#loginButton').click()
        page.locator('#loginAccount').fill('supervisor'); page.locator('#loginPassword').fill(password)
        page.locator('#loginForm button').click()
        expect(page.locator('#localCountry')).to_be_visible()
        page.locator('#primaryLanguage').select_option('en'); page.locator('#secondaryLanguage').select_option('')
        def view(name): page.locator(f'[data-view="{name}"]').click()
        def only(selector, value=SHARED): expect(page.locator(selector+' option')).to_have_count(1); expect(page.locator(selector)).to_have_value(value)
        view('scale'); only('#scDept'); page.locator('#scMonth').fill(MONTH)
        expect(page.locator('[data-sc-number="0"]')).to_have_value(SHARED)
        expect(page.locator('[data-sc-value="0:1"]')).to_have_value('5.0')
        expect(page.locator('[data-sc-value="0:1"]')).to_be_disabled()
        expect(page.locator('#scSave')).to_be_disabled()
        view('scrap'); only('#scDept'); page.locator('#scMonth').fill(MONTH)
        row=page.locator('[data-sc-field="row:0:note"]')
        expect(row).to_have_value(SHARED); expect(row).to_be_disabled(); expect(page.locator('#scSave')).to_be_disabled()
        view('environment'); only('#envDept'); page.locator('#envDate').fill(DAY)
        note=page.locator('[name=note0]')
        expect(note).to_have_value(SHARED); expect(note).to_be_disabled(); expect(page.locator('#envSave')).to_be_disabled()
        view('environmentManage'); only('#envDept')
        expect(page.locator('#envSave')).to_be_disabled()
        for route in ('craneDaily','craneMonthly'):
            view(route); only('#craneEquipment',SHARED+'-crane'); page.locator('#craneMonth').fill(MONTH)
            expect(page.locator('#cranePrint')).to_be_enabled()
            button=page.locator('#craneEdit')
            expect(button).to_have_text('View inspection record')
            button.click()
            expect(page.locator('#craneForm [name=inspector]')).to_have_value(SHARED)
            expect(page.locator('#craneForm [name=inspector]')).to_be_disabled()
            expect(page.locator('#craneForm button[type=submit]')).to_be_disabled()
            page.locator('#craneClose').click()
            if route=='craneDaily':
                expect(page.locator('[data-crane-day="2"]').first).to_be_disabled()
            if route=='craneMonthly':
                page.wait_for_function("() => document.querySelector('#craneSheet [data-crane-photo] img')?.naturalWidth > 0")
            page.locator('#craneMonth').fill('2024-03')
            expect(page.locator('#cranePrint')).to_be_enabled()
            expect(button).to_be_disabled()
        view('qr04'); page.locator('#pmYear').fill('2024'); page.locator('#pmYear').press('Tab')
        pm=page.locator('[data-pm-open]')
        expect(pm).to_have_count(1); expect(pm).to_have_attribute('data-pm-open',SHARED+'-pump')
        pm.click(); page.locator('[data-pm-record]').click()
        expect(page.locator('#maintenanceName')).to_have_value(SHARED)
        expect(page.locator('#maintenanceName')).to_be_disabled()
        expect(page.locator('#maintenanceEditor [data-field=note]')).to_have_value(SHARED)
        expect(page.locator('#saveMaintenanceDraft')).to_have_count(0)
        expect(page.locator('#confirmMaintenance')).to_have_count(0)
        page.locator('#closeMaintenance').click()
        page.locator('#pmBackCards').click()
        view('fireDaily'); page.locator('#fireMonthFilter').fill(MONTH)
        expect(page.locator('#fireNew')).to_be_disabled()
        def open_fire_row():
            area=page.get_by_role('cell',name=SHARED,exact=True).first
            expect(area).to_be_visible()
            expect(page.locator('#content')).not_to_contain_text(HIDDEN)
            expect(page.locator('#content')).not_to_contain_text(FOREIGN)
            area.locator('..').get_by_role('button').click()
        open_fire_row()
        expect(page.locator('#fireArea')).to_have_value(SHARED)
        expect(page.locator('[data-fire-day="1"]').first).to_have_value('O')
        expect(page.locator('[data-fire-day="1"]').first).to_be_disabled()
        expect(page.locator('#fireDraftSave,#fireSubmit,#fireConfirm')).to_have_count(0)
        for kind in (2,3):
            page.locator(f'[data-fire-form-tab="{kind}"]').click()
            page.locator('#fireAttachmentDateFilter').fill(DAY)
            expect(page.locator('#fireAttachmentNew')).to_be_disabled()
            open_fire_row()
            expect(page.locator('#fireAttachmentArea')).to_have_value(SHARED)
            expect(page.locator('#fireAttachmentImplementer')).to_be_disabled()
            expect(page.locator('#fireAttachmentDraft,#fireAttachmentSubmit,#fireAttachmentConfirm')).to_have_count(0)
        print('PASS: maintenance and the three fire forms open existing cross-department records as read-only')
        view('oilReplacement'); only('#oilDept'); only('#oilEquipment',SHARED+'-lube')
        page.locator('#oilYear').fill('2024'); page.locator('#oilYear').press('Tab')
        expect(page.locator('#oilEditItems')).to_have_count(0)
        expect(page.locator('[data-oil-add="0:3"]')).to_have_count(2)
        expect(page.locator('[data-oil-add="0:3"]:disabled')).to_have_count(2)
        page.locator('.oil-entry[data-oil-record]').click()
        expect(page.locator('#maintenanceName')).to_have_value(SHARED)
        expect(page.locator('#maintenanceName')).to_be_disabled()
        expect(page.locator('#maintenanceEditor [data-field=note]')).to_have_value(SHARED)
        expect(page.locator('#saveMaintenanceDraft,#confirmMaintenance')).to_have_count(0)
        page.locator('#closeMaintenance').click()
        view('cadreManage'); only('#cadreDept'); page.locator('#cadreMonth').fill(MONTH)
        expect(page.locator('.cadre-paper')).to_contain_text(SHARED)
        page.locator('#cadreMode').click()
        page.locator('[data-cadre-day="1"][data-cadre-item="0"]').click()
        expect(page.locator('#cadreForm [name=note0]')).to_be_disabled()
        expect(page.locator('#cadreSave')).to_be_disabled()
        page.locator('#cadreCancel').click()
        view('craneMonthlyManage'); only('#craneManageDept'); only('#craneManageEquipment',SHARED+'-crane')
        page.wait_for_function("() => document.querySelector('#craneTemplatePreview [data-crane-photo] img')?.naturalWidth > 0")
        expect(page.locator('#craneTemplateEdit')).to_be_disabled()
        print('PASS: managed view-only access opens oil, cadre and crane-template records without edit or setup actions')

        expect(page.locator('[data-view=craneDailyBatch]')).to_have_count(0)
        expect(page.locator('[data-view=supervisorFormBatch]')).to_have_count(0)
        revoke()
        view('board'); page.locator('#refresh').click()
        for route in ('scale','scrap','environment','environmentManage','craneDaily','craneMonthly','qr04','oilReplacement','fireDaily','cadreManage','craneMonthlyManage'):
            expect(page.locator(f'[data-view="{route}"]')).to_have_count(0)
        assert not errors,errors
        assert not external,external
    print('PASS: real specialty views show only assigned department data, prevent editing and drop the routes after revocation and refresh')


if __name__=='__main__':
    run(Path(sys.argv[1]).resolve(strict=True))
