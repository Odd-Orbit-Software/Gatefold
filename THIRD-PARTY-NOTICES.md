# Third-party notices

## Pimoroni inky

The EL133UF1 panel driver (`crates/gatefold-panel/src/el133uf1.rs`) adapts
the command sequence, the pin assignments and the frame layout of
`inky/inky_el133uf1.py` from <https://github.com/pimoroni/inky>. The panel
profile adapts the palette values of the same file. The driver test fixture
(`crates/gatefold-panel/tests/fixtures/el133uf1-pimoroni-2.8.0.json`) is a
record of the bytes that this library sends.

The UC8159 panel driver (`crates/gatefold-panel/src/uc8159.rs`) adapts the
command sequence and the pin assignments of `inky/inky_uc8159.py` from the
same library. The 7-colour panel profiles adapt the palette values of that
file. The fixtures `uc8159-*-pimoroni-2.8.0.json` in the same folder are
records of the bytes that this library sends.

The AC073TC1A panel driver (`crates/gatefold-panel/src/ac073tc1a.rs`)
adapts the command sequence and the pin assignments of
`inky/inky_ac073tc1a.py` from the same library. The E640 and E673 panel
driver (`crates/gatefold-panel/src/e6xx.rs`) adapts those of
`inky/inky_e640.py` and `inky/inky_e673.py`. The profiles of these panels
adapt the palette values of those files. The fixtures
`ac073tc1a-*-pimoroni-2.8.0.json`, `e640-*-pimoroni-2.8.0.json` and
`e673-*-pimoroni-2.8.0.json` are records of the bytes that this library
sends.

```
MIT License

Copyright (c) 2018 Pimoroni Ltd.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Archivo

The web UI uses the Archivo typeface (`web/src/fonts/archivo-latin.woff2`),
by the Archivo Project Authors (Omnibus-Type). The SIL Open Font License,
version 1.1, applies to it. The full licence is in `web/src/fonts/OFL.txt`.

The panel layouts use three static cuts of the same typeface
(`crates/gatefold-render/fonts/archivo-*.ttf`). The script
`tools/fonts/make-panel-fonts.sh` makes them from the variable font. The
same licence applies. Its full text is in `crates/gatefold-render/fonts/OFL.txt`.

## Noto Sans

The Noto Project Authors made Noto Sans and its script families. The panel
layouts use cuts of Noto Sans and of Noto Sans Thai, Arabic, Hebrew and
Devanagari.
The cuts are in `crates/gatefold-render/fonts/noto/`. The SIL
Open Font License, version 1.1, applies to them. The full licence is in
`crates/gatefold-render/fonts/noto/OFL.txt`. For CJK text, Gatefold reads
Noto Sans CJK from the system (the `fonts-noto-cjk` package). Gatefold does
not include that font.
