#!/usr/bin/env python3
"""Build the Gatefold handbook with MkDocs.

  build-docs.py --output DIR

The script copies the handbook pages to a temporary folder, adds the version
and runs `mkdocs build --strict`. The navigation is in docs/site/mkdocs.yml.
"""
import argparse
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

import yaml

ROOT = Path(__file__).resolve().parents[1]
PAGES = 'https://odd-orbit-software.github.io/Gatefold/'
REPO = 'https://github.com/Odd-Orbit-Software/Gatefold'
# A link from the handbook to a file that is not in the handbook.
OUTSIDE = re.compile(r'\]\((?:\.\./)+(planning/[^)]+|[A-Za-z]+\.md)\)')


def build(output):
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']
    with tempfile.TemporaryDirectory() as temp:
        stage = Path(temp)
        docs = stage / 'docs'
        for folder in ['usage', 'design', 'images']:
            shutil.copytree(ROOT / 'docs' / folder, docs / folder)
        shutil.copy(ROOT / 'docs/site/index.md', docs / 'index.md')
        assets = docs / 'assets'
        assets.mkdir()
        shutil.copy(ROOT / 'docs/site/handbook.css', assets)
        # The icon has no intrinsic size. The theme needs one.
        icon = (ROOT / 'web/src/icon.svg').read_text().replace('<svg ', '<svg width="64" height="64" ', 1)
        (assets / 'gatefold.svg').write_text(icon)
        for page in docs.rglob('*.md'):
            text = page.read_text().replace('RELEASE_VERSION', version)
            text = OUTSIDE.sub(lambda m: f']({REPO}/blob/main/docs/{m.group(1)})'
                               if m.group(1).startswith('planning/')
                               else f']({REPO}/blob/main/{m.group(1)})', text)
            page.write_text(text)
        config = yaml.safe_load((ROOT / 'docs/site/mkdocs.yml').read_text())
        config.update(site_name=f'Gatefold {version}', site_url=PAGES, site_dir=str(output),
                      docs_dir=str(docs),
                      copyright=f'Copyright 2026 Odd Orbit Software. '
                                f'<a href="{REPO}/blob/main/LICENCE.md">PolyForm Noncommercial 1.0.0</a>')
        config_file = stage / 'mkdocs.yml'
        config_file.write_text(yaml.safe_dump(config, allow_unicode=True, sort_keys=False))
        subprocess.run([sys.executable, '-m', 'mkdocs', 'build', '--strict', '--quiet',
                        '--config-file', str(config_file)], check=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    if output.exists() and any(output.iterdir()):
        parser.error('Choose an empty output directory.')
    build(output)
