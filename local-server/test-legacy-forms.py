"""Exercise the packaged legacy import with generated records and real Chrome."""
import base64
import copy
import hashlib
import json
import os
import re
from pathlib import Path
import secrets
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
from contextlib import closing
from urllib.error import URLError
from urllib.request import urlopen
from uuid import UUID, uuid4
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from playwright.sync_api import expect, sync_playwright

exe = Path(sys.argv[1]).resolve(strict=True)
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    data = root / 'data'
    db = data / 'inspection-test.sqlite3'
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        port = sock.getsockname()[1]
    url = f'http://127.0.0.1:{port}'
    passwords = {r: secrets.token_urlsafe(18) for r in ('operator', 'supervisor', 'admin')}
    env = dict(os.environ, NES_TEST_DATA=str(data), NES_TEST_PORT=str(port),
               **{f'NES_{r.upper()}_PASSWORD': p for r, p in passwords.items()})

    def start():
        proc = subprocess.Popen([exe], env=env, cwd=exe.parent)
        for _ in range(200):
            if proc.poll() is not None:
                raise AssertionError('service exited')
            try:
                with urlopen(url, timeout=.4):
                    return proc
            except (URLError, TimeoutError):
                time.sleep(.1)
        proc.terminate(); proc.wait()
        raise AssertionError('startup timed out')

    old_dept, maker, signer = (str(uuid4()) for _ in range(3))
    record_ids = [str(uuid4()) for _ in range(3)]
    old_eq, old_form, inspection_id, rejected_id, draft_id = (str(uuid4()) for _ in range(5))
    catalog_dept, old_group, maintenance_form = (str(uuid4()) for _ in range(3))
    mapping = dict(country_code='TW', departments={old_dept: 'dept'}, accounts={maker: 'operator', signer: 'supervisor'})
    map_path = root / 'mapping.json'
    map_path.write_text(json.dumps(mapping), encoding='utf-8')
    export = root / 'export.json'
    stamp = '2024-02-29T16:32:17.431+08:00'
    base = dict(country_code='TW', department_id=old_dept, updated_by=signer, updated_at=stamp)
    scale = dict(base, month='2024-02-01', revision=7, document=dict(weightId='QA LEGACY standard', minimum='4.8', maximum='5.2',
                 rows=[dict(number='QA LEGACY SCALE', days={'29': dict(value='5.012', inspector='Legacy inspector')})]))
    signed = dict(base, created_by=maker, created_at='2024-02-01T09:00:00Z', confirmed_at=stamp,
                  manager_name='Legacy QA approver', manager_signature='Original Legacy QA signature',
                  manager_disposition='Original Legacy QA disposition', status='confirmed', implementer_name='Legacy QA inspector')
    fire_daily = dict(signed, id=record_ids[0], inspection_month='2024-02-01', responsible_area='QA legacy fire daily area',
                      entries=[dict(day=i, fire_use='O', electrical_wiring='V', cigarette='O', shutdown_fire='O', combustibles='O', note='Original daily note') for i in range(1,30)])
    attachments = [dict(signed, id=record_ids[i-1], inspection_date='2024-02-29', form_type=i, responsible_area=f'QA legacy fire attachment {i} area',
                        owner_signature=f'Original owner {i}',
                        entries=[dict(item=j,status='NA',note=f'Original item {j}') for j in range(1,10)]) for i in (2,3)]
    png='iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jKXcAAAAASUVORK5CYII='
    first_photo=base64.b64decode(png)
    second_photo=first_photo+b'other legacy bytes'
    def uri(raw): return 'data:image/png;base64,'+base64.b64encode(raw).decode()
    daily=dict(id=inspection_id,country_code='TW',equipment_id=old_eq,form_id=old_form,operator_account_id=maker,
               inspector_name='Legacy equipment inspector',inspection_date='2024-02-28',shift='day',
               inspected_at='2024-02-29T14:12:06.002+08:00',recorded_at='2024-02-29T14:12:07.003+08:00',
               overall_status='abnormal',approval_status='approved',is_draft=False,is_backfill=True,backfill_reason='Original late report reason',
               reviewed_by=signer,reviewer_name='Original daily reviewer',review_note='Original daily decision',reviewed_at=stamp,
               answers=[dict(item=dict(name=dict(zh='舊題目一',en='Historic question one'),standard=dict(zh='舊標準')),value='maintenance',note='Legacy repair note',photo=uri(first_photo)),
                        dict(item=dict(name=dict(zh='舊題目二',en='Historic question two')),value='normal',note='',photo=uri(second_photo))])
    rejected=dict(daily,id=rejected_id,approval_status='rejected',review_note='Original rejection')
    draft=dict(daily,id=draft_id,shift='night',approval_status='pending',reviewed_by=None,reviewer_name=None,review_note=None,reviewed_at=None,is_draft=True,overall_status='draft')
    def catalog_doc(id, **fields): return dict(id=id,country_code='TW',**fields)
    dept=catalog_doc(catalog_dept, name_zh='舊站機修部', name_en='Legacy Machinery Dept', in_equipment_directory=True, is_active=True)
    group=catalog_doc(old_group, name_zh='舊站風機組', name_en='Legacy Fan Team', department_id=catalog_dept, group_code='FANS',is_active=True)
    equip=catalog_doc(old_eq, equipment_code='LEGACY-FAN-17', department_id=catalog_dept, equipment_group_id=old_group,
                      name_zh='舊站風機', name_en='Legacy Workshop Fan', status='active', machine_no='FAN-17', property_no='PROP-17',
                      created_at='2024-01-03T06:00:00Z',updated_at='2024-02-10T06:00:00Z',archived_at=None)
    current_items=[dict(name=dict(zh='新的現行題目'),standard=dict(zh='新標準'),method=dict(zh='目視'),cycle=dict(zh='每日'))]
    def form(id,kind): return catalog_doc(id,kind=kind,department=dept['name_zh'],equipment_group=group['name_zh'],equipment_name=equip['name_zh'],
                        machine_no=equip['machine_no'],form_name=f'legacy-{kind}.xlsx',source_sheet='Sheet1',updated_at='2024-02-12T09:00:00+08:00',items=current_items)
    forms=[form(old_form,'daily'),form(maintenance_form,'maintenance')]
    assignments=[dict(country_code='TW',equipment_id=old_eq,form_id=f['id'],kind=f['kind'],assigned_at='2024-02-12T10:00:00+08:00',
                      assigned_by=signer,assignment_source='account') for f in forms]
    maintenance_id=str(uuid4())
    maintenance=catalog_doc(maintenance_id,equipment_id=old_eq,form_id=maintenance_form,form_name='QR18-04-B legacy',
        year=2024,status='confirmed',performer_name='Legacy maintenance operator',created_by=maker,updated_by=signer,
        created_at='2024-02-15T09:00:00+08:00',updated_at=stamp,confirmed_at=stamp,
        rows=[dict(item_index=0,item=dict(name=dict(zh='歷史保養項目'),cycle=dict(zh='每月')),cycle_code='M',cycle_text='Every month',
                   planned_start='2024-02-01',planned_end='2024-02-29',completed_date='2024-02-27',note='Original maintenance evidence')])
    shared_photo, historic_photo, deferred_photo = (str(uuid4()) for _ in range(3))
    current_items[0]['reference_photo_id']=shared_photo  # The same object is used by two forms.
    daily['answers'][0]['item']['reference_photo_id']=historic_photo
    photo_dir=root/'objects'
    (photo_dir/maker).mkdir(parents=True)
    def object_path(photo): return maker+'/'+photo+'.png'
    for ref in [shared_photo,historic_photo]: (photo_dir/object_path(ref)).write_bytes(first_photo)
    photos=[catalog_doc(ref,uploaded_by=maker,object_path=object_path(ref),mime_type='image/png',size_bytes=len(first_photo),
                        original_name='source.png',created_at=stamp) for ref in [shared_photo,historic_photo,deferred_photo]]
    old_cadre_id=str(uuid4())
    cadre_template=dict(base,month_date='2024-02-01',revision=9,items=[dict(id=1,name=dict(zh='現行幹部題目'),standard=dict(zh='現行判定'))])
    cadre_record=dict(base,id=old_cadre_id,inspection_date='2024-02-08',revision=6,duty_name='Legacy cadre duty',
                      supervisor_name='Legacy cadre supervisor',confirmed_at=stamp,template_version='QR18-13-D-monthly-v1',
                      template_snapshot=[dict(id=1,name=dict(zh='歷史幹部題目'),standard=dict(zh='歷史判定'))],
                      results=[dict(id=1,value='Φ',note='Legacy confirmed improvement')])
    current_map, old_map, env_id=(str(uuid4()) for _ in range(3))
    for ref in [current_map,old_map]:
        (photo_dir/object_path(ref)).write_bytes(first_photo)
        photos.append(catalog_doc(ref,uploaded_by=maker,object_path=object_path(ref),mime_type='image/png',size_bytes=len(first_photo),original_name='factory.png',created_at=stamp))
    def env_items(label): return [dict(id='one',area_no='1',area=dict(zh=label),content={},frequency={},cleaning_time={},responsible={},note={})]
    env_defaults=dict(country_code='TW',source_sheet='original-plan',source_filename='factory.xlsx',items=env_items('Default factory area'))
    env_source=dict(country_code='TW',source_key='original-plan',source_filename='factory.xlsx', items=env_items('Imported layout area'),
                    layout=dict(title='Legacy factory layout', department_id=catalog_dept, widths=[4000,7400,6100,6100,6100,6100,5800,5700],merges=[]))
    env_template=dict(base,department_id=catalog_dept, revision=3,source_key='original-plan',source_map_enabled=False,
                      items=env_items('Current factory area'), map_photo_id=current_map)
    env_record=dict(base,id=env_id,department_id=catalog_dept,inspection_date='2024-02-12',revision=7,template_revision=2,
                    template_snapshot=env_items('Historical factory area'),source_key_snapshot='original-plan',source_map_enabled=False,
                    results=[dict(value='△',note='Legacy checked issue')],inspector='Legacy environment inspector',map_photo_id=old_map,
                    confirmed_at=stamp,confirmed_by=signer)
    crane_eq, crane_month_id, crane_day_id, crane_template_id, crane_photo=(str(uuid4()) for _ in range(5))
    crane=catalog_doc(crane_eq,equipment_code='LEG-CRANE-04',department_id=catalog_dept,status='active',name_zh='舊站起重機',machine_no='CR-04',property_no='CR-P4')
    (photo_dir/object_path(crane_photo)).write_bytes(first_photo)
    photos.append(catalog_doc(crane_photo,uploaded_by=maker,object_path=object_path(crane_photo),mime_type='image/png',size_bytes=len(first_photo),original_name='crane.png',created_at=stamp))
    crane_tpl=catalog_doc(crane_template_id,department_id=catalog_dept,equipment_id=crane_eq,updated_at=stamp,updated_by=signer,revision=5,
                          items=[dict(id=1,name=dict(zh='現行起重機月檢'),standard=dict(zh='現行起重機標準'),reference_photo_id=shared_photo)])
    crane_base=dict(base,department_id=catalog_dept,equipment_id=crane_eq,completed=True,confirmed_at=stamp,revision=7,leader_name='Legacy crane lead',
                    supervisor_name='Legacy crane approver',inspector_name='Legacy crane inspector',equipment_snapshot=dict(machine_no='Historic-CR04',property_no='OLD-04',name_zh='舊機台資料'))
    crane_month=dict(crane_base,id=crane_month_id,kind='monthly',period_date='2024-02-01',inspection_date='2024-02-12',details=dict(location='Old hoist'),
                      template_revision=2,template_snapshot=[dict(id=1,name=dict(zh='歷史起重機月檢'),standard=dict(zh='歷史鋼索標準'),reference_photo_id=crane_photo)],
                      results=[dict(id=1,value='✔')])
    crane_day=dict(crane_base,id=crane_day_id,kind='daily',inspection_date='2024-02-12',period_date='2024-02-12',details=dict(measures='Legacy crane repair notes'),
                   template_revision=0,template_snapshot=None,results=[dict(id=i,value='×' if i==1 else 'ˇ') for i in range(1,7)])
    scrap_id, archived_scrap_id, number_id, barrel_id = (str(uuid4()) for _ in range(4))
    scrap_item='鐵屑'
    scrap_group='Legacy Scrap Team'
    scrap_line=dict(id=barrel_id,group_name=scrap_group,item=scrap_item,barrel_no='OLD-BARREL-7',scrap_no='ORIGINAL-NO-7',note='Original imported scrap note',
                    gross_weight=12.5,tare_weight=2.5,net_weight=10,detail_id=number_id,reference='TW-202402-0007',legacy_reference='OLD-0007')
    scrap_archive=dict(base,id=archived_scrap_id,department_id=old_dept,merged_into=catalog_dept,month='2024-02',revision=2,rows=[scrap_line],
                       quotes=[dict(item=scrap_item,price=2.1251)],details=dict(currency='TWD',document_no='Archived source'))
    scrap_primary=dict(scrap_archive,id=scrap_id,department_id=catalog_dept,merged_into=None,details=dict(currency='TWD',document_no='Primary imported document'))
    scrap_merge=dict(country_code='TW',primary_department=catalog_dept,secondary_department=old_dept,label=dict(zh='合併部門'))
    scrap_num=dict(country_code='TW',id=number_id,department_id=old_dept,month='2024-02',group_key=[scrap_group,scrap_item,'ORIGINAL-NO-7'],serial=7,
                   reference=scrap_line['reference'],created_at=stamp)
    scrap_counter=dict(country_code='TW',month='2024-02',last_number=99)
    quote_scopes=[dict(country_code='TW',month='2024-02',currency=cur) for cur in ('TWD','USD')]
    versions=[dict(q,revision=4) for q in quote_scopes]
    prices=[dict(q,item=scrap_item,price=2.1251 if q['currency']=='TWD' else 1.25,updated_by=signer,updated_at=stamp) for q in quote_scopes]
    sheets=[dict(q,updated_by=signer,updated_at=stamp,details=dict(vendor='Legacy quote vendor',note=q['currency']+' legacy price')) for q in quote_scopes]
    oil_eq_id,oil_form_id,oil_record_id=(str(uuid4()) for _ in range(3))
    oil_eq=catalog_doc(oil_eq_id,equipment_code='LEGACY-OIL-03',department_id=catalog_dept,status='active',name_zh='舊站換油設備',machine_no='LO-03')
    oil_item=dict(name=dict(zh='舊油品檢查項目'),standard=dict(zh='源表標準'),method=dict(zh='油位確認'),cycle=dict(zh='每月'))
    oil_form=dict(form(oil_form_id,'maintenance'),form_name='QR158-03 legacy oil',machine_no=oil_eq['machine_no'],equipment_name=oil_eq['name_zh'],items=[oil_item])
    oil_assign=dict(assignments[1],equipment_id=oil_eq_id,form_id=oil_form_id)
    oil_record=dict(maintenance,id=oil_record_id,equipment_id=oil_eq_id,form_id=oil_form_id,form_name=oil_form['form_name'],
                    rows=[dict(maintenance['rows'][0],item=oil_item,note='Legacy oil replacement evidence')])
    imported_lead, imported_dormant, access_group, vm_dept = (str(uuid4()) for _ in range(4))
    lead_code, dormant_code = 'legacy_qa_lead', 'legacy_qa_dormant'
    def account(id, code, role, active):
        return dict(id=id, account_code=code, full_name=code, role=role, country_code='TW',
                    department_id=old_dept, is_active=active, created_at=stamp)
    authority = dict(
        operator_accounts=[account(imported_lead,lead_code,'supervisor',True),account(imported_dormant,dormant_code,'operator',False)],
        operator_account_country_access=[dict(country_code='TW', account_id=imported_lead, department_id=old_dept, role='supervisor', created_at=stamp)],
        access_groups=[dict(country_code='TW',id=access_group, name='Imported review only', department_ids=[catalog_dept],
                            permissions={'daily':{'view':True,'approve':True}},is_active=True,revision=3,updated_by=signer,updated_at=stamp)],
        account_access_policies=[dict(country_code='TW', account_id=imported_lead, managed=True,revision=4,updated_by=signer,updated_at=stamp)],
        access_group_members=[dict(country_code='TW', account_id=imported_lead, group_id=access_group)],
    )
    vm_doc = dict(country_code='VM', exported_at='2024-03-01T00:00:00Z', tables=dict(
        departments=[dict(dept,id=vm_dept,country_code='VM')],
        operator_account_country_access=[dict(country_code='VM', account_id=imported_lead, department_id=vm_dept, role='operator', created_at=stamp)]))
    legacy_nav_config = dict(
        sections=[dict(id='field',label={}),dict(id='custom_legacy',label={'en':'Legacy review'}),
                  dict(id='supervisor',label={}),dict(id='backoffice',label={})],
        items=[dict(key='board',section='field',label={},visible=True),
               dict(key='qr03',section='custom_legacy',label={'en':'Legacy daily label'},visible=False),
               dict(key='navigation',section='backoffice',label={},visible=True)],
    )
    nav_row=dict(country_code='TW',config=legacy_nav_config,revision=8,updated_by=signer,updated_at=stamp)
    calendar_config = catalog_doc(str(uuid4()),timezone='Asia/Taipei',enabled=True,weekends_off=False,
                                   effective_date='2024-02-01',revision=5,updated_by=imported_lead,updated_at=stamp,last_run_at=stamp)
    calendar_days = [catalog_doc(str(uuid4()),calendar_date=date,day_type=kind,label=label) for date,kind,label in (
        ('2024-02-17','workday','Imported special workday'),('2024-02-19','holiday','Imported closure'),
        ('2024-02-26','holiday','Legacy closure without mark'))]
    active_stop=catalog_doc(str(uuid4()),equipment_id=old_eq,inspection_date='2024-02-19',reason='holiday',holiday_label='Imported closure',
                           timezone='Asia/Taipei',due_at='2024-02-20T12:00:00+08:00',created_at='2024-02-20T12:05:00+08:00',calendar_revision=4)
    revoked_stop=dict(active_stop,id=str(uuid4()),inspection_date=daily['inspection_date'],holiday_label='Superseded closure',
                      due_at='2024-02-29T12:00:00+08:00',created_at='2024-02-29T12:05:00+08:00',
                      revoked_at='2024-02-29T14:12:07.003+08:00',revoked_reason='inspection_entered')
    seeded_plant=catalog_doc(str(uuid4()),plant_code='A',plant_name={'zh':'Legacy imported Plant A','en':'Legacy imported Plant A'},
                            plant_scope={'zh':'Fan equipment'},department_ids=[catalog_dept,old_dept],is_active=True,
                            sort_order=12,revision=8,updated_by=signer,updated_at=stamp)
    inactive_plant=dict(seeded_plant,id=str(uuid4()),plant_code='QA_LEGACY',plant_name={'zh':'Legacy retired plant'},
                        department_ids=[catalog_dept],is_active=False,sort_order=90,revision=2,updated_by=None)
    unknown_actor=str(uuid4())
    audit_a=catalog_doc(str(uuid4()),account_id=imported_lead,action='record_approved',entity_type='daily_record',
                        entity_id=inspection_id,created_at=stamp,payload={'after':{'note':'Private historical audit', 'photo':uri(first_photo)}})
    audit_b=dict(audit_a,id=77,account_id=unknown_actor,action='data_export',entity_type='report',entity_id=None,payload={'table':'equipment'})
    import_job=catalog_doc(str(uuid4()),imported_by=maker,import_type='equipment',source_filename='legacy-mapping.xlsx',
                           row_count=3,success_count=2,error_count=1,errors=[{'row':3,'error':'Unknown equipment'}],imported_at=stamp)
    rejected['reviewed_by'] = imported_lead
    doc = dict(country_code='TW', exported_at='2024-03-01T00:00:00Z', tables=dict(
               departments=[dept], equipment_groups=[group], equipments=[equip,crane,oil_eq], inspection_forms=[*forms,oil_form], equipment_form_assignments=[*assignments,oil_assign],
               scale_months=[scale], fire_daily_records=[fire_daily], fire_attachment_records=attachments, inspection_records=[rejected,daily,draft],
               crane_monthly_templates=[crane_tpl],crane_inspection_records=[crane_month,crane_day],
               environment_defaults=[env_defaults],environment_sources=[env_source],environment_templates=[env_template],environment_records=[env_record],
               scrap_months=[scrap_primary,scrap_archive],scrap_department_merges=[scrap_merge],scrap_detail_counters=[scrap_counter],
               scrap_detail_numbers=[scrap_num],scrap_quote_versions=versions,scrap_shared_quotes=prices,scrap_quote_sheets=sheets,
               maintenance_records=[maintenance,oil_record], cadre_month_templates=[cadre_template], cadre_daily_records=[cadre_record], inspection_reference_photos=photos, navigation_settings=[nav_row], company_calendars=[calendar_config], company_calendar_days=calendar_days,
               calendar_auto_stops=[active_stop,revoked_stop], manufacturing_plants=[seeded_plant,inactive_plant],
               audit_logs=[audit_a,audit_b], import_jobs=[import_job], **authority))

    def cli(mode, source=doc, error=None, include_objects=True):
        map_path.write_text(json.dumps(mapping if source['country_code']=='TW' else {'country_code':'VM'}),encoding='utf-8')
        export.write_text(json.dumps(source), encoding='utf-8')
        process = subprocess.run([exe,'import-legacy-forms',mode,data,export,map_path,*([photo_dir] if include_objects else [])],capture_output=True,text=True,encoding='utf-8',timeout=20)
        if error:
            assert process.returncode != 0 and error in process.stderr, process
            return
        assert process.returncode == 0, process
        return json.loads(process.stdout)

    def counts():
        with closing(sqlite3.connect(db)) as conn:
            return [conn.execute(f'SELECT count(*) FROM {table}').fetchone()[0] for table in ('scale_months','fire_records','records','legacy_import_rows')]

    proc=start()
    try:
        cli('apply',error='data directory in use')
    finally:
        proc.terminate(); proc.wait()
    with closing(sqlite3.connect(db)) as conn, conn:
        seed_id=conn.execute("SELECT id FROM manufacturing_plants WHERE country_id='TW' AND code='A'").fetchone()[0]
        conn.execute('ALTER TABLE company_calendars DROP COLUMN legacy_history_through')
        conn.execute('DROP TRIGGER maintenance_identity_on_insert')
        conn.execute('DROP TABLE maintenance_equipment_identity')
        conn.execute('DROP TRIGGER daily_identity_on_insert')
        conn.execute('DROP TABLE daily_equipment_identity')
        conn.execute('DROP VIEW daily_catalog_labels')
        for table, prefix in (('records','daily'), ('maintenance_records','maintenance')):
            for suffix in ('owner_immutable','owner_on_insert','owner_country_on_insert'):
                conn.execute(f'DROP TRIGGER {prefix}_{suffix}')
            conn.execute(f'DROP INDEX {prefix}_owning_department')
            conn.execute(f'ALTER TABLE {table} DROP COLUMN owning_department_id')
        conn.execute('DROP TABLE legacy_history')
        conn.execute('PRAGMA user_version=26')
    cli('check',error='initialize or upgrade')
    proc=start();proc.terminate();proc.wait()
    with closing(sqlite3.connect(db)) as conn:
        assert conn.execute('PRAGMA user_version').fetchone()==(32,)
        assert conn.execute("SELECT id FROM manufacturing_plants WHERE country_id='TW' AND code='A'").fetchone()==(seed_id,)
    # Re-create the exact schema-20-to-21 boundary in disposable data.
    with closing(sqlite3.connect(db)) as conn, conn:
        conn.execute('DROP TABLE legacy_scrap_counter_floor')
        conn.execute('DROP TABLE legacy_environment_defaults')
        conn.execute('DROP TABLE legacy_form_photo_objects')
        conn.execute('ALTER TABLE records DROP COLUMN legacy_inspected_at')
        conn.execute('DROP TABLE legacy_import_rows')
        conn.execute('ALTER TABLE company_calendars DROP COLUMN legacy_history_through')
        conn.execute('DROP TRIGGER maintenance_identity_on_insert')
        conn.execute('DROP TABLE maintenance_equipment_identity')
        conn.execute('DROP TRIGGER daily_identity_on_insert')
        conn.execute('DROP TABLE daily_equipment_identity')
        conn.execute('DROP VIEW daily_catalog_labels')
        for table, prefix in (('records','daily'), ('maintenance_records','maintenance')):
            for suffix in ('owner_immutable','owner_on_insert','owner_country_on_insert'):
                conn.execute(f'DROP TRIGGER {prefix}_{suffix}')
            conn.execute(f'DROP INDEX {prefix}_owning_department')
            conn.execute(f'ALTER TABLE {table} DROP COLUMN owning_department_id')
        conn.execute('DROP TABLE legacy_history')
        conn.execute('PRAGMA user_version=20')
    cli('check',error='initialize or upgrade')
    proc=start();proc.terminate();proc.wait()
    assert counts() == [0,0,0,0]
    cli('check',error='supply PHOTO_DIRECTORY',include_objects=False)
    file=photo_dir/object_path(historic_photo)
    file.unlink()
    cli('apply',error='missing legacy form photo')
    assert counts()==[0,0,0,0] and not list((data/'photos').iterdir())
    file.write_bytes(b'z'*len(first_photo))
    cli('apply',error='MIME does not match bytes')
    file.write_bytes(first_photo)
    attack=copy.deepcopy(doc)
    attack['tables']['inspection_reference_photos'][0]['object_path']='../export.json'
    cli('apply',attack,error='invalid photo object path')
    assert counts()==[0,0,0,0] and not list((data/'photos').iterdir())
    bad_cadre=copy.deepcopy(doc)
    del bad_cadre['tables']['cadre_daily_records'][0]['template_snapshot']
    cli('apply',bad_cadre,error='missing or invalid cadre template snapshot')
    assert counts()==[0,0,0,0]
    bad_env=copy.deepcopy(doc)
    bad_env['tables']['environment_records'][0]['department_id']=old_dept
    cli('apply',bad_env,error='missing or out-of-scope environment source layout')
    assert counts()==[0,0,0,0]
    bad_crane=copy.deepcopy(doc)
    bad_crane['tables']['crane_inspection_records'][0]['period_date']='2024-03-01'
    cli('apply',bad_crane,error='crane date and period disagree')
    assert counts()==[0,0,0,0]
    incomplete=copy.deepcopy(doc)
    del incomplete['tables']['scrap_shared_quotes']
    cli('apply',incomplete,error='quote import requires versions')
    bad_scrap=copy.deepcopy(doc)
    bad_scrap['tables']['scrap_detail_counters'][0]['last_number']=6
    cli('apply',bad_scrap,error='detail serial exceeds source counter')
    assert counts()==[0,0,0,0]
    cli('apply',vm_doc,error='locally imported account')
    bad = copy.deepcopy(doc)
    bad['tables']['operator_accounts'][0]['password_hash'] = 'synthetic-placeholder'
    cli('apply',bad,error='must not contain credentials')
    bad = copy.deepcopy(doc)
    bad['tables']['access_groups'][0]['department_ids'] = [str(uuid4())]
    cli('apply',bad,error='departments')
    bad = copy.deepcopy(doc)
    bad['tables']['account_access_policies'][0]['managed'] = False
    cli('apply',bad,error='requires an unchanged imported managed policy')
    bad = copy.deepcopy(doc)
    bad['tables']['operator_account_country_access'][0]['account_id'] = signer
    cli('apply',bad,error='not a link to a pre-existing account')
    with closing(sqlite3.connect(db)) as conn:
        assert not conn.execute('SELECT 1 FROM accounts WHERE code IN (?,?)',(lead_code,dormant_code)).fetchone()
        assert not conn.execute('SELECT 1 FROM departments WHERE id=?',(vm_dept,)).fetchone()
    bad = copy.deepcopy(doc)
    bad['tables']['navigation_settings'][0]['config']['items'][0]['visible'] = False
    cli('apply',bad,error='hides a required entry')
    assert counts()==[0,0,0,0]
    bad = copy.deepcopy(doc)
    del bad['tables']['company_calendar_days']
    cli('apply',bad,error='calendar snapshot requires')
    bad = copy.deepcopy(doc)
    del bad['tables']['calendar_auto_stops'][1]['revoked_at'], bad['tables']['calendar_auto_stops'][1]['revoked_reason']
    cli('apply',bad,error='calendar stop conflicts with a local mark or human inspection')
    bad = copy.deepcopy(doc)
    bad['tables']['calendar_auto_stops'].append(dict(active_stop,id=str(uuid4())))
    cli('apply',bad,error='duplicate calendar row or slot')
    assert counts()==[0,0,0,0]
    bad = copy.deepcopy(doc)
    bad['tables']['manufacturing_plants'][1]['department_ids']=[old_dept,old_dept]
    cli('apply',bad,error='duplicate or out-of-scope plant department')
    with closing(sqlite3.connect(db)) as conn:
        assert conn.execute("SELECT revision FROM manufacturing_plants WHERE id=?",(seed_id,)).fetchone()==(1,)
    assert counts()==[0,0,0,0]
    bad = copy.deepcopy(doc)
    bad['tables']['import_jobs'][0]['errors'][0]['newPassword']='DUMMY_ARCHIVE_SECRET'
    cli('apply',bad,error='history contains a credential field')
    bad = copy.deepcopy(doc)
    bad['tables']['audit_logs'].append(dict(audit_b,id='77'))
    cli('apply',bad,error='duplicate legacy history ID')
    assert counts()==[0,0,0,0]
    with closing(sqlite3.connect(db)) as conn:
        assert conn.execute('SELECT count(*) FROM legacy_history').fetchone()==(0,)
    plan = cli('check')
    assert plan['tables']['fire_attachment_records'] == dict(new=2,already_imported=0)
    assert plan['tables']['inspection_reference_photos']==dict(new=5,already_imported=0,deferred_not_linked_to_form=1)
    assert plan['missing_form_photo_ids']==[]
    assert plan['tables']['scrap_quote_scopes']==dict(new_scopes=2,already_imported_scopes=0)
    assert plan['tables']['navigation_settings']==dict(new=1,already_imported=0)
    assert plan['not_imported_tables'] == [] and counts() == [0,0,0,0]
    bad = copy.deepcopy(doc)
    bad['tables']['fire_attachment_records'][1]['country_code'] = 'VM'
    cli('apply',bad,error='row belongs to another country')
    assert counts() == [0,0,0,0]
    bad = copy.deepcopy(doc)
    bad['tables']['fire_attachment_records'][1]['id'] = record_ids[1]
    cli('apply',bad,error='duplicate source row')
    assert counts() == [0,0,0,0]
    bad = copy.deepcopy(doc)
    bad['tables']['equipment_form_assignments'][1]['form_id'] = old_form
    cli('apply',bad,error='wrong kind')
    with closing(sqlite3.connect(db)) as conn:
        assert not conn.execute('SELECT 1 FROM departments WHERE id=?',(catalog_dept,)).fetchone()
        assert not conn.execute('SELECT 1 FROM equipment WHERE id=?',(old_eq,)).fetchone()
    bad = copy.deepcopy(doc)
    bad['tables']['inspection_records'][-1]['answers'][0]['photo']='https://not-a-local-photo.example/file.jpg'
    cli('apply',bad,error='invalid_photo')
    files=data/'photos'
    assert counts() == [0,0,0,0] and not list(files.iterdir())
    def photo_id(raw): return str(UUID(bytes=hashlib.sha256(b'nes-legacy-daily-photo-v1\0'+raw).digest()[:16]))
    ids=sorted(photo_id(raw) for raw in [first_photo,second_photo])
    bad_target=files/ids[-1]
    bad_target.write_bytes(b'unrelated existing bytes')
    cli('apply',error='existing legacy photo bytes differ')
    assert counts() == [0,0,0,0] and [p.name for p in files.iterdir()]==[ids[-1]]
    assert bad_target.read_bytes() == b'unrelated existing bytes'
    bad_target.unlink()
    # Exercise reconciliation for an interrupted prior staging attempt.
    stage=data/f'.legacy-photo-{ids[0]}.tmp'
    stage.write_bytes(b'interrupted write')
    (files/photo_id(second_photo)).write_bytes(second_photo)  # Published before an interrupted DB commit.
    result = cli('apply')
    assert not stage.exists() and sorted(p.name for p in files.iterdir() if not p.name.startswith('legacy-form-'))==ids
    assert (files/photo_id(first_photo)).read_bytes()==first_photo
    assert (files/photo_id(second_photo)).read_bytes()==second_photo
    assert (files/f'legacy-form-{shared_photo}').read_bytes()==first_photo
    assert (files/f'legacy-form-{historic_photo}').read_bytes()==first_photo
    assert not (files/f'legacy-form-{deferred_photo}').exists()
    obj=files/f'legacy-form-{historic_photo}'
    obj.unlink()
    blocked = subprocess.run([exe,'backup',data,root/'bad-backup'],capture_output=True,text=True,encoding='utf-8',timeout=20)
    assert blocked.returncode and 'missing referenced photo' in blocked.stderr,blocked
    cli('apply')
    assert obj.read_bytes()==first_photo
    obj.write_bytes(b'bad content with the same size'.ljust(len(first_photo),b'.'))
    blocked = subprocess.run([exe,'backup',data,root/'bad-hash'],capture_output=True,text=True,encoding='utf-8',timeout=20)
    assert blocked.returncode and 'differs from imported bytes' in blocked.stderr,blocked
    obj.write_bytes(first_photo)
    def audit_photos(root=data):
        receipt=subprocess.run([exe,'audit-photos',root],capture_output=True,text=True,encoding='utf-8',timeout=20)
        return receipt.returncode,json.loads(receipt.stdout)
    orphan=files/'orphan-audit-file'
    another=files/f'legacy-form-{shared_photo}'
    orphan.write_bytes(first_photo)
    obj.unlink()
    changed=first_photo[:-1]+bytes([first_photo[-1]^1])
    another.write_bytes(changed)
    try:
        exit_code,audit=audit_photos()
        assert exit_code!=0 and audit['missing']==[obj.name] and audit['orphaned']==[orphan.name] and audit['mismatched_legacy']==[another.name],audit
        assert not obj.exists() and orphan.read_bytes()==first_photo and another.read_bytes()==changed
    finally:
        obj.write_bytes(first_photo)
        another.write_bytes(first_photo)
        orphan.unlink()
    exit_code,audit=audit_photos()
    assert exit_code==0 and audit['stored_count']==audit['referenced_count']==7,audit
    good_backup=root/'valid-backup'
    result_backup=subprocess.run([exe,'backup',data,good_backup],capture_output=True,text=True,encoding='utf-8',timeout=20)
    assert result_backup.returncode==0,result_backup
    assert (good_backup/'photos'/obj.name).read_bytes()==first_photo
    restored=root/'restored-legacy-archive'
    restore=subprocess.run([exe,'restore',good_backup,restored],capture_output=True,text=True,encoding='utf-8',timeout=20)
    assert restore.returncode==0,restore
    with closing(sqlite3.connect(restored/db.name)) as conn:
        assert conn.execute('SELECT count(*) FROM legacy_history').fetchone()==(3,)
        assert conn.execute('SELECT actor_code,excluded_photo_count FROM legacy_history WHERE source_key=?',(audit_a['id'],)).fetchone()==(lead_code,1)
    assert (restored/'photos'/obj.name).read_bytes()==first_photo
    assert audit_photos(restored)[0]==0


    assert result['export_sha256'] == hashlib.sha256(export.read_bytes()).hexdigest()
    assert counts() == [1,3,3,59]
    assert cli('apply')['tables']['fire_attachment_records'] == dict(new=0,already_imported=2)
    assert counts() == [1,3,3,59]
    changed = copy.deepcopy(doc)
    changed['tables']['fire_daily_records'][0]['manager_signature'] = 'changed after import'
    cli('apply',changed,error='differs from its earlier import')
    other = copy.deepcopy(doc)
    other['tables']['fire_daily_records'][0]['id'] = str(uuid4())
    cli('apply',other,error='destination was not overwritten')
    with closing(sqlite3.connect(db)) as conn:
        assert conn.execute('SELECT count(*) FROM legacy_import_rows WHERE export_sha256=?',(result['export_sha256'],)).fetchone() == (59,)
        assert conn.execute('PRAGMA foreign_key_check').fetchall() == []
        assert conn.execute('SELECT eligible_at=unixepoch(?) FROM calendar_equipment_eligibility WHERE equipment_id=?',(equip['created_at'],old_eq)).fetchone()==(1,)
        assert conn.execute('SELECT eligible_at=unixepoch(?) FROM calendar_assignment_eligibility WHERE equipment_id=?',(assignments[0]['assigned_at'],old_eq)).fetchone()==(1,)
        raw=conn.execute("SELECT source_detail FROM legacy_import_rows WHERE source_table='equipment_form_assignments' ORDER BY source_key LIMIT 1").fetchone()[0]
        assert json.loads(raw)==dict(assigned_at=assignments[0]['assigned_at'],assigned_by=signer,assignment_source='account')

    previous_crane_day = dict(crane_day, id=str(uuid4()), department_id=old_dept,
                              inspection_date='2024-01-12', period_date='2024-01-12')
    previous_crane_month = dict(crane_month, id=str(uuid4()), department_id=old_dept,
                                inspection_date='2024-01-12', period_date='2024-01-01')
    previous_crane_doc = dict(doc, tables={'crane_inspection_records':[previous_crane_day,previous_crane_month]})
    with closing(sqlite3.connect(db)) as conn:
        current_owner = conn.execute('SELECT department_id FROM equipment WHERE id=?',(crane_eq,)).fetchone()[0]
        assert current_owner == catalog_dept and current_owner != 'dept'
    before_check = counts()
    assert cli('check',previous_crane_doc)['tables']['crane_inspection_records']==dict(new=2,already_imported=0)
    assert counts()==before_check
    assert cli('apply',previous_crane_doc)['tables']['crane_inspection_records']==dict(new=2,already_imported=0)
    assert cli('apply',previous_crane_doc)['tables']['crane_inspection_records']==dict(new=0,already_imported=2)
    check_wrong_template = dict(doc, tables={'crane_monthly_templates':[dict(crane_tpl,department_id=old_dept)]})
    cli('check',check_wrong_template,error='crane equipment and department mapping do not agree')
    with closing(sqlite3.connect(db)) as conn, conn:
        assert conn.execute('SELECT department_id FROM equipment WHERE id=?',(crane_eq,)).fetchone()==(catalog_dept,)
        assert conn.execute('SELECT department_id FROM crane_records WHERE id IN (?,?)',
                            (previous_crane_day['id'],previous_crane_month['id'])).fetchall()==[('dept',),('dept',)]
        conn.execute("INSERT INTO accounts(code,role,hash) SELECT 'legacy-crane-destination','operator',hash FROM accounts WHERE code='operator'")
        conn.execute("INSERT INTO country_grants VALUES('legacy-crane-destination','TW',?,'operator')",(catalog_dept,))

    assert cli('check',vm_doc)['tables']['operator_account_country_access']['new']==1
    assert cli('apply',vm_doc)['tables']['operator_account_country_access']['new']==1
    assert cli('apply',vm_doc)['tables']['operator_account_country_access']['already_imported']==1
    mapping['departments'][old_dept] = vm_dept
    foreign_crane_doc = dict(doc, tables={'crane_inspection_records':[dict(previous_crane_day,id=str(uuid4()))]})
    cli('check',foreign_crane_doc,error='crane record department mapping is outside the source country')
    mapping['departments'][old_dept] = 'dept'
    assert cli('apply')['tables']['operator_accounts']==dict(new=0,already_imported=2)
    assert cli('apply')['tables']['navigation_settings']==dict(new=0,already_imported=1)

    completed_backup = root / 'completed-legacy-backup'
    recovered = root / 'completed-legacy-recovered'
    for command in [('backup', data, completed_backup), ('verify-backup', completed_backup),
                    ('restore', completed_backup, recovered)]:
        subprocess.run([exe, *command], check=True, capture_output=True, timeout=20)
    for source_photo in (obj, files / f'legacy-form-{crane_photo}'):
        assert (recovered/'photos'/source_photo.name).read_bytes()==source_photo.read_bytes()
    assert audit_photos(recovered)[0]==0
    # Exercise the original forms, authorizations, and subsequent edits on the restored copy.
    data, db = recovered, recovered / db.name
    files, obj = recovered / 'photos', recovered / 'photos' / obj.name
    env['NES_TEST_DATA'] = str(data)

    proc=start()
    try:
        with sync_playwright() as pw, pw.chromium.launch(channel='chrome') as browser:
            page=browser.new_page()
            errors, external = [], []
            page.on('pageerror',lambda exc: errors.append(str(exc)))
            page.on('request',lambda req: external.append(req.url) if not req.url.startswith(url) else None)
            page.goto(url,wait_until='domcontentloaded')
            page.locator('#loginButton').click()
            page.locator('#loginAccount').fill('admin')
            page.locator('#loginPassword').fill(passwords['admin'])
            page.locator('#loginForm button').click()
            expect(page.locator('[data-view=scale]')).to_be_visible(timeout=30000)
            page.locator('[data-view=scale]').click()
            page.locator('#scDept').select_option('dept')
            page.locator('#scMonth').fill('2024-02')
            expect(page.locator('#scBody input[value="QA LEGACY SCALE"]')).to_be_visible(timeout=30000)

            def api(action,**extra):
                return page.evaluate('''body => fetch('/api',{method:'POST',headers:{Authorization:'Bearer '+localStorage.inspection_token},
                                        body:JSON.stringify(body)}).then(async r=>[r.status,await r.json()])''',dict(action=action,country_code='TW',**extra))

            def account_row(code):
                return next(a for a in api('admin_accounts')[1]['accounts'] if a['id']==code)
            lead_row, dormant_row = account_row(lead_code), account_row(dormant_code)
            assert all(not a['is_active'] and a['must_change_password'] for a in (lead_row,dormant_row))
            assert api('admin_account_update',id=lead_code,revision=lead_row['revision'],is_active=True)==[400,{'error':'invalid_password'}]
            temp, new_password = (secrets.token_urlsafe(21) for _ in range(2))
            def explicit(action, token=None, country='TW', **extra):
                return page.evaluate("""({body,token})=>fetch('/api',{method:'POST',headers:{'Content-Type':'application/json',
                      ...(token?{Authorization:'Bearer '+token}:{})},body:JSON.stringify(body)}).then(async r=>[r.status,await r.json()])""",
                      dict(body=dict(action=action,country_code=country,**extra),token=token))
            def login(password): return explicit('login',account_code=lead_code,password=password)
            assert login(temp)[0]==401
            status, saved=api('admin_account_update',id=lead_code,revision=lead_row['revision'],is_active=True,password=temp)
            assert status==200,saved
            status, limited=login(temp)
            assert status==200 and limited['must_change_password'] and 'profile' not in limited, limited.keys()
            limited_token=limited['token']
            assert explicit('workspace',limited_token)==[403,{'error':'password_change_required'}]
            assert explicit('change_password',limited_token,current_password=temp,new_password=new_password)[0]==200
            assert explicit('workspace',limited_token)[0]==401 and login(temp)[0]==401
            status, active=login(new_password)
            assert status==200, status
            token=active['token']
            status, lead_work=explicit('workspace',token)
            assert status==200 and lead_work['access_managed'],lead_work
            assert lead_work['daily_permissions'][catalog_dept]==dict(view=True,create=False,edit=False,approve=True,backfill=False)
            assert 'dept' not in lead_work['daily_permissions']
            assert next(r for r in lead_work['records'] if r['id']==rejected_id)['reviewer']==lead_code
            current_form=next(f for f in lead_work['forms'] if f['id']==old_form)
            denial=explicit('record_save',token,equipment_id=old_eq,form_id=old_form,form_updated_at=current_form['updated_at'],
                            shift='day',is_draft=False,inspector_name='Legacy QA',answers=[dict(value='normal',note='',photo='')])
            assert denial[0]==403,denial
            status, vm_work=explicit('workspace',token,country='VM')
            assert status==200 and vm_work['profile']['department_id']==vm_dept and vm_work['profile']['role']=='operator',vm_work
            assert explicit('workspace',token,country='MX')[0]==403
            assert not account_row(dormant_code)['is_active']

            assert explicit('admin_legacy_history',token,table='audit_logs')==[403,{'error':'forbidden'}]
            assert api('admin_legacy_history',table='accounts')[0]==400
            status, first=api('admin_legacy_history',table='audit_logs',limit=1)
            assert status==200 and first['next_cursor']>0 and len(first['rows'])==1,first
            saved=first['rows'][0]
            assert (saved['source_actor_id'],saved['local_account_code'],saved['source_id'],saved['excluded_photo_count'])==(imported_lead,lead_code,audit_a['id'],1)
            assert saved['record']==dict(audit_a,payload={'after':{'note':'Private historical audit','photo':None}})
            status, second=api('admin_legacy_history',table='audit_logs',after=first['next_cursor'],limit=1)
            assert status==200 and second['next_cursor'] is None and len(second['rows'])==1
            assert second['rows'][0]['record']==audit_b and second['rows'][0]['local_account_code'] is None
            assert second['rows'][0]['source_actor_id']==unknown_actor
            status, jobs=api('admin_legacy_history',table='import_jobs')
            assert status==200 and jobs['rows'][0]['record']==import_job and jobs['rows'][0]['local_account_code']=='operator'
            admin_token=page.evaluate('localStorage.inspection_token')
            assert explicit('admin_legacy_history',admin_token,country='VM',table='audit_logs')==[200,{'rows':[], 'next_cursor':None}]

            assert explicit('admin_export_tables',token)==[403,{'error':'forbidden'}]
            assert explicit('admin_export',token,table='all')==[403,{'error':'forbidden'}]
            assert api('admin_export',table='accounts')==[400,{'error':'invalid_export_table'}]
            status, snapshot=api('admin_export',table='all')
            assert status==200,snapshot
            tables=snapshot['tables']
            assert snapshot['format']=='nes-local-export-v1' and snapshot['country_code']=='TW'
            assert snapshot['row_count']==sum(map(len,tables.values()))
            assert set(tables)=={row['id'] for row in api('admin_export_tables')[1]['tables']}
            assert {row['id'] for row in tables['inspection_records']}=={inspection_id,rejected_id,draft_id}
            assert len(tables['record_answers'])==6 and all('photo' in row for row in tables['record_answers'])
            assert all(not ({'hash','auth_version','password','password_hash'} & row.keys()) for row in tables['operator_accounts'])
            assert all('object_path' not in row for row in tables['legacy_form_photo_objects'])
            assert 'data:image/' not in json.dumps(snapshot) and len(tables['audit_logs'])==2 and len(tables['import_jobs'])==1
            st, vs=explicit('admin_export',admin_token,country='VM',table='departments')
            assert st==200 and [r['id'] for r in vs['tables']['departments']]==[vm_dept],vs
            st, no_tw=explicit('admin_export',admin_token,country='VM',table='inspection_records')
            assert st==200 and no_tw['tables']['inspection_records']==[]
            assert explicit('admin_export',token,table='audit_logs',offset=0,limit=1)==[403,{'error':'forbidden'}]
            for args in (dict(offset=-1),dict(offset='0'),dict(limit=0),dict(limit=501),dict(limit=None)):
                assert api('admin_export',table='audit_logs',**args)==[400,{'error':'invalid_export_page'}],args
            assert api('admin_export',table='all',limit=1)==[400,{'error':'invalid_export_page'}]
            for idx, expected_next in ((0,1),(1,None),(2,None)):
                status, part=api('admin_export',table='audit_logs',offset=idx,limit=1)
                assert status==200 and part['tables']=={'audit_logs':tables['audit_logs'][idx:idx+1]},part
                assert part['page']==dict(offset=idx,limit=1,total=2,next_offset=expected_next),part
                assert part['row_count']==int(idx<2)
            status, part=explicit('admin_export',admin_token,country='VM',table='audit_logs',limit=1)
            assert status==200 and part['page']==dict(offset=0,limit=1,total=0,next_offset=None),part
            # Continuing an audit-table export must not create an endless tail of new entries.
            status, audit_page=api('admin_export',table='manufacturing_audit',offset=1,limit=1)
            assert status==200 and audit_page['page']['total']>1,audit_page
            status, repeated=api('admin_export',table='manufacturing_audit',offset=1,limit=1)
            assert status==200 and repeated['page']==audit_page['page'] and repeated['tables']==audit_page['tables'],repeated
            assert explicit('database_status',token)==[403,{'error':'forbidden'}]
            st, database=api('database_status')
            assert st==200 and database['provider']=='SQLite' and database['connected'],database
            assert database['schema_version']==snapshot['schema_version'] and database['checked_at']
            assert set(database)=={'provider','connected','schema_version','country_code','checked_at','counts'}
            assert database['country_code']=='TW'
            for dataset,count in database['counts'].items():
                assert count==len(tables[dataset]),(dataset,count)
            st, database_vm=explicit('database_status',admin_token,country='VM')
            assert st==200 and database_vm['country_code']=='VM'
            assert database_vm['counts']['departments']==1 and database_vm['counts']['inspection_records']==0
            page.locator('[data-view=database]').click()
            expect(page.locator('#databaseStatus')).to_contain_text('SQLite')
            expect(page.locator('#databaseStatus')).to_contain_text('TW')
            expect(page.locator('#databaseSchema')).to_have_text(str(snapshot['schema_version']))
            expect(page.get_by_role('row').filter(has_text='inspection_records').filter(has_not_text='crane_inspection_records').locator('td')).to_have_text('3')
            expect(page.locator('#content a')).to_have_count(0)
            page.locator('#localCountry').select_option('VM')
            expect(page.locator('[data-view=database]')).to_be_visible()
            page.locator('[data-view=database]').click()
            expect(page.locator('#databaseStatus')).to_contain_text('VM')
            expect(page.get_by_role('row').filter(has_text='inspection_records').filter(has_not_text='crane_inspection_records').locator('td')).to_have_text('0')
            page.locator('#localCountry').select_option('TW')
            expect(page.locator('[data-view=database]')).to_be_visible()
            page.locator('[data-view=database]').click()
            expect(page.locator('#databaseStatus')).to_contain_text('TW')
            print('PASS: database status shows actual SQLite schema and scoped counts across country changes, without external links')
            formula='=2+2'
            assert api('admin_account_update',id=dormant_code,revision=account_row(dormant_code)['revision'],full_name=formula)[0]==200
            page.locator('[data-view=dataExport]').click()
            expect(page.locator('#exportDataset')).to_be_visible()
            page.locator('#exportDataset').select_option('audit_logs')
            with page.expect_download() as waiting:
                page.locator('#export-json').click()
            downloaded=waiting.value
            assert downloaded.suggested_filename.startswith('inspection-TW-audit_logs-')
            content=json.loads(downloaded.path().read_text(encoding='utf-8'))
            assert content['tables']=={'audit_logs':tables['audit_logs']}
            page.locator('#exportPaged').check()
            page.locator('#exportPageSize').fill('1')
            with page.expect_download() as waiting:
                page.locator('#export-json').click()
            page_one=waiting.value
            assert page_one.suggested_filename.endswith('-from-row-1.json')
            doc=json.loads(page_one.path().read_text(encoding='utf-8'))
            assert doc['page']==dict(offset=0,limit=1,total=2,next_offset=1)
            assert doc['tables']=={'audit_logs':tables['audit_logs'][:1]}
            expect(page.locator('#dataExportStatus')).to_contain_text('2')
            page.locator('#exportFirstRow').fill('2')
            with page.expect_download() as waiting:
                page.locator('#export-xlsx').click()
            page_two=waiting.value
            assert page_two.suggested_filename.endswith('-from-row-2.xlsx')
            namespace={'m':'http://schemas.openxmlformats.org/spreadsheetml/2006/main'}
            with ZipFile(page_two.path()) as file:
                worksheets=[ET.fromstring(file.read(f'xl/worksheets/sheet{i}.xml')) for i in (1,2)]
                values=[[c.text for c in sheet.findall('.//m:v',namespace)] for sheet in worksheets]
                assert {'offset','limit','total','next_offset'} <= set(values[0])
                assert tables['audit_logs'][1]['source_id'] in values[1] and tables['audit_logs'][0]['source_id'] not in values[1], (audit_a['id'],audit_b['id'],[x['source_id'] for x in tables['audit_logs']], values[1])
            page.locator('#exportDataset').select_option('all')
            with page.expect_download() as waiting:
                page.locator('#export-xlsx').click()
            downloaded=waiting.value
            assert downloaded.suggested_filename.startswith('inspection-TW-all-')
            ns={'m':'http://schemas.openxmlformats.org/spreadsheetml/2006/main'}
            with ZipFile(downloaded.path()) as file:
                sheets=ET.fromstring(file.read('xl/workbook.xml')).findall('m:sheets/m:sheet',ns)
                assert {sheet.attrib['name'] for sheet in sheets}=={'export_info',*(key[:31] for key in tables)}
                ix=next(i for i,sheet in enumerate(sheets,1) if sheet.attrib['name']=='operator_accounts')
                xlsx=ET.fromstring(file.read(f'xl/worksheets/sheet{ix}.xml'))
                cells=xlsx.findall('.//m:c',ns)
                literal=[cell for cell in cells if cell.findtext('m:v',namespaces=ns)==formula]
                assert len(literal)==1 and literal[0].attrib['t']=='str' and literal[0].find('m:f',ns) is None
            assert api('admin_export',table='manufacturing_audit')[1]['tables']['manufacturing_audit'][-1]['operation']=='data_export'

            photo_action='admin_reference_photo_export_zip'
            assert explicit(photo_action,token,department_id='')==[403,{'error':'forbidden'}]
            assert explicit('admin_reference_photo_export_departments',token)==[403,{'error':'forbidden'}]
            assert api(photo_action,department_id=vm_dept)==[400,{'error':'invalid_photo_export_department'}]
            st, vm_photos=explicit(photo_action,admin_token,country='VM',department_id='')
            assert st==200 and vm_photos['files']==[] and vm_photos['country_code']=='VM', vm_photos
            st, native=api('reference_photo_upload',form_id=old_form,photo=uri(first_photo))
            assert st==200,native
            native_photo=native['photo']['id']
            page.locator('#photoExportDepartment').select_option(catalog_dept)
            with page.expect_download() as waiting:
                page.locator('#photoExportStart').click()
            downloaded=waiting.value
            assert downloaded.suggested_filename.startswith('inspection-reference-photos-TW-')
            with ZipFile(downloaded.path()) as file:
                photo_manifest=json.loads(file.read('manifest.json'))
                assert 'photo-index.xlsx' in file.namelist()
                assert photo_manifest['country_code']=='TW' and photo_manifest['department_id']==catalog_dept
                assert {p['photo_id'] for p in photo_manifest['files']}=={native_photo,shared_photo,historic_photo,old_map,current_map,crane_photo}
                assert len({p['archive_path'] for p in photo_manifest['files']})==6
                assert set(name for name in file.namelist() if not name.endswith('/'))=={'manifest.json','photo-index.xlsx',*(p['archive_path'] for p in photo_manifest['files'])}
                for p in photo_manifest['files']:
                    assert 'base64' not in p and catalog_dept in p['department_ids'] and p['sha256']==hashlib.sha256(file.read(p['archive_path'])).hexdigest()
                    assert file.read(p['archive_path'])==first_photo
            assert api(photo_action,department_id='__unassigned__')[1]['files']==[]
            other_downloads=[]
            capture=lambda entry:other_downloads.append(entry.suggested_filename)
            page.on('download',capture)
            try:
                obj.write_bytes(first_photo[:-1]+bytes([first_photo[-1]^1]))
                assert api(photo_action,department_id=catalog_dept)==[409,{'error':'photo_export_unreadable'}]
                page.locator('#photoExportStart').click()
                expect(page.locator('#photoExportStatus')).to_have_text(page.evaluate("t('photoExportUnreadable')"))
                assert not other_downloads
            finally:
                obj.write_bytes(first_photo)
                page.remove_listener('download',capture)
            assert api('admin_export',table='manufacturing_audit')[1]['tables']['manufacturing_audit'][-1]['operation']=='reference_photo_export'

            page.locator('[data-view=formExport]').click()
            expect(page.locator('#previewFormExport')).to_be_visible()
            page.locator('#exportEquipment').select_option(old_eq)
            page.locator('#exportFrom').fill('2024-12')
            page.locator('#exportTo').fill('2025-02')
            page.locator('#previewFormExport').click()
            expect(page.locator('#exportPreview [data-export-row]')).to_have_count(1)
            expect(page.locator('#exportPreview')).to_contain_text(current_items[0]['name']['zh'])
            expect(page.locator('#exportPreview')).not_to_contain_text('舊題目一')
            expect(page.locator('#downloadExport')).to_be_disabled()
            page.locator('#exportPreview [data-export-row]').uncheck()
            page.locator('#exportChecked').check()
            expect(page.locator('#downloadExport')).to_be_disabled()
            page.locator('#exportPreview [data-export-row]').check()
            expect(page.locator('#exportChecked')).not_to_be_checked()
            page.locator('#exportChecked').check()
            with page.expect_download() as waiting:
                page.locator('#downloadExport').click()
            expected_export=waiting.value
            assert '2024-12_2025-02' in expected_export.suggested_filename
            def cells_for(download):
                with ZipFile(download.path()) as file:
                    sheets=[name for name in file.namelist() if re.match(r'xl/worksheets/sheet\d+\.xml$',name)]
                    assert len(sheets)==1,sheets
                    xlsx=ET.fromstring(file.read(sheets[0]))
                    return {c.findtext('m:v',namespaces=ns) for c in xlsx.findall('.//m:c',ns)}
            values=cells_for(expected_export)
            assert {'TW','2024-12','2025-02',equip['equipment_code']}<=values,values
            assert any(current_items[0]['name']['zh'] in (value or '') for value in values)
            assert all('舊題目一' not in (value or '') for value in values)
            page.evaluate("() => { window.formPrintInvocations=0; window.print = () => {window.formPrintInvocations++;}; }")
            page.locator('#printExport').click()
            assert page.evaluate('window.formPrintInvocations')==1,(errors,page.locator('#localFormPrint').count(),page.evaluate('window.formPrintInvocations'))
            expect(page.locator('#localFormPrint')).to_be_hidden()
            page.emulate_media(media='print')
            expect(page.locator('#localFormPrint')).to_be_visible()
            expect(page.locator('#localFormPrint')).to_contain_text(equip['equipment_code'])
            expect(page.locator('#app')).to_be_hidden()
            pdf=page.pdf(prefer_css_page_size=True)
            assert pdf.startswith(b'%PDF') and len(pdf)>2000 and re.search(rb'/MediaBox \[0 0 8[0-9][0-9](?:\.\d+)? 5[0-9][0-9](?:\.\d+)?\]',pdf),(len(pdf),re.findall(rb'/MediaBox[^\r\n]+',pdf)[:12])
            page.emulate_media(media='screen')
            page.evaluate("window.dispatchEvent(new Event('afterprint'))")
            expect(page.locator('#localFormPrint')).to_have_count(0)
            page.locator('#exportPreview .x').click()
            page.locator('#exportKind').select_option('maintenance')
            page.locator('#exportEquipment').select_option(oil_eq_id)
            page.locator('#exportFrom').fill('2025-01');page.locator('#exportTo').fill('2024-12')
            page.locator('#previewFormExport').click()
            expect(page.locator('#toast')).to_contain_text(page.evaluate("t('exportRangeInvalid')"))
            expect(page.locator('#exportPreview')).to_have_count(0)
            page.locator('#exportFrom').fill('2024-12');page.locator('#exportTo').fill('2025-02')
            page.locator('#exportCycle').select_option('M')
            page.locator('#previewFormExport').click()
            expect(page.locator('#exportPreview [data-export-row]')).to_have_count(1)
            expect(page.locator('#exportPreview')).to_contain_text(oil_item['name']['zh'])
            page.locator('#exportChecked').check()
            with page.expect_download() as waiting:
                page.locator('#downloadExport').click()
            oil_values=cells_for(waiting.value)
            assert {'2024-12','2025-01','2025-02',oil_eq['equipment_code']}<=oil_values,oil_values
            assert any(oil_item['name']['zh'] in (value or '') for value in oil_values)
            assert any(value and 'QR158-03' in value for value in oil_values)
            page.locator('#exportPreview .x').click()

            scoped_export=browser.new_page(service_workers='block')
            scoped_export.on('pageerror',lambda exc: errors.append(str(exc)))
            scoped_export.on('request',lambda req: external.append(req.url) if not req.url.startswith(url) else None)
            scoped_export.goto(url,wait_until='domcontentloaded')
            scoped_export.locator('#loginButton').click()
            scoped_export.locator('#loginAccount').fill(lead_code)
            scoped_export.locator('#loginPassword').fill(new_password)
            scoped_export.locator('#loginForm button').click()
            scoped_export.locator('[data-view=formExport]').click()
            scoped_export.locator('#previewFormExport').click()
            expect(scoped_export.locator('#exportPreview')).to_contain_text(current_items[0]['name']['zh'])
            expect(scoped_export.locator('#exportPreview')).not_to_contain_text('測試風機')
            scoped_export.locator('#exportPreview .x').click()
            scoped_export.locator('#exportKind').select_option('maintenance')
            scoped_export.locator('#previewFormExport').click()
            expect(scoped_export.locator('#toast')).to_contain_text(scoped_export.evaluate("t('noData')"))
            expect(scoped_export.locator('#exportPreview')).to_have_count(0)
            scoped_export.close()

            calendar_status, calendar=api('calendar_get',year=2024)
            assert calendar_status==200 and calendar['calendar']['revision']==5 and calendar['calendar']['effective_date']=='2024-02-01',calendar
            assert calendar['days']==[{k:day[k] for k in ('calendar_date','day_type','label')} for day in calendar_days]
            old_marks=[r for r in api('workspace')[1]['autoStops'] if r['inspection_date']<'2024-03-01']
            assert old_marks==[dict(equipment_id=old_eq,inspection_date='2024-02-19',reason='holiday',holiday_label='Imported closure',due_at=active_stop['due_at'])],old_marks
            assert vm_work['autoStops']==[]
            with closing(sqlite3.connect(db)) as conn:
                saved=conn.execute("SELECT s.revoked_at,s.revoked_reason FROM calendar_auto_stops s JOIN legacy_import_rows l ON l.source_table='calendar_auto_stops' AND l.mapped_key=CAST(s.id AS TEXT) WHERE l.source_key=?",(revoked_stop['id'],)).fetchone()
                assert saved==(revoked_stop['revoked_at'],revoked_stop['revoked_reason']),saved
            page.locator('[data-view=companyCalendar]').click()
            expect(page.locator('#calStart')).to_have_value('2024-02-01')
            page.locator('#calYear').fill('2024')
            page.locator('#calReload').click()
            expect(page.get_by_text('Imported special workday',exact=True)).to_be_visible()

            plants=api('plants_list',include_inactive=True)[1]['plants']
            plant=next(p for p in plants if p['plant_code']=='A')
            assert (plant['id'],plant['plant_name'],plant['plant_scope'],plant['department_ids'],plant['sort_order'],plant['revision'],plant['updated_at'])==(
                seed_id,seeded_plant['plant_name'],seeded_plant['plant_scope'],[catalog_dept,'dept'],12,8,stamp),plant
            retired=next(p for p in plants if p['plant_code']=='QA_LEGACY')
            assert not retired['is_active'] and retired['id']==inactive_plant['id']
            restricted=explicit('plants_list',token)[1]['plants']
            assert [(p['plant_code'],p['department_ids']) for p in restricted]==[('A',['dept'])],restricted
            page.locator('[data-view=manufacturingDepartments]').click()
            page.locator('[data-md-tab=plants]').click()
            expect(page.get_by_text('Legacy imported Plant A',exact=True)).to_be_visible()
            assert api('plant_save',plant=dict(plant,plant_name={'zh':'Renamed locally'}))[0]==200

            nav = api('workspace')[1]['navigationSettings']
            assert nav['revision']==8 and nav['updated_at']==stamp
            assert nav['config']['sections'][:4]==legacy_nav_config['sections']
            assert nav['config']['items'][:3]==legacy_nav_config['items']
            assert any(entry['key']=='scale' for entry in nav['config']['items'])
            assert vm_work['navigationSettings'] is None
            page.locator('[data-view=navigation]').click()
            expect(page.locator('[data-item-label=qr03][data-language=en]')).to_have_value('Legacy daily label')
            expect(page.locator('[data-visible=qr03]')).not_to_be_checked()
            assert api('navigation_save',revision=8,config=nav['config'])[0]==200
            page.locator('[data-view=scale]').click()
            page.locator('#scDept').select_option('dept')
            page.locator('#scMonth').fill('2024-02')

            status, message=api('scale_get', department_id='dept',month='2024-02')
            assert status == 200 and message['record']['document'] == scale['document']
            assert (message['record']['revision'],message['record']['updated_by'],message['record']['updated_at']) == (7,'supervisor',stamp)
            for fid in [old_form,maintenance_form]:
                status,picture=api('reference_photo_get',form_id=fid,photo_id=shared_photo)
                assert status==200 and picture['photo']['url']==uri(first_photo),picture
            assert api('reference_photo_get',form_id='daily',photo_id=shared_photo,preview=True)[0]==403
            assert api('reference_photo_get',form_id=old_form,photo_id=historic_photo)[0]==403
            assert api('reference_photo_get',form_id=old_form,record_id=inspection_id,photo_id=historic_photo)[1]['photo']['url']==uri(first_photo)
            unauth = browser.new_page()
            unauth.goto(url,wait_until='domcontentloaded')
            unauth.locator('#loginButton').click()
            unauth.locator('#loginAccount').fill('operator')
            unauth.locator('#loginPassword').fill(passwords['operator'])
            unauth.locator('#loginForm button').click()
            expect(unauth.locator('[data-check=eq]')).to_be_visible(timeout=30000)
            expect(unauth.locator('[data-view=formExport]')).to_have_count(0)
            status = unauth.evaluate('''args=>fetch('/api',{method:'POST',headers:{Authorization:'Bearer '+localStorage.inspection_token},body:JSON.stringify(args)}).then(r=>r.status)''',
                       dict(action='reference_photo_get',country_code='TW',form_id=old_form,photo_id=historic_photo,record_id=inspection_id))
            assert status==403,status
            unauth.close()
            status,work=api('workspace')
            assert status==200, work
            history={r['id']:r for r in work['records']}
            assert draft_id not in history and history[rejected_id]['approval_status']=='rejected'
            row=history[inspection_id]
            for field in ('inspected_at','recorded_at','inspection_date','is_backfill','backfill_reason','approval_status','reviewed_at','reviewer_name','review_note'):
                assert row[field]==daily[field], (field,row[field],daily[field])
            assert len(row['answers'])==len(daily['answers'])
            for position,(actual,source) in enumerate(zip(row['answers'],daily['answers'])):
                metadata={key:source[key] for key in ('item','value','note')}
                assert actual==dict(metadata,has_photo=bool(source['photo'])),actual
                if source['photo']:
                    assert api('record_answer_photo',record_id=inspection_id,position=position)==[200,{'photo':{'url':source['photo']}}]
            assert row['reviewer']=='supervisor' and row['form_updated_at'].startswith('legacy-')
            assert next(f for f in work['forms'] if f['id']=='daily')['updated_at']=='v1'
            assert next(e for e in work['equipment'] if e['id']==old_eq)['equipment_groups']['id']==old_group
            assert next(f for f in work['forms'] if f['id']==old_form)['items']==current_items
            assert {(a['kind'],a['form_id']) for a in work['assignments'] if a['equipment_id']==old_eq}=={('daily',old_form),('maintenance',maintenance_form)}
            assert row['equipment_id']==old_eq and row['form_id']==old_form
            page.locator('[data-view=board]').click()
            page.locator('#inspector').fill('Catalog acceptance inspector')
            page.locator(f'[data-check="{old_eq}"]').click()
            expect(page.locator('#check')).to_contain_text('新的現行題目')
            page.locator('#check .x').click()

            page.locator('[data-view=history]').click()
            page.locator(f'[data-record="{inspection_id}"]').click()
            expect(page.locator('#detail')).to_contain_text('舊題目一')
            expect(page.locator('#detail')).to_contain_text('Original daily reviewer')
            expect(page.locator('#detail .record-photo').first).to_have_attribute('src',uri(first_photo))
            expect(page.locator('#detail .reference-photo-button img')).to_have_attribute('src',uri(first_photo))

            assert page.locator('#detail .record-photo').first.evaluate('img => img.complete && img.naturalWidth > 0')
            page.locator('#detail .x').click()
            saved_pm=next(r for r in work['maintenanceRecords'] if r['id']==maintenance_id)
            for key in ('id','equipment_id','form_id','rows','status','created_at','updated_at','confirmed_at'):
                assert saved_pm[key]==maintenance[key], (key,saved_pm[key],maintenance[key])
            assert saved_pm['created_by']=='operator' and saved_pm['updated_by']=='supervisor'
            page.locator('[data-view=qr04]').click()
            page.locator('#pmYear').fill('2024');page.locator('#pmYear').press('Tab')
            page.locator(f'[data-pm-open="{old_eq}"]').click()
            expect(page.locator('#pmEquipmentDialog .notice')).to_be_visible()
            expect(page.locator('#pmEquipmentDialog .pm-complete')).to_have_count(0)
            page.locator('#pmBackCards').click()
            page.locator('#pmRecords').click()
            page.locator(f'[data-maintenance="{maintenance_id}"]').click()
            expect(page.locator('#maintenanceEditor')).to_contain_text('歷史保養項目')
            expect(page.locator('[data-field=note]')).to_have_value('Original maintenance evidence')
            page.locator('#maintenanceEditor .x').click()
            status, result=api('cadre_month',department_id='dept',month='2024-02')
            assert status==200 and result['template']==dict(items=cadre_template['items'],revision=9)
            r=result['records'][0]
            for field in ('id','revision','results','duty_name','supervisor_name','confirmed_at','template_snapshot','updated_at'):
                assert r[field]==cadre_record[field], (field,r[field],cadre_record[field])
            page.locator('[data-view=cadre]').click()
            page.locator('#cadreDept').select_option('dept')
            page.locator('#cadreMonth').fill('2024-02')
            expect(page.locator('.cadre-paper')).to_contain_text('現行幹部題目')
            expect(page.locator('.cadre-paper')).to_contain_text('歷史幹部題目')
            expect(page.locator('.cadre-paper')).to_contain_text('Φ')
            status, data_env=api('environment_get',department_id=catalog_dept,inspection_date='2024-02-12')
            assert status==200 and data_env['defaults']['items']==env_defaults['items']
            assert data_env['record']['template_snapshot']==env_record['template_snapshot']
            assert (data_env['record']['confirmed_by'],data_env['record']['confirmed_at'],data_env['record']['results'])==('supervisor',stamp,env_record['results'])
            assert data_env['source']['layout']['title']=='Legacy factory layout'
            assert api('environment_photo_get',department_id=catalog_dept,photo_id=current_map)[1]['photo']['url']==uri(first_photo)
            assert api('environment_photo_get',department_id=catalog_dept,photo_id=old_map)[0]==403
            assert api('environment_photo_get',department_id=catalog_dept,photo_id=old_map,record_id=env_id)[1]['photo']['url']==uri(first_photo)
            assert api('environment_photo_get',department_id='dept',photo_id=old_map,record_id=env_id)[0]==403
            assert api('environment_get',department_id='dept',settings=True)[1]['sources']==[]
            status, updated=api('environment_template_save',department_id=catalog_dept,revision=3,items=env_template['items'],
                                map_photo_id=current_map,source_key='original-plan',source_map_enabled=False)
            assert status==200 and updated['template']['map_photo_id']==current_map,updated

            page.locator('[data-view=environment]').click()
            page.locator('#envDept').select_option(catalog_dept)
            page.locator('#envDate').fill('2024-02-12')
            expect(page.locator('#envRecordForm')).to_contain_text('Historical factory area')
            expect(page.locator('#envMapImage img')).to_have_attribute('src',uri(first_photo))
            _, original_crane_viewer = explicit('login',account_code='operator',password=passwords['operator'])
            _, current_crane_viewer = explicit('login',account_code='legacy-crane-destination',password=passwords['operator'])
            for kind, sample in [('daily',previous_crane_day),('monthly',previous_crane_month)]:
                payload = dict(equipment_id=crane_eq,kind=kind,month='2024-01',history_only=True)
                status, history = explicit('crane_month',original_crane_viewer['token'],**payload)
                assert status==200 and history['template'] is None and len(history['records'])==1,history
                record=history['records'][0]
                assert record['department_id']=='dept'
                for field in ('id','results','equipment_snapshot','template_snapshot','confirmed_at'):
                    assert record[field]==sample[field],(field,record[field],sample[field])
                assert explicit('crane_month',current_crane_viewer['token'],**payload)==[200,dict(records=[],template=None)]
            old_crane_photo = dict(equipment_id=crane_eq,photo_id=crane_photo,crane_record_id=previous_crane_month['id'])
            assert explicit('crane_photo_get',original_crane_viewer['token'],**old_crane_photo)[1]['photo']['url']==uri(first_photo)
            assert explicit('crane_photo_get',current_crane_viewer['token'],**old_crane_photo)[0]==403
            assert explicit('crane_save',current_crane_viewer['token'],equipment_id=crane_eq,kind='daily',
                            inspection_date=previous_crane_day['inspection_date'],inspector_name='Current owner',
                            leader_name='',supervisor_name='',completed=True,confirmed=False,
                            revision=previous_crane_day['revision'],results=previous_crane_day['results'],
                            details=previous_crane_day['details'])==[400,dict(error='equipment_changed')]
            for kind, sample in [('daily',crane_day),('monthly',crane_month)]:
                status, stored=api('crane_month',equipment_id=crane_eq,kind=kind,month='2024-02')
                assert status==200 and len(stored['records'])==1,stored
                actual=stored['records'][0]
                for field in ('id','period_date','inspection_date','equipment_snapshot','template_snapshot','template_revision','results','details','updated_at','confirmed_at','supervisor_name'):
                    assert actual[field]==sample[field],(field,actual[field],sample[field])
                if kind=='monthly': assert stored['template']==dict(items=crane_tpl['items'],revision=5)
            assert api('crane_photo_get',equipment_id=crane_eq,photo_id=shared_photo)[1]['photo']['url']==uri(first_photo)
            assert api('crane_photo_get',equipment_id=crane_eq,photo_id=shared_photo,crane_record_id=crane_month_id)[0]==403
            status, updated=api('crane_template_save',equipment_id=crane_eq,revision=5,items=crane_tpl['items'])
            assert status==200 and updated['template']['items'][0]['reference_photo_id']==shared_photo,updated
            assert api('crane_photo_get',equipment_id=crane_eq,photo_id=crane_photo)[0]==403
            assert api('crane_photo_get',equipment_id=crane_eq,photo_id=crane_photo,crane_record_id=crane_month_id)[1]['photo']['url']==uri(first_photo)
            assert api('crane_photo_get',equipment_id=crane_eq,photo_id=crane_photo,crane_record_id=crane_day_id)[0]==403
            page.locator('[data-view=craneDaily]').click()
            page.locator('#craneMonth').fill('2024-02')
            expect(page.locator('#craneSheet')).to_contain_text('Legacy crane repair notes')
            page.locator('[data-view=craneMonthly]').click()
            page.locator('#craneMonth').fill('2024-02')
            expect(page.locator('#craneSheet')).to_contain_text('歷史起重機月檢')
            expect(page.locator('#craneSheet img[src^="data:image/png"]')).to_have_attribute('src',uri(first_photo))
            page.locator('#craneHistory summary').press('Enter')
            page.locator('#craneHistoryDept').select_option('dept')
            page.locator('#craneHistoryMonth').fill('2024-01')
            page.locator('#craneHistoryQuery button').click()
            page.locator('#craneHistoryRecord').select_option(previous_crane_month['id'])
            recovered_record = page.locator('#craneHistoryPreview')
            expect(recovered_record).to_contain_text('Legacy crane approver')
            expect(recovered_record.locator('img[src^="data:image/png"]')).to_have_attribute('src',uri(first_photo))
            imported_oil=next(r for r in work['maintenanceRecords'] if r['id']==oil_record_id)
            assert imported_oil['rows']==oil_record['rows'] and imported_oil['confirmed_at']==stamp
            page.locator('[data-view=oilReplacement]').click();page.locator('#oilYear').fill('2024');page.locator('#oilYear').press('Tab')
            page.locator(f'.oil-entry.oil-done[data-oil-record="{oil_record_id}"]').click()
            expect(page.locator('#maintenanceEditor')).to_contain_text('舊油品檢查項目')
            expect(page.locator('[data-field=note]')).to_have_value('Legacy oil replacement evidence')
            page.locator('#maintenanceEditor .x').click()
            status, sb=api('scrap_get',department_id=catalog_dept,month='2024-02')
            assert status==200,sb
            local_scrap=sb['record']
            assert (local_scrap['id'],local_scrap['rows'],local_scrap['quote_revision'])==(scrap_id,[scrap_line],4)
            assert api('scrap_get',department_id='dept',month='2024-02')[1]['record']['id']==scrap_id
            tw=api('scrap_quotes_get',month='2024-02',currency='TWD')[1]['sheet']
            usd=api('scrap_quotes_get',month='2024-02',currency='USD')[1]['sheet']
            assert (tw['quotes'][0]['price'],usd['quotes'][0]['price'])==(2.1251,1.25)
            page.locator('[data-view=scrap]').click(); page.locator('#scDept').select_option(catalog_dept); page.locator('#scMonth').fill('2024-02')
            expect(page.locator('[data-sc-field="row:0:note"]')).to_have_value('Original imported scrap note')
            page.locator('[data-sc-tab=sharedQuote]').click()
            expect(page.locator('[data-sq-meta=note]')).to_have_value('TWD legacy price')
            added=dict(scrap_line,id=str(uuid4()),scrap_no='NEW-2024-02',barrel_no='NEW-BARREL',note='Native after migration')
            for field in ('detail_id','reference','legacy_reference','net_weight'): added.pop(field)
            status, sb=api('scrap_save',department_id=catalog_dept,month='2024-02',revision=local_scrap['revision'],
                           quote_revision=tw['revision'],rows=[scrap_line,added],details=local_scrap['details'],quotes=local_scrap['quotes'])
            assert status==200,sb
            assert [x['reference'] for x in sb['record']['rows']]==['TW-202402-0007','TW-202402-0100']
            status, new_quote=api('scrap_quotes_save',month='2024-02',currency='TWD',revision=tw['revision'],details=tw['details'],
                                  quotes=[dict(item=scrap_item,price=3.25)])
            assert status==200,new_quote
            with closing(sqlite3.connect(db)) as conn:
                archive=json.loads(conn.execute('SELECT payload FROM scrap_months WHERE id=?',(archived_scrap_id,)).fetchone()[0])
                assert archive['revision']==2 and archive['quotes']==scrap_archive['quotes']
            page.locator('[data-view=fireDaily]').click()
            page.locator('#fireMonthFilter').fill('2024-02')
            expect(page.get_by_text(fire_daily['responsible_area'],exact=True)).to_be_visible(timeout=30000)
            for t in (2,3):
                page.locator(f'[data-fire-form-tab="{t}"]').click()
                page.locator('#fireAttachmentDateFilter').fill('2024-02-29')
                expect(page.get_by_text(attachments[t-2]['responsible_area'],exact=True)).to_be_visible(timeout=30000)
            for t in (1,2,3):
                source = [fire_daily,*attachments][t-1]
                status,message = api('fire_daily_list',id=source['id']) if t==1 else api('fire_attachment_list',form_type=t,id=source['id'])
                assert status==200 and len(message['records'])==1, message
                row=message['records'][0]
                for field in ('id','status','entries','confirmed_at','updated_at','manager_name','manager_signature','manager_disposition'):
                    assert row[field]==source[field], (field,row[field],source[field])
                assert (row['department_id'],row['created_by'],row['updated_by'])==('dept','operator','supervisor')
            assert not errors and not external,(errors,external)
    finally:
        proc.terminate();proc.wait()
    assert cli('apply')['tables']['navigation_settings']==dict(new=0,already_imported=1)
    assert cli('apply',vm_doc)['tables']['operator_account_country_access']==dict(new=0,already_imported=1)
    with closing(sqlite3.connect(db)) as conn:
        assert conn.execute("SELECT revision FROM navigation_settings WHERE country_id='TW'").fetchone()==(9,)
        assert conn.execute('SELECT is_active,must_change_password FROM accounts WHERE code=?',(lead_code,)).fetchone()==(1,0)
        assert conn.execute('SELECT is_active,must_change_password FROM accounts WHERE code=?',(dormant_code,)).fetchone()==(0,1)
    assert cli('apply',dict(country_code='TW',exported_at=doc['exported_at'],tables={'manufacturing_plants':[seeded_plant,inactive_plant]}))['tables']['manufacturing_plants']==dict(new=0,already_imported=2)
    cli('apply',dict(country_code='TW',exported_at=doc['exported_at'],tables={'manufacturing_plants':[dict(seeded_plant,id=str(uuid4()))]}),error='destination was not overwritten')
    with closing(sqlite3.connect(db)) as conn:
        assert conn.execute("SELECT revision,json_extract(name,'$.zh') FROM manufacturing_plants WHERE id=?",(seed_id,)).fetchone()==(9,'Renamed locally')
    print('PASS: original forms and historical crane photo opened from a restored full legacy import, with original department permissions intact')
    print('PASS: read-only photo reconciliation reports missing, orphaned and changed files, including clean restored data;')
    print('PASS: dedicated daily and oil form reports, workbook contents, month and cycle filters, review gate and landscape Chrome PDF;')
    print('PASS: administrator reference photo ZIP and index, manifest hashes, native and historical bytes, department/country guards and corrupt-file rejection;')
    print('PASS: administrator country-scoped JSON and Excel downloads, linked form rows and formula-safe plain values;')
    print('PASS: country-scoped audit and import archive, cursor paging, source attribution, secret rejection and embedded-photo exclusion;')
    print('PASS: seeded/custom plant records and scoped department joins, original plant editor, and replay without replacing local edits;')
    print('PASS: company calendar overrides and surviving/revoked historical marks, conflicts and isolated browser readback;')
    print('PASS: disabled account and scoped authority import, forced password change, legacy actor history, navigation read/edit and safe rerun;')
    print('PASS: external private form objects import, dedupe, backup guards, published and historical links, and cross-department denial; QR18-13, QR17-01, HR07-10 and QR18-05 histories, configuration maps, crane photos, monthly scrap and shared quotes visible in Chrome; numbering advances from archived high-water mark')
