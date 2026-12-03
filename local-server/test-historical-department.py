"""Prove historical access is independent of the equipment catalog's current department."""
import argparse
import base64
import json
import os
import secrets
import socket
import sqlite3
import subprocess
import tempfile
import time
from contextlib import closing
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen
from uuid import uuid4

PHOTO = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jKXcAAAAASUVORK5CYII='
DEST = 'history-test-destination'


def exercise(url, root, passwords, crane_history, crane_ui, daily_ui, bulk_ui, maintenance_ui, daily_transfer_safety, transfer_preview, transfer_preview_ui):
    database = root / 'inspection-test.sqlite3'

    def call(action, token=None, country='TW', **body):
        headers = {'Content-Type': 'application/json'}
        if token:
            headers['Authorization'] = 'Bearer ' + token
        req = Request(url+'/api', json.dumps(dict(action=action,country_code=country,**body)).encode(), headers)
        try:
            with urlopen(req, timeout=10) as response:
                return response.status, json.load(response)
        except HTTPError as error:
            with error:
                return error.code, json.load(error)

    def ok(action, token=None, **body):
        code, result = call(action,token,**body)
        assert code==200,(action,code,result)
        return result

    def forbid(action, token, **body):
        assert call(action,token,**body)==(403,{'error':'forbidden'}), action

    def login(account, password):
        return ok('login',account_code=account,password=password)['token']

    with closing(sqlite3.connect(database)) as db, db:
        db.execute('PRAGMA foreign_keys=ON')
        db.execute('INSERT INTO departments VALUES(?,?,?)',(DEST,'TW',json.dumps(dict(id=DEST,name_zh=DEST,is_active=True))))
        for account, dept in [('owner-lead','dept'),('destination-lead',DEST)]:
            db.execute("INSERT INTO accounts(code,role,hash) SELECT ?,'supervisor',hash FROM accounts WHERE code='supervisor'",(account,))
            db.execute("INSERT INTO country_grants VALUES(?,'TW',?,'supervisor')",(account,dept))
            for resource in ('daily','maintenance'):
                db.execute("INSERT INTO resource_grants VALUES(?,'TW',?,?,1,1,1,1)",(account,dept,resource))
        db.execute("INSERT INTO forms VALUES('history-test-form','TW','maintenance')")
        doc = dict(id='history-test-form',kind='maintenance',form_name='QR18-04 QA',updated_at='v1',items=[dict(name={'zh':'Fixture'})])
        db.execute("INSERT INTO form_versions VALUES('history-test-form','v1',?,1)",(json.dumps(doc),))
        db.execute("INSERT INTO assignments VALUES('eq','history-test-form','TW','maintenance')")
    admin, old, new, op = (login(account,passwords[role]) for account,role in
                           [('admin','admin'),('owner-lead','supervisor'),('destination-lead','supervisor'),('operator','operator')])
    photo_id = ok('reference_photo_upload',admin,form_id='daily',photo=PHOTO)['photo']['id']
    with closing(sqlite3.connect(database)) as db, db:
        db.execute("UPDATE form_versions SET body=json_set(body,'$.items[0].reference_photo_id',?) WHERE form_id='daily' AND version='v1'",(photo_id,))
    daily = dict(equipment_id='eq',form_id='daily',form_updated_at='v1',shift='day',inspector_name='Fixture',is_draft=False,
                 answers=[dict(value='normal',note='current owner test',photo=PHOTO)])
    rid = ok('record_save',op,**daily)['id']
    archived_id = None
    if bulk_ui:
        with closing(sqlite3.connect(database)) as db, db:
            db.execute('PRAGMA foreign_keys=ON')
            db.execute("INSERT INTO equipment SELECT 'historical-archived',country_id,department_id,'ARCHIVE-03',json_set(body,'$.id','historical-archived','$.equipment_code','ARCHIVE-03') FROM equipment WHERE id='eq'")
            db.execute("INSERT INTO assignments VALUES('historical-archived','daily','TW','daily')")
        archived_id = ok('record_save',op,**dict(daily,equipment_id='historical-archived'))['id']
        with closing(sqlite3.connect(database)) as db, db:
            db.execute("UPDATE equipment SET body=json_set(body,'$.archived_at','2026-01-01T00:00:00Z') WHERE id='historical-archived'")

    maintenance = dict(id=str(uuid4()),equipment_id='eq',form_id='history-test-form',form_updated_at='v1',year=2024,status='draft',performer_name='Fixture',rows=[
        dict(item_index=0,cycle_code='M',cycle_text='Monthly',planned_start='2024-02-01',planned_end='2024-02-29',completed_date='2024-02-01',note='existing history')])
    saved_pm = ok('maintenance_save',admin,**maintenance)['record']
    assert any(r['id']==rid for r in ok('workspace',old)['records'])
    assert any(r['id']==saved_pm['id'] for r in ok('workspace',old)['maintenanceRecords'])
    # Deliberately separate the catalog and record owners in this isolated fixture only.
    with closing(sqlite3.connect(database)) as db, db:
        db.execute('PRAGMA foreign_keys=ON')
        db.execute("UPDATE equipment SET department_id=?,body=json_set(body,'$.department_id',?) WHERE id='eq'",(DEST,DEST))
        if daily_ui:
            db.execute("UPDATE equipment SET code='RENAMED-02',body=json_set(body,'$.equipment_code','RENAMED-02','$.name_zh','New catalog name') WHERE id='eq'")

    for token, is_owner in ((old,True),(new,False)):
        workspace = ok('workspace',token)
        assert any(r['id']==rid for r in workspace['records'])==is_owner,'daily workspace followed equipment instead of record'
        assert any(r['id']==saved_pm['id'] for r in workspace['maintenanceRecords'])==is_owner,'maintenance workspace followed equipment instead of record'
        for action, args in [('record_answer_photo', dict(record_id=rid,position=0)),
                             ('reference_photo_get',dict(record_id=rid,form_id='daily',photo_id=photo_id))]:
            if is_owner:
                result = ok(action,token,**args)['photo']['url']
                assert base64.b64decode(result.split(',',1)[1])==base64.b64decode(PHOTO.split(',',1)[1])
            else:
                forbid(action,token,**args)
    review = dict(id=rid,approve=True,reviewer_name='Old lead',review_note='Actual record owner',review_confirmed=True)
    forbid('record_approve',new,**review)
    if daily_ui:
        exercise_daily_ui(url,passwords['supervisor'],rid,archived_id)
        approved = next(row for row in ok('workspace',old)['records'] if row['id']==rid)
        assert approved['approval_status']=='approved' and approved['reviewer']=='owner-lead'
        assert approved['equipment_identity']['equipment_code']=='TEST-01'
        assert approved['owning_department_id']=='dept'
        if bulk_ui:
            kept = next(row for row in ok('workspace',old)['records'] if row['id']==archived_id)
            assert kept['approval_status']=='pending' and kept['bulk_review_eligible'] is False

    else:
        assert ok('record_approve',old,**review)['status']=='approved'
    update = dict(maintenance,updated_at=saved_pm['updated_at'],performer_name='Original department update')
    forbid('maintenance_save',new,**update)
    assert ok('maintenance_save',old,**update)['record']['performer_name']=='Original department update'
    new_daily = ok('record_save',new,**dict(daily,shift='night'))['id']
    new_pm = ok('maintenance_save',new,**dict(maintenance,id=str(uuid4())))['record']['id']
    for token, daily_id, maintenance_id in ((old,rid,saved_pm['id']),(new,new_daily,new_pm)):
        workspace = ok('workspace',token)
        assert {r['id'] for r in workspace['records']}==({daily_id,archived_id} if token==old and archived_id else {daily_id})
        assert {r['id'] for r in workspace['maintenanceRecords']}=={maintenance_id}
        forbid('record_answer_photo',token,country='VM',record_id=rid,position=0)
    print('PASS: historical daily and maintenance authorization, approval and photos follow the immutable owner; new catalog owner cannot access existing records')
    if maintenance_ui:
        exercise_maintenance_ui(database,url,passwords['supervisor'],ok,forbid,admin,old,new)
    if crane_history:
        monthly, daily = exercise_crane(database, call, ok, forbid, admin, old, new)
        if crane_ui:
            exercise_crane_ui(url,passwords['supervisor'],monthly,daily)
    if daily_transfer_safety:
        exercise_daily_transfer_safety(database, root/'photos', call, ok, forbid, old, new, op)
    if transfer_preview:
        exercise_transfer_preview(database, call, ok, forbid, admin, old, op, passwords['admin'],url if transfer_preview_ui else None)


