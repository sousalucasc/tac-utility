"""Gera, a partir de tac75-specs/dados, as curvas e os switches:

- curvas.h, para o firmware
- app/crates/model/src/switches.rs, para o app

O índice de um switch fica gravado no teclado: um novo entra com o próximo id,
e nenhum id muda de dono.
"""

import csv
from pathlib import Path

here = Path(__file__).parent
data = here / "../../tac75-specs/dados"

rows = list(csv.reader(open(data / "curvas-switch-v502.csv", encoding="utf8")))[1:]
curves = []
for column in range(1, 8):
    um = [round(float(row[column]) * 1000) for row in rows]
    um.append(um[-1])
    for i in range(1, len(um)):
        um[i] = max(um[i], um[i - 1])
    assert len(um) == 257
    curves.append(um)

listed = list(csv.DictReader(open(data / "switches.csv", encoding="utf8")))
switches = sorted(listed, key=lambda s: int(s["id"]))
assert [int(s["id"]) for s in switches] == list(range(len(switches)))
travel = lambda s: round(float(s["curso_mm"]) * 1000)
# A curva só vale como medida nos switches que o firmware da Akko conhece.
MEASURED = range(1, 8)
for s in switches:
    if int(s["id"]) in MEASURED:
        assert travel(s) == curves[int(s["curva"])][-1], s

lines = ["// Gerado por gerar_curvas.py. Não edite.", "", "#pragma once", "", '#include "tecla.h"', ""]
lines += [f"#define CURVE_COUNT {len(curves)}", f"#define SWITCH_COUNT {len(switches)}", ""]
lines += ["static const curve_t curves[CURVE_COUNT] = {"]
for i, um in enumerate(curves):
    lines += [f"    // Curva {i} do firmware da Akko", "    {{"]
    lines += ["        " + ", ".join(map(str, um[at : at + 16])) + "," for at in range(0, 257, 16)]
    lines += ["    }},"]
lines += ["};", "", "static const switch_t switches[SWITCH_COUNT] = {"]
lines += [f"    {{{s['curva']}, {travel(s)}}}, // {s['marca']} {s['nome']}" for s in switches]
lines += ["};", ""]
(here / "curvas.h").write_text("\n".join(lines), encoding="utf8", newline="\n")

flag = lambda on: "true" if on else "false"
lines = ["//! Gerado por firmware/nucleo/gerar_curvas.py. Não edite.", "", "use crate::Switch;", ""]
lines += ["/// Na ordem dos índices gravados no teclado.", "#[rustfmt::skip]", "pub const SWITCHES: &[Switch] = &["]
for s in switches:
    lines += [
        f'    Switch {{ brand: "{s["marca"]}", name: "{s["nome"]}", travel: {travel(s)}, '
        f'measured: {flag(int(s["id"]) in MEASURED)}, published: {flag(s["curso_publicado"] == "1")}, '
        f'housing: 0x{s["caixa"]}, stem: 0x{s["haste"]} }},'
    ]
lines += ["];", "", "/// Ordem em que aparecem na tela.", "#[rustfmt::skip]", "pub const LISTED: &[u8] = &["]
order = [s["id"] for s in listed]
lines += ["    " + ", ".join(order[at : at + 20]) + "," for at in range(0, len(order), 20)]
lines += ["];", ""]
out = here / "../../app/crates/model/src/switches.rs"
out.write_text("\n".join(lines), encoding="utf8", newline="\n")
