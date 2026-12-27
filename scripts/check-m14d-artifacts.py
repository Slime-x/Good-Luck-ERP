"""Check the tracked file inventory and the local release payloads."""

import json
import re
import subprocess
import sys
from pathlib import Path


def git(*args):
    return subprocess.check_output(['git', *args], text=True)


private_path = re.compile(
    r'(^|/)(\.env(?:\.|/|$)|database-origin\.json$)|'
    r'\.(?:sqlite3?|db|xlsx?|xlsm|csv|pdf|key|pem|pfx|p12|log)(?:-|$)', re.I,
)
candidate_paths = git('ls-files', '--cached', '--others', '--exclude-standard', '-z').split('\0')
history_paths = git('log', '--all', '--format=', '--name-only').splitlines()
assert not any(private_path.search(path) for path in candidate_paths + history_paths), 'Private file type in Git inventory'
credentials = re.compile(
    rb'-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----|'
    rb'\bgh[pousr]_[A-Za-z0-9]{35,}\b|\bgithub_pat_[A-Za-z0-9_]{60,}\b|\bAKIA[A-Z0-9]{16}\b'
)
for path in set(candidate_paths) - {''}:
    file = Path(path)
    if file.is_file() and file.suffix in {'.json', '.toml', '.yaml', '.yml', '.sh', '.rs', '.ts', '.tsx', '.md', '.js', '.txt'}:
        assert not credentials.search(file.read_bytes()), f'Credential marker in {path}'

settings = json.loads(Path('src-tauri/tauri.conf.json').read_text())
security = settings['app']['security']
capability, = security['capabilities']
assert capability['local'] is True and capability['windows'] == ['main'] and 'remote' not in capability
assert all(name.startswith('allow-') or name in {
    'core:event:allow-listen', 'core:event:allow-unlisten', 'core:window:allow-destroy',
} for name in capability['permissions'])
assert "default-src 'none'" in security['csp'] and 'unsafe-' not in security['csp']

viewer = Path(sys.argv[1])
fixed = {
    '_headers', 'apple-touch-icon.png', 'icon-192.png', 'icon-512.png', 'index.html',
    'inter-OFL.txt', 'manifest.webmanifest', 'sambat-Apache-2.0.txt', 'sambat-NOTICE.txt', 'sw.js',
}
files = {path.relative_to(viewer).as_posix() for path in viewer.rglob('*') if path.is_file()}
assert fixed <= files and all(re.fullmatch(r'assets/[\w.-]+\.(?:js|css|wasm|woff2)', path) for path in files - fixed)
assert not any(path.is_symlink() for path in viewer.rglob('*'))
headers = (viewer / '_headers').read_text()
assert "default-src 'none'" in headers and "connect-src 'self'" in headers
assert "form-action 'none'" in headers and "frame-ancestors 'none'" in headers

for package in sys.argv[2:]:
    paths = set(subprocess.check_output(['bsdtar', '-tf', package], text=True).splitlines())
    assert paths == {
        '.BUILDINFO', '.MTREE', '.PKGINFO', 'usr/', 'usr/bin/', 'usr/bin/good-luck-footwear-erp',
        'usr/share/', 'usr/share/applications/', 'usr/share/applications/good-luck-footwear-erp.desktop',
        'usr/share/icons/', 'usr/share/icons/hicolor/', 'usr/share/icons/hicolor/128x128/',
        'usr/share/icons/hicolor/128x128/apps/', 'usr/share/icons/hicolor/128x128/apps/good-luck-footwear-erp.png',
    }, package
    executable = subprocess.check_output(['bsdtar', '-xOf', package, 'usr/bin/good-luck-footwear-erp'])
    assert executable.startswith(b'\x7fELF') and not credentials.search(executable), package
    # The -1 artifact is a reconstruction of the published build used only for the upgrade fixture.
    if Path(package).name.endswith('-2-x86_64.pkg.tar.zst'):
        assert (Path.home().as_posix() + '/').encode() not in executable, 'Candidate embeds a local build path'
print(f'Git and capability checks passed. Validated {len(files)} viewer files and {len(sys.argv[2:])} installer inventories.')
