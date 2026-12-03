"""Run after cargo build --locked. Requires Python Playwright and desktop Chrome."""
import argparse, base64, json, os, re, secrets, socket, sqlite3, subprocess, tempfile, time
from datetime import datetime, timedelta, timezone
from uuid import uuid4
from contextlib import closing
from pathlib import Path
from urllib.parse import urlsplit
from urllib.request import urlopen
from playwright.sync_api import TimeoutError as BrowserTimeout, sync_playwright, expect

expect.set_options(timeout=30000)
root = Path(__file__).resolve().parent
png = base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jKXcAAAAASUVORK5CYII=')
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--fire-attachment-offline', action='store_true', help='Run attachment 3 offline submit and review across closed tabs.')
parser.add_argument('--fire-batch', action='store_true', help='Run only the fire normal bulk fill and review scenario.')
parser.add_argument('--crane', action='store_true', help='Run only the crane browser workflow.')
parser.add_argument('--environment-api', action='store_true', help='Run the environment data and map endpoints with private test files.')
parser.add_argument('--environment', action='store_true', help='Run original environment edit, weekly, print and offline approval flows.')
parser.add_argument('--daily-workflow', action='store_true', help='Exercise daily backfill, qualified review and offline review conflicts.')
parser.add_argument('--catalog', action='store_true', help='Create and manage real equipment, forms and assignments through the original UI.')
parser.add_argument('--maintenance', action='store_true', help='Run the original preventive maintenance, batch and oil browser workflows.')
parser.add_argument('--scrap', action='store_true', help='Run original scrap and quote forms with real Excel import and export.')
parser.add_argument('--calendar', action='store_true', help='Run calendar settings, idle scheduling and the visual board.')
parser.add_argument('--manufacturing', action='store_true', help='Run original department and plant settings through Chrome.')
parser.add_argument('--navigation', action='store_true', help='Run original country navigation settings through Chrome.')
parser.add_argument('--accounts', action='store_true', help='Run original account management and country sharing through Chrome.')
parser.add_argument('--access-groups', action='store_true', help='Run group management and cross-department approval in Chrome.')
parser.add_argument('--dashboards', action='store_true', help='Verify the original local plant, EHS and aggregate dashboards.')
parser.add_argument('--backup', action='store_true', help='Back up and restore the signed daily record and photo, then reopen them in Chrome.')
args = parser.parse_args()


def navigate_for_login(target, url, wait_until):
    # Keep original failure and record which static resources were still pending.
    # Attach only during navigation; never log credentials, query strings or headers.
    network = {}
    def note(event, req, status=None):
        path = urlsplit(req.url).path if req.url.startswith(url+'/') else '<external>'
        entry = network.setdefault(req, dict(path=path, status=None, state='requested'))
        if status is not None:
            entry['status'] = status
        entry['state'] = event
    def started(req): note('requested', req)
    def response(res): note('response', res.request, res.status)
    def finished(req): note('finished', req)
    def failed(req): note('failed', req)
    hooks = [('request',started),('response',response),('requestfinished',finished),('requestfailed',failed)]
    for event, callback in hooks:
        target.on(event, callback)
    try:
        target.goto(url, wait_until=wait_until)
    except BrowserTimeout:
        print('Login navigation diagnostics:',json.dumps(list(network.values()),ensure_ascii=True),flush=True)
        raise
    finally:
        for event, callback in hooks:
            target.remove_listener(event, callback)

def sign_in(target, url, role, password, wait_until='domcontentloaded'):
    navigate_for_login(target, url, wait_until)
    target.locator('#loginButton').click()
    target.locator('#loginAccount').fill(role)
    target.locator('#loginPassword').fill(password)
    target.locator('#loginForm button').click()
    expect(target.locator('[data-check=eq]')).to_be_visible()


def request(target, body):
    return target.evaluate('async body => {const r=await fetch("/api",{method:"POST",headers:{Authorization:"Bearer "+localStorage.inspection_token},body:JSON.stringify(body)});return [r.status,await r.json()]}',body)


def run_fire_attachment_offline(browser, url, passwords, db_path):
    context=browser.new_context(service_workers='allow')
    monitor=browser.new_page(service_workers='block')
    external=[]; errors=[]; writes=[]
    context.on('request',lambda r: external.append(r.url) if not r.url.startswith(url) else None)
    def page():
        tab=context.new_page()
        tab.on('pageerror',lambda exc: errors.append(str(exc)))
        return tab
    def track(req):
        if req.method=='POST' and req.url==url+'/api':
            payload=req.post_data_json
            if payload and payload.get('action') in ('fire_attachment_save','fire_attachment_review'):
                writes.append(payload)
    context.on('request',track)
    sign_in(monitor,url,'supervisor',passwords['supervisor'])
    tab=page(); sign_in(tab,url,'supervisor',passwords['supervisor'])
    tab.locator('#primaryLanguage').select_option('en')
    tab.wait_for_function('() => navigator.serviceWorker.controller !== null')
    date, area='2024-02-29','Offline electrical equipment attachment'
    def rows(kind=3):
        status,result=request(monitor,dict(action='fire_attachment_list',country_code='TW',form_type=kind,month='2024-02'))
        assert status==200,result
        return result['records']
    def open_list(tab):
        tab.locator('[data-view=fireDaily]').click()
        tab.locator('[data-fire-form-tab="3"]').click()
        expect(tab.locator('#fireAttachmentNew')).to_be_enabled()
        tab.locator('#fireAttachmentDateFilter').fill(date)
    def reopen_with_queue(tab, queued_text):
        tab.close(); tab=page(); tab.goto(url,wait_until='domcontentloaded')
        expect(tab.locator('#localQueue details')).to_have_count(1)
        expect(tab.locator('#localQueue summary')).not_to_contain_text('Needs review')
        tab.locator('#localQueue summary').click()
        expect(tab.locator('#localQueue ol')).to_contain_text(queued_text)
        return tab
    open_list(tab)
    tab.locator('#fireAttachmentNew').click()
    tab.locator('#fireAttachmentDate').fill(date)
    expect(tab.locator('#fireAttachmentDate')).to_have_value(date)
    context.set_offline(True)
    tab.locator('#fireAttachmentArea').fill(area)
    tab.locator('#fireAttachmentImplementer').fill('Attachment 3 technician')
    tab.locator('#fireAttachmentQuick').click()
    tab.locator('[data-attachment-status="0"]').select_option('NA')
    tab.locator('[data-attachment-note="0"]').fill('Offline electrical check note')
    tab.locator('#fireAttachmentSubmit').click()
    expect(tab.locator('#localQueue details')).to_have_count(1)
    expect(tab.locator('#toast')).to_contain_text('Queued on this device')
    assert rows()==[] and rows(2)==[]
    tab=reopen_with_queue(tab,'Attachment 3 technician')
    context.set_offline(False)
    expect(tab.locator('#localQueue details')).to_have_count(0)
    submitted=rows()
    assert len(submitted)==1 and submitted[0]['status']=='submitted' and submitted[0]['form_type']==3,submitted
    rec=submitted[0]
    assert rec['entries'][0]['note']=='Offline electrical check note' and rec['entries'][0]['status']=='NA'
    open_list(tab)
    tab.get_by_text(area,exact=True).locator('..').locator('button').click()
    expect(tab.locator('#fireAttachmentConfirm')).to_be_visible()
    context.set_offline(True)
    tab.locator('#fireAttachmentManagerName').fill('Attachment 3 qualified reviewer')
    tab.locator('#fireAttachmentDisposition').fill('Reopened offline disposition')
    tab.locator('#fireAttachmentSignature').fill('Attachment 3 offline signature')
    tab.locator('#fireAttachmentConfirm').click()
    expect(tab.locator('#localQueue details')).to_have_count(1)
    assert rows()==submitted
    tab=reopen_with_queue(tab,'Reopened offline disposition')
    context.set_offline(False)
    expect(tab.locator('#localQueue details')).to_have_count(0)
    confirmed=rows()
    assert len(confirmed)==1 and confirmed[0]['id']==rec['id'] and confirmed[0]['status']=='confirmed',confirmed
    assert confirmed[0]['manager_name']=='Attachment 3 qualified reviewer' and confirmed[0]['manager_signature']=='Attachment 3 offline signature'
    assert rows(2)==[]
    accepted=next(payload for payload in reversed(writes) if payload['action']=='fire_attachment_review' and payload.get('client_request_id'))
    assert accepted['form_type']==3
    status,replay=request(monitor,accepted)
    assert status==200 and replay['record']==confirmed[0],replay
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute('SELECT revision,kind,status FROM fire_records').fetchall()==[(2,3,'confirmed')]
        assert db.execute('SELECT revision,operation FROM fire_audit WHERE record_id=? ORDER BY revision',(rec['id'],)).fetchall()==[(1,'submitted'),(2,'confirmed')]
    assert not external and not errors,(external,errors)
    print('PASS: attachment 3 offline submit, tab closure, offline confirmation, ticket replay and one signed record; attachment 2 unaffected')
    context.close();monitor.close()


def run_fire_batch(fire_test, db_path):
    def fire(body): return request(fire_test,dict(country_code='TW',**body))
    def update_fire(action, doc, **extra): return fire(dict(action=action,record=doc,**extra))
    daily_record=dict(department_id='dept',inspection_month='2024-02')
    review=dict(action='fire_daily_review',manager_name='Manager',manager_signature='Signature',manager_disposition='Checked')
    normal_rows=[dict(day=i,fire_use='',electrical_wiring='',cigarette='',shutdown_fire='',combustibles='',note='') for i in range(1,30)]
    normal_rows[0].update(fire_use='V',note='Keep original note')
    batch_record=dict(daily_record,id=str(uuid4()),responsible_area='Batch normal area',implementer_name='Earlier inspector',entries=normal_rows,status='draft',updated_at=None)
    status,result=update_fire('fire_daily_save',batch_record); assert status==200
    original_stamp=result['record']['updated_at']; batch_record['updated_at']=original_stamp
    forged_rows=[dict(row) for row in normal_rows]; forged_rows[0].update(fire_use='O',note='Overwrite')
    status,result=update_fire('fire_daily_save',dict(batch_record,entries=forged_rows),batch_dates=['2024-02-01']); assert (status,result['error'])==(409,'not_qualified')
    fire_test.locator('[data-view=supervisorFormBatch]').click(); expect(fire_test.locator('#sfbForm')).to_have_value('fire')
    def fire_batch_preview(area,start='2024-02-01',end='2024-02-29'):
        fire_test.locator('#sfbDept').select_option('dept')
        fire_test.locator('#sfbStart').fill(start); fire_test.locator('#sfbEnd').fill(end)
        fire_test.locator('#sfbArea').fill(area); fire_test.locator('#sfbLoad').click()
        expect(fire_test.locator('[data-sfb-row]')).to_have_count(1)
    fire_batch_preview('Batch normal area',end='2024-02-02'); expect(fire_test.locator('[data-sfb-row]')).to_be_enabled()
    fire_test.locator('[data-sfb-row]').check(); fire_test.locator('#sfbName').fill('Batch inspector'); fire_test.locator('#sfbActual').check(); fire_test.locator('#sfbSubmit').click()
    expect(fire_test.locator('#sfbStatus')).to_contain_text('Completed\uff1a1')
    def get_batch(): return fire(dict(action='fire_daily_list',id=batch_record['id']))[1]['records'][0]
    batch_after=get_batch(); assert batch_after['status']=='draft' and batch_after['implementer_name']=='Earlier inspector'
    assert batch_after['entries'][0]['fire_use']=='V' and batch_after['entries'][0]['note']=='Keep original note' and batch_after['entries'][1]['combustibles']=='O' and batch_after['entries'][2]['fire_use']==''
    status,result=update_fire('fire_daily_save',dict(batch_record,entries=forged_rows),batch_dates=['2024-02-01']); assert (status,result['error'])==(409,'record_changed')
    fire_batch_preview('Batch normal area'); fire_test.locator('[data-sfb-row]').check(); fire_test.locator('#sfbActual').check(); fire_test.locator('#sfbSubmit').click()
    expect(fire_test.locator('#sfbStatus')).to_contain_text('Completed\uff1a1'); assert get_batch()['status']=='submitted'
    fire_test.locator('[data-sfb-mode=review]').click(); fire_batch_preview('Batch normal area'); fire_test.locator('[data-sfb-row]').check()
    fire_test.locator('#sfbName').fill('Batch manager'); fire_test.locator('#sfbNote').fill('Checked'); fire_test.locator('#sfbSignature').fill('Batch signature')
    fire_test.locator('#sfbActual').check(); fire_test.locator('#sfbSubmit').click(); expect(fire_test.locator('#sfbStatus')).to_contain_text('Completed\uff1a1')
    assert get_batch()['status']=='confirmed' and get_batch()['manager_name']=='Batch manager'
    abnormal=[dict(row) for row in get_batch()['entries']]; abnormal[0]['cigarette']='X'
    status,result=update_fire('fire_daily_save',dict(batch_record,id=str(uuid4()),status='submitted',updated_at=None,responsible_area='Batch abnormal',entries=abnormal)); assert status==200
    abnormal_record=result['record']
    status,result=fire(dict(review,id=abnormal_record['id'],updated_at=abnormal_record['updated_at'],decision='confirm',batch_review=True)); assert (status,result['error'])==(409,'not_qualified')
    fire_batch_preview('Batch abnormal'); expect(fire_test.locator('[data-sfb-row]')).to_be_disabled()
    print('PASS: original fire normal batch fills only selected blanks, keeps corrected marks and notes, forbids abnormal bulk approval')
    # Preview from the cached list, then persist the queued selection without touching SQLite.
    fire_test.locator('[data-sfb-mode=entry]').click()
    fire_test.context.set_offline(True)
    fire_batch_preview('Batch offline area',end='2024-02-02')
    fire_test.locator('[data-sfb-row]').check(); fire_test.locator('#sfbName').fill('Offline bulk inspector')
    fire_test.locator('#sfbActual').check(); fire_test.locator('#sfbSubmit').click()
    expect(fire_test.locator('#sfbStatus')).to_contain_text('Queued on this device: 1')
    expect(fire_test.locator('#sfbStatus')).to_contain_text('Completed\uff1a0')
    expect(fire_test.locator('#localQueue details')).to_have_count(1)
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute("select count(*) from fire_records where area='Batch offline area'").fetchone()==(0,)
    fire_test.context.set_offline(False)
    expect(fire_test.locator('#localQueue details')).to_have_count(0)
    entries=[r for r in fire(dict(action='fire_daily_list'))[1]['records'] if r['responsible_area']=='Batch offline area']
    assert len(entries)==1 and entries[0]['implementer_name']=='Offline bulk inspector' and entries[0]['status']=='draft'
    assert [r['fire_use'] for r in entries[0]['entries'][:3]]==['O','O','']
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute('select count(*) from fire_audit where record_id=?',(entries[0]['id'],)).fetchone()==(1,)
    print('PASS: offline fire bulk fill is queued, not reported complete, then creates one audited draft')

def run_crane(browser, url, passwords, db_path):
    with closing(sqlite3.connect(db_path)) as db, db:
        empty='000-no-crane'
        db.execute("INSERT INTO departments VALUES(?,'TW',?)",(empty,json.dumps(dict(id=empty,name_zh='000 Empty crane department',is_active=True,in_equipment_directory=True))))
        db.execute("INSERT INTO equipment SELECT 'crane-1',country_id,department_id,'CR-01',json_set(body,'$.id','crane-1','$.equipment_code','CR-01','$.name_zh',?,'$.machine_no','CR-01') FROM equipment WHERE id='eq'", ('\u5929\u8eca',))
        db.execute("INSERT INTO resource_grants VALUES('supervisor','TW','dept','crane_daily',1,1,0,1),('supervisor','TW','dept','crane_monthly',1,1,0,1),('supervisor','TW','dept','crane_settings',1,1,1,0)")
        db.execute("INSERT INTO equipment SELECT 'crane-2',country_id,department_id,'CR-02',json_set(body,'$.id','crane-2','$.equipment_code','CR-02','$.machine_no','CR-02') FROM equipment WHERE id='crane-1'")
    field=browser.new_context(service_workers='allow'); op=field.new_page()
    reviewer_device=browser.new_context(service_workers='allow'); lead=reviewer_device.new_page()
    errors=[]
    for page in (op,lead): page.on('pageerror', lambda e:(errors.append(str(e)),print('Browser error:',str(e))))
    sign_in(op,url,'operator',passwords['operator']); sign_in(lead,url,'supervisor',passwords['supervisor'])
    chooser=browser.new_page(service_workers='block'); sign_in(chooser,url,'admin',passwords['admin'])
    try:
        chooser.locator('[data-view=craneDaily]').click()
        department=chooser.locator('#craneDept')
        assert department.locator('option').first.get_attribute('value')==empty
        expect(department).to_have_value('dept')
        expect(chooser.locator('#cranePrint')).to_be_enabled()
        department.select_option(empty)
        expect(chooser.locator('#craneEquipment option')).to_have_count(0)
        expect(chooser.locator('#cranePrint')).to_be_disabled()
        chooser.locator('#craneReload').click()
        expect(department).to_have_value(empty)
        chooser.locator('[data-view=craneMonthly]').click()
        expect(department).to_have_value(empty)
        department.select_option('dept')
        expect(chooser.locator('#cranePrint')).to_be_enabled()
    finally:
        chooser.close()
    print('PASS: crane route starts in an allowed department with equipment, but respects a deliberate empty-department selection')
    def open_month(page, kind, month):
        page.locator('[data-view=crane'+kind+']').click()
        page.locator('#craneMonth').fill(month)
        expect(page.locator('#cranePrint')).to_be_enabled()
    def inspector(page, name):
        expect(page.locator('#craneForm [name=inspector]')).to_be_visible()
        page.locator('#craneForm [name=inspector]').fill(name)
    def approve(page, name):
        expect(page.locator('#craneForm [name=inspector]')).to_be_disabled()
        page.locator('#craneForm [name=supervisor]').fill(name); page.locator('#craneForm [name=confirmed]').check()
        page.locator('#craneForm button[type=submit]').click(); expect(page.locator('#craneForm')).to_have_count(0)
    open_month(op,'Daily','2024-02'); op.locator('[data-crane-day="29"]').first.click()
    inspector(op,'Crane operator'); expect(op.locator('#craneForm [name=confirmed]')).to_have_count(0)
    for i in range(6): op.locator(f'#craneForm [name=result{i}]').select_option('\u02c7' if i else '\u00d7')
    op.locator('[name=measures]').fill('Isolated synthetic observation'); op.locator('[name=completed]').check()
    op.locator('#craneForm button[type=submit]').click(); expect(op.locator('#craneForm')).to_have_count(0)
    expect(op.locator('#craneSheet')).to_contain_text('Isolated synthetic observation')
    open_month(lead,'Daily','2024-02'); lead.locator('[data-crane-day="29"]').first.click(); approve(lead,'Crane supervisor')
    expect(lead.locator('.crane-signature-name').first).to_have_text('Crane supervisor')
    lead.locator('[data-view=craneDailyBatch]').click()
    lead.locator('#cdbStart').fill('2024-02-28');lead.locator('#cdbEnd').fill('2024-02-29');lead.locator('#cdbLoad').click()
    expect(lead.locator('#cdbStatus')).to_contain_text('3 / 4')
    expect(lead.locator('[data-cdb-row]')).to_have_count(4)
    expect(lead.locator('[data-cdb-row]').nth(1)).to_be_disabled()
    lead.locator('#cdbInspector').fill('Daily bulk inspector');lead.locator('#cdbLeader').fill('Bulk leader');lead.locator('#cdbActual').check();lead.locator('#cdbSubmit').click()
    expect(lead.locator('#cdbStatus')).to_contain_text('Completed\uff1a3')
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute("SELECT count(*) FROM crane_records WHERE kind='daily' AND json_extract(payload,'$.inspector_name')='Daily bulk inspector' AND json_extract(payload,'$.leader_name')='Bulk leader'").fetchone()==(3,)
    def upload_template(color, title):
        lead.locator('[data-view=craneMonthlyManage]').click()
        lead.locator('#craneTemplateEdit').click()
        lead.locator('[data-crane-index="0"][data-field=name][data-language=zh]').fill(title)
        encoded=lead.evaluate("color=>{const c=document.createElement('canvas');const x=c.getContext('2d');x.fillStyle=color;x.fillRect(0,0,c.width,c.height);return c.toDataURL();}",color)
        with lead.expect_response(lambda r:r.url.endswith('/api') and (r.request.post_data_json or {}).get('action')=='crane_photo_upload') as posted:
            lead.locator('[data-crane-upload="0"]').set_input_files(dict(name='test.png',mimeType='image/png',buffer=base64.b64decode(encoded.split(',')[1])))
        result=posted.value;assert result.ok,result.text()
        photo_id=result.json()['photo']['id']
        expect(lead.locator('#craneTemplateEditor [data-crane-photo]')).to_have_attribute('data-crane-photo',photo_id)
        lead.wait_for_function("() => document.querySelector('#craneTemplateEditor [data-crane-photo] img')?.naturalWidth > 0")
        assert request(op,dict(action='crane_photo_get',country_code='TW',equipment_id='crane-1',photo_id=photo_id,preview=True))[0]==403
        lead.locator('#craneTemplateSave').click();expect(lead.locator('#craneTemplateEditor')).to_have_count(0)
        return photo_id
    with closing(sqlite3.connect(db_path)) as db,db:
        db.execute("CREATE TRIGGER test_rollback_crane_photo BEFORE INSERT ON crane_photos BEGIN SELECT RAISE(ABORT,'synthetic metadata failure'); END")
    photo_dir=db_path.parent/'photos'; previous_files=set(photo_dir.iterdir())
    rejected=request(lead,dict(action='crane_photo_upload',country_code='TW',equipment_id='crane-1',photo='data:image/png;base64,'+base64.b64encode(png).decode()))
    assert rejected==[500,{'error':'storage_error'}] and set(photo_dir.iterdir())==previous_files
    with closing(sqlite3.connect(db_path)) as db,db:
        db.execute('DROP TRIGGER test_rollback_crane_photo')
    photo_a=upload_template('red','Original crane item')
    open_month(op,'Monthly','2024-02'); op.locator('#craneEdit').click(); inspector(op,'Monthly operator')
    op.locator('#craneForm [name=diameter10]').fill('9.76'); op.locator('#craneQuickComplete').click()
    op.locator('#craneForm button[type=submit]').click(); expect(op.locator('#craneForm')).to_have_count(0)
    expect(op.locator('.crane-measure-display')).to_contain_text('9.76')
    open_month(lead,'Monthly','2024-02'); lead.locator('#craneEdit').click(); approve(lead,'Monthly supervisor')
    expect(lead.locator('#craneSheet')).to_contain_text('Monthly supervisor')
    photo_b=upload_template('blue','Updated crane item')
    assert photo_a!=photo_b
    open_month(op,'Monthly','2024-02')
    expect(op.locator('.crane-paper')).to_contain_text('Original crane item')
    expect(op.locator('.crane-paper [data-crane-photo]')).to_have_attribute('data-crane-photo',photo_a)
    expect(op.locator('.crane-paper [data-crane-photo] img')).to_be_visible()
    record_id=op.locator('.crane-paper [data-crane-photo]').get_attribute('data-crane-record')
    assert request(op,dict(action='crane_photo_get',country_code='TW',equipment_id='crane-2',photo_id=photo_a,crane_record_id=record_id))[0]==403
    assert request(op,dict(action='crane_photo_get',country_code='TW',equipment_id='crane-1',photo_id=photo_a))[0]==403
    open_month(op,'Monthly','2024-03');expect(op.locator('.crane-paper')).to_contain_text('Updated crane item')
    expect(op.locator('.crane-paper [data-crane-photo]')).to_have_attribute('data-crane-photo',photo_b)
    expect(op.locator('.crane-paper [data-crane-photo] img')).to_be_visible()
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute('SELECT count(*) FROM crane_template_audit').fetchone()==(2,)
        assert all((db_path.parent/'photos'/f'crane-{id}').read_bytes().startswith(b'\xff\xd8\xff') for id in (photo_a,photo_b))
    for kind in ('Daily','Monthly'):
        open_month(lead,kind,'2024-02')
        lead.evaluate("window.print=()=>{document.documentElement.dataset.cranePrint=String(document.body.classList.contains('printing-crane'));}")
        lead.locator('#cranePrint').click(); expect(lead.locator('html')).to_have_attribute('data-crane-print','true')
        lead.evaluate("document.body.classList.add('printing-crane')"); lead.emulate_media(media='print')
        expect(lead.locator('.crane-paper')).to_be_visible(); expect(lead.locator('#cranePrint')).to_be_hidden()
        assert lead.pdf(prefer_css_page_size=True).startswith(b'%PDF-')
        lead.emulate_media(media='screen');lead.evaluate("document.body.classList.remove('printing-crane')")
    lead.locator('[data-view=supervisorFormBatch]').click();lead.locator('#sfbForm').select_option('monthly')
    def bulk_preview():
        lead.locator('#sfbStart').fill('2024-03-01');lead.locator('#sfbEnd').fill('2024-03-31');lead.locator('#sfbLoad').click()
        expect(lead.locator('[data-sfb-row]')).to_have_count(2)
    bulk_preview();lead.locator('[data-sfb-row]').nth(1).uncheck()
    lead.locator('[data-sfb-measure="0:10"]').fill('8.00');lead.locator('#sfbName').fill('Monthly bulk inspector')
    lead.locator('#sfbActual').check();lead.locator('#sfbSubmit').click();expect(lead.locator('#sfbStatus')).to_contain_text('Skipped\uff1a1')
    bulk_preview();lead.locator('[data-sfb-row]').nth(1).uncheck();lead.locator('[data-sfb-measure="0:10"]').fill('9.76')
    lead.locator('#sfbActual').check();lead.locator('#sfbSubmit').click();expect(lead.locator('#sfbStatus')).to_contain_text('Completed\uff1a1')
    _,month_records=request(op,dict(action='crane_month',country_code='TW',equipment_id='crane-1',kind='monthly',month='2024-03'))
    batch_record,=month_records['records'];assert batch_record['results'][6]['diameter_measurements']['10']=='9.76'
    def review_body(record):
        keys=('equipment_id','kind','inspection_date','revision','template_revision','results','details','inspector_name','leader_name','completed')
        return dict({k:record[k] for k in keys},action='crane_save',country_code='TW',confirmed=True,supervisor_name='Batch reviewer',batch_mode='review')
    forged=review_body(batch_record);forged['details']['model']='Attempted rewrite'
    assert request(lead,forged)[0]==403
    lead.locator('[data-sfb-mode=review]').click();bulk_preview();expect(lead.locator('[data-sfb-row]').nth(1)).to_be_disabled()
    lead.locator('#sfbName').fill('Batch reviewer');lead.locator('#sfbActual').check();lead.locator('#sfbSubmit').click();expect(lead.locator('#sfbStatus')).to_contain_text('Completed\uff1a1')
    lead.locator('#sfbForm').select_option('daily');lead.locator('[data-sfb-mode=review]').click()
    lead.locator('#sfbStart').fill('2024-02-29');lead.locator('#sfbEnd').fill('2024-02-29');lead.locator('#sfbLoad').click()
    expect(lead.locator('[data-sfb-row]')).to_have_count(2);expect(lead.locator('[data-sfb-row]').first).to_be_disabled()
    open_month(op,'Daily','2024-03'); op.wait_for_function('() => navigator.serviceWorker.controller !== null'); field.set_offline(True)
    op.locator('[data-crane-day="1"]').first.click(); inspector(op,'Offline crane operator')
    op.locator('#craneForm [name=result0]').select_option('\u02c7');op.locator('#craneForm button[type=submit]').click()
    expect(op.locator('#craneMessage')).to_contain_text('Queued on this device')
    op.close(); op=field.new_page();op.goto(url,wait_until='domcontentloaded');open_month(op,'Daily','2024-03')
    expect(op.locator('#craneMessage')).to_contain_text('Queued on this device')
    op.locator('#localQueue summary').click();expect(op.locator('#localQueue ol')).to_contain_text('Offline crane operator')
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute("SELECT count(*) FROM crane_records WHERE kind='daily' AND period_date='2024-03-01'").fetchone()==(0,)
    field.set_offline(False);expect(op.locator('#localQueue')).to_be_hidden()
    with closing(sqlite3.connect(db_path)) as db:
        row,=db.execute("SELECT payload FROM crane_records WHERE kind='daily' AND period_date='2024-03-01'").fetchone()
        assert json.loads(row)['inspector_name']=='Offline crane operator'

    # Put an entire two-machine batch into the outbox. Only one slot changes at
    # the host before reconnect; the other slot must still be saved once.
    reviewer_device.close()
    batch_ctx=browser.new_context(service_workers='allow')
    lead=batch_ctx.new_page(); lead.on('pageerror',lambda e:errors.append(str(e)))
    sign_in(lead,url,'supervisor',passwords['supervisor'])
    expect(lead.locator('#localQueue details')).to_have_count(0)
    batch_day='2024-05-14'
    lead.locator('[data-view=craneDailyBatch]').click()
    lead.locator('#cdbStart').fill(batch_day); lead.locator('#cdbEnd').fill(batch_day); lead.locator('#cdbLoad').click()
    expect(lead.locator('[data-cdb-row]:checked')).to_have_count(2)
    lead.wait_for_function('() => navigator.serviceWorker.controller !== null')
    batch_ctx.set_offline(True)
    lead.locator('#cdbInspector').fill('Queued crane batch inspector'); lead.locator('#cdbLeader').fill('Queued crane batch leader')
    lead.locator('#cdbActual').check(); lead.locator('#cdbSubmit').click()
    expect(lead.locator('#cdbStatus')).to_contain_text('Completed\uff1a0')
    expect(lead.locator('#cdbStatus')).to_contain_text('Queued on this device: 2')
    lead.close();lead=batch_ctx.new_page();lead.on('pageerror',lambda e:errors.append(str(e)))
    lead.goto(url,wait_until='domcontentloaded')
    expect(lead.locator('#localQueue details')).to_have_count(2)
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute('SELECT count(*) FROM crane_records WHERE period_date=?',(batch_day,)).fetchone()==(0,)

    open_month(op,'Daily','2024-05');op.locator('[data-crane-day="14"]').first.click()
    inspector(op,'Competing crane draft');op.locator('#craneForm [name=result0]').select_option('\u02c7')
    op.locator('#craneForm button[type=submit]').click();expect(op.locator('#craneForm')).to_have_count(0)
    captured=[]
    def trace_crane(req):
        if req.method=='POST' and req.url==url+'/api':
            body=req.post_data_json or {}
            if body.get('action')=='crane_save' and body.get('inspection_date')==batch_day:
                captured.append(body)
    batch_ctx.on('request',trace_crane)
    batch_ctx.set_offline(False)
    expect(lead.locator('#localQueue details')).to_have_count(1)
    expect(lead.locator('#localQueue summary')).to_contain_text('Needs review')
    lead.locator('#localQueue summary').click()
    expect(lead.locator('#localQueue')).to_contain_text('Queued crane batch inspector')
    expect(lead.locator('#localQueue')).to_contain_text('record_changed')
    successful,=[body for body in captured if body['equipment_id']=='crane-2']
    status,result=request(lead,successful); assert status==200,result
    with closing(sqlite3.connect(db_path)) as db:
        rows=db.execute('SELECT equipment_id,revision,payload FROM crane_records WHERE period_date=? ORDER BY equipment_id',(batch_day,)).fetchall()
        assert [(e,r,json.loads(p)['inspector_name'],json.loads(p)['completed']) for e,r,p in rows]==[
            ('crane-1',1,'Competing crane draft',False),('crane-2',1,'Queued crane batch inspector',True)]
        assert db.execute('SELECT count(*) FROM crane_audit a JOIN crane_records r ON r.id=a.record_id WHERE r.period_date=?',(batch_day,)).fetchone()==(2,)
    assert result['record']['id']==json.loads(rows[-1][2])['id']
    print('PASS: crane batch queued on two machines, survives offline tab restart, preserves competing draft and commits unaffected slot; receipt replay has no duplicate audit')
    assert not errors,errors
    field.close();batch_ctx.close()
    print('PASS: original crane daily and monthly forms, scoped approval-only, historical private photos, both batch screens, two PDFs, offline draft and recovery')


