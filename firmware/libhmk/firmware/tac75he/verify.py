"""Reproduce the header + application image for the tested TAC75 HE only."""
import argparse
import hashlib
from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parents[2]
BUILD = ROOT / ".pio/build/tac75he/firmware.bin"
TESTED = ROOT / "firmware/tac75he/probe_ryflash.bin"
APP_HASH = "25bfee2bedaf514336b198844ee312813972287cec6fc93589ed23f9c03b85df"
IMAGE_HASH = "ea42f098c65829e3ee8c6f09c4a21b51bcff816c6ffe2d9537d70622c3a6b357"
HEADER = b"AT32F405 8KMKB  ".ljust(512, b"\0")


def check(ok, what):
    if not ok:
        raise ValueError(what)


def package(blob):
    check(len(blob) == 31528 + 16, "Unexpected build size. This verifier targets the reference build.")
    check(blob[-8:-4] == b"UFD\x10", "Expected the 16-byte DFU suffix from this build")
    check((zlib.crc32(blob[:-4]) ^ 0xffffffff) == int.from_bytes(blob[-4:], "little"),
          "DFU suffix CRC mismatch")
    app = blob[:-16]
    check(struct.unpack_from("<II", app) == (0x200197FC, 0x0800AFB9), "Wrong application vectors")
    check(hashlib.sha256(app).hexdigest() == APP_HASH, "Application differs from the tested build")
    image = HEADER + app
    check(hashlib.sha256(image).hexdigest() == IMAGE_HASH, "Image differs from the tested package")
    return image


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build", type=Path, default=BUILD)
    args = parser.parse_args()
    image = package(args.build.read_bytes())
    check(image == TESTED.read_bytes(), "The committed image differs from the build")
    print("Exact match with the tested 32,040-byte package.", IMAGE_HASH)
    print("Verified offline. No keyboard accessed.")


if __name__ == "__main__":
    main()