def exercise_transfer_preview(database, call, ok, forbid, admin, supervisor, operator, admin_password, browser_url):
    equipment = 'transfer-preview-asset'
    with closing(sqlite3.connect(database)) as db, db:
        db.execute('PRAGMA foreign_keys=ON')
        db.execute("INSERT INTO equipment VALUES(?,'TW','dept','PREVIEW-01',?)",(equipment,json.dumps(dict(id=equipment,department_id='dept',equipment_code='PREVIEW-01',updated_at='revision-test'))))
        db.execute("INSERT INTO assignments VALUES(?,'daily','TW','daily')",(equipment,))
        db.execute("INSERT INTO assignments VALUES(?,'history-test-form','TW','maintenance')",(equipment,))
        db.execute("INSERT INTO departments VALUES('preview-foreign','VM','{}')")
        db.execute("INSERT INTO departments VALUES('preview-disabled','TW','{\"is_active\":false}')")
        db.execute("INSERT INTO accounts(code,role,hash) SELECT 'preview-scoped-admin','admin',hash FROM accounts WHERE code='admin'")
        db.execute("INSERT INTO country_grants VALUES('preview-scoped-admin','TW','dept','admin')")
        for day,status,draft,owner in [('2024-02-01','pending',0,'dept'),('2024-02-28','rejected',0,'dept'),('2024-02-29','pending',1,'dept'),('2024-03-01','approved',0,'dept'),('2024-03-02','pending',0,DEST)]:
            db.execute("INSERT INTO records(id,country_id,equipment_id,form_id,form_version,day,shift,created,actor,inspector_name,overall,status,is_draft,owning_department_id) VALUES(?,'TW',?,'daily','v1',?,'day',?,'operator','Fixture','normal',?,?,?)",(str(uuid4()),equipment,day,day,status,draft,owner))
        db.execute("INSERT INTO forms VALUES('preview-oil','TW','maintenance')")
        db.execute("INSERT INTO form_versions VALUES('preview-oil','v1',?,1)",(json.dumps(dict(form_name='Oil fixture',source_filename='QR158_03.xlsx')),))
        for form,year,status,owner in [('history-test-form',2024,'draft','dept'),('preview-oil',2024,'confirmed','dept'),('preview-oil',2025,'draft','dept'),('preview-oil',2024,'draft',DEST)]:
            db.execute("INSERT INTO maintenance_records(id,country_id,equipment_id,form_id,form_version,year,status,created_by,updated_at,payload,owning_department_id) VALUES(?,'TW',?,?,'v1',?,?,'admin','fixture','{}',?)",(str(uuid4()),equipment,form,year,status,owner))
        for day,kind,owner in [('2024-02-01','monthly','dept'),('2024-02-29','daily','dept'),('2024-02-28','daily',DEST),('2024-03-01','daily','dept'),('9999-12-01','monthly','dept'),('9999-12-31','daily','dept')]:
            db.execute("INSERT INTO crane_records VALUES(?,'TW',?,?,?,?,1,'{}')",(str(uuid4()),owner,equipment,kind,day))
    scoped_admin = ok('login',account_code='preview-scoped-admin',password=admin_password)['token']
    def persisted():
        with closing(sqlite3.connect(database)) as db:
            return {table:db.execute(f'SELECT * FROM {table} ORDER BY rowid').fetchall() for table in
                    ('equipment','assignments','records','maintenance_records','crane_records','catalog_audit','daily_receipts')}
    previous = persisted()
    action = 'equipment_transfer_preview'
    request = dict(equipment_id=equipment,destination_department_id=DEST,effective_on='2024-02-29')
    for token in (operator,supervisor,scoped_admin):
        forbid(action,token,**request)
    forbid(action,admin,country='VM',**request)
    for department in ('preview-foreign','preview-disabled'):
        assert call(action,admin,**dict(request,destination_department_id=department))==(400,{'error':'invalid_department'})
    assert call(action,admin,**dict(request,destination_department_id='dept'))==(409,{'error':'same_equipment_department'})
    assert call(action,admin,**dict(request,effective_on='2024-02-30'))==(400,{'error':'invalid_inspection_date'})
    expected = dict(request,equipment_code='PREVIEW-01',equipment_revision='revision-test',archived=False,source_department_id='dept',assigned_forms=2,
                    daily_source_records=dict(total=4,draft=1,pending=1,rejected=1,on_or_after=2),
                    annual_source_records=dict(maintenance=1,maintenance_draft=1,oil=1,oil_draft=0),
                    crane_source_records_in_month=dict(daily=1,monthly=1,monthly_unconfirmed=1))
    assert ok(action,admin,**request)==expected
    assert ok(action,admin,**request)==expected
    last_month = ok(action,admin,**dict(request,effective_on='9999-12-31'))
    assert last_month['crane_source_records_in_month']==dict(daily=1,monthly=1,monthly_unconfirmed=1),last_month
    assert persisted()==previous
    print('PASS: read-only transfer preview counts the original department and correct date windows, denies unrelated scopes and changes no records')
    if browser_url:
        verify_transfer_preview_ui(browser_url,admin_password,equipment)
        assert persisted()==previous


