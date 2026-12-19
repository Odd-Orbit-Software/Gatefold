#!/bin/sh
# Install or update Gatefold on a Raspberry Pi. Run as root on the Pi:
#
#   sudo sh install-pi.sh ./gatefold ./gatefold.service
#
# The script makes the gatefold user, installs the binary and the systemd
# unit, and starts the service. Prepare SPI and I²C first
# (docs/usage/install-pi.md).
set -eu
# HEIC photos need heif-dec.
if command -v apt-get >/dev/null 2>&1 && ! command -v heif-dec >/dev/null 2>&1; then
  DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends libheif-examples || echo "libheif-examples did not install: HEIC photos fail"
fi
# Japanese, Korean and Chinese text on the panel needs Noto Sans CJK.
if command -v apt-get >/dev/null 2>&1 && [ ! -e /usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc ]; then
  DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends fonts-noto-cjk || echo "fonts-noto-cjk did not install: CJK text shows as boxes"
fi
binary=${1:?usage: install-pi.sh BINARY UNIT}
unit=${2:?usage: install-pi.sh BINARY UNIT}
[ "$(id -u)" = 0 ] || { echo "run this script as root" >&2; exit 1; }

if ! id gatefold >/dev/null 2>&1; then
    useradd --system --home-dir /var/lib/gatefold --no-create-home \
        --shell /usr/sbin/nologin gatefold
fi
for g in spi i2c gpio; do
    getent group "$g" >/dev/null && usermod -a -G "$g" gatefold
done

install -m 0755 "$binary" /usr/local/bin/gatefold.new
mv /usr/local/bin/gatefold.new /usr/local/bin/gatefold
install -m 0644 "$unit" /etc/systemd/system/gatefold.service
systemctl daemon-reload
systemctl enable gatefold.service
systemctl restart gatefold.service
sleep 3
systemctl --no-pager --lines=5 status gatefold.service