def run_environment_api(browser,url,passwords,db_path):
    with closing(sqlite3.connect(db_path)) as db,db:
        db.execute("INSERT INTO accounts(code,role,hash) SELECT 'admin-fixture','admin',hash FROM accounts WHERE code='operator'")
        db.execute("INSERT INTO country_grants VALUES('admin-fixture','TW',NULL,'admin')")
        db.execute("INSERT INTO departments VALUES('other-env','TW','{\"id\":\"other-env\",\"name_zh\":\"Other environment\"}')")
    lead=browser.new_page();op=browser.new_page()
    sign_in(lead,url,'admin-fixture',passwords['operator']); sign_in(op,url,'operator',passwords['operator'])
    root=db_path.parent/'photos'
    def api(action,page=lead,**kw):return request(page,dict(action=action,country_code='TW',department_id='dept',**kw))
    image='data:image/png;base64,'+base64.b64encode(png).decode()
    initial_files=set(root.iterdir())
    with closing(sqlite3.connect(db_path)) as db,db:
        db.execute("CREATE TRIGGER test_rollback_environment_photo BEFORE INSERT ON environment_photos BEGIN SELECT RAISE(ABORT,'synthetic environment photo metadata failure'); END")
    assert api('environment_photo_upload',photo=image)==[500,{'error':'storage_error'}]
    assert set(root.iterdir())==initial_files
    with closing(sqlite3.connect(db_path)) as db,db:db.execute('DROP TRIGGER test_rollback_environment_photo')
    def upload():
        status,response=api('environment_photo_upload',photo=image);assert status==200,response
        photo=response['photo'];assert photo['url']==image
        assert (root/f'environment-{photo["id"]}').read_bytes()==png
        return photo['id']
    a=upload()
    assert api('environment_photo_get',page=op,photo_id=a,settings=True,preview=True)[0]==403
    assert api('environment_photo_get',page=op,photo_id=a)[0]==403
    assert api('environment_photo_get',photo_id=a,settings=True,preview=True)[0]==200
    item=dict(id='one',area_no='1',area={'zh':'Synthetic test area'},**{k:{} for k in ('content','frequency','cleaning_time','responsible','note')})
    assert api('environment_template_save',revision=0,items=[item],map_photo_id=a)[0]==200
    status,response=api('environment_record_save',page=op,inspection_date='2024-02-29',revision=0,template_revision=1,results=[{'value':'O','note':'Map A'}],inspector='Operator',confirmed=False)
    assert status==200,response
    record_id=response['record']['id'];assert response['record']['map_photo_id']==a
    b=upload();assert b!=a
    assert api('environment_template_save',revision=1,items=[item],map_photo_id=b)[0]==200
    assert api('environment_photo_get',page=op,photo_id=a)[0]==403
    assert api('environment_photo_get',page=op,photo_id=b,record_id=record_id)[0]==403
    assert api('environment_photo_get',page=op,photo_id=b)[0]==200
    assert api('environment_photo_get',page=op,photo_id=a,record_id=record_id)[1]['photo']['url']==image
    assert request(lead,dict(action='environment_photo_get',country_code='TW',department_id='other-env',photo_id=a,record_id=record_id))[0]==403
    lead.close();op.close()
    print('PASS: environment map file rollback, upload preview, private history, cross-department access denial')


def run_environment(browser,url,passwords,db_path):
    with closing(sqlite3.connect(db_path)) as db,db:
        db.execute("INSERT INTO accounts(code,role,hash) SELECT 'env-admin','admin',hash FROM accounts WHERE code='operator'")
        db.execute("INSERT INTO country_grants VALUES('env-admin','TW',NULL,'admin')")
        item=dict(id='source-1',area_no='1',area={'zh':'Original environment area'},**{k:{} for k in ('content','frequency','cleaning_time','responsible','note')})
        src=dict(source_key='Test layout',items=[item],layout=dict(code='QR17-01-SYNTHETIC',widths=[1000]*8,heights=[47]))
        db.execute("INSERT INTO environment_sources VALUES('TW','Test layout',?)",(json.dumps(src),))
    field=browser.new_context(service_workers='allow'); op=field.new_page(); admin=browser.new_context(service_workers='allow'); lead=admin.new_page()
    errors=[]; external=[]
    def watch(tab):
        tab.on('pageerror',lambda e:(errors.append(str(e)),print('Browser error:',str(e))))
        tab.on('request',lambda r:external.append(r.url) if r.url.startswith(('http://','https://')) and not r.url.startswith(url+'/') else None)
    watch(op);watch(lead)
    sign_in(op,url,'operator',passwords['operator']);sign_in(lead,url,'env-admin',passwords['operator'])
    lead.locator('[data-view=environmentManage]').click();lead.locator('#envImportOriginal').click()
    expect(lead.locator('#envItems')).to_contain_text('Original environment area')
    photo=lead.evaluate("()=>{const c=document.createElement('canvas');const ctx=c.getContext('2d');ctx.fillStyle='red';ctx.fillRect(0,0,100,100);return c.toDataURL().split(',')[1]}")
    lead.locator('#envMapFile').set_input_files(dict(name='factory.png',mimeType='image/png',buffer=base64.b64decode(photo)))
    lead.wait_for_function("() => document.querySelector('#envMapImage img')?.naturalWidth > 0")
    lead.locator('#envSave').click();expect(lead.locator('#envMessage')).to_contain_text('Saved')
    def open_day(page,day):
        page.locator('[data-view=environment]').click();page.locator('#envDate').fill(day)
        expect(page.locator('.env-original-code')).to_contain_text('QR17-01-SYNTHETIC')
        expect(page.locator('[name=result0]')).to_be_visible()
    def enter(page,value,inspector):
        page.locator('[name=result0]').select_option(value);page.locator('[name=inspector]').fill(inspector);page.locator('#envSave').click()
        expect(page.locator('#envMessage')).to_contain_text('Saved')
    open_day(op,'2024-02-29');enter(op,'\u25b3','February issue')
    open_day(op,'2024-03-01');enter(op,'N/A','March complete')
    weekly=op.locator('#envWeeklyRows tr').filter(has_text='2024-02-26')
    expect(weekly).to_contain_text('February issue');expect(weekly).to_contain_text('March complete')
    open_day(lead,'2024-02-29');expect(lead.locator('[name=confirmed]')).to_be_disabled()
    lead.wait_for_function("() => document.querySelector('#envMapImage img')?.naturalWidth > 0")
    lead.locator('#envMapImage button').click();expect(lead.locator('#envMapViewer img')).to_be_visible();lead.locator('#envMapViewer .x').click()
    lead.evaluate("window.print=()=>{document.documentElement.dataset.envPrint=String(document.body.classList.contains('printing-environment'));}")
    lead.locator('#envPrint').click();expect(lead.locator('html')).to_have_attribute('data-env-print','true')
    lead.evaluate("document.body.classList.add('printing-environment')");lead.emulate_media(media='print')
    expect(lead.locator('.env-paper')).to_be_visible();expect(lead.locator('#envWeeklyRows')).to_be_hidden()
    assert lead.pdf(prefer_css_page_size=True).startswith(b'%PDF-')
    lead.emulate_media(media='screen');lead.evaluate("document.body.classList.remove('printing-environment')")
    lead.locator('[data-view=environmentBulk]').click();lead.locator('#ebLoad').click()
    expect(lead.locator('[data-eb-row]')).to_have_count(2);expect(lead.locator('[data-eb-row]').first).to_be_disabled()
    lead.wait_for_function('() => navigator.serviceWorker.controller !== null');admin.set_offline(True)
    lead.locator('[data-eb-name=dept]').fill('Named offline supervisor');lead.locator('#ebConfirmed').check();lead.locator('#ebApprove').click()
    expect(lead.locator('#ebMessage')).to_contain_text('Queued on this device: 1');expect(lead.locator('#ebMessage')).to_contain_text(': 0 / 0')
    def saved(day):
        with closing(sqlite3.connect(db_path)) as db:
            return json.loads(db.execute('SELECT payload FROM environment_records WHERE day=?',(day,)).fetchone()[0])
    assert saved('2024-03-01')['confirmed_at'] is None
    admin.set_offline(False);expect(lead.locator('#localQueue')).to_be_hidden();assert saved('2024-03-01')['supervisor_name']=='Named offline supervisor'
    open_day(op,'2024-03-02');op.wait_for_function('() => navigator.serviceWorker.controller !== null');field.set_offline(True)
    op.locator('[name=result0]').select_option('O');op.locator('[name=note0]').fill('Keep my offline note');op.locator('[name=inspector]').fill('Offline inspector');op.locator('#envSave').click()
    expect(op.locator('#envMessage')).to_contain_text('Queued on this device');op.close();op=field.new_page();watch(op);op.goto(url,wait_until='domcontentloaded');open_day(op,'2024-03-02')
    expect(op.locator('[name=note0]')).to_have_value('Keep my offline note');expect(op.locator('[name=note0]')).to_be_disabled();expect(op.locator('#envPrint')).to_be_disabled()
    status,_=request(lead,dict(action='environment_record_save',country_code='TW',department_id='dept',inspection_date='2024-03-02',revision=0,template_revision=1,results=[{'value':'O','note':'Newer online content'}],inspector='Online record',confirmed=True));assert status==200
    field.set_offline(False);expect(op.locator('#localQueue summary')).to_contain_text('Needs review');op.locator('#localQueue summary').click();expect(op.locator('#localQueue ol')).to_contain_text('Keep my offline note')
    assert saved('2024-03-02')['results'][0]['note']=='Newer online content'
    assert not errors and not external,(errors,external)
    field.close();admin.close()
    print('PASS: original environment source import, local map, cross-month week, PDF, offline bulk approval and draft conflict')


def run_daily_workflow(browser,url,passwords,db_path):
    ctx=browser.new_context(locale='en-US'); lead=ctx.new_page(); admin_ctx=browser.new_context(locale='en-US'); admin=admin_ctx.new_page(); field=browser.new_page(locale='en-US')
    errors=[]
    for tab,role in [(lead,'supervisor'),(admin,'admin'),(field,'operator')]:
        tab.on('pageerror',lambda e:errors.append(str(e))); sign_in(tab,url,role,passwords[role])
    def api(tab,action,**fields): return request(tab,dict(action=action,country_code='TW',**fields))
    def records(tab=lead): return api(tab,'workspace')[1]['records']
    def body(day, value='normal', reason='Late form handoff'):
        return dict(equipment_id='eq',form_id='daily',form_updated_at='v1',shift='night',inspector_name='Dated inspector',is_draft=False,inspection_date=day,is_backfill=True,backfill_reason=reason,answers=[dict(value=value,note='Needs service' if value!='normal' else '',photo='')])
    expect(field.locator('[data-view=backfill]')).to_have_count(0)
    assert api(field,'record_save',**body('2024-02-29'))[0]==403
    assert api(lead,'record_save',**body('2024-02-30'))==[409,{'error':'invalid_inspection_date'}]
    assert api(lead,'record_save',**body('2024-02-29',reason='   '))==[400,{'error':'backfill_reason_required'}]
    lead.locator('[data-view=backfill]').click(); lead.locator('#backfillDate').fill('2024-02-29'); lead.locator('#backfillDate').press('Tab')
    lead.locator('#backfillShift').select_option('night'); lead.locator('#backfillName').fill('Browser Inspector'); lead.locator('#backfillNote').fill('Browser late entry reason')
    lead.locator('[data-backfill=eq]').click()
    expect(lead.locator('#check')).to_contain_text('Browser late entry reason')
    toolbar=lead.locator('#check .dialog-body > :first-child')
    quick=toolbar.locator('#quickPass')
    expect(quick).to_be_visible()
    expect(toolbar).to_have_css('position','sticky')
    lead.emulate_media(media='print'); expect(quick).to_be_hidden()
    lead.emulate_media(media='screen'); quick.focus(); quick.press('Enter')
    expect(lead.locator('#check [data-value=normal]').first).to_have_attribute('aria-pressed','true')
    lead.locator('#submitCheck').click(); expect(lead.locator('#check')).to_have_count(0)
    print('PASS: backfill keeps the sticky mark-all action first, works by keyboard and hides it from print')
    historic=next(r for r in records() if r['inspection_date']=='2024-02-29'); hist=historic['id']
    assert historic['is_backfill'] and historic['shift']=='night' and historic['backfill_reason']=='Browser late entry reason'
    assert historic['inspection_date'] not in historic['recorded_at'] and historic['approval_status']=='pending'
    assert api(lead,'record_save',**body('2024-02-29'))==[409,{'error':'record_changed'}]
    unchanged=dict(body('2024-02-28'),client_request_id=str(uuid4())); status,result=api(lead,'record_save',**unchanged); assert status==200
    stale_id=result['id']; assert api(lead,'record_save',**unchanged)==[200,result]
    status,result=api(lead,'record_save',**body('2024-02-27','maintenance')); assert status==200; abnormal=result['id']
    lead.locator('#refresh').click(); lead.locator('[data-view=approval]').click()
    expect(lead.locator(f'[data-approve="{abnormal}"]')).to_be_visible()
    assert api(lead,'record_approve',id=abnormal,approve=True)==[400,{'error':'review_required'}]
    abnormal_record=next(r for r in records() if r['id']==abnormal)
    base_review=dict(approve=True,reviewer_name='QA Lead',review_note='Manual inspection',review_confirmed=True)
    assert api(lead,'record_approve',id=abnormal,normal_only=True,review_version=abnormal_record['review_version'],**base_review)==[409,{'error':'not_qualified'}]
    lead.locator('#bulkApprove').click()
    expect(lead.locator('#bulkReview tbody tr')).to_have_count(2)
    with closing(sqlite3.connect(db_path)) as db,db:
        db.execute('UPDATE record_answers SET note=? WHERE record_id=?',('Changed after preview',stale_id))
    lead.locator('#bulkReviewer').fill('Batch signed by QA'); lead.locator('#bulkNote').fill('All eligible rows normal')
    lead.locator('#bulkChecked').check(); lead.locator('#bulkConfirm').click()
    expect(lead.locator('#bulkStatus')).to_contain_text('Approved in this batch')
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute('SELECT status,reviewer_name,review_note FROM records WHERE id=?',(hist,)).fetchone()==('approved','Batch signed by QA','All eligible rows normal')
        assert db.execute('SELECT status FROM records WHERE id=?',(stale_id,)).fetchone()==('pending',)
        assert db.execute('SELECT status FROM records WHERE id=?',(abnormal,)).fetchone()==('pending',)
    lead.locator('#bulkClose').click()
    lead.evaluate('navigator.serviceWorker.ready'); lead.wait_for_function('() => navigator.serviceWorker.controller !== null')
    ctx.set_offline(True); lead.locator(f'[data-reject="{abnormal}"]').click()
    lead.locator('#reviewNote').fill('Retain this offline decision'); lead.locator('#reviewChecked').check(); lead.locator('#reviewReject').click()
    expect(lead.locator('#localQueue summary').last).to_contain_text('TEST-01')
    assert api(admin,'record_approve',id=abnormal,**base_review)[0]==200
    ctx.set_offline(False)
    expect(lead.locator('#localQueue')).to_contain_text('record_changed')
    expect(lead.locator('#localQueue')).to_contain_text('Retain this offline decision')
    lead.locator('[data-view=history]').click(); lead.locator(f'[data-record="{hist}"]').click()
    expect(lead.locator('#detail')).to_contain_text('Browser late entry reason')
    expect(lead.locator('#detail')).to_contain_text('Batch signed by QA')
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute('SELECT operation FROM daily_audit WHERE record_id=? ORDER BY id',(hist,)).fetchall()==[('backfill_save',),('approved',)]
    expect(lead.locator('[data-view=adminDailyNormal]')).to_have_count(0)
    assert api(lead,'admin_daily_normal',equipment_id='eq')[0]==403
    admin.locator('[data-view=adminDailyNormal]').click()
    admin.locator('#batchDate').fill('2024-03-01'); admin.locator('#batchEndDate').fill('2024-03-02')
    admin.locator('#batchShift').select_option('night'); admin.locator('#batchInspector').fill('Admin batch inspector'); admin.locator('#batchReason').fill('Paper checklist confirmed')
    admin.locator('#previewNormalBatch').click()
    expect(admin.locator('[data-normal-row]')).to_have_count(2)
    # An intervening draft must block that exact slot, even though it was free at preview.
    draft=dict(body('2024-03-02'),is_draft=True)
    assert api(admin,'record_save',**draft)[0]==200
    loss=[]
    def lose_batch_reply(route):
        payload=route.request.post_data_json
        if payload.get('action')=='admin_daily_normal' and not loss:
            response=route.fetch(); assert response.status==200
            loss.append(payload); route.abort()
        else: route.continue_()
    admin.wait_for_function('() => navigator.serviceWorker.controller !== null')
    admin.route('**/api',lose_batch_reply)
    admin.locator('#normalActualCheck').check(); admin.locator('#submitNormalBatch').click()
    expect(admin.locator('#retryNormalBatch')).to_be_enabled(); assert len(loss)==1
    admin_ctx.set_offline(True)
    admin.close(); admin=admin_ctx.new_page(); admin.on('pageerror',lambda e:errors.append(str(e))); admin.goto(url,wait_until='domcontentloaded')
    admin.locator('[data-view=adminDailyNormal]').click()
    expect(admin.locator('#normalBatchProgress')).to_contain_text('0/2')
    expect(admin.locator('#finishNormalBatch')).to_be_disabled()
    admin.locator('[data-view=board]').click()
    with admin.expect_request(lambda r:r.method=='POST' and r.url==url+'/api' and
                              r.post_data_json.get('submission_key')==loss[0]['submission_key']):
        admin_ctx.set_offline(False)
    admin.locator('[data-view=adminDailyNormal]').click()
    expect(admin.locator('#normalBatchProgress')).to_contain_text('2/2')
    by_day={r['inspection_date']:r for r in records(admin) if r['inspection_date'] in ('2024-03-01','2024-03-02')}
    assert by_day['2024-03-01']['approval_status']=='pending' and not by_day['2024-03-01']['is_draft']
    assert by_day['2024-03-01']['answers'][0]['value']=='normal' and by_day['2024-03-02']['is_draft']
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute("SELECT count(*) FROM records WHERE day IN ('2024-03-01','2024-03-02')").fetchone()==(2,)
        raw=db.execute("SELECT details FROM daily_audit WHERE operation='admin_daily_normal'").fetchall()
        assert len(raw)==1 and json.loads(raw[0][0])['batch_id']==loss[0]['batch_id']
    admin.locator('#finishNormalBatch').click(); expect(admin.locator('#previewNormalBatch')).to_be_visible()
    # An entirely offline submission remains scoped to the original account after changing users.
    admin.locator('#batchDate').fill('2024-03-03'); admin.locator('#batchEndDate').fill('2024-03-03')
    admin.locator('#batchShift').select_option('night'); admin.locator('#batchInspector').fill('Offline administrator')
    admin.locator('#batchReason').fill('Verified signed paper checklist')
    admin_ctx.set_offline(True)
    admin.locator('#previewNormalBatch').click(); expect(admin.locator('[data-normal-row]')).to_have_count(1)
    admin.locator('#normalActualCheck').check(); admin.locator('#submitNormalBatch').click()
    expect(admin.locator('#normalBatchProgress')).to_contain_text('0/1')
    admin.locator('#loginButton').click()
    admin_ctx.set_offline(False)
    sign_in(admin,url,'supervisor',passwords['supervisor'])
    expect(admin.locator('[data-view=adminDailyNormal]')).to_have_count(0)
    assert not any(r['inspection_date']=='2024-03-03' for r in records(admin))
    admin.locator('#loginButton').click()
    sign_in(admin,url,'admin',passwords['admin'])
    admin.locator('[data-view=adminDailyNormal]').click()
    expect(admin.locator('#normalBatchProgress')).to_contain_text('1/1')
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute("SELECT day FROM records WHERE day='2024-03-03' AND shift='night'").fetchall()==[('2024-03-03',)]
        assert db.execute("SELECT count(*) FROM daily_audit WHERE operation='admin_daily_normal'").fetchone()==(2,)
    photo_ctx=browser.new_context(locale='en-US'); photo_page=photo_ctx.new_page()
    photo_page.on('pageerror',lambda e:errors.append(str(e)))
    sign_in(photo_page,url,'supervisor',passwords['supervisor'])
    photo='data:image/png;base64,'+base64.b64encode(png).decode()
    retained_day='2024-03-15'
    draft_payload=dict(body(retained_day,'maintenance'),is_draft=True,answers=[dict(value='maintenance',note='Retained original QA photo',photo=photo)])
    st,created=api(photo_page,'record_save',**draft_payload); assert st==200,created
    photo_draft=created['id']
    assert api(admin,'record_answer_photo',record_id=photo_draft,position=0)[0]==403
    assert api(photo_page,'record_answer_photo',record_id=photo_draft,position=0)==[200,{'photo':{'url':photo}}]
    def open_retained(tab):
        tab.locator('[data-view=backfill]').click(); tab.locator('#backfillDate').fill(retained_day)
        tab.locator('#backfillShift').select_option('night')
        tab.locator('#backfillName').fill('Retained-photo tester'); tab.locator('#backfillNote').fill('Paper evidence checked')
        tab.locator('[data-backfill=eq]').click()
        expect(tab.locator('#check .record-photo')).to_have_attribute('src',photo)
    photo_page.locator('#refresh').click()
    photo_page.wait_for_function('id => data.records.some(r=>r.id===id && r.answers[0].has_photo && !r.answers[0].photo)',arg=photo_draft)
    open_retained(photo_page)
    photo_page.wait_for_function('() => navigator.serviceWorker.controller !== null')
    photo_ctx.set_offline(True); photo_page.close(); photo_page=photo_ctx.new_page(); photo_page.on('pageerror',lambda e:errors.append(str(e)))
    photo_page.goto(url,wait_until='domcontentloaded'); open_retained(photo_page)
    photo_page.locator('#submitCheck').click(); expect(photo_page.locator('#check')).to_have_count(0)
    expect(photo_page.locator('#localQueue')).to_be_visible()
    photo_ctx.set_offline(False); expect(photo_page.locator('#localQueue')).to_be_hidden()
    pending=next(r for r in records(admin) if r['inspection_date']==retained_day)
    assert pending['answers'][0]['has_photo'] and pending['approval_status']=='pending'
    st,result=api(admin,'record_approve',id=pending['id'],**dict(base_review,approve=False))
    assert st==200,result
    photo_page.locator('#refresh').click()
    photo_page.wait_for_function('id=>data.records.some(r=>r.id===id && r.approval_status==="rejected")',arg=pending['id'])
    open_retained(photo_page)
    photo_page.locator('#check [data-note]').fill('Updated after rejection'); photo_page.locator('#submitCheck').click()
    expect(photo_page.locator('#check')).to_have_count(0)
    all_saved=[r for r in records(admin) if r['inspection_date']==retained_day]
    resubmitted=next(r for r in all_saved if r['approval_status']=='pending')
    assert resubmitted['answers'][0]['note']=='Updated after rejection'
    assert api(admin,'record_answer_photo',record_id=resubmitted['id'],position=0)==[200,{'photo':{'url':photo}}]
    with closing(sqlite3.connect(db_path)) as db:
        paths=db.execute('SELECT photo FROM record_answers WHERE record_id IN (?,?,?)',(photo_draft,pending['id'],resubmitted['id'])).fetchall()
        assert len(paths)==3 and len(set(paths))==1 and paths[0][0]
    torn=dict(draft_payload,inspection_date='2024-03-16',answers=[dict(value='maintenance',note='Wrong record',photo='',retain_photo_from=photo_draft)])
    assert api(photo_page,'record_save',**torn)==[409,{'error':'photo_reference_changed'}]
    photo_ctx.close()
    print('PASS: daily photo metadata only in workspace, private draft preview survives offline close, original bytes retained on queued submission and rejection resubmit')
    assert not errors,errors
    ctx.close(); admin_ctx.close(); field.close()
    print('PASS: admin multi-day normal entry, competing draft interlock, automatic reconnect replay away from batch view and original-account-only offline recovery')
    print('PASS: browser daily backfill, date/role/duplicate guards, qualified batch, stale snapshot, signing metadata and offline review conflict')