def launch_browser(pw):
    netlog = os.environ.get('NES_TEST_CHROME_NETLOG')
    if netlog:
        trace = Path(netlog).resolve()
        if trace.exists() or not trace.parent.is_dir():
            raise ValueError('expected a new Chrome NetLog in an existing evidence directory')
        return pw.chromium.launch(channel='chrome',args=[f'--log-net-log={trace}'])
    return pw.chromium.launch(channel='chrome')


def verify_transfer_preview_ui(url, password, equipment):
    from playwright.sync_api import expect, sync_playwright

    with sync_playwright() as pw, launch_browser(pw) as browser:
        page = browser.new_page(locale='en-US',service_workers='block')
        page.add_init_script("localStorage.setItem('primary_language','en');localStorage.setItem('secondary_language','');")
        actions, errors, external = [], [], []
        def watch(request):
            if not request.url.startswith(url+'/'):
                external.append(request.url)
            elif request.url==url+'/api' and request.method=='POST':
                actions.append(request.post_data_json['action'])
        page.on('request',watch)
        page.on('pageerror',lambda error: errors.append(str(error)))
        page.goto(url,wait_until='domcontentloaded')
        page.locator('#loginButton').click()
        page.locator('#loginAccount').fill('admin')
        page.locator('#loginPassword').fill(password)
        page.locator('#loginForm button').click()
        page.locator('[data-view="equipmentAdmin"]').click()
        page.locator(f'[data-edit-equipment="{equipment}"]').click()
        expect(page.locator('#equipmentDept')).to_be_disabled()
        expect(page.locator('#equipmentDept')).to_have_value('dept')
        pane = page.locator('#equipmentTransferPreview')
        pane.locator('summary').press('Enter')
        form = pane.get_by_role('form',name='Department transfer preview (read-only)')
        expect(form).to_be_visible()
        target = form.get_by_label('Destination department (required)')
        expect(target.locator('option[value="preview-disabled"],option[value="preview-foreign"]')).to_have_count(0)
        target.select_option(DEST)
        date = form.get_by_label('Proposed effective date (required)')
        date.fill('2024-02-29')
        form.get_by_role('button',name='Run read-only preview').press('Enter')
        expect(pane.get_by_role('status')).to_have_text('Preview complete. No data changed.')
        expect(pane.locator('#equipmentTransferResult')).to_contain_text('PREVIEW-01')
        for key, value in [('assignments',2),('daily-total',4),('daily-draft',1),('daily-rejected',1),('daily-after',2),('pm',1),('oil',1),('crane-monthly',1)]:
            expect(pane.locator(f'[data-transfer-count="{key}"]')).to_have_text(str(value))
        date.fill('2024-03-01')
        expect(pane.locator('[data-transfer-count]')).to_have_count(0)
        form.get_by_role('button',name='Run read-only preview').press('Enter')
        expect(pane.locator('[data-transfer-count="crane-monthly"]')).to_have_text('0')
        expect(pane.locator('[data-transfer-count="daily-after"]')).to_have_text('1')
        pane.locator('summary').press('Enter')
        expect(pane.locator('[data-transfer-count]')).to_have_count(0)
        assert actions.count('equipment_transfer_preview')==2,actions
        assert set(actions)<= {'login','workspace','equipment_transfer_preview'},actions
        assert not errors and not external,(errors,external)
    print('PASS: Chrome equipment editor previews dated counts and clears stale results without sending a write or scheduling a transfer')




