"""Check that every required offline shell asset is served by the packaged executable."""
import argparse
from html.parser import HTMLParser
import os
from pathlib import Path
import re
import runpy
import secrets
import socket
import tempfile
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, build_opener

service = runpy.run_path(str(Path(__file__).with_name('test-windows-upgrade.py')))['service']
CONTENT_TYPES = {
    '/': 'text/html', '.js': 'text/javascript', '.css': 'text/css',
    '.png': 'image/png', '.json': 'application/json',
    '.xlsx': 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
}


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class Shell(HTMLParser):
    def __init__(self):
        super().__init__()
        self.paths = set()

    def handle_starttag(self, tag, attrs):
        fields = dict(attrs)
        if tag == 'script' and fields.get('src'):
            raw = fields['src']
        elif tag == 'link' and fields.get('rel') in ('stylesheet', 'preconnect', 'dns-prefetch', 'preload', 'modulepreload'):
            raw = fields.get('href')
        else:
            return
        assert raw and raw.startswith('/') and not urlsplit(raw).netloc, (tag, raw)
        parsed = urlsplit(raw)
        assert not (parsed.query or parsed.fragment), (tag, raw)
        self.paths.add(parsed.path)


def exercise(exe):
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        port = sock.getsockname()[1]
    # Hold the isolated data directory until the server exits.
    with tempfile.TemporaryDirectory(prefix='nes-package-shell-') as data:
        env = {k: v for k, v in os.environ.items() if not k.upper().startswith('NES_')}
        env.update(NES_TEST_DATA=data, NES_TEST_PORT=str(port),
                   NES_OPERATOR_PASSWORD=secrets.token_urlsafe(20), NES_SUPERVISOR_PASSWORD=secrets.token_urlsafe(20))
        url = f'http://127.0.0.1:{port}'
        opener = build_opener(ProxyHandler({}), NoRedirect())

        def read(path, expected_type):
            with opener.open(url + path, timeout=5) as response:
                assert response.geturl() == url + path, path
                assert response.status == 200, path
                assert response.headers.get_content_type() == expected_type, (path, response.headers.get_content_type())
                body = response.read()
                assert body, path
                return body

        with service(exe, env, url):
            shell = Shell()
            shell.feed(read('/', 'text/html').decode('utf-8'))
            assert {'/app.js', '/local.js', '/local-offline.js'} <= shell.paths
            worker = read('/local-worker.js', 'text/javascript').decode('utf-8').replace('\r\n', '\n')
            declaration = re.search(r'^const ASSETS = \[([^\n]+)\];$', worker, re.MULTILINE)
            assert declaration, 'offline shell manifest not found'
            literals = declaration[1].split(', ')
            assert all(re.fullmatch(r"'/[A-Za-z0-9_./-]*'", segment) for segment in literals), literals
            paths = [segment[1:-1] for segment in literals]
            assert len(set(paths)) == len(paths), 'duplicate cached path'
            assert shell.paths <= set(paths), sorted(shell.paths.difference(paths))
            assert {'/', '/cadre-logo.png', '/fire-attachments-data.json', '/power-check.png', '/scrap-import-template.xlsx'} <= set(paths)
            for path in paths:
                if path != '/':
                    read(path, CONTENT_TYPES[Path(path).suffix])
            print(f'PASS: {len(shell.paths)} HTML assets all in offline manifest; {len(paths)} cached routes served with expected MIME')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    args = parser.parse_args()
    exercise(args.executable.resolve(strict=True))