def run_catalog(browser, url, passwords, db_path):
    lead = browser.new_page(locale='en-US', accept_downloads=True); errors = []
    lead.on('pageerror', lambda error: errors.append(str(error)))
    lead.on('dialog',lambda dialog:dialog.accept())
    sign_in(lead,url,'admin',passwords['admin'])
    def api(action,**fields): return request(lead,dict(action=action,country_code='TW',**fields))
    def workspace(): return api('workspace')[1]
    lead.locator('[data-view=equipmentAdmin]').click()
    lead.locator('#addEquipment').click()
    lead.locator('#eq_equipment_code').fill('LOCAL-101')
    lead.locator('#eq_name_zh').fill('Local pump')
    lead.locator('#equipmentGroup').fill('Pump group')
    lead.locator('#saveEquipment').click(); expect(lead.locator('#equipmentEditor')).to_have_count(0)
    eq=next(e for e in workspace()['equipment'] if e['equipment_code']=='LOCAL-101'); eid=eq['id']
    assert eq['equipment_groups']['name_zh']=='Pump group'
    lead.locator('[data-view=mapping]').click(); expect(lead.locator('.er-preview')).to_contain_text('Local pump')
    with lead.expect_download() as download: lead.locator('#mappingExport').click()
    from zipfile import ZipFile
    with ZipFile(download.value.path()) as xlsx:
        assert b'Local pump' in xlsx.read('xl/worksheets/sheet1.xml')
        assert b'QR18-02-B' in xlsx.read('xl/worksheets/sheet1.xml')
    mapping_csv = '部門,設備群組,設備編號,設備名稱,機台編號,財產編號\nImported Area,Imported group,LOCAL-IMPORT,Imported equipment,M-01,P-01\n'
    lead.locator('#mappingFile').set_input_files(dict(name='catalog.csv',mimeType='text/csv',buffer=mapping_csv.encode('utf-8-sig')))
    lead.locator('#mappingImport').click()
    expect(lead.locator('.er-preview')).to_contain_text('Imported equipment')
    assert any(d['name_zh']=='Imported Area' for d in workspace()['departments'])
    good_map=dict(department='Must Roll Back',equipment_code='ROLLBACK',equipment_name='Valid first row')
    bad_map=dict(department='Must Roll Back',equipment_code='Invalid code!',equipment_name='Invalid second row')
    assert api('equipment_mapping_import',rows=[good_map,bad_map])[0]==400
    assert not any(d['name_zh']=='Must Roll Back' for d in workspace()['departments'])
    lead.locator('[data-view=items]').click()
    def create_form(kind, name, question):
        lead.locator('#kind').select_option(kind)
        lead.locator('#add').click()
        owner=next(d for d in workspace()['departments'] if d['id']=='dept')
        lead.locator('#editor [data-field=department]').select_option(owner['name_zh'])
        lead.locator('#editor [data-field=form_name]').fill(name)
        lead.locator('#editor [data-field=equipment_name]').fill('Local pump')
        lead.locator('#editor [data-key=name][data-lang=zh]').fill(question)
        lead.locator('#editor [data-key=name][data-lang=en]').fill(question)
        lead.locator('#editor [data-key=cycle][data-lang=zh]').fill('Monthly')
        lead.locator('#saveForm').click(); expect(lead.locator('#editor')).to_have_count(0)
        return next(f for f in workspace()['forms'] if f.get('form_name')==name+'.csv')
    daily=create_form('daily','Local day','Pump leakage'); pm=create_form('maintenance','Local PM','Pump filter')
    def assign(f):
        lead.locator('[data-view=assignment]').click(); lead.locator(f'[data-assign-equipment="{eid}"]').click()
        lead.locator('#assignKind').select_option(f['kind'])
        lead.locator('#assignForm').select_option(f['id']); lead.locator('#saveAssignment').click()
        expect(lead.locator('#assignmentDialog')).to_have_count(0)
    lead.locator('[data-view=items]').click(); lead.locator('#kind').select_option('daily')
    lead.locator(f'[data-item-photos="{daily["id"]}"]').click()
    lead.locator('[data-manage-photo="0"]').set_input_files(dict(name='test-photo.png',mimeType='image/png',buffer=png))
    expect(lead.locator('#itemPhotoManager .reference-photo-button img')).to_be_visible()
    lead.locator('#savePhotoManager').click(); expect(lead.locator('#itemPhotoManager')).to_have_count(0)
    daily=next(f for f in workspace()['forms'] if f['id']==daily['id']); photo_id=daily['items'][0]['reference_photo_id']
    assert (db_path.parent / 'photos' / ('form-'+photo_id)).read_bytes().startswith(b'\xff\xd8\xff')
    import urllib.error
    try:
        urlopen(url+'/form-'+photo_id)
        raise AssertionError('Photo unexpectedly served as a static asset')
    except urllib.error.HTTPError as response:
        assert response.code==404
    assert request(lead,dict(action='reference_photo_get',country_code='VM',form_id=daily['id'],photo_id=photo_id))[0]==403
    assert api('reference_photo_get',form_id=pm['id'],photo_id=photo_id)[0]==403
    image_body=dict(form_id=pm['id'],photo='data:image/png;base64,'+base64.b64encode(png).decode())
    with closing(sqlite3.connect(db_path)) as db,db:
        db.execute("CREATE TRIGGER reject_test_photo BEFORE INSERT ON form_reference_photos BEGIN SELECT raise(ABORT,'test rollback'); END")
    assert api('reference_photo_upload',**image_body)[0]==500
    assert sorted(p.name for p in (db_path.parent/'photos').glob('form-*'))==['form-'+photo_id]
    with closing(sqlite3.connect(db_path)) as db,db: db.execute('DROP TRIGGER reject_test_photo')
    status, staged=api('reference_photo_upload',**image_body); assert status==200
    pm_photo=staged['photo']['id']
    assert api('reference_photo_get',form_id=pm['id'],photo_id=pm_photo)[0]==403
    assert api('reference_photo_get',form_id=pm['id'],photo_id=pm_photo,preview=True)[0]==200
    pm['items'][0]['reference_photo_id']=pm_photo
    status, attached=api('form_save',form=pm); assert status==200
    pm=attached['form']
    assign(daily); assign(pm)
    assert {a['form_id'] for a in workspace()['assignments'] if a['equipment_id']==eid}=={daily['id'],pm['id']}
    # Failed batch must roll back the preceding valid row.
    copy=dict(daily,form_name='Batch candidate',items=[dict(daily['items'][0],reference_photo_id=None)]); bad=dict(pm,form_name='Invalid candidate',items=[])
    assert api('forms_import',forms=[copy,bad])[0]==400
    assert not any(f.get('form_name')=='Batch candidate.csv' for f in workspace()['forms'])
    assert api('forms_import',forms=[copy])[0]==200
    imported=next(f for f in workspace()['forms'] if f.get('form_name')=='Batch candidate.csv')
    assert api('forms_import',forms=[copy])[0]==200
    assert [(f['id'],f['updated_at']) for f in workspace()['forms'] if f.get('form_name')=='Batch candidate.csv']==[(imported['id'],imported['updated_at'])]
    assert api('assignment_save',department_id='dept',equipment_ids=[eid,'missing'],form_id=imported['id'],form_updated_at=imported['updated_at'],expected_assignments={eid:daily['id'],'missing':None})[0]==403
    assert {a['form_id'] for a in workspace()['assignments'] if a['equipment_id']==eid}=={daily['id'],pm['id']}
    assert api('assignment_remove',department_id='dept',equipment_ids=[eid],kind='daily',expected_assignments={eid:None})==[409,{'error':'record_changed'}]
    operator=browser.new_page(locale='en-US'); sign_in(operator,url,'operator',passwords['operator'])
    expect(operator.locator('[data-view=equipmentAdmin]')).to_have_count(0)
    assert request(operator,dict(action='form_delete',country_code='TW',id=daily['id'],expected_updated_at=daily['updated_at']))[0]==403
    operator.locator('#inspector').fill('Reference tester')
    operator.locator(f'[data-check="{eid}"]').click()
    expect(operator.locator('#check .reference-photo-button img')).to_be_visible()
    operator.locator('#check .reference-photo-button').click(); expect(operator.locator('#referencePhotoViewer img')).to_be_visible()
    operator.keyboard.press('Escape'); expect(operator.locator('#referencePhotoViewer')).to_have_count(0)
    operator.locator('#check .x').click()
    with closing(sqlite3.connect(db_path)) as db, db:
        other_dept=db.execute("SELECT id FROM departments WHERE json_extract(body,'$.name_zh')='Imported Area'").fetchone()[0]
        db.execute("INSERT INTO accounts(code,role,hash) SELECT 'photo-other','operator',hash FROM accounts WHERE code='operator'")
        db.execute("INSERT INTO country_grants VALUES('photo-other','TW',?,'operator')",(other_dept,))
    other=browser.new_page(); other.goto(url)
    status,login=request(other,dict(action='login',account_code='photo-other',password=passwords['operator']))
    assert status==200
    other.evaluate("token => localStorage.setItem('inspection_token',token)",login['token'])
    assert request(other,dict(action='reference_photo_get',country_code='TW',form_id=daily['id'],photo_id=photo_id))[0]==403
    submit=dict(action='record_save',country_code='TW',equipment_id=eid,form_id=daily['id'],form_updated_at=daily['updated_at'],shift='day',inspector_name='Catalog tester',is_draft=False,answers=[dict(value='normal',note='',photo='')])
    status, submitted=request(operator,submit); assert status==200
    historic_id=submitted['id']
    lead.locator('[data-view=equipmentAdmin]').click(); lead.locator(f'[data-edit-equipment="{eid}"]').click()
    expect(lead.locator('#equipmentDept')).to_be_disabled()
    expect(lead.locator('#equipmentDept')).to_have_value('dept')
    def equipment_state():
        with closing(sqlite3.connect(db_path)) as db:
            return (db.execute('SELECT department_id,body FROM equipment WHERE id=?',(eid,)).fetchone(),
                    db.execute('SELECT kind,form_id FROM assignments WHERE equipment_id=? ORDER BY kind',(eid,)).fetchall(),
                    db.execute('SELECT count(*) FROM catalog_audit').fetchone())
    before_transfer=equipment_state()
    denied=[409,{'error':'equipment_department_locked'}]
    assert api('equipment_save',id=eid,department_id=other_dept,equipment_code='LOCAL-101',equipment_name='Local pump',
               equipment_group='Pump group',expected_updated_at=eq['updated_at'])==denied
    assert api('equipment_mapping_import',rows=[dict(department='Imported Area',equipment_code='LOCAL-101',equipment_name='Local pump')])==denied
    assert equipment_state()==before_transfer
    assert any(r['id']==historic_id for r in request(operator,dict(action='workspace',country_code='TW'))[1]['records'])
    assert all(r['id']!=historic_id for r in request(other,dict(action='workspace',country_code='TW'))[1]['records'])
    print('PASS: existing equipment transfer is explicitly denied in editor, API and import; department, assignments, history scope and audit unchanged')
    lead.locator('#equipmentEditor .dialog-head .x').click(); expect(lead.locator('#equipmentEditor')).to_have_count(0)
    other.close()
    row=dict(item_index=0,cycle_code='M',cycle_text='Monthly',planned_start='2024-02-01',planned_end='2024-02-29',completed_date='2024-02-04',note='')
    pm_submit=dict(action='maintenance_save',country_code='TW',id=str(uuid4()),equipment_id=eid,form_id=pm['id'],form_updated_at=pm['updated_at'],year=2024,performer_name='PM Photo tester',status='draft',rows=[row])
    status, pm_result=request(operator,pm_submit); assert status==200
    assert pm_result['record']['rows'][0]['item']['reference_photo_id']==pm_photo
    assert request(operator,dict(action='reference_photo_get',country_code='TW',form_id=pm['id'],photo_id=pm_photo,record_id=pm_submit['id']))[0]==200
    lead.locator('[data-view=items]').click(); lead.locator('#kind').select_option('daily'); lead.locator(f'[data-edit="{daily["id"]}"]').click()
    lead.locator('#editor [data-key=name][data-lang=zh]').fill('Revised leakage')
    lead.locator('#saveForm').click(); expect(lead.locator('#editor')).to_have_count(0)
    new=next(f for f in workspace()['forms'] if f['id']==daily['id'])
    assert new['updated_at']!=daily['updated_at'] and api('form_save',form=daily)[0]==409
    lead.locator('[data-view=equipmentAdmin]').click(); lead.locator(f'[data-toggle-equipment="{eid}"]').click()
    expect(lead.locator(f'[data-toggle-equipment="{eid}"]')).to_contain_text('Reactivate equipment')
    assert api('equipment_set_active',id=eid,active=True,expected_archived_at=None)[0]==409
    lead.locator(f'[data-toggle-equipment="{eid}"]').click()
    expect(lead.locator(f'[data-toggle-equipment="{eid}"]')).not_to_contain_text('Reactivate equipment')
    lead.locator('[data-view=items]').click(); lead.locator('#kind').select_option('daily'); lead.locator(f'[data-delete="{daily["id"]}"]').click()
    expect(lead.locator(f'[data-delete="{daily["id"]}"]')).to_have_count(0)
    saved=workspace(); assert any(r['equipment_id']==eid and r['answers'][0]['item']['name']['zh']=='Pump leakage' for r in saved['records'])
    assert [a['form_id'] for a in saved['assignments'] if a['equipment_id']==eid]==[pm['id']]
    assert request(operator,dict(action='reference_photo_get',country_code='TW',form_id=daily['id'],photo_id=photo_id))[0]==403
    operator.locator('#refresh').click(); operator.locator('[data-view=history]').click()
    operator.locator(f'[data-record="{historic_id}"]').click()
    expect(operator.locator('#detail .reference-photo-button img')).to_be_visible()
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute('SELECT count(*) FROM form_versions WHERE form_id=? AND is_current=0',(daily['id'],)).fetchone()==(3,)
        assert db.execute('SELECT count(*) FROM catalog_audit').fetchone()[0]>=8
    run_source_workbooks(lead, api, workspace)
    owner=next(d['name_zh'] for d in workspace()['departments'] if d['id']=='dept')
    item_specs=[dict(name=dict(zh='Shared title',en='Same label'),standard=dict(zh='Upper stop')),
                dict(name=dict(zh='Shared title',en='Same label'),standard=dict(zh='Lower stop')),
                dict(name=dict(zh='Unique title',en='Translation before'),standard=dict(zh='Unique standard'))]
    status, created=api('form_save',form=dict(kind='daily',department=owner,equipment_name='Photo reimport fixture',form_name='Reference reimport',items=item_specs))
    assert status==200,created
    ref=created['form']
    original_items=ref['items']
    for item in original_items:
        status, uploaded=api('reference_photo_upload',form_id=ref['id'],photo=image_body['photo'])
        assert status==200,uploaded
        item['reference_photo_id']=uploaded['photo']['id']
    status, attached=api('form_save',form=ref); assert status==200,attached
    ref=attached['form']
    ids=[item['reference_photo_id'] for item in ref['items']]
    altered=dict(item_specs[2],name=dict(zh='Unique title',en='Translation after'))
    reimport=dict(kind='daily',department=owner,equipment_name='Photo reimport fixture',form_name='Reference reimport',items=[item_specs[1],altered,item_specs[0]])
    def current_ref(): return next(form for form in workspace()['forms'] if form['id']==ref['id'])
    status, result=api('forms_import',forms=[reimport]); assert status==200,result
    latest=current_ref()
    reordered=[ids[1],ids[2],ids[0]]
    assert [i['reference_photo_id'] for i in latest['items']]==reordered
    assert latest['items'][1]['name']['en']=='Translation after'
    assert latest['updated_at']!=ref['updated_at']
    assert api('forms_import',forms=[reimport])[0]==200 and current_ref()==latest
    lead.locator('#refresh').click()
    lead.locator('[data-view=items]').click(); lead.locator('#kind').select_option('daily')
    lead.locator(f'[data-item-photos="{ref["id"]}"]').click()
    visible_photos=lead.locator('#itemPhotoManager .reference-photo-button img')
    expect(visible_photos).to_have_count(3)
    lead.wait_for_function("() => [...document.querySelectorAll('#itemPhotoManager .reference-photo-button img')].every(img => img.naturalWidth > 0)")
    lead.locator('#itemPhotoManager .dialog-head .x').click()
    duplicate_items=[dict(latest['items'][0]),dict(latest['items'][0],reference_photo_id=ids[0])]
    status, saved=api('form_save',form=dict(latest,items=duplicate_items)); assert status==200,saved
    ambiguous=current_ref()
    valid_neighbor=dict(reimport,form_name='Must not commit before ambiguity')
    missing_ids=dict(reimport,items=[item_specs[1]])
    assert api('forms_import',forms=[valid_neighbor,missing_ids])==[409,{'error':'ambiguous_reference_photo'}]
    assert current_ref()==ambiguous
    assert not any(f.get('form_name')=='Must not commit before ambiguity.csv' for f in workspace()['forms'])
    status, removed=api('form_save',form=dict(ambiguous,items=[dict(item_specs[1],reference_photo_id=None)]))
    assert status==200 and removed['form']['items'][0]['reference_photo_id'] is None,removed
    print('PASS: form reimport keeps reference photos across reorder, same-title different criteria and retranslation; ambiguous photos roll back and explicit removal works')
    assert not errors,errors
    lead.close(); operator.close()
    print('PASS: original equipment registration, CSV import and XLSX download, daily and maintenance forms and assignments, retirement, private reference image upload and retained history, permission checks')


def run_source_workbooks(lead, api, workspace):
    dept = next(d['name_zh'] for d in workspace()['departments'] if d['id']=='dept')
    def xlsx(name, sheets):
        binary=lead.evaluate("""sheets=>{const book=XLSX.utils.book_new();for(const [name,rows] of sheets){XLSX.utils.book_append_sheet(book,XLSX.utils.aoa_to_sheet(rows),name);}return XLSX.write(book,{type:'base64',bookType:'xlsx'});}""",sheets)
        return dict(name=name,mimeType='application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',buffer=base64.b64decode(binary))
    daily_rows=[['使用單位',dept],['設備名稱','Workbook Daily'],['機台編號','WB-DAILY'],['點檢項目','判定基準','檢查方法'],['漏油\nOil leak\nSin fuga\nRò dầu','無漏油\nNo leakage\nSin fugas\nKhông rò dầu','目視\nVisual\nInspección visual\nQuan sát bằng mắt']]
    lead.locator('[data-view=items]').click(); lead.locator('#kind').select_option('daily')
    lead.locator('#formFile').set_input_files(xlsx('source-daily.xlsx',[['Daily original',daily_rows]]))
    lead.locator('#import').click(); expect(lead.locator('#confirmDailyImport')).to_be_enabled()
    assert not any(f.get('source_filename')=='source-daily.xlsx' for f in workspace()['forms'])
    lead.locator('#confirmDailyImport').click(); expect(lead.locator('#dailyImportResult')).to_contain_text('(1)')
    d=next(f for f in workspace()['forms'] if f.get('source_filename')=='source-daily.xlsx')
    assert d['items'][0]['cycle']['zh']=='每日' and d['items'][0]['method']['vi']=='Quan sát bằng mắt'
    lead.locator('#cancelDailyImport').click()
    lead.locator('#kind').select_option('maintenance')
    months=['一','二','三','四','五','六','七','八','九','十','十一','十二']
    maint_rows=[['QR18-04-B'],[],[],['使用單位',dept,'','','','','設備名稱','Workbook PM'],['機台編號','WB-PM'],['保養項目','週期',*[m+'月份' for m in months]],[],['更換濾清器','每季','','','◇','','','◇'],['備註']]
    lead.locator('#formFile').set_input_files(xlsx('invalid-mixed.xlsx',[['Annual original',maint_rows],['Unexpected sheet',[['not a maintenance layout']]]]))
    lead.locator('#import').click(); expect(lead.locator('#pmImportErrors')).to_contain_text('Unexpected sheet')
    assert not any(f.get('source_filename')=='invalid-mixed.xlsx' for f in workspace()['forms'])
    lead.locator('#pmImportErrors .x').click()
    lead.locator('#formFile').set_input_files(xlsx('source-pm.xlsx',[['Annual original',maint_rows]]))
    lead.locator('#import').click(); expect(lead.locator('#pmImportConfirm')).to_be_enabled()
    assert not any(f.get('source_filename')=='source-pm.xlsx' for f in workspace()['forms'])
    lead.locator('#pmImportConfirm').click(); expect(lead.locator('#pmImportPreview')).to_have_count(0)
    m=next(f for f in workspace()['forms'] if f.get('source_filename')=='source-pm.xlsx')
    assert m['items'][0]['schedule']==[dict(month=3,cycle_code='Q'),dict(month=6,cycle_code='Q')],m
    collateral=dict(d,form_name='Should Not Commit',items=d['items']); collateral.pop('id')
    stale=dict(m,updated_at='stale')
    assert api('forms_import',previewed=True,forms=[collateral,stale])==[409,{'error':'form_changed'}]
    assert not any(f.get('form_name')=='Should Not Commit.csv' for f in workspace()['forms'])
    print('PASS: genuine original-style daily and annual XLSX preview, four languages, symbols and no partial commit on version conflict')