def exercise_daily_transfer_safety(database, photos, call, ok, forbid, old, new, operator):
    equipment = 'daily-slot-safety'
    with closing(sqlite3.connect(database)) as db, db:
        db.execute('PRAGMA foreign_keys=ON')
        db.execute("INSERT INTO equipment VALUES(?,'TW','dept',?,?)",(equipment,equipment,json.dumps(dict(id=equipment,department_id='dept',equipment_code=equipment))))
        db.execute("INSERT INTO assignments VALUES(?,'daily','TW','daily')",(equipment,))
    body = dict(equipment_id=equipment,form_id='daily',form_updated_at='v1',shift='day',inspector_name='Original actor',is_draft=False,
                answers=[dict(value='normal',note='Original photo',photo=PHOTO)],client_request_id=str(uuid4()))
    pending = ok('record_save',operator,**body)
    draft_body = dict(body,shift='night',is_draft=True,client_request_id=str(uuid4()))
    draft = ok('record_save',operator,**draft_body)
    rejected = dict(id=pending['id'],approve=False,reviewer_name='Original lead',review_note='Retain photos before resubmission',review_confirmed=True)
    assert ok('record_approve',old,**rejected)['status']=='rejected'
    assert ok('record_save',operator,**draft_body)==draft

    def persisted():
        with closing(sqlite3.connect(database)) as db:
            rows = db.execute("SELECT r.shift,r.id,r.status,r.is_draft,r.owning_department_id,a.photo FROM records r JOIN record_answers a ON a.record_id=r.id WHERE r.equipment_id=? ORDER BY r.shift",(equipment,)).fetchall()
            receipts = db.execute("SELECT count(*) FROM daily_receipts").fetchone()[0]
        return rows,receipts,{path.name:path.read_bytes() for path in photos.iterdir()}
    previous = persisted()
    with closing(sqlite3.connect(database)) as db, db:
        db.execute('PRAGMA foreign_keys=ON')
        db.execute("UPDATE equipment SET department_id=?,body=json_set(body,'$.department_id',?) WHERE id=?",(DEST,DEST,equipment))
        db.execute("UPDATE country_grants SET department_id=? WHERE account_code='operator' AND country_id='TW'",(DEST,))
    expected = (409,{'error':'equipment_department_changed'})
    for source, request in ((pending,body),(draft,draft_body)):
        # Same account, same request key, but the account now belongs to the destination department.
        result = call('record_save',operator,**request)
        assert result==expected,('replay after department change',result)
        # A new request must not copy from or replace either an old draft or a rejected record.
        retained = dict(request,client_request_id=str(uuid4()),is_draft=False,answers=[
            dict(value='normal',note='Must not be moved',photo='',retain_photo_from=source['id'])])
        result = call('record_save',operator,**retained)
        assert result==expected,('retained photo',result)
        without_reference = dict(retained,answers=[dict(value='normal',note='Same slot, new actor',photo='')])
        assert call('record_save',new,**without_reference)==expected
        forbid('record_answer_photo',operator,record_id=source['id'],position=0)
    assert ok('record_answer_photo',old,record_id=pending['id'],position=0)['photo']['url']==PHOTO
    assert persisted()==previous
    print('PASS: destination cannot replay old receipts, copy old photos or fill an old owner slot; retained records, files and receipts are unchanged')



