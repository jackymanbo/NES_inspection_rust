"""Hold real login HTTP responses while changing language or closing the dialog."""
import os
import runpy
import secrets
import socket
import sys
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

service = runpy.run_path(str(Path(__file__).with_name('test-windows-upgrade.py')))['service']


def run(executable):
    with tempfile.TemporaryDirectory(prefix='nes-login-language-') as data, sync_playwright() as pw:
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            port = sock.getsockname()[1]
        password = secrets.token_urlsafe(24)
        url = f'http://127.0.0.1:{port}'
        env = dict(os.environ, NES_TEST_PORT=str(port), NES_TEST_DATA=data, NES_OPERATOR_PASSWORD=password,
                   NES_SUPERVISOR_PASSWORD=secrets.token_urlsafe(24))
        with service(executable, env, url), pw.chromium.launch(channel='chrome') as browser:
            page = browser.new_page(service_workers='block')
            page.goto(url, wait_until='domcontentloaded')
            held, errors = [], []
            page.on('pageerror', lambda error: errors.append(str(error)))

            def hold_login(route):
                payload = route.request.post_data_json
                if payload and payload.get('action') == 'login':
                    held.append(route)
                else:
                    route.continue_()

            page.route(url + '/api', hold_login)
            page.evaluate("""() => {
                const original = api;
                api = async body => {
                    try { return await original(body); }
                    finally {
                        if (body.action === 'login') {
                            requestAnimationFrame(() => {
                                document.body.dataset.loginSettled = String(Number(document.body.dataset.loginSettled || 0) + 1);
                            });
                        }
                    }
                };
            }""")
            modal = page.locator('#loginDialog')
            button = page.locator('#loginForm [type=submit]')
            language = page.locator('#primaryLanguage')
            page.locator('#loginButton').click()

            def attempt(entered, expected, index, lang=None, close=False):
                account = page.locator('#loginAccount')
                account.fill('operator')
                page.locator('#loginPassword').fill(entered)
                button.click()
                expect(button).to_have_attribute('aria-busy', 'true')
                if lang:
                    language.select_option(lang)
                    expect(button).to_be_disabled()
                if close:
                    modal.locator('.x').click()
                assert len(held) == 1
                pending = held.pop()
                response = pending.fetch()
                assert response.status == expected
                pending.fulfill(response=response)
                expect(page.locator('body')).to_have_attribute('data-login-settled', str(index))

            attempt('wrong fixture password', 401, 1, lang='es')
            expect(modal).to_be_visible()
            expect(page.locator('#loginError')).to_have_text(page.evaluate("t('invalidLogin')"))
            expect(page.locator('#loginAccount')).to_have_value('operator')
            expect(button).to_be_enabled()
            assert not page.evaluate("localStorage.getItem('inspection_token')")

            attempt(password, 200, 2, lang='en')
            expect(modal).to_have_count(0)
            expect(page.locator('[data-check=eq]')).to_be_visible()
            assert page.evaluate("!!localStorage.getItem('inspection_token')")
            page.locator('#loginButton').click()  # Log out.
            page.locator('#loginButton').click()  # Open a new login dialog.

            attempt(password, 200, 3, close=True)
            expect(modal).to_have_count(0)
            expect(page.locator('[data-check=eq]')).to_have_count(0)
            assert not page.evaluate("localStorage.getItem('inspection_token')")
            assert not errors, errors
            print('PASS: language changes preserve pending login; failed login stays retryable, success closes the dialog, and closing ignores the late token')


if __name__ == '__main__':
    run(Path(sys.argv[1]).resolve(strict=True))