def run_maintenance(browser, url, passwords, db_path):
    with closing(sqlite3.connect(db_path)) as db, db:
        eq = dict(id='oil-eq', department_id='dept', equipment_code='OIL-01', name_zh='Oil station', machine_no='O-1')
        db.execute("INSERT INTO equipment VALUES('oil-eq','TW','dept','OIL-01',?)", (json.dumps(eq),))
        def item(name):
            return dict(name=dict(zh=name, en=name), standard=dict(zh='Check'), method=dict(zh='Observe'), cycle=dict(zh='Monthly'), schedule=[])
        for form_id, code, eq_id, names in [('pm','QR18-04','eq',['PM filter','PM belt']), ('oil','QR158-03','oil-eq',['Oil level'])]:
            items = list(map(item,names))
            if form_id == 'pm':
                year_boundary = item('Year boundary cycles')
                year_boundary['schedule'] = [dict(month=m, cycle_code=c) for m, c in
                                             [(12, 'W')]*5 + [(12, 'Q'), (1, 'W'), (1, 'M'), (1, 'Y')]]
                items.append(year_boundary)
            doc = dict(id=form_id, kind='maintenance', updated_at='v1', form_name=code, items=items)
            db.execute("INSERT INTO forms VALUES(?,'TW','maintenance')", (form_id,))
            db.execute("INSERT INTO form_versions VALUES(?,'v1',?,1)", (form_id,json.dumps(doc)))
            db.execute("INSERT INTO assignments VALUES(?,?,'TW','maintenance')", (eq_id,form_id))
    field = browser.new_context(locale='en-US'); tab = field.new_page(); errors=[]
    tab.on('pageerror',lambda e:errors.append(str(e)))
    sign_in(tab,url,'operator',passwords['operator'])
    tab.locator('[data-view=qr04]').click(); tab.locator('#pmYear').fill('2024'); tab.locator('#pmYear').press('Tab')
    expect(tab.locator('[data-pm-open=oil-eq]')).to_have_count(0)
    tab.locator('[data-pm-open=eq]').click()
    tab.locator('[data-pm-preset=eq][data-item="0"][data-month="2"]').click()
    tab.locator('#maintenanceName').fill('PM operator')
    tab.locator('[data-field=completed_date]').fill('2024-02-03')
    tab.locator('[data-field=note]').fill('Inspection note')
    expect(tab.locator('#confirmMaintenance')).to_have_count(0)
    tab.locator('#saveMaintenanceDraft').click(); expect(tab.locator('#maintenanceEditor')).to_have_count(0)
    lead = browser.new_page(locale='en-US'); lead.on('pageerror',lambda e:errors.append(str(e)))
    sign_in(lead,url,'admin',passwords['admin']); lead.locator('[data-view=qr04]').click()
    lead.locator('#pmYear').fill('2024'); lead.locator('#pmYear').press('Tab'); lead.locator('[data-pm-open=eq]').click()
    lead.locator('[data-pm-record]').click(); expect(lead.locator('[data-field=note]')).to_have_value('Inspection note')
    lead.locator('#confirmMaintenance').click(); expect(lead.locator('#maintenanceEditor')).to_have_count(0)
    lead.locator('[data-pm-open=eq]').click(); expect(lead.locator('.pm-complete')).to_have_count(1)
    lead.locator('#pmBackCards').click(); lead.locator('[data-view=pmBatch]').click()
    lead.locator('#pmBatchStart').fill('2024-02-01'); lead.locator('#pmBatchStart').press('Tab')
    lead.locator('#pmBatchEnd').fill('2024-02-29'); lead.locator('#pmBatchEnd').press('Tab')
    lead.locator('#pmBatchPreview').click(); expect(lead.locator('[data-pm-batch-select]')).to_have_count(1)
    expect(lead.locator('#content')).not_to_contain_text('Oil level')
    lead.locator('[data-pm-batch-select]').check()
    lead.locator('#pmBatchPerformer').fill('PM bulk')
    lead.locator('[data-pm-batch-date]').fill('2024-02-04')
    lead.locator('#pmBatchSubmit').click()
    expect(lead.locator('#pmBatchStatus')).to_contain_text('1')
    with closing(sqlite3.connect(db_path)) as db:
        records = [json.loads(r[0]) for r in db.execute('SELECT payload FROM maintenance_records ORDER BY status')]
        assert [(r['status'],r['rows'][0]['item_index']) for r in records]==[('confirmed',0),('draft',1)],records
        assert records[1]['rows'][0]['completed_date']=='2024-02-04'
    lead.locator('#pmBatchStart').fill('2024-12-30'); lead.locator('#pmBatchStart').press('Tab')
    lead.locator('#pmBatchEnd').fill('2025-01-02'); lead.locator('#pmBatchEnd').press('Tab')
    lead.locator('#pmBatchPreview').click()
    expect(lead.locator('[data-pm-batch-select]')).to_have_count(9)
    boundary = lead.locator('tr').filter(has_text='Year boundary cycles')
    expect(boundary).to_have_count(5)
    for interval, count in [('2024-12-29 ~ 2024-12-31',1), ('2024-12-01 ~ 2024-12-31',1),
                            ('2025-01-01 ~ 2025-01-07',1), ('2025-01-01 ~ 2025-01-31',2)]:
        expect(boundary.filter(has_text=interval)).to_have_count(count)
    selected = boundary.filter(has_text='2025-01-01 ~ 2025-01-07')
    selected.locator('[data-pm-batch-select]').check()
    lead.locator('#pmBatchPerformer').fill('Cross-year operator')
    selected.locator('[data-pm-batch-date]').fill('2025-01-02')
    lead.locator('#pmBatchSubmit').click()
    expect(lead.locator('#pmBatchStatus')).to_contain_text('Saved for approval')
    lead.locator('#pmBatchPreview').click()
    expect(lead.locator('[data-pm-batch-select]')).to_have_count(8)
    expect(selected).to_contain_text('2025-01-02')
    with closing(sqlite3.connect(db_path)) as db:
        year_records = [json.loads(r[0]) for r in db.execute("SELECT payload FROM maintenance_records WHERE form_id='pm'")]
    cross_year, = [record for record in year_records if record['year']==2025]
    assert cross_year['status']=='draft' and cross_year['performer_name']=='Cross-year operator'
    cross_row, = cross_year['rows']
    assert (cross_row['item_index'],cross_row['cycle_code'],cross_row['planned_start'],cross_row['planned_end'],cross_row['completed_date']) == (2,'W','2025-01-01','2025-01-07','2025-01-02')
    print('PASS: cross-year maintenance candidates, clipped weekly periods, monthly/quarterly/annual occurrences, selected-only persistence and no duplicate candidate')
    tab.locator('[data-view=oilReplacement]').click(); expect(tab.locator('.oil-paper')).to_contain_text('Oil level')
    tab.locator('#oilYear').fill('2024'); tab.locator('#oilYear').press('Tab')
    tab.evaluate('navigator.serviceWorker.ready'); tab.wait_for_function('() => navigator.serviceWorker.controller !== null')
    field.set_offline(True)
    tab.locator('[data-oil-add="0:2"]').first.click(); tab.locator('#maintenanceName').fill('Oil operator')
    tab.locator('[data-field=completed_date]').fill('2024-02-05'); tab.locator('[data-field=note]').fill('Offline oil note')
    tab.locator('#saveMaintenanceDraft').click(); expect(tab.locator('#localQueue summary').last).to_contain_text('OIL-01')
    tab.close(); tab=field.new_page(); tab.on('pageerror',lambda e:errors.append(str(e))); tab.goto(url)
    expect(tab.locator('#localQueue summary').last).to_contain_text('OIL-01')
    tab.locator('#localQueue summary').last.click(); expect(tab.locator('#localQueue')).to_contain_text('Offline oil note')
    field.set_offline(False); expect(tab.locator('#localQueue')).to_be_hidden()
    lead.locator('#refresh').click(); lead.locator('[data-view=oilReplacement]').click(); lead.locator('#oilYear').fill('2024'); lead.locator('#oilYear').press('Tab')
    tab.locator('#refresh').click(); tab.locator('[data-view=oilReplacement]').click()
    tab.locator('#oilYear').fill('2024'); tab.locator('#oilYear').press('Tab')
    tab.locator('.oil-entry').click(); expect(tab.locator('[data-field=note]')).to_have_value('Offline oil note')
    field.set_offline(True)
    tab.locator('[data-field=note]').fill('Keep stale oil change')
    tab.locator('#saveMaintenanceDraft').click(); expect(tab.locator('#localQueue summary').last).to_contain_text('OIL-01')
    lead.locator('.oil-entry').click(); expect(lead.locator('[data-field=note]')).to_have_value('Offline oil note')
    lead.locator('#confirmMaintenance').click(); expect(lead.locator('.oil-entry.oil-done')).to_have_count(1)
    field.set_offline(False)
    expect(tab.locator('#localQueue summary').last).to_contain_text('OIL-01')
    tab.locator('#localQueue summary').last.click()
    expect(tab.locator('#localQueue')).to_contain_text('record_changed')
    expect(tab.locator('#localQueue')).to_contain_text('Keep stale oil change')
    expect(tab.locator('#oilEditItems')).to_have_count(0)
    original = next(f for f in request(lead,dict(action='workspace',country_code='TW'))[1]['forms'] if f['id']=='oil')
    lead.locator('#oilEditItems').click()
    lead.locator('[data-oil-item="0"][data-oil-field=name][data-oil-lang=zh]').fill('Oil level revised')
    lead.locator('[data-oil-item="0"][data-oil-field=name][data-oil-lang=en]').fill('Oil level revised')
    lead.locator('#oilAddItem').click()
    lead.locator('[data-oil-item="1"][data-oil-field=name][data-oil-lang=zh]').fill('Oil pressure')
    lead.locator('#oilSaveItems').click(); expect(lead.locator('#oilItemsEditor')).to_have_count(0)
    expect(lead.locator('.oil-paper')).to_contain_text('Oil level revised')
    lead.reload(); expect(lead.locator('[data-view=oilReplacement]')).to_be_visible(); lead.locator('[data-view=oilReplacement]').click()
    lead.locator('#oilYear').fill('2024'); lead.locator('#oilYear').press('Tab')
    expect(lead.locator('.oil-paper')).to_contain_text('Oil pressure')
    stale=dict(action='oil_items_save',country_code='TW',form_id='oil',form_updated_at='v1',items=original['items'])
    assert request(lead,stale)==[409,{'error':'form_changed'}]
    assert request(tab,stale)==[403,{'error':'forbidden'}]
    lead.locator('.oil-entry.oil-done').click()
    with closing(sqlite3.connect(db_path)) as db:
        old=db.execute("SELECT body FROM form_versions WHERE form_id='oil' AND version='v1' AND is_current=0").fetchone()
        assert json.loads(old[0])['items'][0]['name']['zh']=='Oil level'
        record=json.loads(db.execute("SELECT payload FROM maintenance_records WHERE form_id='oil'").fetchone()[0]); assert record['rows'][0]['item']['name']['zh']=='Oil level'
    lead.locator('#closeMaintenance').click()
    lead.evaluate("window.print = () => window.oilPrintClass = document.body.classList.contains('printing-oil')")
    lead.locator('#oilPrint').click(); assert lead.evaluate('window.oilPrintClass')
    lead.evaluate("document.body.classList.add('printing-oil')")
    assert lead.pdf(prefer_css_page_size=True).startswith(b'%PDF-')
    assert not errors, errors
    field.close(); lead.close()
    print('PASS: preventive annual draft and immutable approval, range batch skips completed and oil, offline oil reopen, sync and conflict retention, audited history stays on original item after form edit, oil original print and Chrome PDF')


def run_scrap(browser,url,passwords,db_path):
    office=browser.new_context(service_workers='allow'); page=office.new_page(); other=browser.new_page()
    from zipfile import ZipFile
    errors=[]; external=[]
    def watch(p):
        p.on('dialog',lambda d:d.accept())
        p.on('pageerror',lambda e:(errors.append(str(e)),print('Browser error:',str(e))))
        p.on('request',lambda r:external.append(r.url) if r.url.startswith(('http://','https://')) and not r.url.startswith(url+'/') else None)
    watch(page);watch(other)
    sign_in(page,url,'admin',passwords['admin']);sign_in(other,url,'admin',passwords['admin'])
    def upload(p,selector,kind,rows):
        data=p.evaluate("([kind,rows])=>{const w=XLSX.utils.book_new();XLSX.utils.book_append_sheet(w,XLSX.utils.aoa_to_sheet([...(kind==='quote'?[ScrapQuoteImport.columns]:[ScrapImport.headers]),...rows]),kind==='quote'?'\u5831\u50f9\u8cc7\u6599':'\u532f\u5165\u8cc7\u6599');return XLSX.write(w,{type:'base64',bookType:'xlsx'});}",[kind,rows])
        p.locator(selector).set_input_files(dict(name='fixture.xlsx',mimeType='application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',buffer=base64.b64decode(data)))
    page.locator('[data-view=scrap]').click();page.locator('#scMonth').fill('2024-02');expect(page.locator('#scAdd')).to_be_enabled()
    page.locator('[data-sc-tab=sharedQuote]').click();expect(page.locator('#sqFile')).to_be_attached()
    item='\u9435\u5c51'
    upload(page,'#sqFile','quote',[['2024-02','TWD',item,2.1251,'Synthetic Vendor','Quote-01','2024-02-29','Workbook quote note']]);page.locator('#sqApply').click();page.locator('#sqSave').click()
    expect(page.locator('#scMessage')).to_contain_text('Data saved')
    with page.expect_download() as emitted:page.locator('#sqExport').click()
    quote_bytes=Path(emitted.value.path()).read_bytes()
    def workbook(data):
        return page.evaluate("encoded=>{const w=XLSX.read(encoded,{type:'base64'});return Object.fromEntries(w.SheetNames.map(name=>[name,XLSX.utils.sheet_to_json(w.Sheets[name],{header:1,raw:true,defval:''})]));}",base64.b64encode(data).decode())
    assert any(row[2]==item and row[3]==2.1251 and row[4]=='Synthetic Vendor' for rows in workbook(quote_bytes).values() for row in rows if len(row)>4)
    page.locator('#scDept').select_option('dept');expect(page.locator('#scImportFile')).to_be_attached()
    valid=['2024-02','Test group','BARREL-001',item,12.500,2.500,2.1251,'Doc-001','','Imported note']
    invalid=['2024-02','Test group','BAD',item,1,2,'','Doc-002','','Bad row']
    upload(page,'#scImportFile','doc',[valid,invalid]);expect(page.locator('#scImportPreview')).to_contain_text('Import');expect(page.locator('#scImportApply')).to_have_count(0)
    with closing(sqlite3.connect(db_path)) as db:assert db.execute('SELECT count(*) FROM scrap_months').fetchone()==(0,)
    upload(page,'#scImportFile','doc',[valid]);page.locator('#scImportApply').click();expect(page.locator('[data-net="0"]')).to_have_text('10');page.locator('#scSave').click();expect(page.locator('#scMessage')).to_contain_text('Data saved')
    def read(action,**body):
        status,result=request(other,dict(action=action,country_code='TW',month='2024-02',**body));assert status==200,result;return result
    stored=read('scrap_get',department_id='dept')['record'];assert stored['rows'][0]['reference']=='TW-202402-0001' and stored['rows'][0]['net_weight']==10
    page.locator('#scReload').click();expect(page.locator('[data-sc-field="row:0:note"]')).to_have_value('Imported note')
    page.locator('[data-sc-tab=application]').click();expect(page.locator('#scExport')).to_be_enabled()
    with page.expect_download() as emitted:page.locator('#scExport').click()
    workbook_path=emitted.value.path(); data=workbook(Path(workbook_path).read_bytes())
    assert any('BARREL-001' in row and 10 in row for rows in data.values() for row in rows)
    application=data['\u8655\u4efd\u7533\u8acb\u5f59\u7e3d']
    actual=[row for row in application if len(row)>6 and 'Test group' in str(row[1])]
    assert any(row[3]==2.1251 and row[5]==10 and row[6]==21.25 for row in actual),actual
    with ZipFile(workbook_path) as z:
        assert 'xl/drawings/scrap-application.xml' in z.namelist() and 'xl/media/scrap-application-logo.png' in z.namelist()
        assert any(b'<mergeCells' in z.read(name) for name in z.namelist() if name.startswith('xl/worksheets/sheet'))
    page.locator('[data-sc-tab=sharedQuote]').click();expect(page.locator('#sqSave')).to_be_enabled();page.wait_for_function('() => navigator.serviceWorker.controller !== null')
    office.set_offline(True);page.locator('[data-sq-meta=note]').fill('Keep offline quote');page.locator('#sqSave').click();expect(page.locator('#scMessage')).to_contain_text('Queued on this device')
    page.close();page=office.new_page();watch(page);page.goto(url,wait_until='domcontentloaded');page.locator('[data-view=scrap]').click();page.locator('#scMonth').fill('2024-02');page.locator('[data-sc-tab=sharedQuote]').click();expect(page.locator('[data-sq-meta=note]')).to_have_value('Keep offline quote')
    latest=read('scrap_quotes_get',currency='TWD')['sheet'];latest['details']['note']='Newer quote from host'
    read('scrap_quotes_save',currency='TWD',quotes=latest['quotes'],details=latest['details'],revision=latest['revision'])
    office.set_offline(False);expect(page.locator('#localQueue summary')).to_contain_text('Needs review');page.locator('#localQueue summary').click();expect(page.locator('#localQueue ol')).to_contain_text('Keep offline quote')
    assert read('scrap_quotes_get',currency='TWD')['sheet']['details']['note']=='Newer quote from host'
    page.locator('#scDept').select_option('dept');expect(page.locator('[data-sc-field="row:0:note"]')).to_have_value('Imported note')
    office.set_offline(True);page.locator('[data-sc-field="row:0:note"]').fill('Queued monthly revision');page.locator('#scSave').click()
    expect(page.locator('#scMessage')).to_contain_text('Queued on this device')
    assert read('scrap_get',department_id='dept')['record']['rows'][0]['note']=='Imported note'
    page.close();page=office.new_page();watch(page);page.goto(url,wait_until='domcontentloaded');page.locator('[data-view=scrap]').click();page.locator('#scMonth').fill('2024-02')
    expect(page.locator('[data-sc-field="row:0:note"]')).to_have_value('Queued monthly revision');expect(page.locator('[data-sc-field="row:0:note"]')).to_be_disabled()
    office.set_offline(False);expect(page.locator('#localQueue details')).to_have_count(1)
    applied=read('scrap_get',department_id='dept')['record']['rows'][0];assert applied['note']=='Queued monthly revision' and applied['reference']=='TW-202402-0001'
    assert not errors and not external,(errors,external)
    office.close();other.close();print('PASS: original scrap/quote UI, Excel import validation and export cells/styles, offline monthly recovery and quote conflict')


def run_calendar(browser, url, passwords, db_path):
    utc = datetime.now(timezone.utc)
    zone = 'UTC' if utc.hour >= 12 else 'Etc/GMT-12'
    local = utc if zone == 'UTC' else utc + timedelta(hours=12)
    closed = local.date() - timedelta(days=1)
    while closed.weekday() >= 5:
        closed -= timedelta(days=1)
    day = closed.isoformat()
    # Only the temporary DB is seeded, so a due calendar day is available without changing the host clock.
    with closing(sqlite3.connect(db_path)) as db, db:
        db.execute("UPDATE company_calendars SET timezone=?, effective_date=?, last_run_at=NULL, weekends_off=0 WHERE country_id='TW'", (zone,day))
        db.execute("UPDATE calendar_equipment_eligibility SET eligible_at=unixepoch('2000-01-01')")
        db.execute("UPDATE calendar_assignment_eligibility SET eligible_at=unixepoch('2000-01-01')")
        db.execute("INSERT INTO company_calendar_days VALUES('TW',?,'holiday','Synthetic holiday')", (day,))
    for _ in range(100):
        with closing(sqlite3.connect(db_path)) as db:
            if db.execute('SELECT count(*) FROM calendar_auto_stops WHERE day=? AND revoked_at IS NULL', (day,)).fetchone() == (1,):
                assert db.execute('SELECT count(*) FROM records').fetchone() == (0,)
                break
        time.sleep(.1)
    else:
        raise AssertionError('idle scheduler did not create the due stop before browser sign-in')
    admin=browser.new_page(); op=browser.new_page()
    errors=[]
    for page in [admin,op]:
        page.on('pageerror',lambda e:errors.append(str(e)))
    sign_in(admin,url,'admin',passwords['admin']); sign_in(op,url,'operator',passwords['operator'])
    admin.locator('#primaryLanguage').select_option('en'); op.locator('#primaryLanguage').select_option('en')
    assert request(op,dict(action='calendar_get',year=closed.year))[0]==403
    assert request(op,dict(action='workspace',country_code='MX'))[0]==403
    assert request(admin,dict(action='workspace',country_code='MX'))[1]['autoStops']==[]
    op.locator('[data-view=visual]').click()
    op.locator('[data-year]').select_option(str(closed.year)); op.locator('#visualMonth').select_option(str(closed.month))
    badge=op.locator(f'[data-inspection-day="{day}"] .calendar-auto')
    expect(badge).to_have_text('X'); expect(badge).to_have_attribute('title', re.compile('Synthetic holiday'))
    admin.locator('[data-view=companyCalendar]').click()
    expect(admin.locator('#calendarForm')).to_be_visible()
    if int(admin.locator('#calYear').input_value()) != closed.year:
        admin.locator('#calYear').fill(str(closed.year)); admin.locator('#calYear').press('Tab')
    expect(admin.locator('#calendarForm')).to_contain_text('Synthetic holiday')
    admin.locator('#calFrom').fill(day); admin.locator('#calType').select_option('workday'); admin.locator('#calName').fill('Corrected workday')
    admin.locator('#calAdd').click(); admin.locator('#calSave').click(); expect(admin.locator('#calendarMessage')).to_have_text('Saved')
    op.locator('#refresh').click(); expect(badge).to_have_count(0)
    assert request(op,dict(action='workspace',country_code='TW'))[1]['autoStops']==[]
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute('SELECT revoked_reason FROM calendar_auto_stops WHERE day=?', (day,)).fetchone()==('calendar_changed',)
        assert db.execute('SELECT count(*) FROM company_calendar_audit').fetchone()==(1,)
    assert not errors,errors
    print('PASS: idle scheduler writes a separate mark without browser, country and admin scopes, visual X, original calendar save and audited makeup-day revocation')


def run_manufacturing(browser, url, passwords, db_path, restart):
    admin=browser.new_page(); op=browser.new_page(); errors=[]; external=[]
    for page in [admin,op]:
        page.on('pageerror',lambda e:errors.append(str(e)))
        page.on('request',lambda req:external.append(req.url) if not req.url.startswith(url) else None)
    sign_in(admin,url,'admin',passwords['admin']); sign_in(op,url,'operator',passwords['operator'])
    for page in [admin,op]: page.locator('#primaryLanguage').select_option('en')
    def api(body,c='TW',page=admin): return request(page,dict(country_code=c,**body))
    def departments(c='TW'): return api({'action':'manufacturing_departments_list'},c)[1]['departments']
    def plants(c='TW',inactive=False,page=admin): return api(dict(action='plants_list',include_inactive=inactive),c,page)
    assert len(plants()[1]['plants'])==8 and len(plants('VM')[1]['plants'])==2 and plants('MX')[1]['plants']==[]
    assert plants('VM',page=op)[0]==403
    assert api({'action':'manufacturing_departments_list'},page=op)[0]==403
    expect(op.locator('[data-view=manufacturingDepartments]')).to_have_count(0)
    # Keep a real draft through the disable/enable cycle; use the original inspection screen.
    op.locator('#inspector').fill('Manufacturing test draft'); op.locator('[data-check=eq]').click()
    op.locator('#saveDraft').click(); expect(op.locator('#check')).to_have_count(0)
    admin.locator('[data-view=manufacturingDepartments]').click()
    expect(admin.locator('#mdCountry')).to_have_value('TW')
    def create(c,zh,en):
        admin.locator('#mdCountry').select_option(c); expect(admin.locator('#mdReload')).to_be_enabled()
        admin.locator('details:has(#mdCreate) summary').click()
        admin.locator('#mdCreate [name=zh]').fill(zh);admin.locator('#mdCreate [name=en]').fill(en)
        admin.locator('#mdCreate button[type=submit]').click()
        expect(admin.locator('#mdStatus')).to_contain_text('Saved.')
        return next(d['id'] for d in departments(c) if d['name_en']==en)
    tw=create('TW','光篩全檢包裝組','Optical test group')
    assert next(d['name_zh'] for d in departments() if d['id']==tw)=='光學全檢包裝組'
    vm=create('VM','VN test','Vietnam test group')
    admin.locator('#mdCountry').select_option('TW'); expect(admin.locator(f'[data-md-dept="{tw}"]')).to_be_checked()
    bad=dict(action='manufacturing_departments_save',changes=[dict(id=tw,previous=True,enabled=False),dict(id=vm,previous=True,enabled=False)])
    assert api(bad)==[400,{'error':'invalid_department'}]
    assert next(d['is_active'] for d in departments() if d['id']==tw)
    admin.locator('[data-md-dept=dept]').uncheck(); admin.locator('#mdSave').click(); expect(admin.locator('#mdStatus')).to_contain_text('Saved.')
    assert api({'action':'workspace'},page=op)[0]==403
    assert api(dict(action='manufacturing_departments_save',changes=[dict(id='dept',previous=True,enabled=False)]))==[409,{'error':'record_changed'}]
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute("SELECT count(*) FROM records WHERE equipment_id='eq' AND is_draft=1").fetchone()==(1,)
    admin.locator('[data-view=board]').click(); expect(admin.locator('[data-check=eq]')).to_have_count(0)
    admin.locator('[data-view=manufacturingDepartments]').click(); expect(admin.locator('[data-md-dept=dept]')).not_to_be_checked()
    admin.locator('[data-md-dept=dept]').check(); admin.locator('#mdSave').click(); expect(admin.locator('#mdStatus')).to_contain_text('Saved.')
    admin.locator('[data-md-tab=plants]').click(); admin.locator('#mdPlantAdd').click()
    admin.locator('#mdPlantForm [name=plant_code]').fill('QA_PLANT')
    admin.locator('#mdPlantForm [name=name_zh]').fill('QA local plant')
    admin.locator('#mdPlantForm [name=name_en]').fill('QA plant')
    for dept in ['dept',tw]: admin.locator(f'[data-plant-dept][value="{dept}"]').check()
    admin.locator('#mdPlantForm button[type=submit]').click(); expect(admin.locator('#mdStatus')).to_have_text('Plant settings saved.')
    plant=next(p for p in plants(inactive=True)[1]['plants'] if p['plant_code']=='QA_PLANT')
    assert set(plant['department_ids'])=={'dept',tw}
    restricted=plants(inactive=True,page=op)[1]['plants']
    assert len(restricted)==1 and restricted[0]['department_ids']==['dept']
    assert api(dict(action='plant_save',plant=dict(plant,department_ids=[vm])))==[400,{'error':'invalid_department'}]
    assert api(dict(action='plant_save',plant=dict(plant,is_active=False)),page=op)[0]==403
    admin.locator('tr').filter(has_text='QA_PLANT').get_by_role('button',name='Disable plant').click()
    expect(admin.locator('#mdStatus')).to_have_text('Plant settings saved.')
    assert not plants(page=op)[1]['plants']
    assert api(dict(action='plant_save',plant=dict(plant,is_active=True)))==[409,{'error':'record_changed'}]
    restart()
    admin.evaluate('localStorage.clear()'); op.evaluate('localStorage.clear()')
    sign_in(admin,url,'admin',passwords['admin']); sign_in(op,url,'operator',passwords['operator'])
    restored=next(p for p in plants(inactive=True)[1]['plants'] if p['id']==plant['id'])
    assert restored['revision']==2 and not restored['is_active'] and set(restored['department_ids'])=={'dept',tw}
    assert next(d['is_active'] for d in departments() if d['id']=='dept')
    assert api({'action':'workspace'},page=op)[1]['records'][0]['is_draft']
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute('SELECT count(*) FROM manufacturing_audit').fetchone()==(6,)
        assert not list(db.execute('PRAGMA foreign_key_check'))
    assert not errors,errors
    assert not external,external
    print('PASS: original manufacturing settings, country isolation, atomic toggle, protected draft, plant scopes and stale writes, audit and restart; zero external requests')