def exercise_maintenance_ui(database, url, password, ok, forbid, admin, old, new):
    from playwright.sync_api import expect, sync_playwright

    cases = [('qr04','pm-history','ORIG-PM','Annual form','QR18-04 fixture.xlsx'),
             ('oilReplacement','oil-history','ORIG-OIL','Lubrication log','QR158_03 fixture.xlsx')]
    for _, kind, code, title, source in cases:
        with closing(sqlite3.connect(database)) as db, db:
            db.execute('PRAGMA foreign_keys=ON')
            db.execute("INSERT INTO equipment VALUES(?,'TW','dept',?,?)",(kind,code,json.dumps(dict(id=kind,department_id='dept',equipment_code=code,name_zh=title))))
            db.execute("INSERT INTO forms VALUES(?,'TW','maintenance')",(kind,))
            body = dict(id=kind,kind='maintenance',form_name=title,source_filename=source,updated_at='v1',items=[dict(name={'zh':title},standard={'zh':'Historical standard'},method={'zh':'Observe'},cycle={'zh':'Monthly'},schedule=[dict(month=2,cycle_code='M')])])
            db.execute("INSERT INTO form_versions VALUES(?,'v1',?,1)",(kind,json.dumps(body)))
            db.execute("INSERT INTO assignments VALUES(?,?,'TW','maintenance')",(kind,kind))
    records = []
    for name, kind, code, title, _ in cases:
        photo = ok('reference_photo_upload',admin,form_id=kind,photo=PHOTO)['photo']['id']
        with closing(sqlite3.connect(database)) as db, db:
            db.execute("UPDATE form_versions SET body=json_set(body,'$.items[0].reference_photo_id',?) WHERE form_id=? AND version='v1'",(photo,kind))
        data = dict(id=str(uuid4()),equipment_id=kind,form_id=kind,form_updated_at='v1',year=2024,status='draft',performer_name='Original technician',
                    rows=[dict(item_index=0,cycle_code='M',cycle_text='Monthly',planned_start='2024-02-01',planned_end='2024-02-29',completed_date='',note='Original note')])
        record = ok('maintenance_save',admin,**data)['record']
        with closing(sqlite3.connect(database)) as db, db:
            db.execute('PRAGMA foreign_keys=ON')
            db.execute("UPDATE equipment SET department_id=?,code=?,body=json_set(body,'$.department_id',?,'$.equipment_code',?,'$.name_zh','Renamed equipment') WHERE id=?",(DEST,'NEW-'+code,DEST,'NEW-'+code,kind))
        forbid('reference_photo_get',new,form_id=kind,record_id=record['id'],photo_id=photo)
        assert ok('reference_photo_get',old,form_id=kind,record_id=record['id'],photo_id=photo)['photo']['url']==PHOTO
        records.append((name,kind,code,title,record['id']))

    with sync_playwright() as pw, launch_browser(pw) as browser:
        errors, external = [], []
        def login(account):
            page = browser.new_page(locale='en-US',service_workers='block')
            page.add_init_script("localStorage.setItem('primary_language','en');localStorage.setItem('secondary_language','');")
            page.on('pageerror',lambda error: errors.append(str(error)))
            page.on('request',lambda request: external.append(request.url) if not request.url.startswith(url+'/') else None)
            page.goto(url,wait_until='domcontentloaded')
            page.locator('#loginButton').click()
            page.locator('#loginAccount').fill(account)
            page.locator('#loginPassword').fill(password)
            page.locator('#loginForm button').click()
            expect(page.locator('[data-view="oilReplacement"]')).to_be_visible()
            return page
        def open_history(page, name):
            page.locator(f'[data-view="{name}"]').click()
            year = page.locator('#oilYear' if name=='oilReplacement' else '#pmYear')
            year.fill('2024'); year.press('Tab')
            page.locator('#maintenanceHistory summary').press('Enter')
        owner, destination = login('owner-lead'), login('destination-lead')
        for name, kind, code, title, rid in records:
            open_history(owner,name)
            options = owner.locator('#maintenanceHistoryRecord option')
            expect(options.filter(has_text=code)).to_have_count(1)
            expect(options.filter(has_text='ORIG-OIL' if name=='qr04' else 'ORIG-PM')).to_have_count(0)
            owner.locator('#maintenanceHistoryRecord').select_option(rid)
            owner.locator('#maintenanceHistoryOpen').click()
            editor = owner.locator('#maintenanceEditor')
            expect(editor).to_contain_text(code)
            expect(editor).not_to_contain_text('NEW-'+code)
            expect(editor).to_contain_text(title)
            expect(editor.locator('#maintenanceName')).to_have_value('Original technician')
            expect(editor.locator('#maintenanceName')).to_be_disabled()
            expect(editor.locator('#saveMaintenanceDraft,#confirmMaintenance')).to_have_count(0)
            expect(editor.locator('[data-reference-photo] img')).to_have_attribute('src',PHOTO)
            editor.locator('#closeMaintenance').click()
            open_history(destination,name)
            expect(destination.locator(f'#maintenanceHistory option[value="{rid}"]')).to_have_count(0)
        assert not errors and not external,(errors,external)
    print('PASS: Chrome shows only original department annual and oil history, immutable identity and photos; no historical edits or cross-department access')


