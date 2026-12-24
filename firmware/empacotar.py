"""Junta o cabeçalho do bootloader ao firmware compilado, para o app gravar."""

import struct
from pathlib import Path

here = Path(__file__).parent
app = (here / "libhmk/.pio/build/tac75he/firmware.bin").read_bytes()[:-16]
stack, reset = struct.unpack_from("<II", app)
assert 0x20000000 < stack <= 0x20019800 and 0x08005200 < reset < 0x08005200 + len(app) and reset & 1
assert 0x08005200 + len(app) <= 0x08025800 and b"TAC75HE\0" in app
out = here / "pronto/tac75he.bin"
out.write_bytes(b"AT32F405 8KMKB  ".ljust(512, b"\0") + app)
print(out, out.stat().st_size, "bytes")
