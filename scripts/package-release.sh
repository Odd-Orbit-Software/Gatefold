#!/bin/sh
# Put the files of a release in a folder:
#
#   sh scripts/package-release.sh VERSION BINARY OUTPUT
#
# OUTPUT gets:
#   gatefold-aarch64.tar.gz          binary, systemd units, install script, licence
#   gatefold-aarch64                 the binary alone, for updates
#   BUILD.json                       the version and the source commit
#   SHA256SUMS                       the SHA-256 of each file above
# The release workflow signs SHA256SUMS (SHA256SUMS.sig).
set -eu
version=${1:?usage: package-release.sh VERSION BINARY OUTPUT}
binary=${2:?usage: package-release.sh VERSION BINARY OUTPUT}
out=${3:?usage: package-release.sh VERSION BINARY OUTPUT}
root=$(cd "$(dirname "$0")/.." && pwd)

# The binary must be a 64-bit ARM Linux executable.
head -c 20 "$binary" | od -An -tx1 | tr -d ' \n' | grep -q '^7f454c460201.\{24\}b700' \
  || { echo "$binary is not a 64-bit ARM Linux executable" >&2; exit 1; }

mkdir -p "$out"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
dir="$stage/gatefold"
mkdir "$dir"
install -m 0755 "$binary" "$dir/gatefold"
install -m 0644 "$root/deploy/gatefold.service" "$dir/gatefold.service"
install -m 0644 "$root/deploy/gatefold-update.service" "$dir/gatefold-update.service"
install -m 0644 "$root/deploy/gatefold-update.path" "$dir/gatefold-update.path"
install -m 0755 "$root/scripts/install-pi.sh" "$dir/install-pi.sh"
install -m 0644 "$root/LICENCE.md" "$dir/LICENCE.md"
tar -C "$stage" --owner=0 --group=0 --numeric-owner -czf "$out/gatefold-aarch64.tar.gz" gatefold
install -m 0755 "$binary" "$out/gatefold-aarch64"
commit=$(git -C "$root" rev-parse HEAD)
printf '{\n  "version": "%s",\n  "tag": "v%s",\n  "source_commit": "%s",\n  "platform": "aarch64-unknown-linux-gnu"\n}\n' \
  "$version" "$version" "$commit" > "$out/BUILD.json"
(cd "$out" && sha256sum gatefold-aarch64.tar.gz gatefold-aarch64 BUILD.json > SHA256SUMS)
ls -l "$out"