def exercise_daily_ui(url, password, record_id, archived_id):
    from playwright.sync_api import expect, sync_playwright

    with sync_playwright() as pw, launch_browser(pw) as browser:
        errors, external = [], []
        def login(account):
            page = browser.new_page(service_workers='block')
            page.on('pageerror',lambda error: errors.append(str(error)))
            page.on('request',lambda req: external.append(req.url) if not req.url.startswith(url+'/') else None)
            page.goto(url,wait_until='domcontentloaded')
            page.locator('#loginButton').click()
            page.locator('#loginAccount').fill(account)
            page.locator('#loginPassword').fill(password)
            page.locator('#loginForm button').click()
            expect(page.locator('[data-view="approval"]')).to_be_visible()
            return page
        owner = login('owner-lead')
        expect(owner.locator('[data-check="eq"]')).to_have_count(0)
        owner.locator('[data-view="history"]').click()
        detail = owner.locator(f'[data-record="{record_id}"]')
        expect(detail.locator('xpath=ancestor::tr')).to_contain_text('TEST-01')
        detail.click()
        expect(owner.locator('#detail')).to_contain_text('TEST-01')
        expect(owner.locator('#detail .record-photo')).to_have_attribute('src',PHOTO)
        owner.locator('#detail .x').click()
        new = login('destination-lead')
        new.locator('[data-view="history"]').click()
        expect(new.locator(f'[data-record="{record_id}"]')).to_have_count(0)
        new.locator('[data-view="approval"]').click()
        expect(new.locator(f'[data-approve="{record_id}"]')).to_have_count(0)
        owner.locator('[data-view="approval"]').click()
        if archived_id:
            expect(new.locator('#bulkApprove')).to_be_disabled()
            owner.locator('#bulkApprove').click()
            expect(owner.locator('#bulkReview tbody tr')).to_have_count(1)
            expect(owner.locator('#bulkReview tbody tr')).to_contain_text('TEST-01')
            expect(owner.locator('#bulkReview tbody tr')).not_to_contain_text('ARCHIVE-03')
            owner.locator('#bulkReviewer').fill('Original supervisor')
            owner.locator('#bulkChecked').check()
            owner.locator('#bulkConfirm').click()
            expect(owner.locator('#bulkConfirm')).to_be_disabled()
            expect(owner.locator(f'[data-approve="{record_id}"]')).to_have_count(0)
            expect(owner.locator(f'[data-approve="{archived_id}"]')).to_have_count(1)
        else:
            owner.locator(f'[data-approve="{record_id}"]').click()
            expect(owner.locator('#dailyReview')).to_contain_text('TEST-01')
            owner.locator('#reviewName').fill('Original supervisor')
            owner.locator('#reviewNote').fill('Approved from the original department')
            owner.locator('#reviewChecked').check()
            owner.locator('#reviewApprove').click()
            expect(owner.locator('#dailyReview')).to_have_count(0)
            expect(owner.locator(f'[data-approve="{record_id}"]')).to_have_count(0)
        assert not errors and not external,(errors,external)
    mode = 'qualified bulk approval (archived equipment excluded)' if archived_id else 'single approval'
    print(f'PASS: Chrome history, private photo and {mode} survive a simulated department move and catalog rename')