def run_navigation(browser,url,passwords,db_path,restart):
    admin=browser.new_page(); op=browser.new_page(); errors=[]; external=[]
    for page in [admin,op]:
        page.on('pageerror',lambda e:(errors.append(str(e)),print('Browser error:',str(e))))
        page.on('request',lambda req:external.append(req.url) if not req.url.startswith(url) else None)
    sign_in(admin,url,'admin',passwords['admin']); sign_in(op,url,'operator',passwords['operator'])
    verify_secondary_font(browser,url,passwords['supervisor'])
    for page in [admin,op]: page.locator('#primaryLanguage').select_option('en')
    def workspace(page,c='TW'): return request(page,dict(action='workspace',country_code=c))[1]
    def save(page,config,revision): return request(page,dict(action='navigation_save',country_code='TW',config=config,revision=revision))
    default=workspace(admin)['navigationDefaults']
    supervisor=admin.locator('.nav-section[data-section=supervisor] .nav-section-items')
    def ordered():
        return supervisor.locator(':scope > [data-view]').evaluate_all('(nodes) => nodes.map(b => b.dataset.view)')
    routes=ordered()
    assert routes[:5]==['approval','cadreManage','mapping','equipmentAdmin','backfill'],routes
    approval=supervisor.locator('[data-view=approval]')
    expect(approval.locator('.menu-one-click img')).to_be_visible()
    expect(approval).to_have_attribute('aria-description','This page has a one-click action')
    assert supervisor.locator('[data-view=mapping] .menu-one-click').count()==0
    expect(op.locator('[data-view=approval]')).to_have_count(0)
    admin.locator('#primaryLanguage').select_option('es')
    expect(approval).to_have_attribute('aria-description','Esta página incluye una acción con un clic')
    admin.locator('#primaryLanguage').select_option('en')
    assert save(op,default,0)[0]==403
    invalid=json.loads(json.dumps(default)); invalid['items'][0]['visible']=False
    assert save(admin,invalid,0)==[400,{'error':'invalid_navigation'}]
    admin.locator('[data-view=navigation]').click(); expect(admin.locator('#navSave')).to_be_enabled()
    expect(admin.locator('[data-visible=board]')).to_be_disabled()
    expect(admin.locator('[data-visible=navigation]')).to_be_disabled()
    admin.locator('[data-item-label=board][data-language=en]').fill('Local equipment board')
    admin.locator('#navGroupName').fill('Shift tools'); admin.locator('#navAddGroup').click()
    custom=admin.locator('[data-menu-group=history] option').last.get_attribute('value')
    assert custom.startswith('custom_')
    admin.locator('[data-menu-group=history]').select_option(custom)
    admin.locator('[data-menu-group=visual]').select_option(custom)
    admin.locator('[data-move=history][data-direction="-1"]').click()
    admin.locator('[data-visible=fireDaily]').uncheck()
    admin.locator('[data-move=approval][data-direction="1"]').click()
    admin.locator('#navSave').click(); expect(admin.locator('#navMessage')).to_have_text('Saved')
    assert ordered()[:2]==['cadreManage','approval']
    saved=workspace(admin)['navigationSettings']
    assert saved['revision']==1 and workspace(admin,'VM')['navigationSettings'] is None
    assert [i['key'] for i in saved['config']['items'] if i['section']==custom]==['history','visual']
    assert save(admin,default,0)==[409,{'error':'record_changed'}]
    op.locator('#refresh').click(); expect(op.locator('[data-view=board]')).to_contain_text('Local equipment board')
    assert op.locator(f'details[data-section="{custom}"] [data-view]').evaluate_all('(nodes)=>nodes.map(b=>b.dataset.view)')==['history','visual']
    expect(op.locator('[data-view=navigation]')).to_have_count(0)
    expect(op.locator('[data-view=manufacturingDepartments]')).to_have_count(0)
    expect(op.locator('[data-view=fireDaily]')).to_have_count(0)
    restart(); admin.evaluate('localStorage.clear()'); op.evaluate('localStorage.clear()')
    sign_in(admin,url,'admin',passwords['admin']); sign_in(op,url,'operator',passwords['operator'])
    op.locator('#primaryLanguage').select_option('en')
    expect(op.locator('[data-view=board]')).to_contain_text('Local equipment board')
    assert workspace(admin)['navigationSettings']==saved
    assert ordered()[:2]==['cadreManage','approval']
    print('PASS: supervisor defaults use the original order and quick-action hints; saved reordering survives restart and does not expose unauthorized routes')
    op.set_viewport_size(dict(width=1280,height=900))
    splitter=op.get_by_role('separator',name=re.compile('Drag to resize'))
    side=op.locator('.layout > .side')
    expect(splitter).to_be_visible()
    expect(splitter).to_have_attribute('aria-controls','inspectionSidebar')
    def sidebar_width(px):
        expect(splitter).to_have_attribute('aria-valuenow',str(px))
        assert side.bounding_box()['width']==px
    sidebar_width(340)
    splitter.focus(); splitter.press('ArrowRight'); sidebar_width(350)
    splitter.press('Home'); sidebar_width(240)
    splitter.press('End'); sidebar_width(560)
    splitter.press('Enter'); sidebar_width(340)
    box=splitter.bounding_box(); x=box['x']+box['width']/2; y=box['y']+50
    op.mouse.move(x,y); op.mouse.down(); op.mouse.move(x+75,y,steps=6); op.mouse.up()
    sidebar_width(415)
    op.locator('[data-view=history]').click(); sidebar_width(415)
    op.locator('[data-view=board]').click(); sidebar_width(415)
    op.wait_for_function('() => navigator.serviceWorker.controller !== null')
    op.context.set_offline(True)
    try:
        op.reload(wait_until='domcontentloaded'); sidebar_width(415)
        expect(op.locator('[data-view=board]')).to_contain_text('Local equipment board')
        op.set_viewport_size(dict(width=780,height=900)); expect(splitter).to_be_hidden()
        expect(op.locator('[data-view=board]')).to_be_visible()
        op.set_viewport_size(dict(width=920,height=900)); sidebar_width(415)
        splitter.dblclick(position=dict(x=4,y=50)); sidebar_width(340)
        op.emulate_media(media='print'); expect(splitter).to_be_hidden()
        op.emulate_media(media='screen'); sidebar_width(340)
    finally:
        op.context.set_offline(False)
    print('PASS: desktop sidebar can resize by pointer and keyboard, persists during navigation and offline reload, hides at narrow widths and in print')
    with closing(sqlite3.connect(db_path)) as db, db:
        for i in range(32):
            key=f'pane-fixture-{i}'
            db.execute("INSERT INTO equipment VALUES(?,'TW','dept',?,?)",(key,key,json.dumps(dict(
                id=key,department_id='dept',equipment_code=key,name_zh=f'Scroll fixture {i}'))))
            db.execute("INSERT INTO assignments VALUES(?,'daily','TW','daily')",(key,))
    admin.set_viewport_size(dict(width=1280,height=440))
    admin.locator('#primaryLanguage').select_option('en')
    admin.locator('#refresh').click()
    expect(admin.locator('[data-check=pane-fixture-31]')).to_have_count(1)
    menu=admin.get_by_label('Navigation menu',exact=True)
    content=admin.get_by_role('main')
    topbar=admin.locator('.topbar')
    header_y=topbar.bounding_box()['y']
    def scroll_y(pane): return pane.evaluate('(el) => el.scrollTop')
    expect(menu).to_have_attribute('tabindex','0')
    expect(content).to_have_attribute('tabindex','0')
    menu.focus()
    menu.evaluate("el => el.addEventListener('scrollend', () => el.dataset.testScrolled='1', {once:true})")
    admin.keyboard.press('PageDown')
    expect(menu).to_have_attribute('data-test-scrolled','1')
    admin.wait_for_function("() => document.querySelector('.layout > .side').scrollTop > 0")
    assert scroll_y(content)==0
    menu.evaluate('(el) => {el.scrollTop=64}')
    menu_y=scroll_y(menu)
    assert menu_y>0, (menu_y, menu.evaluate('(el) => [el.scrollHeight,el.clientHeight]'))
    content.hover(position=dict(x=110,y=140)); admin.mouse.wheel(0,230)
    admin.wait_for_function("() => document.querySelector('.layout > .main').scrollTop >= 200")
    content_y=scroll_y(content)
    assert scroll_y(menu)==menu_y and topbar.bounding_box()['y']==header_y
    admin.locator('#primaryLanguage').select_option('zh')
    menu=admin.get_by_label('功能選單',exact=True)
    assert scroll_y(menu)==menu_y and scroll_y(content)==content_y
    destination=admin.locator('[data-view=history]')
    destination.scroll_into_view_if_needed()
    menu_y=scroll_y(menu)
    def pane_geometry(): return menu.evaluate('(el) => [el.scrollTop,el.clientHeight,el.scrollHeight,el.clientWidth,window.scrollY]')
    before_jump=pane_geometry()
    destination.click()
    print('Pane navigation metrics:', before_jump, pane_geometry(), flush=True)
    assert scroll_y(menu)==menu_y and scroll_y(content)==0, (menu_y,scroll_y(menu),scroll_y(content),pane_geometry())
    admin.locator('[data-view=board]').click()
    admin.emulate_media(media='print')
    assert content.evaluate('(el) => getComputedStyle(el).overflowY')=='visible'
    admin.emulate_media(media='screen')
    admin.set_viewport_size(dict(width=780,height=620))
    expect(menu).not_to_have_attribute('tabindex','0')
    expect(content).not_to_have_attribute('tabindex','0')
    admin.mouse.move(350,500); admin.mouse.wheel(0,350)
    admin.wait_for_function('() => window.scrollY > 0')
    print('PASS: desktop panes scroll independently while the header stays in place; language redraw preserves both offsets, navigation resets only content, narrow and print layouts retain normal flow')
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute("SELECT count(*) FROM manufacturing_audit WHERE operation='navigation_save'").fetchone()==(1,)
    assert not errors,errors
    assert not external,external
    verify_appearance(op)
    print('PASS: original navigation editor, pinned routes, label, custom grouping, ordering, hide-only permissions, per-country revision, reload and host restart; zero external requests')


def verify_secondary_font(browser,url,password):
    context=browser.new_context(service_workers='allow')
    try:
        lead=context.new_page(); sign_in(lead,url,'supervisor',password)
        lead.locator('#primaryLanguage').select_option('zh')
        lead.locator('#secondaryLanguage').select_option('en')
        menu=lead.locator('[data-view=cadreManage]')
        text=menu.locator('.secondary-inline')
        assert text.count()==1, 'cadre route shows no separately sized secondary text'
        expect(text).to_have_attribute('lang','en')
        menu.click(); expect(lead.locator('.cadre-paper')).to_be_visible()
        cadre=lead.locator('.cadre-paper .secondary-note').first
        heading=lead.locator('.page-title h1')
        size=lambda locator:locator.evaluate('e=>getComputedStyle(e).fontSize')
        before=size(heading)
        lead.emulate_media(media='print'); print_before=size(cadre)
        lead.emulate_media(media='screen')
        control=lead.locator('#secondaryFontSize')
        for n in (10,26):
            control.fill(str(n))
            expect(cadre).to_have_css('font-size',f'{n}px')
            expect(text).to_have_css('font-size',f'{n}px')
            assert size(heading)==before
        lead.emulate_media(media='print'); expect(cadre).to_have_css('font-size',print_before)
        lead.emulate_media(media='screen')
        lead.locator('[data-view=fireDaily]').click(); lead.locator('#fireNew').click()
        fire=lead.locator('.fire-document-title .fire-translation').first
        expect(fire).to_have_css('font-size','26px')
        lead.wait_for_function('() => navigator.serviceWorker.controller !== null')
        context.set_offline(True)
        lead.reload(wait_until='domcontentloaded')
        expect(control).to_have_value('26')
        expect(text).to_have_css('font-size','26px')
        context.set_offline(False)
        lead.locator('#secondaryLanguage').select_option('zh')
        expect(text).to_have_count(0)
        lead.locator('#primaryLanguage').select_option('en')
        expect(text).to_have_attribute('lang','zh-Hant')
        assert lead.locator('option small,[aria-label*="secondary-inline"],[title*="secondary-inline"]').count()==0
    finally:
        context.close()
    print('PASS: secondary type size changes at once on navigation, cadre and fire forms, preserves primary/print sizing, and persists across an offline reload')


def verify_appearance(operator):
    theme=operator.locator('[data-view=settings]')
    expect(theme).to_contain_text('Page color settings')
    expect(operator.locator('[data-view=accounts]')).to_have_count(0)
    operator.wait_for_function('() => navigator.serviceWorker.controller !== null')
    operator.context.set_offline(True)
    try:
        theme.click()
        expect(operator.locator('.palette-grid input[type="color"]')).to_have_count(19)
        expect(operator.locator('[data-palette]')).to_have_count(5)
        topbar=operator.locator('.topbar')
        background=lambda: topbar.evaluate('el => getComputedStyle(el).backgroundColor')
        unthemed=background()
        operator.emulate_media(media='print')
        printed=background()
        operator.emulate_media(media='screen')
        operator.locator('[data-palette=green]').click()
        expect(topbar).to_have_css('background-color','rgb(40, 91, 67)')
        operator.locator('#topColor').fill('#ffffff')
        expect(topbar).to_have_css('background-color','rgb(255, 255, 255)')
        expect(operator.locator('[data-contrast=top]')).to_be_visible()
        operator.locator('#topColor').fill('#123456')
        expect(operator.locator('[data-contrast=top]')).to_be_hidden()
        operator.emulate_media(media='print')
        expect(topbar).to_have_css('background-color',printed)
        operator.emulate_media(media='screen')
        operator.reload(wait_until='domcontentloaded')
        expect(topbar).to_have_css('background-color','rgb(18, 52, 86)')
        theme.click()
        expect(operator.locator('#topColor')).to_have_value('#123456')
        operator.locator('#resetColors').click()
        expect(topbar).to_have_css('background-color',unthemed)
        operator.reload(wait_until='domcontentloaded')
        expect(topbar).to_have_css('background-color',unthemed)
        operator.evaluate("""() => {
          localStorage.removeItem('inspection_appearance_v2');
          localStorage.setItem('inspection_appearance_v1',JSON.stringify({side:'#121212',page:'#fafafa'}));
        }""")
        operator.reload(wait_until='domcontentloaded')
        expect(operator.locator('.side')).to_have_css('background-color','rgb(18, 18, 18)')
        expect(topbar).to_have_css('background-color',unthemed)
        theme.click()
        operator.locator('#resetColors').click()
        assert operator.evaluate("localStorage.getItem('inspection_appearance_v1')") is None
    finally:
        operator.emulate_media(media='screen')
        operator.context.set_offline(False)
    print('PASS: operator appearance presets and custom contrast, offline persistence and reload, unchanged print colors, legacy preferences and reset; no account access')


def run_accounts(browser,url,passwords,db_path,restart):
    admin=browser.new_page(); operator=browser.new_page(); restricted=browser.new_page(); errors=[]; external=[]
    for page in [admin,operator,restricted]:
        page.on('pageerror',lambda e:(errors.append(str(e)),print('Browser error:',str(e))))
        page.on('request',lambda req:external.append(req.url) if not req.url.startswith(url) else None)
    sign_in(admin,url,'admin',passwords['admin']); admin.locator('#primaryLanguage').select_option('en')
    def admin_api(action,country='TW',**kw): return request(admin,dict(action=action,country_code=country,**kw))
    def row(code='qa_worker',country='TW'):
        return next(a for a in admin_api('admin_accounts',country)[1]['accounts'] if a['id']==code)
    def explicit(page,cmd,token=None,**kw):
        return page.evaluate("""async ({body,token})=>{const r=await fetch('/api',{method:'POST',body:JSON.stringify(body),headers:{'Content-Type':'application/json',...(token?{Authorization:'Bearer '+token}:{})}});return [r.status,await r.json()]}""",dict(body=dict(action=cmd,**kw),token=token))
    def login_token(page,code,pwd):
        return explicit(page,'login',account_code=code,password=pwd)
    vm=admin_api('manufacturing_department_create','VM',names={'zh':'QA Vietnam','en':'QA Vietnam'})[1]['id']
    temp=secrets.token_urlsafe(21); first=secrets.token_urlsafe(21); reset=secrets.token_urlsafe(21); second=secrets.token_urlsafe(21)
    # Add a department in place without submitting or clearing the account form.
    admin.locator('[data-view=accounts]').click(); admin.locator('#newAccount').click()
    admin.locator('#accountCode').fill('qa_new_dept_worker'); admin.locator('#accountName').fill('QA New Department Worker')
    admin.locator('#accountPassword').fill(secrets.token_urlsafe(21))
    admin.locator('#accountAddDepartmentTitle').click()
    dep_name=admin.get_by_label('Department name (required)')
    dep_status=admin.locator('#accountDepartmentStatus')
    dep_name.fill('<invalid>'); dep_name.press('Enter')
    expect(dep_name).to_have_attribute('aria-invalid','true')
    expect(dep_status).to_contain_text('Enter a valid department name')
    dep_name.fill('  QA   Inline Department  '); dep_name.press('Enter')
    expect(dep_status).to_contain_text('The account has not been saved')
    expect(admin.locator('#accountCode')).to_have_value('qa_new_dept_worker')
    expect(admin.locator('#accountName')).to_have_value('QA New Department Worker')
    assert admin.locator('#accountPassword').input_value()
    dep_id=admin.locator('#accountDept').input_value()
    assert dep_id and dep_id!='dept'
    expect(admin.locator('#accountDept option:checked')).to_have_text('QA Inline Department')
    assert 'qa_new_dept_worker' not in {a['id'] for a in admin_api('admin_accounts')[1]['accounts']}
    dep_name.fill('QA Inline Department'); dep_name.press('Enter')
    expect(dep_status).to_contain_text('This department already exists')
    expect(admin.locator('#accountDept')).to_have_value(dep_id)
    admin.locator('#saveAccount').click()
    expect(admin.locator('#accountEditor')).to_have_count(0)
    expect(admin.locator('[data-country-access=qa_new_dept_worker]')).to_be_visible()
    assert row('qa_new_dept_worker')['department_id']==dep_id
    assert any(d['id']==dep_id for d in admin_api('manufacturing_departments_list')[1]['departments'])
    assert all(d['id']!=dep_id for d in admin_api('manufacturing_departments_list','VM')[1]['departments'])
    print('PASS: add department from account editor, without saving account early; duplicate and invalid input rejected; new account uses same-country department')
    admin.locator('[data-view=accounts]').click(); admin.locator('#newAccount').click()
    admin.locator('#accountCode').fill('qa_worker'); admin.locator('#accountName').fill('QA Operator')
    admin.locator('#accountPassword').fill(temp); admin.locator('#accountDept').select_option('dept'); admin.locator('#saveAccount').click()
    expect(admin.locator('#accountEditor')).to_have_count(0)
    expect(admin.locator('[data-country-access=qa_worker]')).to_be_visible()
    assert row()['must_change_password'] and not {'password','hash','password_hash'} & row().keys()
    assert admin_api('admin_account_create',account_code='QA_WORKER',full_name='',role='operator',department_id='dept',password=temp)[0]==409
    operator.goto(url,wait_until='domcontentloaded'); operator.locator('#primaryLanguage').select_option('en')
    def first_change(initial, replacement):
        if not operator.locator('#loginDialog').count(): operator.locator('#loginButton').click()
        operator.locator('#loginAccount').fill('qa_worker'); operator.locator('#loginPassword').fill(initial); operator.locator('#loginForm button').click()
        expect(operator.locator('#localPasswordForm')).to_be_visible()
        assert operator.evaluate("!localStorage.getItem('inspection_token') && !localStorage.getItem('inspection-local-identity')")
        operator.locator('#localPasswordForm [name=current_password]').fill(initial)
        operator.locator('#localPasswordForm [name=new_password]').fill(replacement)
        operator.locator('#localPasswordForm button').click(); expect(operator.locator('#loginDialog')).to_be_visible()
        assert login_token(operator,'qa_worker',initial)[0]==401
    def login_normal(password):
        if not operator.locator('#loginDialog').count(): operator.locator('#loginButton').click()
        operator.locator('#loginAccount').fill('qa_worker'); operator.locator('#loginPassword').fill(password)
        operator.locator('#loginForm button').click(); expect(operator.locator('[data-check=eq]')).to_be_visible()
    status,limited=login_token(operator,'qa_worker',temp)
    assert status==200 and limited['must_change_password'] and 'profile' not in limited
    for action in ['workspace','session','reference_photo_get','admin_accounts']:
        assert explicit(operator,action,limited['token'],country_code='TW')==[403,{'error':'password_change_required'}]
    assert explicit(operator,'change_password',limited['token'],current_password='incorrect',new_password=first)[0]==400
    first_change(temp,first)
    assert explicit(operator,'workspace',limited['token'],country_code='TW')[0]==401
    login_normal(first)
    assert request(operator,dict(action='manufacturing_department_create',country_code='TW',names={'zh':'Forbidden department'}))[0]==403
    assert request(operator,dict(action='admin_accounts',country_code='TW'))[0]==403
    assert request(operator,dict(action='workspace',country_code='VM'))[0]==403
    admin.locator('[data-country-access=qa_worker]').click()
    expect(admin.locator('[data-access-country=TW]')).to_be_disabled()
    admin.locator('[data-access-country=VM]').check(); admin.locator('[data-access-department=VM]').select_option(vm)
    admin.locator('[data-access-role=VM]').select_option('supervisor'); admin.locator('#countryAccessSave').click()
    expect(admin.locator('#countryAccessDialog')).to_have_count(0)
    assert request(operator,dict(action='workspace',country_code='TW'))[0]==401
    operator.locator('#refresh').click(); expect(operator.locator('#loginDialog')).to_be_visible()
    login_normal(first)
    operator.locator('#localCountry').select_option('VM')
    expect(operator.locator('#localCountry')).to_have_value('VM')
    st,work=request(operator,dict(action='workspace',country_code='VM'))
    assert st==200 and work['profile']['role']=='supervisor' and work['profile']['department_id']==vm and work['equipment']==[]
    assert request(operator,dict(action='workspace',country_code='MX'))[0]==403
    grants=admin_api('admin_account_country_access_get',id='qa_worker')[1]; version=grants['account']['revision']
    assert admin_api('admin_account_country_access_set',id='qa_worker',revision=version-1,grants=grants['grants'])[0]==409
    invalid=[dict(g,department_id='dept') if g['country_code']=='VM' else g for g in grants['grants']]
    assert admin_api('admin_account_country_access_set',id='qa_worker',revision=version,grants=invalid)==[400,{'error':'invalid_department'}]
    assert admin_api('admin_account_country_access_get',id='qa_worker')[1]['grants']==grants['grants']
    # A country admin cannot edit a home account in a different country even with the ID.
    assert admin_api('admin_account_update','VM',id='qa_worker',revision=version,full_name='Wrong')==[404,{'error':'invalid_account'}]
    admin.locator('[data-view=board]').click(); admin.locator('[data-view=accounts]').click(); admin.locator('[data-reset-account=qa_worker]').click()
    admin.locator('#resetPasswordValue').fill(reset); admin.locator('#resetPasswordConfirm').fill(reset)
    admin.locator('#submitResetPassword').click(); expect(admin.locator('#resetPasswordStatus')).to_contain_text('Password saved and verified')
    admin.locator('#cancelResetPassword').click()
    assert request(operator,dict(action='workspace',country_code='VM'))[0]==401
    operator.locator('#refresh').click(); expect(operator.locator('#loginDialog')).to_be_visible()
    first_change(reset,second)
    login_normal(second)
    saved=admin_api('admin_account_update',id='qa_worker',revision=row()['revision'],is_active=False)
    assert saved[0]==200 and not saved[1]['account']['is_active']
    assert request(operator,dict(action='workspace',country_code='TW'))[0]==401
    assert login_token(operator,'qa_worker',second)[0]==401
    assert admin_api('admin_account_update',id='qa_worker',revision=row()['revision'],is_active=True)[0]==200
    assert admin_api('admin_account_delete',id='admin',revision=row('admin')['revision'])[0]==409
    restart(); admin.evaluate('localStorage.clear()'); operator.evaluate('localStorage.clear()')
    sign_in(admin,url,'admin',passwords['admin']); operator.reload(wait_until='domcontentloaded'); login_normal(second)
    assert request(operator,dict(action='workspace',country_code='VM'))[0]==200
    with closing(sqlite3.connect(db_path)) as db:
        department=db.execute("SELECT country_id,json_extract(body,'$.name_zh') FROM departments WHERE id=?",(dep_id,)).fetchone()
        assert department==('TW','QA Inline Department')
        assert db.execute("SELECT country_id,actor FROM manufacturing_audit WHERE operation='department_create' AND entity_id=?",(dep_id,)).fetchall()==[('TW','admin')]
        db_hash=db.execute("SELECT hash FROM accounts WHERE code='qa_worker'").fetchone()[0]
        assert db_hash.startswith('$2') and all(s not in db_hash for s in [temp,first,reset,second])
        audit=db.execute("SELECT operation,detail FROM account_audit WHERE target='qa_worker' ORDER BY id").fetchall()
        assert [a[0] for a in audit]==['create','password_change','country_access','password_reset','password_change','update','update']
        assert all(secret not in detail for secret in [temp,first,reset,second] for _,detail in audit)
    assert not errors,errors
    assert not external,external
    print('PASS: original accounts and sharing UI, restricted temporary login, password change and reset, scopes, stale requests, disable/enable, audit and restart; zero external requests')


