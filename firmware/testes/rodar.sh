#!/bin/sh
# Roda todos os testes do firmware montado, 6 por vez.
cd "$(dirname "$0")" || exit 1
export PYTHONUTF8=1
grep -o '^def test_[a-z_0-9]*' testar.py | cut -c5- | xargs -P 6 -n 1 timeout 100 ../../.ferramentas/venv/Scripts/python.exe testar.py