def exercise_crane(database, call, ok, forbid, admin, old, new):
    equipment = 'history-test-crane'
    with closing(sqlite3.connect(database)) as db, db:
        db.execute('PRAGMA foreign_keys=ON')
        body = dict(id=equipment,department_id='dept',name_zh='Fixture \u8d77\u91cd\u6a5f',machine_no='A')
        db.execute("INSERT INTO equipment VALUES(?,'TW','dept',?,?)",(equipment,equipment,json.dumps(body)))
    photo = ok('crane_photo_upload',admin,equipment_id=equipment,photo=PHOTO)['photo']['id']
    original_items = [dict(id=1,name={'zh':'Original'},standard={'zh':'Original'},reference_photo_id=photo)]
    ok('crane_template_save',admin,equipment_id=equipment,revision=0,items=original_items)
    common = dict(equipment_id=equipment,inspection_date='2024-02-29',revision=0,details={'location':'Original location'},
                  inspector_name='Original shift',leader_name='',supervisor_name='',completed=False,confirmed=False)
    monthly_body = dict(common,kind='monthly',template_revision=1,results=[dict(id=1,value='')])
    monthly = ok('crane_save',old,**monthly_body)['record']
    daily = ok('crane_save',old,**dict(common,kind='daily',results=[dict(id=n,value='') for n in range(1,7)]))['record']
    with closing(sqlite3.connect(database)) as db, db:
        db.execute('PRAGMA foreign_keys=ON')
        db.execute("UPDATE equipment SET department_id=?,body=json_set(body,'$.department_id',?) WHERE id=?",(DEST,DEST,equipment))
    new_items = [dict(id=1,name={'zh':'Current'},standard={'zh':'Current'})]
    ok('crane_template_save',admin,equipment_id=equipment,revision=1,items=new_items)
    for kind, record in [('daily',daily),('monthly',monthly)]:
        query = dict(equipment_id=equipment,kind=kind,month='2024-02')
        assert ok('crane_month',old,**query,history_only=True)=={'records':[record],'template':None}
        assert ok('crane_month',new,**query,history_only=True)=={'records':[],'template':None}
        assert ok('crane_month',admin,country='VM',**query,history_only=True)=={'records':[],'template':None}
        forbid('crane_month',old,**query)
        current = ok('crane_month',new,**query)
        assert current['records']==[]
        assert current['template']==(dict(items=new_items,revision=2) if kind=='monthly' else None)
    historic_photo = dict(equipment_id=equipment,crane_record_id=monthly['id'],photo_id=photo)
    assert ok('crane_photo_get',old,**historic_photo)['photo']['url']==PHOTO
    forbid('crane_photo_get',new,**historic_photo)
    forbid('crane_save',old,**dict(monthly_body,revision=1))
    assert call('crane_save',new,**dict(monthly_body,revision=1))==(400,{'error':'equipment_changed'})
    print('PASS: crane history returns only saved owner snapshots; current template, archived photos, writes and country scope stay separate')
    return monthly, daily