def run_access_groups(browser,url,passwords,db_path,restart):
    with closing(sqlite3.connect(db_path)) as db, db:
        db.execute('PRAGMA foreign_keys=ON')
        db.execute("UPDATE country_grants SET department_id='dept' WHERE country_id='TW' AND account_code='supervisor'")
        for dept,name in [('qa_review','Review Department'),('qa_secret','Unrelated Department')]:
            db.execute('INSERT INTO departments VALUES(?,?,?)',(dept,'TW',json.dumps(dict(id=dept,name_zh=name,is_active=True,in_equipment_directory=True))))
            eq=dept+'_equipment'
            db.execute('INSERT INTO equipment VALUES(?,?,?,?,?)',(eq,'TW',dept,eq,json.dumps(dict(id=eq,equipment_code=eq,department_id=dept,name_zh=name))))
            db.execute('INSERT INTO assignments VALUES(?,?,?,?)',(eq,'daily','TW','daily'))
    admin=browser.new_page(service_workers='block'); lead=browser.new_page(service_workers='block'); errors=[]; external=[]
    for page in [admin,lead]:
        page.on('pageerror',lambda e:(errors.append(str(e)),print('Browser error:',str(e))))
        page.on('request',lambda req:external.append(req.url) if not req.url.startswith(url) else None)
    sign_in(admin,url,'admin',passwords['admin']); sign_in(lead,url,'supervisor',passwords['supervisor'])
    for page in [admin,lead]: page.locator('#primaryLanguage').select_option('en')
    def api(page,action,c='TW',**kw): return request(page,dict(action=action,country_code=c,**kw))
    def state(): return api(admin,'access_admin_get')[1]
    def lead_workspace(): return api(lead,'workspace')[1]
    def payload(eq,**kw): return dict(dict(equipment_id=eq,form_id='daily',form_updated_at='v1',shift='day',is_draft=False,inspector_name='QA Inspector',answers=[dict(value='normal',note='',photo='')]),**kw)
    photo_body='data:image/png;base64,'+base64.b64encode(png).decode()
    review_eq='qa_review_equipment'; secret_eq='qa_secret_equipment'
    review_body=payload(review_eq,answers=[dict(value='disable',note='Private authorized photo',photo=photo_body)])
    review_id=api(admin,'record_save',**review_body)[1]['id']
    secret_id=api(admin,'record_save',**payload(secret_eq))[1]['id']
    assert api(lead,'access_admin_get')[0]==403 and all(r['id']!=review_id for r in lead_workspace()['records'])
    assert api(admin,'access_group_save',revision=0,name='Invalid',department_ids=['qa_review'],permissions={'daily':{'approve':True}},is_active=True)==[400,{'error':'view_required'}]
    assert api(admin,'access_group_save','VM',revision=0,name='Wrong country',department_ids=['qa_review'],permissions={},is_active=True)[0]==400
    admin.locator('[data-view=accessGroups]').click(); admin.locator('#accessNewGroup').click()
    admin.locator('#accessGroupName').fill('Daily cross-department review')
    admin.locator('[data-access-dept=qa_review]').check()
    admin.locator('[data-access-resource=daily][data-access-action=approve]').check()
    expect(admin.locator('[data-access-resource=daily][data-access-action=view]')).to_be_checked()
    admin.locator('#accessGroupForm button[type=submit]').click(); expect(admin.locator('#accessMessage')).to_have_text('Saved')
    group=next(x for x in state()['groups'] if x['name']=='Daily cross-department review'); gid=group['id']
    other=api(admin,'access_group_save',revision=0,name='Home create only',department_ids=['dept'],permissions={'daily':{'view':True,'create':True}},is_active=True)[1]['result']
    assert api(admin,'access_group_save',id=gid,revision=0,name='Stale',department_ids=['qa_review'],permissions=group['permissions'],is_active=True)[0]==409
    admin.locator('[data-view=board]').click(); admin.locator('[data-view=accessGroups]').click()
    admin.locator('[data-access-tab=people]').click(); admin.locator('#accessAccount').select_option('supervisor')
    admin.locator('#accessManaged').check(); admin.locator(f'[data-member-group="{gid}"]').check(); admin.locator(f'[data-member-group="{other["id"]}"]').check()
    admin.locator('#accessPersonForm button[type=submit]').click(); expect(admin.locator('#accessMessage')).to_have_text('Saved')
    assert api(admin,'access_membership_save',account_id='supervisor',group_ids=[],revision=0,managed=True)[0]==409
    assert api(admin,'access_group_delete',id=gid,revision=group['revision'])==[409,{'error':'group_in_use'}]
    w=lead_workspace(); assert w['access_managed'] and {e['id'] for e in w['equipment']}=={'eq',review_eq}
    assert w['daily_permissions']['qa_review']==dict(view=True,create=False,edit=False,approve=True,backfill=False)
    assert [r['id'] for r in w['records']]==[review_id]
    answer=w['records'][0]['answers'][0]
    assert answer['has_photo'] and 'photo' not in answer and 'data:image/' not in json.dumps(w)
    assert api(lead,'record_answer_photo',record_id=review_id,position=0)==[200,{'photo':{'url':photo_body}}]
    assert api(lead,'record_answer_photo',record_id=secret_id,position=0)[0]==403
    assert api(lead,'record_answer_photo','VM',record_id=review_id,position=0)[0]==403
    assert api(lead,'record_answer_photo',record_id=review_id,position=200)[0]==400
    with closing(sqlite3.connect(db_path)) as db:
        photo_name,=db.execute('SELECT photo FROM record_answers WHERE record_id=?',(review_id,)).fetchone()
    path=db_path.parent/'photos'/photo_name; unavailable=path.with_suffix('.test-hold')
    path.rename(unavailable)
    try:
        missing=lead_workspace()['records'][0]['answers'][0]
        assert missing['has_photo'] and 'photo' not in missing
        assert api(lead,'record_answer_photo',record_id=review_id,position=0)==[404,{'error':'photo_unavailable'}]
    finally:
        unavailable.rename(path)
    assert api(lead,'record_save',**payload(review_eq,shift='night'))[0]==403
    assert api(lead,'record_save',**payload(review_eq,is_backfill=True,inspection_date='2024-02-01',backfill_reason='Not permitted'))[0]==403
    assert api(lead,'record_approve',id=secret_id,approve=True,reviewer_name='QA Review',review_note='Cannot approve',review_confirmed=True)[0]==403
    assert api(lead,'scale_get',department_id='qa_review',month='2024-02')[0]==403
    st,fire_data=api(lead,'fire_daily_list',department_id='qa_review')
    assert st==200 and fire_data['departments']==[] and fire_data['records']==[]
    st,summary=api(lead,'fire_attachment_dashboard_list',form_type=2)
    assert st==200 and summary['departments']==[] and summary['records']==[]
    lead.locator('#refresh').click(); expect(lead.locator(f'[data-check="{review_eq}"]')).to_be_disabled()
    lead.locator('[data-view=approval]').click(); lead.locator(f'[data-approve="{review_id}"]').click()
    lead.locator('#dailyReview details summary').click()
    expect(lead.locator('#dailyReview .record-photo')).to_have_attribute('src',photo_body)
    lead.locator('#reviewName').fill('Cross-department QA'); lead.locator('#reviewNote').fill('Reviewed without edit authority')
    lead.locator('#reviewChecked').check(); lead.locator('#reviewApprove').click(); expect(lead.locator('#dailyReview')).to_have_count(0)
    assert next(r for r in lead_workspace()['records'] if r['id']==review_id)['approval_status']=='approved'
    cadre_day='2024-03-12'
    code,seeded=api(admin,'cadre_bulk_entry',department_id='qa_review',inspection_date=cadre_day,
                    revision=0,template_revision=0,duty_name='Scoped cadre draft',inspection_confirmed=True)
    assert code==200,seeded
    record=seeded['record']
    def cadre_grant(**rights):
        nonlocal group
        code,result=api(admin,'access_group_save',id=gid,revision=group['revision'],name=group['name'],
                        department_ids=['qa_review'],permissions={**group['permissions'],'cadre':dict(view=True,**rights)},is_active=True)
        assert code==200,result
        group=result['result']
        lead.locator('#refresh').click()
        lead.wait_for_function('grant => { const r=data.cadre_permissions?.qa_review?.cadre; return r?.view && r.edit===!!grant.edit && r.approve===!!grant.approve; }',arg=rights)
        expect(lead.locator('[data-view=cadreManage]')).to_be_visible()
        lead.locator('[data-view=cadreManage]').click(); lead.locator('#cadreMonth').fill('2024-03')
        expect(lead.locator('.cadre-paper')).to_contain_text('Scoped cadre draft')
        assert lead.locator('#cadreDept option').evaluate_all('(nodes) => nodes.map(n=>n.value)')==['qa_review']
        button=lead.locator('[data-cadre-day="12"][data-cadre-item="0"]')
        if button.is_disabled(): lead.locator('#cadreMode').click()
        button.click()
        expect(lead.locator('#cadreForm')).to_be_visible()

    def cadre_payload(row, **updates):
        return dict(dict(department_id='qa_review',inspection_date=cadre_day,revision=row['revision'],
                         template_revision=0,template_version='QR18-13-D-monthly-v1',results=row['results'],
                         duty_name=row['duty_name'],supervisor_name='Scoped cadre reviewer',confirmed=True),**updates)

    cadre_grant(approve=True)
    expect(lead.locator('#cadreForm [name=note0]')).to_be_disabled()
    expect(lead.locator('#cadreForm [name=confirmed]')).to_be_disabled(timeout=3000)
    expect(lead.locator('#cadreSave')).to_be_disabled()
    expect(lead.locator('[data-view=cadreBulk]')).to_have_count(0)
    assert api(lead,'cadre_save',**cadre_payload(record))[0]==403
    assert api(lead,'cadre_bulk_confirm',id=record['id'],revision=record['revision'],
               reviewer_name='Unauthorized reviewer',review_confirmed=True)[0]==403
    assert api(lead,'cadre_month',department_id='qa_secret',month='2024-03')[0]==403
    lead.locator('#cadreCancel').click()

    cadre_grant(edit=True)
    expect(lead.locator('#cadreForm [name=note0]')).to_be_enabled()
    expect(lead.locator('#cadreForm [name=confirmed]')).to_be_disabled(timeout=3000)
    expect(lead.locator('#cadreForm [name=supervisor]')).to_be_disabled()
    assert api(lead,'cadre_save',**cadre_payload(record))[0]==403
    lead.locator('#cadreForm [name=note0]').fill('Edited without signing rights')
    lead.locator('#cadreSave').click(); expect(lead.locator('#cadreForm')).to_have_count(0)
    record=api(lead,'cadre_month',department_id='qa_review',month='2024-03')[1]['records'][0]
    assert record['revision']==2 and record['results'][0]['note']=='Edited without signing rights' and not record['confirmed_at']

    cadre_grant(edit=True,approve=True)
    expect(lead.locator('[data-view=cadreBulk]')).to_be_visible()
    lead.locator('#cadreForm [name=supervisor]').fill('Scoped cadre reviewer')
    lead.locator('#cadreForm [name=confirmed]').check(); lead.locator('#cadreSave').click()
    expect(lead.locator('#cadreForm')).to_have_count(0)
    expect(lead.locator('.cadre-paper')).to_contain_text('Scoped cadre reviewer')
    signed=api(lead,'cadre_month',department_id='qa_review',month='2024-03')[1]['records'][0]
    assert signed['id']==record['id'] and signed['revision']==3 and signed['confirmed_at'] and signed['results']==record['results']
    print('PASS: QR18-13 managed cross-department read, edit without confirm, signed edit, direct API and unrelated department denial')
    assert api(admin,'access_group_save',id=gid,revision=group['revision'],name=group['name'],department_ids=group['department_ids'],permissions=group['permissions'],is_active=False)[0]==200
    assert all(r['id']!=review_id for r in lead_workspace()['records'])
    assert api(lead,'record_approve',id=review_id,approve=True,reviewer_name='QA Review',review_note='Revoked',review_confirmed=True)[0]==403
    assert api(lead,'record_answer_photo',record_id=review_id,position=0)[0]==403
    restart(); admin.evaluate('localStorage.clear()'); lead.evaluate('localStorage.clear()')
    sign_in(admin,url,'admin',passwords['admin']); sign_in(lead,url,'supervisor',passwords['supervisor'])
    assert not next(g for g in state()['groups'] if g['id']==gid)['is_active']; assert lead_workspace()['records']==[]
    with closing(sqlite3.connect(db_path)) as db:
        assert db.execute('SELECT COUNT(*) FROM access_audit').fetchone()==(7,)
        assert db.execute("SELECT status,reviewer FROM records WHERE id=?",(review_id,)).fetchone()==('approved','supervisor')
        assert not list(db.execute('PRAGMA foreign_key_check'))
    assert not errors,errors
    assert not external,external
    print('PASS: original access editor, group union scoped per department, cross-department view and signed approval without edit, denied foreign/photo records, live revocation, stale and in-use guards, restart and audit')


def run_dashboards(browser,url,passwords,db_path):
    with closing(sqlite3.connect(db_path)) as db,db:
        db.execute('PRAGMA foreign_keys=ON')
        db.execute("INSERT INTO departments VALUES('private','TW',?)",(json.dumps(dict(id='private',name_zh='Hidden Department',is_active=True)),))
        for id,dept,code,name in [('qa_crane','dept','QA Crane','本機起重機'),('hidden_crane','private','Hidden Crane','私有起重機')]:
            db.execute("INSERT INTO equipment VALUES(?,'TW',?,?,?)",(id,dept,code,json.dumps(dict(id=id,department_id=dept,equipment_code=code,machine_no=id,name_zh=name))))
        for id,dept,code,name in [('qa_plant','dept','QA','QA Mapped Plant'),('hidden_plant','private','PRIVATE','Hidden Plant')]:
            db.execute("INSERT INTO manufacturing_plants(id,country_id,code,name,scope,is_active,sort_order) VALUES(?,'TW',?,?,'{}',1,90)",(id,code,json.dumps(dict(zh=name,en=name))))
            db.execute("INSERT INTO manufacturing_plant_departments VALUES(?,?,'TW',0)",(id,dept))
        db.execute("INSERT INTO company_calendar_days VALUES('TW','2024-02-02','holiday','Synthetic closure')")
        db.execute("INSERT INTO resource_grants VALUES('supervisor','TW','dept','crane_daily',1,0,0,0)")
        db.execute("INSERT INTO departments VALUES('qa-mx-dept','MX',?)",(json.dumps(dict(id='qa-mx-dept',name_zh='Mexico KPI department',is_active=True)),))
        db.execute("INSERT INTO equipment VALUES('qa-mx-eq','MX','qa-mx-dept','QA-MX-EQ',?)",(json.dumps(dict(id='qa-mx-eq',department_id='qa-mx-dept',equipment_code='QA-MX-EQ',name_zh='Mexico KPI machine')),))
        db.execute("INSERT INTO forms VALUES('qa-mx-daily','MX','daily')")
        db.execute("INSERT INTO form_versions SELECT 'qa-mx-daily',version,json_set(body,'$.id','qa-mx-daily','$.form_name','Mexico daily form'),is_current FROM form_versions WHERE form_id='daily' AND is_current=1")
        db.execute("INSERT INTO assignments VALUES('qa-mx-eq','qa-mx-daily','MX','daily')")
        db.execute("INSERT INTO country_grants VALUES('operator','MX','qa-mx-dept','operator')")
        d='2024-02-01'
        crane=dict(id=str(uuid4()),equipment_id='qa_crane',department_id='dept',inspection_date=d,kind='daily',completed=True,results=[dict(value='異常')],revision=1,inspector_name='QA Crane Operator',equipment_snapshot={'name_zh':'本機起重機'})
        db.execute("INSERT INTO crane_records VALUES(?,'TW','dept','qa_crane','daily',?,1,?)",(crane['id'],d,json.dumps(crane)))
        monthly=dict(crane,id=str(uuid4()),kind='monthly',results=[dict(value='正常')],confirmed_at='2024-02-01T03:00:00Z')
        db.execute("INSERT INTO crane_records VALUES(?,'TW','dept','qa_crane','monthly',?,1,?)",(monthly['id'],d,json.dumps(monthly)))
        item=dict(name={'zh':'KPI check'},standard={'zh':'Check'},method={'zh':'Observe'},cycle={'zh':'Monthly'},schedule=[dict(month=2,cycle_code='M')])
        for eq,form,code in [('eq','kpi-pm','QR18-04 KPI'),('qa_oil','kpi-oil','QR158-03 KPI')]:
            if eq=='qa_oil':
                db.execute("INSERT INTO equipment VALUES(?,'TW','dept',?,?)",(eq,eq,json.dumps(dict(id=eq,department_id='dept',equipment_code=eq,name_zh='QA lubricant station'))))
            form_doc=dict(id=form,kind='maintenance',updated_at='kpi-v1',form_name=code,items=[item])
            db.execute("INSERT INTO forms VALUES(?,'TW','maintenance')",(form,))
            db.execute("INSERT INTO form_versions VALUES(?,'kpi-v1',?,1)",(form,json.dumps(form_doc)))
            db.execute("INSERT INTO assignments VALUES(?,?,'TW','maintenance')",(eq,form))
    admin=browser.new_page(service_workers='block'); viewer=browser.new_page(service_workers='block'); field=browser.new_page(service_workers='block'); external=[]; errors=[]
    for page in [admin,viewer,field]:
        page.on('request',lambda r:external.append(r.url) if not r.url.startswith(url) else None)
        page.on('pageerror',lambda e:(errors.append(str(e)),print('Browser error:',str(e))))
    for page,role in [(admin,'admin'),(viewer,'supervisor'),(field,'operator')]:
        sign_in(page,url,role,passwords[role]); page.locator('#primaryLanguage').select_option('en')
    def call(page,action,**body): return request(page,dict(action=action,country_code='TW',**body))
    reply=call(admin,'record_save',equipment_id='eq',form_id='daily',form_updated_at='v1',shift='day',is_draft=False,inspector_name='QA Dashboard inspector',inspection_date='2024-02-01',is_backfill=True,backfill_reason='Dashboard fixture',answers=[dict(value='normal',note='',photo='')]);assert reply[0]==200,reply
    for day in ('2024-02-01','2024-02-02'):
        reply=request(admin,dict(action='record_save',country_code='MX',equipment_id='qa-mx-eq',form_id='qa-mx-daily',
            form_updated_at='v1',shift='day',is_draft=False,inspector_name='Mexico KPI operator',inspection_date=day,
            is_backfill=True,backfill_reason='Dashboard fixture',answers=[dict(value='normal',note='',photo='')]))
        assert reply[0]==200,reply
    for eq,form,status in [('eq','kpi-pm','confirmed'),('qa_oil','kpi-oil','draft')]:
        occurrence=dict(item_index=0,cycle_code='M',cycle_text='Monthly',planned_start='2024-02-01',planned_end='2024-02-29',completed_date='2024-02-01',note='Dashboard KPI fixture')
        st, result=call(admin,'maintenance_save',equipment_id=eq,form_id=form,form_updated_at='kpi-v1',id=str(uuid4()),year=2024,
                       performer_name='Dashboard fixture',status=status,rows=[occurrence])
        assert st==200,result
    env_item=dict(id='kpi',area_no='1',area={'zh':'Dashboard area'},**{k:{} for k in ('content','frequency','cleaning_time','responsible','note')})
    for dept in ['dept','private']:
        assert call(admin,'environment_template_save',department_id=dept,revision=0,items=[env_item])[0]==200
        st,res=call(admin,'environment_record_save',department_id=dept,inspection_date='2024-02-01',revision=0,template_revision=1,
                    results=[dict(value='O',note=f'KPI-{dept}')],inspector='Dashboard fixture',confirmed=True)
        assert st==200,res
        st,res=call(admin,'cadre_bulk_entry',department_id=dept,inspection_date='2024-02-01',revision=0,template_revision=0,
                    inspection_confirmed=True,duty_name='Dashboard cadre fixture')
        assert st==200,res
        if dept=='dept':
            historical=res['record']['template_snapshot']
            revised=historical+[dict(id=str(len(historical)+1),name={'zh':'Added after inspection'},standard={'zh':'New check'})]
            st,res=call(admin,'cadre_template_save',department_id=dept,month='2024-02',revision=0,items=revised)
            assert st==200,res
        scale_doc=dict(weightId='KPI standard',minimum='4.8',maximum='5.2',rows=[dict(number=f'Scale A {dept}',days={
            '1':dict(value='5.0',inspector='Checked'), '2':dict(value='5.1',inspector='Holiday check')}),dict(number=f'Scale B {dept}',days={})])
        st,res=call(admin,'scale_save',department_id=dept,month='2024-02',revision=0,document=scale_doc)
        assert st==200,res
    for dept in ['dept','private']:
        fire_rows=[dict(day=i,fire_use='O',electrical_wiring='O',cigarette='O',shutdown_fire='O',combustibles='O',note='') for i in range(1,30)]
        form=dict(id=str(uuid4()),department_id=dept,inspection_month='2024-02',responsible_area='QA Fire Area' if dept=='dept' else 'Hidden Fire Area',implementer_name='Synthetic',entries=fire_rows,status='draft')
        reply=call(admin,'fire_daily_save',record=form);assert reply[0]==200,reply
    for dept in ['dept','private']:
        for kind in [2,3]:
            attachment=dict(id=str(uuid4()),form_type=kind,department_id=dept,inspection_date='2024-02-29',
                responsible_area=f'Attachment {kind} {dept}',implementer_name='Dashboard fixture',
                entries=[dict(item=i,status='NA',note=f'Note {kind} {dept}') for i in range(1,10)],status='submitted')
            status, result=call(admin,'fire_attachment_save',form_type=kind,record=attachment)
            assert status==200,result
            st, confirmed=call(admin,'fire_attachment_review',form_type=kind,id=attachment['id'],updated_at=result['record']['updated_at'],
                manager_name='QA qualified manager',manager_signature='Dashboard test signature',
                manager_disposition='Reviewed for dashboard QA',decision='confirm')
            assert st==200,confirmed
    for kind in [2,3]:
        st, report=call(field,'fire_attachment_dashboard_list',form_type=kind,month='2024-02',dashboard_scoped=True)
        assert st==200 and len(report['records'])==1 and report['records'][0]['department_id']=='dept',report
        assert not ({'implementer_name','manager_signature','situation_report'} & report['records'][0].keys())
        st, detail=call(field,'fire_attachment_list',form_type=kind,month='2024-02')
        assert st==200 and [row['responsible_area'] for row in detail['records']]==[f'Attachment {kind} dept'],detail
        st, public_summary=call(field,'fire_attachment_dashboard_list',form_type=kind,month='2024-02')
        assert st==200 and {row['department_id'] for row in public_summary['records']}=={'dept','private'}
        assert all(not ({'implementer_name','manager_signature','situation_report'} & row.keys()) for row in public_summary['records'])
    assert call(field,'calendar_get',year=2024)[0]==403
    status,calendar=call(field,'calendar_status',year=2024);assert status==200 and calendar['days'][0]['label']=='Synthetic closure' and 'revision' not in calendar['calendar']
    status,plants=call(field,'dashboard_plants');assert status==200 and {p['id'] for p in plants['plants']}=={'qa_plant'}
    assert request(field,dict(action='dashboard_plants',country_code='VM'))[0]==403
    def view(page,key): page.locator(f'[data-view="{key}"]').click()
    field.locator('#refresh').click(); field.wait_for_function("() => data.records.some(r => r.inspector_name==='QA Dashboard inspector')")
    view(field,'boardTotal'); field.locator('#btValue').fill('2024-02')
    expect(field.locator('#btStatus')).to_have_text('Statistics updated')
    expect(field.locator('#btResults')).not_to_contain_text('Hidden Department')
    expect(field.locator('#btResults .notice')).to_have_count(0)
    summary=field.locator('#btResults table').last.locator('tbody tr').filter(has_text='測試風機')
    values=summary.locator('td').all_text_contents(); assert values[2:7]==['1','20','1','0','1'],values
    assert field.locator('#btResults .table-wrap').first.get_attribute('tabindex')=='0'
    for period,value,start,end,expected in [('week','2024-02-01','2024-01-29','2024-02-04','4'),
                                          ('year','2024','2024-01-01','2024-12-31','261')]:
        field.locator('#btMode').select_option(period)
        field.locator('#btValue').fill(value)
        field.locator('#btValue').press('Tab')
        expect(field.locator('.bt-period')).to_contain_text(start)
        expect(field.locator('.bt-period')).to_contain_text(end)
        expect(field.locator('#btStatus')).to_have_text('Statistics updated',timeout=30000)
        values=summary.locator('td').all_text_contents()
        assert values[2:7]==['1',expected,'1','0','1'],(period,values)
    field.locator('#btMode').select_option('month'); field.locator('#btValue').fill('2024-02')
    view(field,'allFormBoard'); expect(field.locator('#btStatus')).to_have_text('Statistics updated')
    expect(field.locator('.bt-status-matrix tbody tr')).to_have_count(1)
    cells=field.locator('.bt-status-matrix tbody tr .bt-status-cell small')
    # Order follows the original all-form board: daily, crane day/month, PM, oil, cadre, environment, scale, fire.
    counts=['1/20','1/20','1/1','1/1','1/1','1/20','1/4','1/40','20/20']
    expect(cells).to_have_text(counts)
    words=[('zh','zh-Hant','統計完成','QR18-13 幹部日常管理點檢','QR705-01 磅秤日常點檢'),
           ('es','es','Estadísticas actualizadas','QR18-13 Inspección diaria de supervisores','QR705-01 Inspección diaria de básculas'),
           ('vi','vi','Đã cập nhật thống kê','QR18-13 Kiểm tra hằng ngày của cán bộ','QR705-01 Kiểm tra cân hằng ngày'),
           ('en','en','Statistics updated','QR18-13 Cadre daily inspection','QR705-01 Scale daily inspection')]
    field.locator('#secondaryLanguage').select_option('')
    for language,html_lang,status,cadre_label,scale_label in words:
        field.locator('#primaryLanguage').select_option(language)
        expect(field.locator('html')).to_have_attribute('lang',html_lang)
        expect(field.locator('#btStatus')).to_have_text(status)
        headers=field.locator('.bt-status-matrix thead th')
        expect(headers.nth(6)).to_contain_text(cadre_label)
        expect(headers.nth(8)).to_contain_text(scale_label)
        expect(cells).to_have_text(counts)
        expect(field.locator('#btValue')).to_have_value('2024-02')
        if language=='es':
            view(field,'boardTotal'); expect(field.locator('#btStatus')).to_have_text(status)
            forms=field.locator('#btResults table').last.locator('tbody tr td:nth-child(2)')
            for label in ('HR07-10 Inspección diaria de grúa fija','QR18-05 Inspección mensual de grúa fija',
                          'QR705-01 Inspección diaria de básculas','Autoverificación diaria de fuentes de fuego'):
                expect(forms.filter(has_text=label)).to_have_count(1)
            view(field,'allFormBoard'); expect(field.locator('#btStatus')).to_have_text(status)
    view(field,'boardTotal');expect(field.locator('#btStatus')).to_have_text('Statistics updated')
    details=field.locator('#btResults table').last.locator('tbody tr')
    expected_kpi=[('QR18-04 KPI',['1','1','1','1','0']),('QR158-03 KPI',['1','1','1','0','1']),
                  ('HR07-10',['1','20','1','0','1']),('QR18-05',['1','1','1','1','0']),
                  ('QR705-01',['2','40','1','1','0'])]
    for name,kpi in expected_kpi:
        row=details.filter(has_text=name)
        expect(row).to_have_count(1)
        assert row.locator('td').all_text_contents()[2:7]==kpi,(name,row.inner_text())
    print('PASS: nine populated all-form categories, specialty totals and scope, invariant counts and localized headers across zh/en/es/vi')
    view(field,'allFormBoard')
    # Jan 29-Feb 4 has four workdays after the Feb 2 closure; two month slots
    # for the crane, but the scales were not configured until February.
    # 2024 has 262 weekdays, less Feb 2. The scales carry forward after January
    # (23 weekdays), and the environmental form uses the 52 Sundays in 2024.
    period_counts=[('week','2024-02-01','2024-01-29','2024-02-04',
                    ['1/4','1/4','1/2','1/1','1/1','1/4','1/1','1/2','1/4']),
                   ('year','2024','2024-01-01','2024-12-31',
                    ['1/261','1/261','1/12','1/1','1/1','1/261','1/52','1/476','20/261'])]
    for period,value,start,end,expected in period_counts:
        field.locator('#btMode').select_option(period); field.locator('#btValue').fill(value); field.locator('#btValue').press('Tab')
        expect(field.locator('.bt-period')).to_contain_text(start)
        expect(field.locator('.bt-period')).to_contain_text(end)
        expect(cells).to_have_text(expected)
        expect(field.locator('.bt-status-matrix tfoot .bt-status-cell small')).to_have_text(expected)
        expect(field.locator('#btResults')).not_to_contain_text('Hidden Department')
    print('PASS: all nine form totals and visible-department totals match the hand-counted cross-month week and year')
    view(field,'fireDashboard');field.locator('#fireDashboardMonth').fill('2024-02')
    expect(field.locator('#fireDashboardStatus')).to_have_text('Fire checklist progress updated')
    expect(field.locator('#fireDashboardResults')).to_contain_text('QA Mapped Plant')
    expect(field.locator('#fireDashboardResults')).not_to_contain_text('Hidden Plant')
    expect(field.locator('[data-vm-fire-dept=dept]')).to_contain_text('Executed')
    field.locator('[data-vm-fire-dept=dept]').click(); expect(field.locator('#fireMonth')).to_have_value('2024-02')
    expect(field.locator('#fireArea')).to_have_value('QA Fire Area')
    field.locator('[data-fire-visual]').click(); expect(field.locator('#fireDashboardMonth')).to_have_value('2024-02')
    for kind,category in [(2,'fireEscape'),(3,'fireEquipment')]:
        slot=f'[data-vm-fire-plant=qa_plant][data-vm-fire-kind={category}][data-vm-fire-start="2024-02-29"]'
        expect(field.locator(slot+':not([data-vm-fire-o])')).to_have_class(re.compile(r'\bcomplete\b'))
        expect(field.locator(slot+'[data-vm-fire-o]')).to_be_disabled()
        field.locator(slot+':not([data-vm-fire-o])').click()
        expect(field.locator('#fireAttachmentDate')).to_have_value('2024-02-29')
        expect(field.locator('#fireAttachmentArea')).to_have_value(f'Attachment {kind} dept')
        expect(field.locator('#fireAttachmentArea')).to_be_disabled()
        expect(field.locator('#content')).to_contain_text('Dashboard test signature')
        expect(field.locator('#content')).not_to_contain_text(f'Attachment {kind} private')
        field.locator('[data-fire-visual]').click()
        expect(field.locator('#fireDashboardMonth')).to_have_value('2024-02')
    view(field,'visualSummary');expect(field.locator('#vsStatus')).to_have_text('Loaded 1/1')
    expect(field.locator('#vsResults .vm-matrix')).to_have_count(6)
    expect(field.locator('#vsResults')).to_contain_text('QA Mapped Plant')
    expect(field.locator('#vsResults')).not_to_contain_text('Hidden Plant')
    field.locator('#vsMonth').fill('2024-02')
    historical_cell=field.locator('[data-vm-plant=qa_plant][data-vm-form=cadre][data-vm-date="2024-02-01"]')
    expect(historical_cell).to_have_class(re.compile(r'\bcomplete\b'))
    view(viewer,'ehsDashboard');viewer.locator('#ehsDate').fill('2024-02-01')
    expect(viewer.locator('.ehs-machine-card')).to_have_count(1)
    expect(viewer.locator('.ehs-machine-card')).to_contain_text('QA Crane Operator')
    expect(viewer.locator('.ehs-machine-card .ehs-state.abnormal')).to_have_count(1)
    expect(viewer.locator('#ehsMessage')).to_be_empty()
    viewer.locator('[data-ehs-open=daily]').click(); expect(viewer.locator('#craneSheet')).to_be_visible()
    expect(viewer.locator('#craneSheet')).to_contain_text('QA Crane Operator')
    viewer.locator('#craneClose').click(); expect(viewer.locator('.crane-modal.open')).to_have_count(0)
    view(viewer,'ehsDashboard');viewer.locator('#ehsDate').fill('2024-02-02');expect(viewer.locator('#ehsMessage')).to_be_empty()
    expect(viewer.locator('[data-ehs-filter=expected] b')).to_have_text('0')
    field.locator('#primaryLanguage').select_option('zh')
    for country,visible,hidden,expected in [('MX','Mexico KPI department','測試部門','2/21'),
                                          ('TW','測試部門','Mexico KPI department','1/20')]:
        field.locator('#localCountry').select_option(country)
        expect(field.locator(f'[data-check={"eq" if country=="TW" else "qa-mx-eq"}]')).to_be_visible()
        view(field,'allFormBoard'); field.locator('#btMode').select_option('month'); field.locator('#btValue').fill('2024-02')
        expect(field.locator('.bt-status-matrix tbody tr th')).to_have_text(visible)
        expect(field.locator('#btResults')).not_to_contain_text(hidden)
        expect(cells.first).to_have_text(expected)
        expect(field.locator('.bt-status-matrix tfoot .bt-status-cell small').first).to_have_text(expected)
    print('PASS: switching countries replaces visible departments and populated KPI totals in both directions')
    assert not errors,errors
    assert not external,external
    print('PASS: aggregate week/month/year, all-form matrix, fire daily and attachments 2/3 drilldown, plant visual dashboards and EHS drilldown; scope and zero cloud requests')


