"""Run the existing browser smoke tests with Chrome's external HTTP(S) blocked.

Usage and arguments match smoke.py. Set NES_SMOKE_EXE to a packaged executable.
The OS network and other applications are not changed.
"""
import runpy
import socket
import sys
from pathlib import Path
from unittest.mock import patch

from playwright.sync_api import BrowserType, Error, sync_playwright


def main():
    # Keep this socket bound but unlistened for the whole run. A browser cannot
    # accidentally reach a different process that binds the same proxy port.
    with socket.socket() as unavailable_proxy:
        unavailable_proxy.bind(('127.0.0.1', 0))
        port = unavailable_proxy.getsockname()[1]
        launch = BrowserType.launch

        def launch_blocked(browser_type, **kwargs):
            if kwargs.get('proxy') or any(arg.startswith('--proxy-') for arg in (kwargs.get('args') or ())):
                raise ValueError('smoke tests must not override the external network block')
            options = dict(kwargs)
            options['args'] = [*(kwargs.get('args') or ()),
                               f'--proxy-server=http://127.0.0.1:{port}',
                               '--proxy-bypass-list=127.0.0.1']
            return launch(browser_type, **options)

        with patch.object(BrowserType, 'launch', launch_blocked):
            with sync_playwright() as pw, pw.chromium.launch(channel='chrome') as browser:
                page = browser.new_page()
                for scheme in ('http', 'https'):
                    try:
                        page.goto(f'{scheme}://inspection-egress-test.invalid/', timeout=5000)
                    except Error as exc:
                        if 'net::ERR_PROXY_CONNECTION_FAILED' not in str(exc):
                            raise
                    else:
                        raise AssertionError(f'{scheme} bypassed the closed local proxy')
                print('PASS: Chrome blocked the external HTTP and HTTPS probes; starting the loopback smoke test', flush=True)
            smoke = Path(__file__).with_name('smoke.py')
            sys.argv[0] = str(smoke)
            runpy.run_path(str(smoke), run_name='__main__')


if __name__ == '__main__':
    main()