def exercise_crane_ui(url, password, monthly, daily):
    from playwright.sync_api import expect, sync_playwright

    with sync_playwright() as pw, launch_browser(pw) as browser:
        errors, external = [], []
        def login(account):
            page = browser.new_page(locale='en-US',service_workers='block')
            page.add_init_script("localStorage.setItem('primary_language','en');localStorage.setItem('secondary_language','');")
            page.on('pageerror',lambda error: errors.append(str(error)))
            page.on('request',lambda req: external.append(req.url) if not req.url.startswith(url+'/') else None)
            page.goto(url,wait_until='domcontentloaded')
            page.locator('#loginButton').click()
            page.locator('#loginAccount').fill(account)
            page.locator('#loginPassword').fill(password)
            page.locator('#loginForm button').click()
            expect(page.locator('[data-view="craneMonthly"]')).to_be_visible()
            return page
        def history(page, name):
            page.locator(f'[data-view="{name}"]').click()
            page.locator('#craneHistory summary').press('Enter')
            expect(page.locator('#craneHistoryQuery')).to_be_visible()
            page.locator('#craneHistoryMonth').fill('2024-02')
            page.locator('#craneHistoryQuery button').click()
        owner = login('owner-lead')
        for name, record in [('craneMonthly',monthly),('craneDaily',daily)]:
            history(owner,name)
            expect(owner.locator('#craneEquipment option[value="history-test-crane"]')).to_have_count(0)
            owner.locator('#craneHistoryRecord').select_option(record['id'])
            preview = owner.locator('#craneHistoryPreview')
            expect(preview.get_by_role('heading',name='2024-02-29 · A')).to_be_visible()
            expect(preview).to_contain_text('Original shift')
            expect(preview.locator('input,textarea,select,[type=submit]')).to_have_count(0)
            if name=='craneMonthly':
                expect(preview).to_contain_text('Original')
                expect(preview).not_to_contain_text('Current')
                image = preview.locator('[data-crane-photo] img')
                image.scroll_into_view_if_needed()
                expect(image).to_have_attribute('src',PHOTO)
            else:
                expect(preview.get_by_role('row')).to_have_count(7)
            owner.locator('#craneHistory summary').press('Enter')
            expect(preview.get_by_role('heading')).to_have_count(0)
        destination = login('destination-lead')
        history(destination,'craneMonthly')
        expect(destination.locator('#craneEquipment option[value="history-test-crane"]')).to_have_count(1)
        expect(destination.locator('#craneHistoryStatus')).to_contain_text('No visible records')
        expect(destination.locator('#craneHistoryRecord option')).to_have_count(1)
        expect(destination.locator('#craneHistoryPreview').get_by_role('heading')).to_have_count(0)
        assert not errors and not external,(errors,external)
    print('PASS: Chrome opens old daily and monthly records and the original photo without a current equipment row; destination sees no historical records')



def run(exe, crane_history, crane_ui, daily_ui, bulk_ui, maintenance_ui, daily_transfer_safety, transfer_preview, transfer_preview_ui):
    with tempfile.TemporaryDirectory(prefix='nes-historical-scope-') as temp:
        with socket.socket() as sock:
            sock.bind(('127.0.0.1',0)); port=sock.getsockname()[1]
        url=f'http://127.0.0.1:{port}'
        passwords={role:secrets.token_urlsafe(18) for role in ('admin','supervisor','operator')}
        env=dict(os.environ,NES_TEST_DATA=temp,NES_TEST_PORT=str(port),
                 **{f'NES_{role.upper()}_PASSWORD': value for role,value in passwords.items()})
        with subprocess.Popen([exe],cwd=exe.parent,env=env) as proc:
            try:
                for _ in range(300):
                    assert proc.poll() is None,proc.returncode
                    try:
                        with urlopen(url,timeout=.5):
                            break
                    except OSError:
                        time.sleep(.1)
                else:
                    raise AssertionError('local service did not start')
                exercise(url,Path(temp),passwords,crane_history,crane_ui,daily_ui,bulk_ui,maintenance_ui,daily_transfer_safety,transfer_preview,transfer_preview_ui)
            finally:
                if proc.poll() is None:
                    proc.terminate(); proc.wait(timeout=15)


if __name__=='__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable',type=Path)
    parser.add_argument('--crane-history',action='store_true')
    parser.add_argument('--crane-history-ui',action='store_true')
    parser.add_argument('--daily-history-ui',action='store_true')
    parser.add_argument('--daily-bulk-history',action='store_true')
    parser.add_argument('--maintenance-history-ui',action='store_true')
    parser.add_argument('--daily-transfer-safety',action='store_true')
    parser.add_argument('--transfer-preview',action='store_true')
    parser.add_argument('--transfer-preview-ui',action='store_true')
    args = parser.parse_args()
    run(args.executable.resolve(strict=True),args.crane_history or args.crane_history_ui,args.crane_history_ui,args.daily_history_ui or args.daily_bulk_history,args.daily_bulk_history,args.maintenance_history_ui,args.daily_transfer_safety,args.transfer_preview or args.transfer_preview_ui,args.transfer_preview_ui)

