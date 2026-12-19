#!/usr/bin/env python3
"""Gatefold versions: check a branch, and find the release for main.

The version in Cargo.toml ([workspace.package]) is the version of the next
release. Each branch that changes code sets it:

- a fix: the patch number (0.1.0 -> 0.1.1)
- a new feature: the minor number (0.1.1 -> 0.2.0)
- a breaking change to the API or the settings: the major number

Commands:

  version.py current          print the version in Cargo.toml
  version.py check --base REF fail if the branch changes code and does not
                              set a new version with a changelog section
  version.py release          print the version if main must release it,
                              else nothing
  version.py notes VERSION    print the changelog section of VERSION
"""
import argparse
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TAG = re.compile(r'v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)')
# Changes to these paths alone do not need a new version.
NO_RELEASE = ('docs/', 'README.md', 'changelog.md', 'AGENTS.md', '.github/', 'scripts/version.py',
              'scripts/build-docs.py', 'PRODUCT.md', 'DESIGN.md', '.impeccable/')


def current():
    cargo = tomllib.loads((ROOT / 'Cargo.toml').read_text())
    return cargo['workspace']['package']['version']


def parse(version):
    m = TAG.fullmatch('v' + version)
    if not m:
        sys.exit(f'Not a version: {version}')
    return tuple(int(x) for x in m.groups())


def git(*args):
    return subprocess.check_output(['git', '-C', str(ROOT), *args], text=True)


def latest_tag():
    tags = [t for t in git('tag', '--list', 'v*').split() if TAG.fullmatch(t)]
    return max((parse(t[1:]) for t in tags), default=None)


def notes(version):
    text = (ROOT / 'changelog.md').read_text()
    m = re.search(rf'^## {re.escape(version)}\b.*?\n(.*?)(?=^## |\Z)', text, re.M | re.S)
    return m.group(1).strip() if m else None


def check(base):
    version = current()
    now = parse(version)
    last = latest_tag()
    changed = [f for f in git('diff', '--name-only', f'{base}...HEAD').split() if f]
    code = [f for f in changed if not f.startswith(NO_RELEASE)]
    if last and now < last:
        sys.exit(f'Version {version} is lower than the last release v{".".join(map(str, last))}.')
    if last and now == last:
        if code:
            print('These files change the release:', *code[:10], sep='\n  ')
            sys.exit('Set a new version in Cargo.toml: the patch number for a fix, the minor '
                     'number for a feature, the major number for a breaking API change. '
                     'Then add a "## ' + 'X.Y.Z" section to changelog.md.')
        print(f'No code changes. Version {version} stays.')
        return
    if notes(version) is None:
        sys.exit(f'changelog.md has no "## {version}" section.')
    print(f'This branch releases {version} when it merges to main.')


def release():
    version = current()
    if subprocess.run(['git', '-C', str(ROOT), 'rev-parse', '-q', '--verify', f'refs/tags/v{version}'],
                      capture_output=True).returncode == 0:
        return
    print(version)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest='cmd', required=True)
    sub.add_parser('current')
    c = sub.add_parser('check')
    c.add_argument('--base', default='origin/main')
    sub.add_parser('release')
    n = sub.add_parser('notes')
    n.add_argument('version')
    a = p.parse_args()
    if a.cmd == 'current':
        print(current())
    elif a.cmd == 'check':
        check(a.base)
    elif a.cmd == 'release':
        release()
    else:
        text = notes(a.version)
        if text is None:
            sys.exit(f'changelog.md has no "## {a.version}" section.')
        print(text)