with tempfile.TemporaryDirectory() as tmp, tempfile.TemporaryDirectory() as recovery, sync_playwright() as pw:
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0)); port = sock.getsockname()[1]
    url = f'http://127.0.0.1:{port}'
    passwords = {r: secrets.token_urlsafe(18) for r in ('operator', 'supervisor')}
    if args.crane or args.scrap or args.maintenance or args.catalog or args.daily_workflow or args.calendar or args.manufacturing or args.navigation or args.accounts or args.access_groups or args.dashboards: passwords['admin'] = secrets.token_urlsafe(18)
    env = dict(os.environ, NES_TEST_DATA=tmp, NES_TEST_PORT=str(port), **{f'NES_{k.upper()}_PASSWORD':v for k,v in passwords.items()})
    executable=Path(os.environ['NES_SMOKE_EXE']).resolve() if 'NES_SMOKE_EXE' in os.environ else root/'target/debug/inspection-local.exe'
    def start():
        proc = subprocess.Popen([executable], env=env, cwd=executable.parent)
        for _ in range(450):
            if proc.poll() is not None: raise RuntimeError('service exited')
            try:
                with urlopen(url,timeout=.4): return proc
            except OSError: time.sleep(.1)
        proc.kill(); proc.wait(); raise RuntimeError('startup timeout')
    def launch_chrome():
        netlog = os.environ.get('NES_TEST_CHROME_NETLOG')
        if not netlog:
            return pw.chromium.launch(channel='chrome')
        trace = Path(netlog).resolve()
        if not trace.parent.is_dir() or trace.exists():
            raise ValueError('NES_TEST_CHROME_NETLOG must name a new file in an existing test evidence directory')
        return pw.chromium.launch(channel='chrome', args=[f'--log-net-log={trace}'])

    proc = start()
    try:
        if args.dashboards:
            with launch_chrome() as browser:
                run_dashboards(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        if args.manufacturing or args.navigation or args.accounts or args.access_groups:
            def restart():
                global proc
                proc.terminate(); proc.wait(); proc=start()
            with launch_chrome() as browser:
                run_settings = run_manufacturing if args.manufacturing else run_navigation if args.navigation else run_accounts if args.accounts else run_access_groups
                run_settings(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3',restart)
            raise SystemExit(0)
        if args.calendar:
            with launch_chrome() as browser:
                run_calendar(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        if args.daily_workflow:
            with launch_chrome() as browser:
                run_daily_workflow(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        if args.catalog:
            with launch_chrome() as browser:
                run_catalog(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        if args.maintenance:
            with launch_chrome() as browser:
                run_maintenance(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        if args.scrap:
            with launch_chrome() as browser:
                run_scrap(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        if args.environment:
            with launch_chrome() as browser:
                run_environment(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        if args.environment_api:
            with launch_chrome() as browser:
                run_environment_api(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        if args.crane:
            with launch_chrome() as browser:
                run_crane(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        if args.fire_attachment_offline:
            with launch_chrome() as browser:
                run_fire_attachment_offline(browser,url,passwords,Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        if args.fire_batch:
            with launch_chrome() as browser:
                fire_test = browser.new_page()
                sign_in(fire_test, url, 'supervisor', passwords['supervisor'])
                run_fire_batch(fire_test, Path(tmp)/'inspection-test.sqlite3')
            raise SystemExit(0)
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn, conn:
            equipment = dict(id='eq-2', equipment_code='TEST-02', department_id='dept', name_zh='Second Test Equipment')
            second = dict(id='daily-2', updated_at='v1', kind='daily', equipment_name='Second Test Equipment', source_sheet='', items=[dict(name={'zh': name}, standard={'zh':'OK'}, method={'zh':'Visual'}) for name in ('Original item one','Original item two')])
            conn.execute("insert into equipment values (?, 'TW', 'dept', ?, ?)", ('eq-2', 'TEST-02', json.dumps(equipment)))
            conn.execute("insert into forms values ('daily-2','TW','daily')")
            conn.execute("insert into form_versions values ('daily-2','v1',?,1)", (json.dumps(second),))
            conn.execute("insert into assignments values ('eq-2','daily-2','TW','daily')")
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn, conn:
            conn.execute('pragma foreign_keys=on')
            for code, dept, eid in [('TW','other-dept','other-eq'), ('MX','mx-dept','mx-eq')]:
                conn.execute('insert into departments values (?,?,?)',(dept,code,json.dumps(dict(id=dept,name_zh=dept))))
                conn.execute('insert into equipment values (?,?,?,?,?)',(eid,code,dept,eid,json.dumps(dict(id=eid,equipment_code=eid,name_zh=eid,department_id=dept))))
            conn.execute("insert into accounts(code,role,hash) select 'other-user',role,hash from accounts where code='operator'")
            conn.execute("insert into country_grants values ('other-user','TW','other-dept','supervisor')")
            conn.execute("insert into accounts(code,role,hash) select 'test-admin','admin',hash from accounts where code='operator'")
            conn.execute("insert into country_grants(account_code,country_id,department_id,role) values ('test-admin','TW',null,'admin')")
        passwords['test-admin']=passwords['operator']
        passwords['other-user']=passwords['operator']
        browser = launch_chrome(); page = browser.new_page(service_workers='block'); external=[]; errors=[]
        page.on('pageerror', lambda e: errors.append(str(e)))
        def gate(route):
            if route.request.url.startswith(url+'/'): route.continue_()
            else: external.append(route.request.url); route.abort()
        page.route('**/*', gate)
        def login(role):
            sign_in(page, url, role, passwords[role], wait_until='load')
        login('operator'); page.locator('#inspector').fill('Test Inspector'); page.locator('[data-check=eq]').click()
        page.locator('[data-note]').fill('draft survives reload'); page.locator('#saveDraft').click(); expect(page.locator('#check')).to_have_count(0)
        page.reload(); expect(page.locator('[data-check=eq]')).to_be_enabled(); page.locator('[data-check=eq]').click(); expect(page.locator('[data-note]')).to_have_value('draft survives reload')
        page.locator('[data-value="normal"]').click(); page.locator('[data-photo]').set_input_files(dict(name='test.png',mimeType='image/png',buffer=png)); expect(page.locator('#check .record-photo')).to_be_visible()
        captured=[]
        def lose_response(route):
            payload=route.request.post_data_json
            if payload['action']!='record_save' or payload['is_draft']:
                route.fallback(); return
            captured.append(payload['client_request_id'])
            if len(captured)==1:
                assert route.fetch().ok
                route.abort()
            else:
                route.fallback()
        page.route(url+'/api', lose_response)
        page.locator('#submitCheck').click(); expect(page.locator('#check')).to_have_count(0); expect(page.locator('#localQueue button')).to_be_visible()
        page.locator('#localQueue button').click(); expect(page.locator('#localQueue')).to_be_hidden()
        page.unroute(url+'/api',lose_response)
        assert len(captured)==2 and captured[0]==captured[1]
        assert len(list((Path(tmp)/'photos').iterdir()))==1
        expect(page.locator('[data-check=eq-2]')).to_be_enabled()
        page.locator('[data-check=eq-2]').click(); expect(page.locator('#check .item')).to_have_count(2)
        for choice in page.locator('#check [data-value=normal]').all(): choice.click()
        page.locator('#submitCheck').click(); expect(page.locator('#check')).to_have_count(0)
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn, conn:
            assert conn.execute('select count(*), count(distinct day || shift) from records where is_draft=0').fetchone() == (2,1)
            second_id = conn.execute("select id from records where equipment_id='eq-2'").fetchone()[0]
            second['updated_at']='v2'; second['items'][0]['name']['zh']='Replacement item'
            conn.execute("update form_versions set is_current=0 where form_id='daily-2'")
            conn.execute("insert into form_versions values ('daily-2','v2',?,1)", (json.dumps(second),))
        def api(payload):
            return page.evaluate('async b => (await fetch("/api",{method:"POST",headers:{Authorization:"Bearer "+localStorage.inspection_token},body:JSON.stringify(b)})).status', payload)
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn: rid=conn.execute("select id from records where equipment_id='eq' and is_draft=0").fetchone()[0]
        assert api(dict(action='record_approve',id=rid,approve=True))==403
        page.locator('#loginButton').click(); login('supervisor'); page.locator('[data-view="approval"]').click(); page.locator(f'[data-approve="{rid}"]').click(); page.locator('#reviewNote').fill('Release smoke signed'); page.locator('#reviewChecked').check(); page.locator('#reviewApprove').click(); expect(page.locator(f'[data-approve="{rid}"]')).to_have_count(0); assert api(dict(action='record_approve',id=rid,approve=False))==409
        proc.terminate(); proc.wait(); proc=start(); page.evaluate('localStorage.clear()'); login('supervisor'); page.locator('[data-view="history"]').click(); page.locator(f'[data-record="{rid}"]').click(); expect(page.locator('#detail .record-photo')).to_have_attribute('src','data:image/png;base64,'+base64.b64encode(png).decode()); assert page.locator('#detail img').evaluate('img=>img.complete && img.naturalWidth>0'); assert not external and not errors,(external,errors)
        page.locator('#detail .x').click(); page.locator(f'[data-record="{second_id}"]').click()
        expect(page.locator('#detail')).to_contain_text('Original item one'); expect(page.locator('#detail')).to_contain_text('Original item two'); expect(page.locator('#detail')).not_to_contain_text('Replacement item')
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn: status, actor, reviewer, reviewed, file, inspector=conn.execute('select status,actor,reviewer,reviewed,photo,inspector_name from records join record_answers on records.id=record_answers.record_id where records.equipment_id=? and records.is_draft=0', ('eq',)).fetchone()
        assert (status,actor,reviewer)==('approved','operator','supervisor') and inspector=='Test Inspector' and reviewed and (Path(tmp)/'photos'/file).read_bytes()==png
        if args.backup:
            backup, restored = (Path(recovery)/name for name in ('verified', 'restored'))
            def cli(*parts, error=None):
                result = subprocess.run([executable,*parts], capture_output=True, text=True, encoding='utf-8', timeout=20)
                if error: assert result.returncode != 0 and error in result.stderr, result
                else: assert result.returncode == 0, result
            cli('backup',tmp,backup,error='data directory in use')
            assert not backup.exists()
            proc.terminate(); proc.wait()
            original_photo = Path(tmp)/'photos'/file
            missing = Path(tmp)/'held-photo'
            original_photo.rename(missing)
            try:
                cli('backup',tmp,backup,error='missing referenced photo')
                assert not backup.exists()
            finally:
                missing.rename(original_photo)
            cli('backup',tmp,backup)
            cli('verify-backup',backup)
            wrong_data = subprocess.run([executable], env=dict(env,NES_TEST_DATA=str(backup)), capture_output=True, text=True, encoding='utf-8', timeout=10)
            assert wrong_data.returncode != 0 and 'cannot be used as working data' in wrong_data.stderr, wrong_data
            cli('verify-backup',backup)
            cli('backup',tmp,backup,error='destination must not exist')
            backed_photo = backup/'photos'/file
            backed_photo.write_bytes(b'damaged')
            cli('verify-backup',backup,error='does not match')
            cli('restore',backup,restored,error='does not match')
            assert not restored.exists()
            backed_photo.write_bytes(png)
            cli('restore',backup,restored)
            cli('restore',backup,restored,error='destination must not exist')
            with closing(sqlite3.connect(restored/'inspection-test.sqlite3')) as conn:
                assert conn.execute('SELECT reviewer,reviewed FROM records WHERE id=?',(rid,)).fetchone() == (reviewer,reviewed)
            assert (restored/'photos'/file).read_bytes() == png and original_photo.read_bytes() == png
            env['NES_TEST_DATA'] = str(restored)
            for name in list(env):
                if name.startswith('NES_') and name.endswith('_PASSWORD'): del env[name]
            proc=start()
            restored_page=browser.new_context().new_page()
            sign_in(restored_page,url,'supervisor',passwords['supervisor'])
            restored_page.locator('[data-view="history"]').click();restored_page.locator(f'[data-record="{rid}"]').click()
            expect(restored_page.locator('#detail .record-photo')).to_have_attribute('src','data:image/png;base64,'+base64.b64encode(png).decode())
            assert not external and not errors,(external,errors)
            browser.close()
            print('PASS: offline backup lock, missing/corrupt photo and no-overwrite guards, restored signed record and photo in Chrome')
            raise SystemExit(0)
        # Separate browser contexts represent the field device and supervisor workstation.
        field=browser.new_context(service_workers='allow'); field_page=field.new_page()
        def sign_in_as(target, role): return sign_in(target, url, role, passwords[role])
        sign_in_as(field_page,'operator'); field_page.wait_for_function('() => navigator.serviceWorker.controller !== null')
        field_page.locator('#inspector').fill('Offline Inspector'); field_page.locator('#shift').select_option('night')
        field.set_offline(True)
        field_page.locator('[data-check=eq]').click(); field_page.locator('[data-note]').fill('Offline draft survives tab close')
        field_page.locator('[data-photo]').set_input_files(dict(name='offline.png',mimeType='image/png',buffer=png)); expect(field_page.locator('#check .record-photo')).to_be_visible()
        field_page.locator('#saveDraft').click(); expect(field_page.locator('#check')).to_have_count(0); expect(field_page.locator('#localQueue')).to_be_visible()
        field_page.close(); field_page=field.new_page(); field_page.goto(url)
        expect(field_page.locator('[data-check=eq]')).to_be_visible(); field_page.locator('#shift').select_option('night'); field_page.locator('[data-check=eq]').click()
        expect(field_page.locator('[data-note]')).to_have_value('Offline draft survives tab close'); expect(field_page.locator('#check .record-photo')).to_be_visible()
        field_page.locator('[data-value=normal]').click(); field_page.locator('#submitCheck').click(); expect(field_page.locator('#check')).to_have_count(0)
        field_page.locator('[data-check=eq-2]').click()
        field_page.locator('#check [data-value=maintenance]').first.click(); field_page.locator('#check [data-note]').first.fill('Keep this abnormal offline answer')
        field_page.locator('#check [data-value=normal]').nth(1).click(); field_page.locator('#submitCheck').click(); expect(field_page.locator('#check')).to_have_count(0)
        expect(field_page.locator('#localQueue details')).to_have_count(3)
        supervisor=browser.new_page(); sign_in_as(supervisor,'supervisor')
        supervisor.locator('#inspector').fill('Online Supervisor'); supervisor.locator('#shift').select_option('night')
        supervisor.locator('[data-check=eq-2]').click()
        expect(supervisor.locator('#check [data-value=normal]')).to_have_count(2)
        for button in supervisor.locator('#check [data-value=normal]').all(): button.click()
        supervisor.locator('#submitCheck').click(); expect(supervisor.locator('#check')).to_have_count(0)
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn:
            assert not conn.execute("select 1 from records where equipment_id='eq' and shift='night'").fetchone()
            online_id=conn.execute("select id from records where equipment_id='eq-2' and shift='night'").fetchone()[0]
        supervisor.locator('[data-view=approval]').click(); supervisor.locator(f'[data-approve="{online_id}"]').click()
        supervisor.locator('#reviewNote').fill('Approval precedes offline sync'); supervisor.locator('#reviewChecked').check(); supervisor.locator('#reviewApprove').click()
        expect(supervisor.locator(f'[data-approve="{online_id}"]')).to_have_count(0)
        field.set_offline(False); expect(field_page.locator('#localQueue details')).to_have_count(1)
        field_page.locator('#localQueue summary').click(); expect(field_page.locator('#localQueue ol')).to_contain_text('Keep this abnormal offline answer')
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn:
            assert conn.execute("select status from records where id=?",(online_id,)).fetchone()==('approved',)
            assert conn.execute("select count(*) from records where equipment_id='eq-2' and shift='night'").fetchone()==(1,)
            assert conn.execute("select count(*) from records where equipment_id='eq' and shift='night' and is_draft=0").fetchone()==(1,)
        field_page.reload(); field_page.locator('#localQueue summary').click(); expect(field_page.locator('#localQueue ol')).to_contain_text('Keep this abnormal offline answer')
        field_page.locator('#loginButton').click(); expect(field_page.locator('#localQueue')).to_be_hidden()
        sign_in_as(field_page,'supervisor'); expect(field_page.locator('#localQueue')).to_be_hidden()
        field_page.locator('#loginButton').click(); sign_in_as(field_page,'operator')
        expect(field_page.locator('#localQueue details')).to_have_count(1)
        # Same-country department isolation applies before media reads or review writes.
        outsider=browser.new_page(); outsider.goto(url); outsider.locator('#loginButton').click(); outsider.locator('#loginAccount').fill('other-user'); outsider.locator('#loginPassword').fill(passwords['other-user']); outsider.locator('#loginForm button').click()
        expect(outsider.locator('[data-check=other-eq]')).to_be_visible(); expect(outsider.locator('[data-check=eq]')).to_have_count(0)
        status,work=request(outsider,dict(action='workspace',country_code='TW')); assert status==200 and not work['records'] and not work['forms']
        assert request(outsider,dict(action='workspace',country_code='MX'))[0]==403
        assert request(outsider,dict(action='record_approve',country_code='TW',id=online_id,approve=False))[0]==403
        forged=dict(action='record_save',country_code='TW',equipment_id='eq',form_id='daily',form_updated_at='v1',inspector_name='outsider',shift='day',is_draft=False,answers=[dict(value='normal',note='',photo='')])
        assert request(outsider,forged)[0]==403
        supervisor.locator('#localCountry').select_option('MX'); expect(supervisor.locator('[data-check=mx-eq]')).to_be_visible(); expect(supervisor.locator('[data-check=eq]')).to_have_count(0)
        status,work=request(supervisor,dict(action='workspace',country_code='MX')); assert status==200 and not work['records']
        assert request(supervisor,dict(action='record_approve',country_code='MX',id=online_id,approve=False))[0]==403
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn, conn:
            conn.execute("update accounts set auth_version=auth_version+1 where code='other-user'")
        assert request(outsider,dict(action='workspace',country_code='TW'))[0]==401
        assert request(outsider,dict(action='scale_get',country_code='MX',department_id='mx-dept',month='2024-02'))[0]==401
        field_page.locator('[data-view=scale]').click(); expect(field_page.locator('#scMonth')).to_be_visible()
        field_page.locator('#scMonth').fill('2024-02'); expect(field_page.locator('#scSave')).to_be_enabled()
        field_page.locator('[data-sc-header=weightId]').fill('TEST-WEIGHT')
        field_page.locator('[data-sc-number="0"]').fill('SCALE-A'); field_page.locator('[data-sc-number="1"]').fill('SCALE-B')
        field_page.locator('[data-sc-value="0:29"]').fill('1.990'); field_page.locator('[data-sc-inspector="0:29"]').fill('Scale operator')
        field_page.locator('[data-sc-value="1:29"]').fill('X'); field_page.locator('[data-sc-inspector="1:29"]').fill('Scale operator')
        field_page.locator('[data-sc-header=notes]').fill('Test repair note'); field_page.locator('[data-sc-header=supervisor]').fill('Test supervisor')
        field_page.locator('#scSave').click(); expect(field_page.locator('#scMessage')).to_contain_text('Saved')
        assert request(field_page,dict(action='scale_get',country_code='TW',department_id='other-dept',month='2024-02'))[0]==403
        status, result=request(field_page,dict(action='scale_get',country_code='TW',department_id='dept',month='2024-02'))
        document=result['record']['document']; assert status==200 and result['record']['revision']==1 and document['rows'][1]['days']['29']['value']=='X'
        dangerous=dict(action='scale_save',country_code='TW',department_id='dept',month='2024-02',revision=0,document=document)
        assert request(field_page,dangerous)[0]==409
        dangerous['revision']=1; document['rows'][0]['days']['30']=dict(value='1.997',inspector='Scale operator')
        assert request(field_page,dangerous)[0]==400
        field_page.locator('#scMonth').fill('2024-03'); expect(field_page.locator('[data-sc-number="0"]')).to_have_value('SCALE-A')
        expect(field_page.locator('[data-sc-value="0:29"]')).to_have_value(''); expect(field_page.locator('[data-sc-inspector="0:29"]')).to_have_value('')
        expect(field_page.locator('[data-sc-header=notes]')).to_have_value(''); expect(field_page.locator('[data-sc-header=supervisor]')).to_have_value('')
        proc.terminate(); proc.wait(); proc=start(); field_page.evaluate('localStorage.clear()'); sign_in_as(field_page,'operator')
        field_page.locator('[data-view=scale]').click(); field_page.locator('#scMonth').fill('2024-02'); expect(field_page.locator('[data-sc-value="0:29"]')).to_have_value('1.990')
        expect(field_page.locator('td.sc-abnormal [data-sc-value="0:29"]')).to_be_visible(); expect(field_page.locator('[data-sc-value="1:29"]')).to_have_value('X')
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn:
            assert conn.execute("select count(*),max(revision) from scale_audit").fetchone()==(1,1)
        print('PASS: original scale form, readings and limits, copy-forward without readings, stale/invalid save denial, restart and audit')
        # Same original monthly form, cached month, closed tab, then automatic sync.
        field.set_offline(True); field_page.locator('[data-sc-header=notes]').fill('Scale note queued offline')
        field_page.locator('#scSave').click(); expect(field_page.locator('#scMessage')).to_contain_text('Queued on this device')
        expect(field_page.locator('#scSave')).to_be_disabled()
        field_page.close(); field_page=field.new_page(); field_page.goto(url)
        field_page.locator('[data-view=scale]').click(); field_page.locator('#scMonth').fill('2024-02')
        expect(field_page.locator('[data-sc-header=notes]')).to_have_value('Scale note queued offline'); expect(field_page.locator('#scSave')).to_be_disabled()
        field.set_offline(False)
        queued_scale=field_page.locator('#localQueue details').filter(has_text='QR705-01')
        expect(queued_scale).to_have_count(0); expect(field_page.locator('#scSave')).to_be_enabled()
        _, saved=request(field_page,dict(action='scale_get',country_code='TW',department_id='dept',month='2024-02'))
        assert saved['record']['revision']==2 and saved['record']['document']['notes']=='Scale note queued offline'
        # Conflict with a second signed-in browser editing the same month.
        competitor=browser.new_page(); sign_in_as(competitor,'operator')
        field.set_offline(True); field_page.locator('[data-sc-header=notes]').fill('Conflicting offline scale note')
        field_page.locator('#scSave').click(); expect(field_page.locator('#scSave')).to_be_disabled()
        winner=saved['record']['document']; winner['notes']='Keep the server revision'
        response=request(competitor,dict(action='scale_save',country_code='TW',department_id='dept',month='2024-02',revision=2,document=winner))
        assert response[0]==200 and response[1]['record']['revision']==3
        field.set_offline(False); expect(queued_scale.locator('summary')).to_contain_text('Needs review')
        queued_scale.locator('summary').click(); expect(queued_scale.locator('ol')).to_contain_text('Conflicting offline scale note')
        expect(field_page.locator('[data-sc-header=notes]')).to_have_value('Keep the server revision')
        field_page.evaluate("window.print=()=>{document.documentElement.dataset.printTriggered=String(document.body.classList.contains('printing-scale'));}")
        field_page.locator('#scPrint').click(); expect(field_page.locator('html')).to_have_attribute('data-print-triggered','true')
        field_page.evaluate("document.body.classList.add('printing-scale')"); field_page.emulate_media(media='print')
        expect(field_page.locator('#localQueue')).to_be_hidden(); expect(field_page.locator('.sc-paper')).to_be_visible()
        expect(field_page.locator('#scSave')).to_be_hidden(); assert field_page.pdf(prefer_css_page_size=True).startswith(b'%PDF-')
        field_page.emulate_media(media='screen'); field_page.evaluate("document.body.classList.remove('printing-scale')")
        competitor.close()
        print('PASS: scale offline tab restart, auto-sync and conflict retention, original print button and Chromium PDF generation')
        # Original Cadre page: save an issue, then record and confirm the improvement.
        cadre_page=browser.new_page(); sign_in_as(cadre_page,'supervisor')
        cadre_page.locator('[data-view=cadreManage]').click(); expect(cadre_page.locator('#cadreMode')).to_be_visible()
        cadre_page.locator('#cadreMonth').fill('2024-03'); expect(cadre_page.locator('.cadre-paper')).to_be_visible()
        cadre_page.locator('#cadreMode').click(); cadre_page.locator('[data-cadre-day="1"][data-cadre-item="0"]').click()
        expect(cadre_page.locator('[name=result0]')).to_be_visible()
        cadre_page.locator('[name=duty]').fill('Cadre duty'); cadre_page.locator('#cadreFillNormal').click()
        cadre_page.locator('[name=result0]').select_option('\u2216'); cadre_page.locator('#cadreSave').click(); expect(cadre_page.locator('.cadre-modal')).to_have_count(0)
        read_cadre=lambda: request(cadre_page,dict(action='cadre_month',country_code='TW',department_id='dept',month='2024-03'))
        status, data_cadre=read_cadre(); assert status==200 and len(data_cadre['records'])==1
        previous=data_cadre['records'][0]; assert previous['results'][0]['value']=='\u2216' and previous['revision']==1
        cadre_page.locator('[data-cadre-day="1"][data-cadre-item="0"]').click(); cadre_page.locator('[name=result0]').select_option('\u03a6')
        cadre_page.locator('[name=supervisor]').fill('Cadre supervisor'); cadre_page.locator('[name=confirmed]').check()
        cadre_page.locator('#cadreSave').click(); expect(cadre_page.locator('.cadre-modal')).to_have_count(0)
        _, data_cadre=read_cadre(); confirmed=data_cadre['records'][0]; assert confirmed['confirmed_at'] and confirmed['revision']==2 and confirmed['results'][0]['value']=='\u03a6'
        fresh=dict(action='cadre_save',country_code='TW',department_id='dept',inspection_date='2024-03-02',revision=0,results=confirmed['results'],duty_name='Cadre duty',supervisor_name='',confirmed=False,template_version='QR18-13-D-monthly-v1',template_revision=0)
        assert request(cadre_page,fresh)[1]['error']=='improvement_requires_issue'
        assert request(field_page,fresh)[0]==403
        original_items=confirmed['template_snapshot']; newer=json.loads(json.dumps(original_items)); newer[0]['name']['zh']='Replacement prompt'
        revised=request(cadre_page,dict(action='cadre_template_save',country_code='TW',department_id='dept',month='2024-03',revision=0,items=newer)); assert revised[0]==200
        _, data_cadre=read_cadre(); assert data_cadre['template']['revision']==1 and data_cadre['records'][0]['template_snapshot']==original_items
        assert request(cadre_page,fresh)[1]['error']=='record_changed'
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn:
            assert conn.execute("select count(*) from cadre_audit").fetchone()==(3,)
        batch_admin=browser.new_page(); sign_in_as(batch_admin,'test-admin')
        results=[dict(id=item['id'],value=('', 'N/A')[i==0],note='Keep exception' if i==0 else '') for i,item in enumerate(newer)]
        fresh=dict(fresh,revision=0,template_revision=1,results=results,duty_name='Original duty')
        assert request(batch_admin,fresh)[0]==200
        issue=dict(fresh,inspection_date='2024-03-03',results=[dict(item) for item in results]); issue['results'][0]['value']='\u2216'
        assert request(batch_admin,issue)[0]==200
        bulk=dict(action='cadre_bulk_list',country_code='TW',department_id='dept',start='2024-03-01',end='2024-03-03',mode='entry')
        response=request(batch_admin,bulk); assert response[0]==200 and [r['eligible'] for r in response[1]['records']]==[False,True,False]
        assert request(cadre_page,bulk)[0]==403
        assert request(batch_admin,dict(action='cadre_bulk_entry',country_code='TW',department_id='dept',inspection_date='2024-03-02',revision=0,template_revision=1,duty_name='Replacement',inspection_confirmed=True))[0]==409
        def batch_preview(tab,mode):
            tab.locator('[data-view=cadreBulk]').click()
            if mode=='review': tab.locator('#cbReviewTab').click()
            tab.locator('#cbDept').select_option('dept'); tab.locator('#cbStart').fill('2024-03-01'); tab.locator('#cbEnd').fill('2024-03-03')
            tab.locator('#cbLoad').click(); expect(tab.locator('[data-cb-row]')).to_have_count(3)
            expect(tab.locator('[data-cb-row]').nth(0)).to_be_disabled(); expect(tab.locator('[data-cb-row]').nth(1)).to_be_checked(); expect(tab.locator('[data-cb-row]').nth(2)).to_be_disabled()
        def batch_submit(tab,name):
            tab.locator('#cbName').fill(name); tab.locator('#cbChecked').check(); tab.locator('#cbSubmit').click()
            expect(tab.locator('#cbStatus')).to_contain_text('1 / 0 / 0')
        batch_preview(batch_admin,'entry'); batch_submit(batch_admin,'Replacement')
        _, current=read_cadre(); record=current['records'][1]
        assert record['duty_name']=='Original duty' and record['results'][0]['value']=='N/A' and record['results'][0]['note']=='Keep exception'
        assert all(r['value']=='V' for r in record['results'][1:]) and not record['confirmed_at']
        batch_preview(cadre_page,'review'); batch_submit(cadre_page,'Batch reviewer')
        _, current=read_cadre(); assert current['records'][1]['supervisor_name']=='Batch reviewer' and current['records'][1]['confirmed_at']
        assert current['records'][2]['results'][0]['value']=='\u2216' and not current['records'][2]['confirmed_at']
        cadre_device=browser.new_context(service_workers='allow'); cadre_offline=cadre_device.new_page()
        sign_in_as(cadre_offline,'supervisor'); cadre_offline.wait_for_function('() => navigator.serviceWorker.controller !== null')
        cadre_offline.locator('[data-view=cadreManage]').click(); cadre_offline.locator('#cadreMonth').fill('2024-03'); expect(cadre_offline.locator('.cadre-paper')).to_be_visible()
        cadre_offline.locator('#cadreMode').click(); cadre_device.set_offline(True)
        cadre_offline.locator('[data-cadre-day="4"][data-cadre-item="0"]').click(); cadre_offline.locator('[name=duty]').fill('Offline cadre duty')
        cadre_offline.locator('#cadreFillNormal').click(); cadre_offline.locator('[name=note0]').fill('Keep offline cadre note')
        cadre_offline.locator('#cadreSave').click(); expect(cadre_offline.locator('.cadre-modal')).to_have_count(0)
        cadre_offline.close(); cadre_offline=cadre_device.new_page(); cadre_offline.goto(url)
        expect(cadre_offline.locator('#localQueue details')).to_have_count(1); cadre_offline.locator('#localQueue summary').click(); expect(cadre_offline.locator('#localQueue ol')).to_contain_text('Keep offline cadre note')
        cadre_device.set_offline(False); expect(cadre_offline.locator('#localQueue details')).to_have_count(0)
        _, current=read_cadre(); assert current['records'][3]['duty_name']=='Offline cadre duty' and current['records'][3]['revision']==1
        batch_local=browser.new_context(service_workers='allow'); batch_offline=batch_local.new_page(); sign_in_as(batch_offline,'test-admin')
        batch_offline.wait_for_function('() => navigator.serviceWorker.controller !== null'); batch_offline.locator('[data-view=cadreBulk]').click()
        batch_offline.locator('#cbDept').select_option('dept'); batch_offline.locator('#cbStart').fill('2024-03-05'); batch_offline.locator('#cbEnd').fill('2024-03-06')
        batch_offline.locator('#cbLoad').click(); expect(batch_offline.locator('[data-cb-row]')).to_have_count(2)
        batch_local.set_offline(True); batch_offline.locator('#cbName').fill('Batch offline duty'); batch_offline.locator('#cbChecked').check(); batch_offline.locator('#cbSubmit').click()
        expect(batch_offline.locator('#cbStatus')).to_contain_text('Queued on this device: 2')
        ahead=dict(fresh,inspection_date='2024-03-06',results=[dict(item) for item in results],duty_name='Server wins')
        assert request(batch_admin,ahead)[0]==200
        batch_local.set_offline(False); expect(batch_offline.locator('#localQueue details')).to_have_count(1)
        expect(batch_offline.locator('#localQueue summary')).to_contain_text('Needs review'); batch_offline.locator('#localQueue summary').click()
        expect(batch_offline.locator('#localQueue ol')).to_contain_text('Batch offline duty')
        _, current=read_cadre(); indexed={r['inspection_date']:r for r in current['records']}
        assert indexed['2024-03-05']['duty_name']=='Batch offline duty' and indexed['2024-03-06']['duty_name']=='Server wins'
        assert indexed['2024-03-05']['revision']==indexed['2024-03-06']['revision']==1
        cadre_offline.locator('[data-view=cadreBulk]').click(); cadre_offline.locator('#cbDept').select_option('dept')
        cadre_offline.locator('#cbStart').fill('2024-03-05'); cadre_offline.locator('#cbEnd').fill('2024-03-05'); cadre_offline.locator('#cbLoad').click()
        expect(cadre_offline.locator('[data-cb-row]')).to_be_checked(); cadre_device.set_offline(True)
        cadre_offline.locator('#cbName').fill('Queued reviewer'); cadre_offline.locator('#cbChecked').check(); cadre_offline.locator('#cbSubmit').click()
        expect(cadre_offline.locator('#cbStatus')).to_contain_text('Queued on this device: 1')
        _, current=read_cadre(); assert not next(r for r in current['records'] if r['inspection_date']=='2024-03-05')['confirmed_at']
        cadre_device.set_offline(False); expect(cadre_offline.locator('#localQueue details')).to_have_count(0)
        _, current=read_cadre(); approved=next(r for r in current['records'] if r['inspection_date']=='2024-03-05'); assert approved['confirmed_at'] and approved['supervisor_name']=='Queued reviewer'
        cadre_device.close(); batch_local.close()
        print('PASS: Cadre queued daily save survives offline tab close, bulk sync keeps successful row, concurrent row conflict remains visible')
        batch_admin.close()
        print('PASS: original Cadre bulk entry and review, blank-only fill, preserved duty, stale revision rejection, unresolved and signed rows excluded')
        cadre_page.locator('[data-view=cadreManage]').click(); expect(cadre_page.locator('.cadre-paper')).to_be_visible()
        cadre_page.evaluate("window.print=()=>{document.documentElement.dataset.printTriggered=String(document.body.classList.contains('printing-cadre'));}")
        cadre_page.locator('#cadrePrint').click(); expect(cadre_page.locator('html')).to_have_attribute('data-print-triggered','true')
        cadre_page.evaluate("document.body.classList.add('printing-cadre')"); cadre_page.emulate_media(media='print')
        expect(cadre_page.locator('.cadre-paper')).to_be_visible(); expect(cadre_page.locator('.cadre-toolbar').first).to_be_hidden()
        assert cadre_page.pdf(prefer_css_page_size=True).startswith(b'%PDF-')
        print('PASS: Cadre monthly print button and Chromium PDF generation')
        cadre_page.close()
        print('PASS: original cadre monthly form, issue-to-improved confirmation, authorization, and template snapshot persistence')
        fire_test=browser.new_page(); sign_in_as(fire_test,'supervisor')
        def fire(body, tab=fire_test): return request(tab,dict(country_code='TW',**body))
        fire_rows=[dict(day=i,fire_use='O',electrical_wiring='V',cigarette='O',shutdown_fire='O',combustibles='O',note='') for i in range(1,30)]
        daily_record=dict(id=str(uuid4()),department_id='dept',inspection_month='2024-02',responsible_area='Test fire zone',implementer_name='Test implementer',entries=fire_rows,status='draft')
        def update_fire(action, doc, tab=fire_test, **extra): return fire(dict(action=action,record=doc,**extra),tab)
        assert update_fire('fire_daily_save',dict(daily_record,entries=fire_rows[:-1]))[0]==400
        status,result=update_fire('fire_daily_save',daily_record); assert status==200
        stored=result['record']; daily_record.update(status='submitted',updated_at=stored['updated_at'])
        incomplete=dict(daily_record,entries=[dict(r) for r in fire_rows]); incomplete['entries'][28]['fire_use']=''
        status,result=update_fire('fire_daily_save',incomplete); assert (status,result['error'])==(400,'fire_daily_incomplete')
        key=str(uuid4()); status,result=update_fire('fire_daily_save',daily_record,client_request_id=key); assert status==200; daily_sent=result['record']
        assert update_fire('fire_daily_save',daily_record,client_request_id=key)==[200,result]
        assert update_fire('fire_daily_save',dict(daily_record,implementer_name='Changed replay'),client_request_id=key)[0]==409
        assert update_fire('fire_daily_save',dict(daily_record,updated_at=daily_sent['updated_at']))[1]['error']=='fire_daily_locked'
        review=dict(action='fire_daily_review',id=daily_sent['id'],updated_at=daily_sent['updated_at'],manager_name='Manager one',manager_signature='Test signature',manager_disposition='Test correction',decision='return')
        status,result=fire(review); assert status==200 and result['record']['status']=='draft'
        assert fire(review)[0]==409
        status,result=update_fire('fire_daily_save',dict(daily_record,updated_at=result['record']['updated_at'])); assert status==200 and result['record']['manager_disposition']=='Test correction'
        status,result=fire(dict(review,decision='confirm',updated_at=result['record']['updated_at'])); assert status==200 and result['record']['status']=='confirmed'
        attachment=dict(id=str(uuid4()),form_type=2,department_id='dept',inspection_date='2024-02-29',responsible_area='Test fire zone',implementer_name='Test inspector',entries=[dict(item=i,status='NA' if i==1 else 'V',note='Private attachment note') for i in range(1,10)],status='submitted',situation_report='Private report')
        assert update_fire('fire_attachment_save',dict(attachment,inspection_date='2023-02-29'))[0]==400
        status,result=update_fire('fire_attachment_save',attachment); assert status==200; attached2=result['record']
        status,result=update_fire('fire_attachment_save',dict(attachment,id=str(uuid4()),form_type=3)); assert status==200; attached3=result['record']
        assert attached2['id']!=attached3['id']
        assert update_fire('fire_attachment_save',dict(attachment,id=str(uuid4())))[1]['error']=='fire_attachment_exists'
        for record in (attached2,attached3):
            action=dict(review,action='fire_attachment_review',form_type=record['form_type'],id=record['id'],updated_at=record['updated_at'],decision='confirm')
            assert fire(action,field_page)[0]==403
            assert fire(action)[0]==200
        exact_daily=fire(dict(action='fire_daily_list',id=daily_sent['id'])); assert exact_daily[0]==200 and [x['id'] for x in exact_daily[1]['records']]==[daily_sent['id']]
        status,result=fire(dict(action='fire_approval_history')); assert status==200 and {r['form_type'] for r in result['records']}=={1,2,3}
        status,result=fire(dict(action='fire_attachment_dashboard_list',form_type=2,month='2024-02'),field_page)
        assert status==200 and len(result['records'])==1 and result['records'][0]['entries'][0]=={'status':'NA'}
        assert not ({'implementer_name','manager_signature','situation_report'} & result['records'][0].keys())
        assert request(fire_test,dict(action='fire_attachment_review',country_code='MX',form_type=2,id=attached2['id'],updated_at=attached2['updated_at'],decision='return'))[0]==403
        with closing(sqlite3.connect(Path(tmp)/'inspection-test.sqlite3')) as conn:
            assert conn.execute('select count(*) from fire_records').fetchone()==(3,)
            assert conn.execute('select count(*) from fire_audit').fetchone()==(9,)
        print('PASS: Rust fire lifecycle, real leap calendar, replay, return and resubmit, type isolation, safe dashboard summary and confirmed history')
        def print_fire(tab, selector, appendix):
            tab.evaluate('window.print=()=>{}'); tab.locator(selector).click()
            tab.emulate_media(media='print')
            expect(tab.locator('#firePrintSheet')).to_be_visible()
            expect(tab.locator('#firePrintSheet header > span')).to_contain_text(str(appendix))
            expect(tab.locator('#firePrintSheet')).to_contain_text('Browser fire area')
            expect(tab.locator('#localQueue')).to_be_hidden()
            assert tab.pdf(prefer_css_page_size=True).startswith(b'%PDF-')
            tab.emulate_media(media='screen'); tab.evaluate("window.dispatchEvent(new Event('afterprint'))")
        fire_test.locator('[data-view=fireDaily]').click(); expect(fire_test.locator('#fireNew')).to_be_enabled()
        fire_test.locator('#fireMonthFilter').fill('2024-02'); fire_test.locator('#fireNew').click()
        expect(fire_test.locator('[data-fire-day="29"]')).to_have_count(5)
        fire_test.locator('#fireArea').fill('Browser fire area'); fire_test.locator('#fireImplementer').fill('Browser fire inspector')
        fire_test.locator('#fireQuickComplete').click(); fire_test.locator('#fireSubmit').click(); expect(fire_test.locator('#fireConfirm')).to_be_visible()
        fire_test.locator('#fireManagerName').fill('Browser fire reviewer'); fire_test.locator('#fireDisposition').fill('Reviewed'); fire_test.locator('#fireSignature').fill('Test signature')
        fire_test.locator('#fireConfirm').click(); expect(fire_test.locator('#fireConfirm')).to_have_count(0)
        print_fire(fire_test,'#firePrint',1)
        for n in (2,3):
            fire_test.locator(f'[data-fire-form-tab="{n}"]').click(); expect(fire_test.locator('#fireAttachmentNew')).to_be_enabled()
            fire_test.locator('#fireAttachmentDateFilter').fill('2024-02-29'); fire_test.locator('#fireAttachmentNew').click()
            expect(fire_test.locator('[data-attachment-status]')).to_have_count(9)
            fire_test.locator('#fireAttachmentArea').fill('Browser fire area'); fire_test.locator('#fireAttachmentImplementer').fill('Browser fire inspector')
            fire_test.locator('#fireAttachmentQuick').click(); fire_test.locator('[data-attachment-status="0"]').select_option('NA')
            fire_test.locator('#fireAttachmentSubmit').click(); expect(fire_test.locator('#fireAttachmentConfirm')).to_be_visible()
            fire_test.locator('#fireAttachmentManagerName').fill('Browser fire reviewer'); fire_test.locator('#fireAttachmentDisposition').fill('Reviewed'); fire_test.locator('#fireAttachmentSignature').fill('Test signature')
            fire_test.locator('#fireAttachmentConfirm').click(); expect(fire_test.locator('#fireAttachmentConfirm')).to_have_count(0)
            print_fire(fire_test,'#fireAttachmentPrint',n)
        fire_test.locator('[data-fire-form-tab="4"]').click(); expect(fire_test.locator('[data-fire-history-open]')).to_have_count(6)
        fire_test.locator('[data-fire-history-open]').first.click(); expect(fire_test.locator('#fireAttachmentPrint')).to_be_visible()
        off_fire=browser.new_context(service_workers='allow'); of=off_fire.new_page(); sign_in_as(of,'supervisor')
        of.wait_for_function('() => navigator.serviceWorker.controller !== null')
        of.locator('[data-view=fireDaily]').click(); expect(of.locator('#fireNew')).to_be_enabled()
        of.locator('#fireMonthFilter').fill('2024-02'); of.locator('#fireNew').click()
        off_fire.set_offline(True)
        of.locator('#fireArea').fill('Offline fire area'); of.locator('#fireImplementer').fill('Offline fire inspector')
        of.locator('#fireDraftSave').click(); expect(of.locator('#localQueue details')).to_have_count(1)
        expect(of.locator('#toast')).to_contain_text('Queued on this device')
        of.close(); of=off_fire.new_page(); of.goto(url,wait_until='domcontentloaded'); expect(of.locator('#localQueue details')).to_have_count(1)
        of.locator('#localQueue summary').click(); expect(of.locator('#localQueue ol')).to_contain_text('Offline fire inspector')
        off_fire.set_offline(False); expect(of.locator('#localQueue details')).to_have_count(0)
        assert any(r['responsible_area']=='Offline fire area' and r['status']=='draft' for r in fire(dict(action='fire_daily_list'))[1]['records'])
        # Attachment 2 pending manager review; a separate browser changes the same submitted revision first.
        race=dict(attachment,id=str(uuid4()),inspection_date='2024-02-28',responsible_area='Offline review area')
        status,result=update_fire('fire_attachment_save',race); assert status==200; race=result['record']
        of.locator('[data-view=fireDaily]').click(); of.locator('[data-fire-form-tab="2"]').click()
        of.locator('#fireAttachmentDateFilter').fill('2024-02-28'); of.get_by_text('Offline review area',exact=True).locator('..').locator('button').click()
        expect(of.locator('#fireAttachmentConfirm')).to_be_visible(); off_fire.set_offline(True)
        of.locator('#fireAttachmentManagerName').fill('Offline attempt'); of.locator('#fireAttachmentDisposition').fill('Keep this review'); of.locator('#fireAttachmentSignature').fill('Offline signature')
        of.locator('#fireAttachmentConfirm').click(); expect(of.locator('#localQueue details')).to_have_count(1)
        server_review=dict(review,action='fire_attachment_review',id=race['id'],form_type=2,updated_at=race['updated_at'],decision='confirm',manager_name='Authoritative reviewer')
        assert fire(server_review)[0]==200
        off_fire.set_offline(False); expect(of.locator('#localQueue summary')).to_contain_text('Needs review'); of.locator('#localQueue summary').click()
        expect(of.locator('#localQueue ol')).to_contain_text('Keep this review')
        actual=fire(dict(action='fire_attachment_list',form_type=2,id=race['id']))[1]['records'][0]; assert actual['manager_name']=='Authoritative reviewer'
        off_fire.close()
        print('PASS: Fire offline draft survives closed tab, queued review conflict remains local, and all three original print outputs generate PDF')
        run_fire_batch(fire_test, Path(tmp)/'inspection-test.sqlite3')
        fire_test.close()
        print('PASS: original monthly daily fire and fire attachment 2/3 browser forms, nine-item check and approval history links')
        outsider.close()
        print('PASS: country switching, department-restricted workspace/records/photos, direct mutation denial, password-version session invalidation')
        field.close(); supervisor.close()
        print('PASS: real Chrome context offline, cached shell after closing tab, draft with photo, automatic recovery, approved record preserved and conflict retained')
        browser.close(); print('PASS: Chrome draft reload, lost-response retry without duplicate photo, same-shift multi-equipment and multi-answer submit, form-version history, photo, role denial, approval, conflict, restart, authenticated photo read; zero external requests')
    finally:
        proc.terminate(); proc.wait()


