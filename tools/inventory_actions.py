"""List API action literals from actual index scripts and server sources; not a parity validator."""
import json
import re
from collections import defaultdict
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]


class Scripts(HTMLParser):
    local = []
    external = []

    def handle_starttag(self, tag, attrs):
        src = dict(attrs).get('src')
        if tag != 'script' or not src:
            return
        url = urlsplit(src)
        if url.scheme or url.netloc:
            self.external.append(src)
        else:
            self.local.append(url.path.lstrip('/'))


def matches(paths, pattern):
    index = defaultdict(set)
    for path in paths:
        for hit in re.finditer(pattern, path.read_text(encoding='utf-8-sig')):
            index[hit.group(2)].add(path.relative_to(ROOT).as_posix())
    return {key: sorted(files) for key, files in sorted(index.items())}


def main():
    page = Scripts()
    page.feed((ROOT / 'dist/index.html').read_text(encoding='utf-8-sig'))
    frontend = matches((ROOT / 'dist' / script for script in page.local), r'''(?:\baction\s*:\s*)(['"])([a-z][a-z_0-9]*)\1''')
    backend = matches(sorted((ROOT / 'backend').glob('*.ts')), r'''(?:\baction\s*(?:===|==)\s*|\bcase\s*)(['"])([a-z][a-z_0-9]*)\1''')
    print(json.dumps({'loaded_local_scripts': page.local, 'external_scripts': page.external, 'frontend_action_literals': frontend, 'backend_action_literals': backend}, ensure_ascii=True, indent=2))


if __name__ == '__main__':
    main()
