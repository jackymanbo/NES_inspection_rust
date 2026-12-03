"""Capture local asset and service-worker evidence without signing in or editing the package."""
import argparse
import json
import os
import runpy
import secrets
import socket
import sys
import tempfile
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import TimeoutError, sync_playwright

SERVER = Path(__file__).resolve().parents[1] / 'local-server'
service = runpy.run_path(str(SERVER / 'test-windows-upgrade.py'))['service']


def snapshot(page, context, url, deadline, restart=False, worker=True):
    network = {}

    def record(request, state, status=None):
        if not request.url.startswith(url + '/'):
            return
        entry = network.setdefault(request, dict(path=urlsplit(request.url).path, status=None))
        entry['state'] = state
        if status is not None:
            entry['status'] = status

    hooks = [
        ('request', lambda req: record(req, 'requested')),
        ('response', lambda res: record(res.request, 'response', res.status)),
        ('requestfinished', lambda req: record(req, 'finished')),
        ('requestfailed', lambda req: record(req, 'failed')),
    ]
    for event, callback in hooks:
        context.on(event, callback)
    phase = 'load' if restart else 'domcontentloaded'
    try:
        page.goto(url, wait_until=phase, timeout=deadline)
        if not worker:
            phase = 'login_button'
            page.locator('#loginButton').wait_for(timeout=deadline)
        else:
            phase = 'service_worker_control'
            page.wait_for_function('() => navigator.serviceWorker.controller !== null', timeout=deadline)
        phase = 'completed'
    except TimeoutError:
        pass
    finally:
        for event, callback in hooks:
            context.remove_listener(event, callback)
    return dict(phase=phase, network=list(network.values()))


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    parser.add_argument('output', type=Path, help='New evidence directory')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--restart', action='store_true', help='Reuse a browser page while replacing the server on the same port each round')
    mode.add_argument('--fresh-blocked', action='store_true', help='Open a new isolated Chrome context per round with service workers blocked')
    parser.add_argument('--http-trace', action='store_true', help='Emit only local Rust path and socket receipts on stderr')
    parser.add_argument('--rounds', type=int, default=12)
    parser.add_argument('--deadline-ms', type=int, default=12000)
    args = parser.parse_args()
    if not 1 <= args.rounds <= 100 or args.deadline_ms < 1000:
        parser.error('require 1–100 rounds and a deadline of at least 1000 ms')
    exe, out = args.executable.resolve(strict=True), args.output.resolve()
    out.mkdir(exist_ok=False)
    with tempfile.TemporaryDirectory(prefix='nes-shell-audit-') as data, sync_playwright() as pw:
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            port = sock.getsockname()[1]
        url = f'http://127.0.0.1:{port}'
        env = dict(os.environ, NES_TEST_DATA=data, NES_TEST_PORT=str(port),
                   NES_OPERATOR_PASSWORD=secrets.token_urlsafe(24), NES_SUPERVISOR_PASSWORD=secrets.token_urlsafe(24))
        if args.http_trace:
            env['NES_TEST_HTTP_TRACE'] = '1'
        (out / 'server-port.txt').write_text(str(port)+'\n',encoding='ascii')
        def save_report(i, report):
            (out / f'round-{i:03}.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
            stalled = [row['path'] for row in report['network'] if row['state'] != 'finished']
            print(f'{i}: {report["phase"]}, {len(report["network"])} requests; unfinished: {stalled}', flush=True)
            return report['phase'] != 'completed'

        failures = 0
        with pw.chromium.launch(channel='chrome', args=[f'--log-net-log={out / "netlog.json"}']) as browser:
            if args.restart:
                context = browser.new_context(service_workers='block')
                page = context.new_page()
                for i in range(1, args.rounds + 1):
                    with service(exe, env, url):
                        failed = save_report(i, snapshot(page, context, url, args.deadline_ms, restart=True, worker=False))
                    if failed:
                        failures += 1
                        break  # Preserve the first occurrence and its exact socket state.
            else:
                with service(exe, env, url):
                    previous = None
                    for i in range(1, args.rounds + 1):
                        context = browser.new_context(service_workers='block' if args.fresh_blocked else 'allow')
                        failures += save_report(i, snapshot(context.new_page(), context, url, args.deadline_ms, worker=not args.fresh_blocked))
                        if failures and args.fresh_blocked:
                            break  # Leave only the first stalled network context to diagnose.
                        if previous:
                            previous.close()
                        previous = context
    return int(failures > 0)


if __name__ == '__main__':
    sys.exit(run())
