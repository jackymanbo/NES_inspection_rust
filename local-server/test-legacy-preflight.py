"""Run against the packaged Windows executable. Uses only generated exports."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

exe = Path(sys.argv[1]).resolve(strict=True)
with TemporaryDirectory() as tmp:
    root = Path(tmp)
    photos = root / 'objects'
    object_dir = photos / 'reference'
    object_dir.mkdir(parents=True)
    key = 'reference/synthetic.png'
    present = photos / key
    present.write_bytes(b'Test object bytes')
    export = root / 'export.json'
    synthetic_hash = '$2a$10$not-an-actual-hash-do-not-echo'
    doc = dict(country_code='TW', exported_at='2024-02-03T12:30:00.000Z', tables=dict(
        departments=[], operator_accounts=[dict(id='a', country_code='TW', password_hash=synthetic_hash)],
        inspection_reference_photos=[dict(id='p', country_code='TW', object_path=key, size_bytes=17)]))

    def capture():
        export.write_text(json.dumps(doc), encoding='utf-8')
        process = subprocess.run([exe, 'preflight-legacy', export, photos], cwd=root,
                                 capture_output=True, text=True, encoding='utf-8', timeout=15)
        assert synthetic_hash not in process.stdout + process.stderr, process
        assert {f.name for f in root.iterdir()} == {'objects', 'export.json'}, list(root.iterdir())
        assert present.read_bytes() == b'Test object bytes'
        return process

    out = capture()
    assert out.returncode == 0, out
    summary = json.loads(out.stdout)
    assert summary['sqlite_written'] is False
    assert summary['source_sha256'] == hashlib.sha256(export.read_bytes()).hexdigest()
    assert summary['reference_photo_index']['files'][key]['sha256'] == hashlib.sha256(present.read_bytes()).hexdigest()
    assert 'scale_months' in summary['missing_supplemental_tables']
    assert {'preventive_maintenance_plans', 'preventive_maintenance_records'} <= set(summary['missing_supplemental_tables'])
    assert summary['accounts_requiring_reset_plan'] == 1
    assert summary['tables']['departments'] == 0 and 'departments' not in summary['missing_export_tables']
    assert capture().stdout == out.stdout

    assert summary['crane_department_comparison'] is None
    doc['tables']['crane_inspection_records'] = []
    assert json.loads(capture().stdout)['crane_department_comparison'] is None
    doc['tables']['equipments'] = [dict(id='eq1',department_id='destination'),dict(id='eq2')]
    assert json.loads(capture().stdout)['crane_department_comparison'] == dict(same=0,different=0,unresolved=0)
    doc['tables']['crane_inspection_records'] = [
        dict(id='same',equipment_id='eq1',department_id='destination'),
        dict(id='previous',equipment_id='eq1',department_id='source'),
        dict(id='unknown',equipment_id='not-in-export',department_id='source'),
        dict(id='missing-current',equipment_id='eq2',department_id='source'),
        dict(id='missing-historical',equipment_id='eq1'),
    ]
    inspected = capture()
    assert inspected.returncode == 0, inspected
    comparison = json.loads(inspected.stdout)['crane_department_comparison']
    assert comparison == dict(same=1,different=1,unresolved=3), comparison
    assert 'not-in-export' not in inspected.stdout
    assert capture().stdout == inspected.stdout

    doc['tables']['preventive_maintenance_plans'] = [dict(id='old-plan', country_code='TW', equipment_id='old-equipment')]
    doc['tables']['preventive_maintenance_records'] = [dict(id='old-maintenance', country_code='TW', plan_id='old-plan')]
    old_pair = capture()
    assert old_pair.returncode == 0, old_pair
    old_inventory = json.loads(old_pair.stdout)
    for table in ('preventive_maintenance_plans', 'preventive_maintenance_records'):
        assert old_inventory['tables'][table] == 1 and table not in old_inventory['missing_supplemental_tables']
    doc['tables']['preventive_maintenance_records'][0]['country_code'] = 'VM'
    assert capture().returncode != 0
    doc['tables']['preventive_maintenance_records'][0]['country_code'] = 'TW'

    rows = doc['tables']['inspection_reference_photos']
    rows.append(dict(id='p2', object_path='reference/missing.png'))
    rows[0]['size_bytes'] = 1
    out = capture()
    assert out.returncode and json.loads(out.stdout)['reference_photo_index']['missing'] == ['reference/missing.png'], out
    assert json.loads(out.stdout)['reference_photo_index']['size_mismatch'] == [key]
    rows.pop()
    rows[0]['object_path'] = '../export.json'
    out = capture()
    assert out.returncode and 'invalid photo object path' in out.stderr, out
    rows[0]['object_path'] = key
    rows[0]['country_code'] = 'VM'
    out = capture()
    assert out.returncode and 'another country' in out.stderr, out
    rows[0]['country_code'] = 'TW'
    rows.append(dict(rows[0]))
    out = capture()
    assert out.returncode and 'duplicate row ID' in out.stderr, out
    print('PASS: legacy JSON inventory and hashes, missing files, size mismatch, cross-country and duplicate denial; no SQLite writes')
