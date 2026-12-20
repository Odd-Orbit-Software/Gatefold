# Versions, CI and releases

A merge to `main` makes a release. This page tells you how to set the
version, what CI does, and how the workflow signs the release.

## Versions

Gatefold uses semantic versions: `MAJOR.MINOR.PATCH`. The version is in
`Cargo.toml`, in `[workspace.package]`. It is the version of the next
release.

Each branch that changes code must set a new version:

| Change | Number to increase | Example |
|---|---|---|
| A fix | The patch number | 0.1.0 to 0.1.1 |
| A new feature | The minor number. Set the patch number to 0 | 0.1.1 to 0.2.0 |
| A breaking change to the JSON API or to the settings | The major number. Set the other numbers to 0 | 0.2.0 to 1.0.0 |

A branch with many changes increases one number one time. Use the largest
change of the branch to select the number.

Do these steps on the branch:

1. Change the version in `Cargo.toml`.
2. Run `cargo check`. This command writes the new version to `Cargo.lock`.
   CI uses `--locked` and fails if `Cargo.lock` is not up to date.
3. Add a `## X.Y.Z` section to `changelog.md`. The release notes come from
   this section.
4. Run `python3 scripts/version.py check --base origin/main`.

A branch that changes only documentation or CI files does not need a new
version. `scripts/version.py` has the list of these paths (`NO_RELEASE`).

## CI

There are three workflows in `.github/workflows`.

| Workflow | When it runs | What it does |
|---|---|---|
| `check.yml` | Each push to a branch that is not `main` | The version check, the web UI build, `cargo fmt`, clippy, the tests and the handbook build |
| `release.yml` | Each push to `main` | The checks of `check.yml`. If the version has no tag, it also builds, signs and publishes the release |
| `pages.yml` | Each push to `main` | Builds the handbook and publishes it to GitHub Pages |

Changes to `main` come only from a merge. Thus CI tests each commit on the
branch, and tests `main` again at the merge.

The web UI check builds `web/dist` again and compares it with the committed
files. If you change `web/src`, build the web UI and commit `web/dist`.

## The release job

When `main` has a version with no `vX.Y.Z` tag, `release.yml` does these
steps:

1. It builds `gatefold` on an ARM64 runner (`ubuntu-24.04-arm`) with
   Rust 1.96.0 and `--locked`.
2. It runs `scripts/package-release.sh`. This script makes these files:

   | File | Content |
   |---|---|
   | `gatefold-aarch64.tar.gz` | The binary, `gatefold.service`, the two update units, `install-pi.sh` and `LICENCE.md`, in a `gatefold/` folder |
   | `gatefold-aarch64` | The binary alone, for updates |
   | `BUILD.json` | The version, the tag, the source commit and the platform |
   | `SHA256SUMS` | The SHA-256 hash of each file above |

3. It signs `SHA256SUMS` with the release key. The signature is
   `SHA256SUMS.sig`. Then it checks the signature with
   `deploy/release-key.pub`. If the key and the public key do not match,
   the job stops.
4. It makes the GitHub release `vX.Y.Z` on the merge commit. The release
   notes are the `## X.Y.Z` section of `changelog.md`.

The update helper on the Pi uses `gatefold-aarch64`, `BUILD.json`,
`SHA256SUMS` and `SHA256SUMS.sig`. Read [Updates from the web UI](updates.md).

The file names do not contain the version. Thus this address always gives
the latest release:

```text
https://github.com/Odd-Orbit-Software/Gatefold/releases/latest/download/gatefold-aarch64.tar.gz
```

## The release key

The release key is an Ed25519 key. The public key is in
`deploy/release-key.pub`. The private key is a secret of the `release`
environment in GitHub. It is not in the repository.

| Name | Type | Content |
|---|---|---|
| `release` | Environment | The publish job runs in this environment |
| `GATEFOLD_RELEASE_KEY` | Environment secret | The private key in PEM format, encoded as base64 on one line |

To set the secret from the PEM file:

```sh
base64 -w0 release-key.pem
```

Keep a backup of the private key in a safe location. If you lose the key,
make a new key pair, put the new public key in `deploy/release-key.pub` and
set the secret again.

To check a release by hand:

```sh
openssl pkeyutl -verify -rawin -pubin -inkey deploy/release-key.pub \
    -in SHA256SUMS -sigfile SHA256SUMS.sig
sha256sum --check SHA256SUMS
```

## The handbook

`scripts/build-docs.py` builds the handbook with MkDocs. It copies
`docs/usage`, `docs/design` and `docs/images` to a temporary folder and
runs `mkdocs build --strict`. The navigation is in `docs/site/mkdocs.yml`.

To build the handbook on your computer:

```sh
python3 -m venv /tmp/docs-env
/tmp/docs-env/bin/pip install mkdocs==1.6.1
/tmp/docs-env/bin/python scripts/build-docs.py --output /tmp/handbook
```

The handbook is at <https://odd-orbit-software.github.io/Gatefold/>.
