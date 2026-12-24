"""Confere a libhmk sem mudanças contra o firmware publicado para o TAC75 HE.

O único trecho que pode diferir é o bloco gzip de metadados, porque cada versão
do Python compacta de um jeito. Nele, vale o conteúdo descompactado.
"""

import sys
import zlib
from pathlib import Path

root = Path(__file__).parent / "libhmk"
built = (Path(sys.argv[1]) if len(sys.argv) > 1 else root / ".pio/build/tac75he/firmware.bin").read_bytes()[:-16]
known = (root / "firmware/tac75he/probe_ryflash.bin").read_bytes()[512:]


def split(blob):
    start = blob.index(b"\x1f\x8b\x08")
    inflate = zlib.decompressobj(31)
    text = inflate.decompress(blob[start:])
    return blob[:start], text, inflate.unused_data, len(blob)


a, b = split(built), split(known)
assert a == b, "o programa difere do publicado"
print(f"igual ao publicado: {a[3]} bytes, {len(a[1])} de metadados")
