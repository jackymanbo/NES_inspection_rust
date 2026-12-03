"""Run the Windows Release acceptance suite against an independent package.

Requires the Python environment that runs smoke.py (Playwright + desktop Chrome).
All test data and servers are temporary. Output is a new folder of native exit
codes and raw logs, keyed to the executable's SHA-256. No automatic retries.
"""
import argparse
from datetime import datetime, timezone
from hashlib import file_digest
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parent
SUITES = {
    'preflight': ['test-legacy-preflight.py', '{exe}'],
    'windows-launcher': ['test-windows-launcher.py', '{exe}'],
    'packaged-shell': ['test-packaged-shell.py', '{exe}'],
    'legacy-forms': ['test-legacy-forms.py', '{exe}'],
    'legacy-maintenance-archive': ['test-legacy-maintenance-archive.py', '{exe}'],
    'backup': ['smoke.py', '--backup'],
    'daily-workflow': ['smoke.py', '--daily-workflow'],
    'catalog': ['smoke.py', '--catalog'],
    'maintenance': ['smoke.py', '--maintenance'],
    'maintenance-history-ui': ['test-historical-department.py', '{exe}', '--maintenance-history-ui'],
    'scrap': ['smoke.py', '--scrap'],
    'calendar': ['smoke.py', '--calendar'],
    'manufacturing': ['smoke.py', '--manufacturing'],
    'navigation': ['smoke.py', '--navigation'],
    'accounts': ['smoke.py', '--accounts'],
    'login-language': ['test-login-language.py', '{exe}'],
    'access-groups': ['smoke.py', '--access-groups'],
    'specialty-access': ['test-specialty-access.py', '{exe}'],
    'historical-department': ['test-historical-department.py', '{exe}'],
    'daily-history-ui': ['test-historical-department.py', '{exe}', '--daily-history-ui'],
    'daily-bulk-history': ['test-historical-department.py', '{exe}', '--daily-bulk-history'],
    'daily-transfer-safety': ['test-historical-department.py', '{exe}', '--daily-transfer-safety'],
    'equipment-transfer-preview': ['test-historical-department.py', '{exe}', '--transfer-preview'],
    'equipment-transfer-preview-ui': ['test-historical-department.py', '{exe}', '--transfer-preview-ui'],
    'dashboards': ['smoke.py', '--dashboards'],
    'fire-batch': ['smoke.py', '--fire-batch'],
    'fire-attachment-offline': ['smoke.py', '--fire-attachment-offline'],
    'crane': ['smoke.py', '--crane'],
    'crane-historical-department': ['test-historical-department.py', '{exe}', '--crane-history'],
    'crane-history-ui': ['test-historical-department.py', '{exe}', '--crane-history-ui'],
    'environment-api': ['smoke.py', '--environment-api'],
    'environment': ['smoke.py', '--environment'],
    'baseline': ['test-browser-loopback-only.py'],
}


def run() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    parser.add_argument('new_evidence_directory', type=Path)
    parser.add_argument('--chrome-netlog', action='store_true', help='Save independent Chrome NetLogs and HTTP traces for supported browser scenarios')
    parser.add_argument('--only', action='append', choices=tuple(SUITES), help='Repeat for targeted runs')
    args = parser.parse_args()
    exe = args.executable.resolve(strict=True)
    if not exe.is_file():
        parser.error('executable must be a regular file')
    output = args.new_evidence_directory.resolve()
    output.mkdir(exist_ok=False)
    with exe.open('rb') as stream:
        sha = file_digest(stream, 'sha256').hexdigest()
    known = list(SUITES)
    selected = list(dict.fromkeys(args.only)) if args.only else known
    evidence = dict(format=1, executable=str(exe), executable_sha256=sha,
                    started_at=datetime.now(timezone.utc).isoformat(), required_suites=known,
                    selected_suites=selected, results=[])
    env = dict(os.environ, NES_SMOKE_EXE=str(exe), PYTHONUTF8='1')

    def save():
        temporary = output / 'summary.json.tmp'
        temporary.write_text(json.dumps(evidence, indent=2) + '\n', encoding='utf-8')
        temporary.replace(output / 'summary.json')

    save()
    for name in selected:
        script_and_arguments = [item.replace('{exe}', str(exe)) for item in SUITES[name]]
        command = [sys.executable, '-u', *script_and_arguments]
        with (ROOT / script_and_arguments[0]).open('rb') as stream:
            script_sha = file_digest(stream, 'sha256').hexdigest()
        log_path = output / f'{name}.log'
        started = time.monotonic()
        with log_path.open('wb') as log:
            suite_env = env.copy()
            suite_env.pop('NES_TEST_CHROME_NETLOG', None)
            browser_test = script_and_arguments[0] in {'smoke.py', 'test-browser-loopback-only.py'} or name in {
                'crane-history-ui', 'daily-history-ui', 'daily-bulk-history', 'maintenance-history-ui', 'equipment-transfer-preview-ui',
            }
            if args.chrome_netlog and browser_test:
                suite_env['NES_TEST_CHROME_NETLOG'] = str(output / f'{name}.netlog.json')
                suite_env['NES_TEST_HTTP_TRACE'] = '1'
            finished = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, env=suite_env, cwd=ROOT)
        result = dict(name=name, exit_code=finished.returncode, log=log_path.name,
                      seconds=round(time.monotonic()-started, 2), script=script_and_arguments, script_sha256=script_sha)
        evidence['results'].append(result)
        save()
        print(f"{'PASS' if result['exit_code'] == 0 else 'FAIL'} {name} ({result['seconds']}s, exit={result['exit_code']})", flush=True)
    evidence['completed_at'] = datetime.now(timezone.utc).isoformat()
    evidence['all_selected_passed'] = all(row['exit_code'] == 0 for row in evidence['results'])
    evidence['full_suite_passed'] = set(selected) == set(known) and evidence['all_selected_passed']
    save()
    return 0 if evidence['all_selected_passed'] else 1


if __name__ == '__main__':
    sys.exit(run())
