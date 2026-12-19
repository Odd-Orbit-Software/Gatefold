"""Record the hardware sequence of the Pimoroni EL133UF1 driver, without hardware.

Run on a machine that has the Pimoroni `inky` package (any version 2.x that has
`inky_el133uf1`). The script replaces the GPIO lines, the SPI bus and
`time.sleep` with recorders, calls `show()` one time for each speed, and writes
a JSON transcript to stdout.

The Gatefold EL133UF1 driver tests compare their own sequence to this file.
"""
import hashlib
import json
import sys

import numpy
from gpiod.line import Value

import inky.inky_el133uf1 as drv
from inky.inky_el133uf1 import Inky

PINS = {26: "cs0", 16: "cs1", 22: "dc", 27: "reset"}


def test_frame():
    """1600 x 1200 frame of native colour codes. The pattern is not symmetric,
    so a wrong rotation or split changes the hash."""
    codes = numpy.array([0, 1, 2, 3, 5, 6], dtype=numpy.uint8)
    y, x = numpy.mgrid[0:1200, 0:1600]
    return codes[((x // 7) + (y // 13) + (x * y // 977)) % 6].astype(numpy.uint8)


class Recorder:
    def __init__(self):
        self.events = []
        self.after_drf = False
        self.busy_reads = 0

    def spi(self, data):
        data = bytes(data)
        if len(data) <= 64:
            self.events.append({"op": "spi", "data": data.hex()})
        else:
            self.events.append({"op": "spi", "len": len(data),
                                "sha256": hashlib.sha256(data).hexdigest()})
        if data == bytes([0x12]):
            self.after_drf = True


class FakeGpio:
    def __init__(self, rec):
        self.rec = rec

    def set_value(self, pin, value):
        self.rec.events.append({"op": "gpio", "pin": PINS[pin],
                                "level": 1 if value == Value.ACTIVE else 0})

    def get_value(self, pin):
        # Busy is active-low. After DRF, report "busy" one time, then "ready".
        if self.rec.after_drf:
            self.rec.after_drf = False
            return Value.INACTIVE
        return Value.ACTIVE


class FakeSpi:
    def __init__(self, rec):
        self.rec = rec

    def open(self, bus, dev):
        pass

    def xfer3(self, data):
        self.rec.spi(data)

    def writebytes(self, data):
        self.rec.spi(data)


def capture(speed_name):
    rec = Recorder()
    drv.time.sleep = lambda s: rec.events.append({"op": "sleep", "ms": round(s * 1000)})
    panel = Inky(resolution=(1600, 1200), speed=getattr(Inky, speed_name))
    panel._gpio = FakeGpio(rec)
    panel._spi_bus = FakeSpi(rec)
    panel._gpio_setup = True
    panel.cs0_pin, panel.cs1_pin = 26, 16
    panel.dc_pin, panel.reset_pin, panel.busy_pin = 22, 27, 17
    panel.buf = test_frame()
    panel.show()
    # Busy polling sleeps depend on timing, not on the protocol. Remove them.
    events = [e for e in rec.events if not (e["op"] == "sleep" and e["ms"] in (10, 100))]
    return events


frame = test_frame()
out = {
    "source": "pimoroni/inky inky_el133uf1.py",
    "inky_version": __import__("importlib.metadata").metadata.version("inky"),
    "frame_pattern": "codes[(x//7 + y//13 + x*y//977) % 6], codes = [0,1,2,3,5,6]",
    "frame_sha256": hashlib.sha256(frame.tobytes()).hexdigest(),
    "speeds": {name: capture(name) for name in ("NORMAL", "MEDIUM", "FAST")},
}
json.dump(out, sys.stdout, indent=1)
sys.stdout.write("\n")
