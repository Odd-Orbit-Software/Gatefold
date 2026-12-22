"""Record the hardware sequence of a Pimoroni driver for a panel with one
controller, without hardware.

Run on a machine that has the Pimoroni `inky` package, version 2.8.0:

    python capture_inky_one_controller.py uc8159-600x448 > uc8159-600x448-pimoroni-2.8.0.json

The script replaces the GPIO lines, the SPI bus, the EEPROM read, `time.sleep`
and the busy wait with recorders. It calls `show()` one time for each speed of
the panel and writes a JSON transcript to stdout.

The Gatefold driver tests compare their own sequence to these files. The
`busy_wait` events show where Pimoroni waits and for how long. The Gatefold
drivers follow the busy line there, so the tests do not compare these events.
"""
import hashlib
import importlib
import importlib.metadata
import json
import sys

import numpy
from gpiod.line import Value

ACEP7 = [0, 1, 2, 3, 4, 5, 6]
SPECTRA6 = [0, 1, 2, 3, 5, 6]
SPEEDS = ("NORMAL", "MEDIUM", "FAST")

# name: (module, (width, height), native codes, speeds)
MODELS = {
    "uc8159-600x448": ("inky.inky_uc8159", (600, 448), ACEP7, None),
    "uc8159-640x400": ("inky.inky_uc8159", (640, 400), ACEP7, None),
    "ac073tc1a-800x480": ("inky.inky_ac073tc1a", (800, 480), ACEP7, None),
    "e640-600x400": ("inky.inky_e640", (600, 400), SPECTRA6, SPEEDS),
    "e673-800x480": ("inky.inky_e673", (800, 480), SPECTRA6, SPEEDS),
}
PINS = {8: "cs0", 22: "dc", 27: "reset"}


def test_frame(width, height, codes):
    """A frame of native colour codes. The pattern is not symmetric, so a
    wrong rotation changes the hash."""
    table = numpy.array(codes, dtype=numpy.uint8)
    y, x = numpy.mgrid[0:height, 0:width]
    return table[((x // 7) + (y // 13) + (x * y // 977)) % len(codes)].astype(numpy.uint8)


class Recorder:
    def __init__(self):
        self.events = []
        self.pending = bytearray()

    def flush(self):
        """Consecutive SPI writes become one event: some drivers send a
        buffer one byte at a time."""
        if not self.pending:
            return
        data = bytes(self.pending)
        self.pending = bytearray()
        if len(data) <= 64:
            self.events.append({"op": "spi", "data": data.hex()})
        else:
            self.events.append({"op": "spi", "len": len(data),
                                "sha256": hashlib.sha256(data).hexdigest()})

    def add(self, event):
        self.flush()
        self.events.append(event)


class FakeGpio:
    def __init__(self, rec):
        self.rec = rec

    def set_value(self, pin, value):
        self.rec.add({"op": "gpio", "pin": PINS[pin],
                      "level": 1 if value == Value.ACTIVE else 0})

    def get_value(self, pin):
        raise AssertionError("the busy wait is replaced: nothing reads a line")


class FakeSpi:
    def __init__(self, rec):
        self.rec = rec

    def open(self, bus, dev):
        pass

    def xfer(self, data):
        self.rec.pending.extend(bytes(data))

    xfer3 = xfer
    writebytes = xfer


def capture(model, speed_name):
    module, resolution, codes, _ = MODELS[model]
    drv = importlib.import_module(module)
    rec = Recorder()
    drv.time.sleep = lambda s: rec.add({"op": "sleep", "ms": round(s * 1000)})
    drv.eeprom.read_eeprom = lambda **kwargs: None
    kwargs = {"resolution": resolution}
    if speed_name is not None:
        kwargs["speed"] = getattr(drv.Inky, speed_name)
    panel = drv.Inky(**kwargs)
    panel._gpio = FakeGpio(rec)
    panel._spi_bus = FakeSpi(rec)
    panel._gpio_setup = True
    panel._busy_wait = lambda timeout=40.0: rec.add({"op": "busy_wait", "ms": round(timeout * 1000)})
    panel.buf = test_frame(*resolution, codes)
    panel.show()
    rec.flush()
    return rec.events


def main():
    if len(sys.argv) != 2 or sys.argv[1] not in MODELS:
        sys.exit("usage: capture_inky_one_controller.py " + "|".join(MODELS))
    model = sys.argv[1]
    module, (width, height), codes, speeds = MODELS[model]
    frame = test_frame(width, height, codes)
    out = {
        "source": "pimoroni/inky " + module.split(".")[1] + ".py",
        "inky_version": importlib.metadata.version("inky"),
        "model": model,
        "frame_pattern": "codes[(x//7 + y//13 + x*y//977) %% %d], codes = %s" % (len(codes), codes),
        "frame_sha256": hashlib.sha256(frame.tobytes()).hexdigest(),
        "speeds": {name or "NORMAL": capture(model, name) for name in (speeds or (None,))},
    }
    json.dump(out, sys.stdout, indent=1)
    sys.stdout.write("\n")


main()
