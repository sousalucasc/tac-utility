"""Gera curvas.h a partir de tac75-specs/dados/curvas-switch-v502.csv."""

import csv
from pathlib import Path

here = Path(__file__).parent
rows = list(csv.reader(open(here / "../../tac75-specs/dados/curvas-switch-v502.csv", encoding="utf8")))[1:]
curves = []
for column in range(1, 8):
    um = [round(float(row[column]) * 1000) for row in rows]
    um.append(um[-1])
    for i in range(1, len(um)):
        um[i] = max(um[i], um[i - 1])
    curves.append((f"Curva {column - 1} do firmware da Akko", um))

# Sem medição, a melhor aproximação é a forma da curva que o teclado já usa.
base = curves[0][1]
curves.insert(0, ("Lekker Tikken, 4 mm. ESTIMADA: falta medir com calibres", [round(v * 4000 / base[-1]) for v in base]))

lines = ["// Gerado por gerar_curvas.py. Não edite.", "", "#pragma once", "", '#include "tecla.h"', ""]
lines += [f"#define CURVE_COUNT {len(curves)}", "", "static const curve_t curves[CURVE_COUNT] = {"]
for name, um in curves:
    assert len(um) == 257
    lines += [f"    // {name}", "    {{"]
    lines += ["        " + ", ".join(map(str, um[i : i + 16])) + "," for i in range(0, 257, 16)]
    lines += ["    }},"]
lines += ["};", ""]
(here / "curvas.h").write_text("\n".join(lines), encoding="utf8", newline="\n")
