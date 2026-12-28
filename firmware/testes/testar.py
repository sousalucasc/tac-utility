"""Testes do binário final no TAC75 virtual. Um teste por argumento, ou todos."""

import csv
import math
import struct
import sys
import time
import zlib
from pathlib import Path
from random import Random

from unicorn import UC_HOOK_CODE, UC_HOOK_MEM_WRITE
from unicorn.arm_const import UC_ARM_REG_PC, UC_ARM_REG_SP

from emulador import (
    APP,
    BUILD,
    FLASH,
    HEADER,
    OFFICIAL,
    RAM,
    ROOT,
    Board,
    Reset,
    add_calibration,
    calibration,
    new_flash,
    symbols,
)

SYM = symbols()
KEYS = {r[0]: int(r[1]) - 1 for r in list(csv.reader(open(ROOT / "tac75-specs/dados/matriz-teclas.csv", encoding="utf8")))[1:]}
CONFIRM, LOG, MAILBOX = 0x08027000, 0x08027800, 0x08004800
REST, SPAN = 1300, 900
OURS = {CONFIRM, LOG}


def boot(flash, at=REST, fast=False):
    """Liga o teclado. Passa pelo bootloader original, a menos que `fast`."""
    if not fast:
        assert Board(flash, SYM).bootloader() == "aplicativo"
    board = Board(flash, SYM)
    # As posições sem tecla leem zero no sensor, que o firmware inverte.
    board.adc = [at if key in KEYS.values() else 4095 for key in range(90)]
    board.start()
    return board


def real_sensors():
    """Leituras do teclado do usuário com este firmware, soltas."""
    rows = csv.reader(open(ROOT / "tac75-specs/dados/sensores-firmware-proprio-2026-12-24.csv", encoding="utf8"))
    return [int(r[1]) for r in list(rows)[1:]]


def ready(board):
    """Até terminar a medição do repouso."""
    while board.word("counter") < 700:
        board.tick()
    board.ticks(20)
    assert not board.errors, board.errors
    return board


def words(flash, at, n):
    return struct.unpack_from(f"<{n}I", flash, at - FLASH)


def key_state(board, key):
    raw = board.uc.mem_read(board.word_address("key_matrix") + key * SIZE, SIZE)
    return struct.unpack("<HHHH", raw[4:12]) + (raw[17],)


# key_state_t: filtro, 4 leituras, trigger (u16, u8, folga), distance, is_pressed
SIZE = 20
Board.word_address = lambda self, name: self.sym[name]


def move(board, key, to, ms):
    start = board.adc[key]
    for i in range(1, ms + 1):
        board.adc[key] = round(start + (to - start) * i / ms)
        board.tick()


def press(board, key, peak, settled, ms=12):
    move(board, key, REST + peak, ms)
    move(board, key, REST + settled, 5)
    board.ticks(90)
    move(board, key, REST, ms)
    board.ticks(30)


def test_liga_e_digita():
    """As 83 teclas acionam com o código certo, e só elas."""
    board = ready(boot(new_flash()))
    assert board.touched <= OURS | {FLASH + p for p in range(0x38000, 0x40000, 0x800)}, board.touched
    assert not board.keys_sent, board.keys_sent
    keymap = open(BUILD.parents[2] / "keyboards/tac75he/keyboard.json", encoding="utf8").read()
    sent = {}
    for name, key in KEYS.items():
        board.keys_sent.clear()
        board.adc[key] = REST + SPAN
        board.ticks(25)
        assert key_state(board, key)[4] == 1, f"{name} não acionou"
        board.adc[key] = REST
        board.ticks(25)
        assert key_state(board, key)[4] == 0, f"{name} não soltou"
        if name != "Fn":
            assert [on for on, _ in board.keys_sent] == [True, False], (name, board.keys_sent)
            sent[name] = board.keys_sent[0][1]
    assert len(set(sent.values())) == 82, "duas teclas com o mesmo código"
    assert "KC_NO" in keymap
    # Fn + F9 a F10 troca de perfil; Fn + Esc é a crase.
    board.adc[KEYS["Fn"]] = REST + SPAN
    board.ticks(25)
    board.keys_sent.clear()
    board.adc[KEYS["Esc"]] = REST + SPAN
    board.ticks(25)
    assert board.keys_sent == [(True, sent["Grave"])]


def test_posicoes_sem_tecla_nao_digitam():
    """As 7 posições vazias leem como apertadas na placa."""
    empty = set(range(90)) - set(KEYS.values())
    assert len(empty) == 7
    board = boot(new_flash())
    for key in empty:
        board.adc[key] = 4000
    ready(board)
    for i in range(60):
        for key in empty:
            board.adc[key] = 4000 if i % 7 else 0
        board.tick()
    assert not board.keys_sent


def test_folga_no_fundo():
    """Calibra a M pelo USB e confere que o fundo mostra sempre 4,00 mm."""
    flash = new_flash()
    board = ready(boot(flash))
    m = KEYS["M"]
    board.command(66)
    count = lambda reply: reply[1 + m // 2] >> m % 2 * 4 & 15
    press(board, m, 400, 400)
    assert count(board.command(67)) == 0, "um aperto pela metade não conta"
    board.keys_sent.clear()
    press(board, m, 695, 625)
    assert not board.keys_sent, "não digita durante a calibração"
    assert count(board.command(67)) == 1, "um aperto completo basta"
    assert board.command(68)[0] == 68
    bottom = key_state(board, m)[2] - key_state(board, m)[1]
    # Pode medir até 8 a menos, a janela de ruído, e o repouso acompanha a leitura.
    assert 610 <= bottom <= 627, bottom
    other = key_state(board, KEYS["N"])
    assert other[2] - other[1] == 650, "as outras não mudam"

    # Batida forte, tecla assentada e dedo tremendo: sempre o curso inteiro.
    move(board, m, REST + 720, 8)
    move(board, m, REST + 630, 4)
    board.ticks(20)
    for i in range(60):
        board.adc[m] = REST + 622 + i * 7 % 16
        board.tick()
        _, _, _, depth, pressed = key_state(board, m)
        assert (depth, pressed) == (4000, 1), depth

    # Desligar e ligar mantém a calibração.
    board.off()
    board = ready(boot(flash))
    after = key_state(board, m)
    assert after[2] - after[1] == bottom, (after, bottom, board.word("counter"))


def test_rapid_trigger_na_folga():
    board = ready(boot(new_flash()))
    d = KEYS["D"]
    config = struct.pack("<5H4B", 400, 0, 300, 100, 100, 1, 0, 0, 0)
    assert board.command(131, 0, d, 1, *config)[0] == 131
    assert board.command(130, 0, d)[1:15] == config
    # Impossível: atuação dentro da folga.
    bad = struct.pack("<5H4B", 3900, 0, 300, 100, 100, 1, 0, 0, 0)
    assert board.command(131, 0, d, 1, *bad)[0] == 255
    assert board.command(130, 0, d)[1:15] == config
    for ms in (3, 40, 400):
        move(board, d, REST + 650, ms)
        board.ticks(15)
        released = None
        for r in range(650, 300, -1):
            board.adc[d] = REST + r
            board.ticks(2)
            _, _, _, depth, pressed = key_state(board, d)
            if not pressed:
                released = depth
                break
        assert released is not None and 3560 <= released <= 3640, (ms, released)
        move(board, d, REST, 5)
        board.ticks(15)


def test_calibracao_cancela_sozinha():
    board = ready(boot(new_flash()))
    board.command(66)
    board.uc.mem_write(SYM["counter"], struct.pack("<I", board.word("counter") + 120_000))
    board.ticks(5)
    board.adc[KEYS["D"]] = REST + SPAN
    board.ticks(25)
    assert board.keys_sent, "o teclado precisa voltar a digitar"


def test_atualizar_pelo_usb():
    """O comando do app leva ao modo de atualização, sem mexer no bootloader."""
    flash = new_flash()
    before = bytes(flash[:0x4800])
    board = ready(boot(flash))
    try:
        board.command(64)
        raise AssertionError("não reiniciou")
    except Reset:
        board.off()
    assert words(flash, MAILBOX, 1) == (0x55AA55AA,)
    assert flash[:0x4800] == before and not board.errors
    assert Board(flash, SYM).bootloader() == "atualizar"


def hang(flash):
    """Partida em que o firmware trava depois da trava ligada. Devolve o destino."""
    board = Board(flash, SYM)
    if board.bootloader() == "atualizar":
        return "atualizar"
    board = boot(flash, fast=True)
    stuck = SYM["matrix_recalibrate"] & ~1
    board.uc.mem_protect(FLASH, 0x40000, 7)
    board.uc.mem_write(stuck, b"\xfe\xe7")  # b .
    board.uc.mem_protect(FLASH, 0x40000, 5)
    keep = bytes(flash[stuck - FLASH : stuck - FLASH + 2])
    try:
        for _ in range(9000):
            stopped = board.pc & ~1 == stuck
            if stopped:
                board.regs[0x40026008] = 0  # sem sensores, só o tempo passa
            board.tick(20 if stopped else 60_000)
        raise AssertionError("o chip não reiniciou sozinho")
    except Reset:
        board.off()
        flash[stuck - FLASH : stuck - FLASH + 2] = keep
    assert not board.errors, board.errors
    return "reiniciou"


def test_firmware_travado_volta_para_atualizacao():
    """Sem aprovação do app: três partidas ruins e o USB volta, sem tirar o cabo."""
    flash = new_flash()
    results = []
    while not results or results[-1] != "atualizar":
        results.append(hang(flash))
        assert len(results) < 8, "nunca voltou"
    # A quarta partida só pede a atualização e reinicia.
    assert results == ["reiniciou"] * 4 + ["atualizar"], results


def test_aprovado_e_travado_depois():
    """Um defeito que só aparece depois também devolve o teclado."""
    flash = new_flash()
    board = ready(boot(flash))
    assert board.command(65)[0] == 65
    board.off()
    assert words(flash, CONFIRM, 1) == (0xC0F1C0F1,)
    count = 0
    while hang(flash) != "atualizar":
        count += 1
        assert count < 15
    assert count == 11, count


def test_uso_normal_nunca_cai_em_atualizacao():
    """600 partidas boas, com partidas curtas no meio, e a flash dando a volta."""
    flash = new_flash()
    board = ready(boot(flash))
    board.command(65)
    board.off()
    for i in range(600):
        board = boot(flash, fast=True)
        try:
            while not board.watchdog:
                board.tick(4000)
        except Reset:
            raise AssertionError(f"partida {i} pediu atualização") from None
        if i % 9 == 8:  # boa: passou de 2 s ligado
            board.call("guard_confirm")
        board.off()
        assert not board.errors, board.errors
        assert board.touched <= OURS
    assert Board(flash, SYM).bootloader() == "aplicativo"


def test_partida_boa_e_anotada():
    flash = new_flash()
    board = ready(boot(flash))
    board.command(65)
    board.off()
    board = ready(boot(flash))
    board.uc.mem_write(SYM["counter"], struct.pack("<I", 1990))
    board.ticks(3)
    board.off()
    assert words(flash, LOG + 8, 2)[1] == 0xFFFFFFFF, "ainda não deu 2 s"
    board.ticks(25)
    board.off()
    assert words(flash, LOG + 8, 2)[1] == 0x600D600D


def test_queda_de_energia_em_qualquer_ponto_da_trava():
    """Desliga a cada poucas instruções da partida. Nunca fica sem saída."""
    base = new_flash()
    outcomes = set()
    for cut in range(50, 6000, 97):
        flash = bytearray(base)
        board = boot(flash, fast=True)
        try:
            board.run(board.pc, 0, count=cut)
        except Reset:
            pass
        board.off()
        assert flash[:0x5000] == base[:0x5000]
        for _ in range(6):
            if Board(flash, SYM).bootloader() == "atualizar":
                outcomes.add("atualizar")
                break
            board = boot(flash, fast=True)
            try:
                while not board.watchdog:
                    board.tick(4000)
            except Reset:
                pass
            board.off()
            assert not board.errors, board.errors
        else:
            raise AssertionError(f"corte em {cut}: não chegou à atualização")
    assert outcomes == {"atualizar"}


def test_filtro_chega_ao_valor():
    """Subindo ou descendo, a leitura parada é a mesma."""
    board = ready(boot(new_flash()))
    d = KEYS["D"]
    for target in (100, 640, 333, 640, 901, 640):
        board.adc[d] = REST + target
        board.ticks(60)
        assert key_state(board, d)[0] == REST + target


def test_sem_computador_nao_trava():
    """Tecla apertada sem USB por 8 s: não reinicia e volta a soltar."""
    board = ready(boot(new_flash()))
    d = KEYS["D"]
    board.adc[d] = REST + SPAN
    board.ticks(8000, instructions=20_000)
    assert board.word("counter") > 8000 and not board.reset
    board.adc[d] = REST
    board.ticks(25)
    assert [on for on, _ in board.keys_sent] == [True, False]


def test_aproveita_a_calibracao_da_akko():
    flash = new_flash()
    add_calibration(flash)
    akko = bytes(flash[0x32000:0x33000])
    board = boot(flash)
    board.adc = real_sensors()
    ready(board)
    for key, (_, rest, bottom) in calibration().items():
        span = (rest - bottom) * 7 // 8
        state = key_state(board, key)
        assert state[2] - state[1] == span - span // 20, (key, state, span)
    # O pico que a Akko guardou, na escala daqui, é o fundo.
    # Em grupos: todas juntas seria uma mudança de energia, e não dedos.
    keys = list(calibration().items())
    for start in range(0, len(keys), 12):
        group = keys[start : start + 12]
        for key, (_, rest, bottom) in group:
            board.adc[key] += (rest - bottom) * 7 // 8
        board.ticks(30)
        assert all(key_state(board, key)[3] == 4000 for key, _ in group), start
        for key, (_, rest, bottom) in group:
            board.adc[key] -= (rest - bottom) * 7 // 8
        board.ticks(30)
    board.off()
    assert flash[0x32000:0x33000] == akko, "a área da Akko fica intocada"


def sensitive(board):
    """Atuação no mínimo em todas as teclas, onde qualquer desvio aciona."""
    for key in range(0, 90, 3):
        config = struct.pack("<5H4B", 100, 0, 150, 100, 100, 1, 1, 0, 0)
        assert board.command(131, 0, key, 3, *config * 3)[0] == 131


def test_repouso_acompanha_a_partida():
    """Como no teclado real: a leitura sobe 30 unidades depois de ligar."""
    flash = new_flash()
    add_calibration(flash)
    board = boot(flash)
    board.adc = [v - 30 for v in real_sensors()]
    ready(board)
    sensitive(board)
    board.off()
    board = boot(flash, fast=True)
    board.adc = [v - 30 for v in real_sensors()]
    ready(board)
    for i in range(300):
        board.adc = [v - 30 + min(30, i // 5) + (i * 7 + k) % 5 - 2 for k, v in enumerate(real_sensors())]
        board.tick()
    assert not board.keys_sent, f"digitou sozinho: {board.keys_sent[:5]}"
    depths = [key_state(board, key)[3] for key in KEYS.values()]
    assert max(depths) == 0, sorted(depths)[-5:]
    # Um aperto de verdade na fase inicial sai normalmente.
    board.adc[KEYS["D"]] += 600
    board.ticks(20)
    assert [on for on, _ in board.keys_sent] == [True]


def noise(i, key):
    """O dobro do medido no teclado: picos de 40 unidades, juntos em todas."""
    return (i * 7919 + key * 31) % 9 - 4 + (40 if i % 97 < 12 else 0)


def test_ruido_nao_aciona():
    """Atuação no mínimo em todas as teclas, com o ruído do teclado real."""
    board = ready(boot(new_flash()))
    sensitive(board)
    late(board)
    keys = set(KEYS.values())
    for i in range(1500):
        for key in keys:
            board.adc[key] = REST + noise(i, key)
        board.tick(instructions=30_000)
        if i % 10 == 0:
            assert all(key_state(board, key)[3] == 0 for key in keys), "a tecla solta marca zero, parada"
    assert not board.keys_sent, f"digitou sozinho: {board.keys_sent[:6]}"


def test_segurar_no_meio_nao_solta():
    """No meio do curso não há folga: só o cancelamento do ruído segura."""
    board = ready(boot(new_flash()))
    sensitive(board)
    late(board)
    m = KEYS["M"]
    move(board, m, REST + 300, 8)
    board.ticks(30)
    for i in range(1000):
        for key in KEYS.values():
            board.adc[key] = REST + noise(i, key) + (300 if key == m else 0)
        board.tick(instructions=30_000)
    assert [on for on, _ in board.keys_sent] == [True], board.keys_sent


def test_segurar_nao_solta():
    """Uma tecla sensível, segurada no fundo com ruído, é um aperto só."""
    board = ready(boot(new_flash()))
    sensitive(board)
    late(board)
    m = KEYS["M"]
    move(board, m, REST + 660, 8)
    for i in range(1500):
        for key in KEYS.values():
            board.adc[key] = REST + noise(i, key) + (640 if key == m else 0)
        board.tick(instructions=30_000)
    move(board, m, REST, 8)
    board.ticks(40)
    assert [on for on, _ in board.keys_sent] == [True, False], board.keys_sent


def late(board):
    """Pula para depois da fase inicial."""
    board.uc.mem_write(SYM["counter"], struct.pack("<I", 5000))
    board.ticks(3)


def test_dedo_apoiado_nao_vira_repouso():
    board = ready(boot(new_flash()))
    late(board)
    d = KEYS["D"]
    rest = key_state(board, d)[1]
    board.adc[d] = REST + 40
    board.ticks(4000, instructions=20_000)
    assert key_state(board, d)[1] - rest <= 2, "4 s apoiado não mudam quase nada"
    board.adc[d] = REST
    board.ticks(30)
    assert key_state(board, d)[3] <= 60


def test_tecla_segurada_ao_ligar():
    board = boot(new_flash())
    d = KEYS["D"]
    board.adc[d] = REST + 500
    ready(board)
    board.adc[d] = REST
    board.ticks(40)
    board.keys_sent.clear()
    board.adc[d] = REST + SPAN
    board.ticks(25)
    board.adc[d] = REST
    board.ticks(25)
    assert [on for on, _ in board.keys_sent] == [True, False]


def test_aciona_no_comeco_do_curso():
    """Com 0,10 mm, um aperto bem devagar aciona antes de 0,25 mm, e solta."""
    board = ready(boot(new_flash()))
    sensitive(board)
    late(board)
    m = KEYS["M"]
    for unit in range(1, 40):
        board.adc[m] = REST + unit
        board.ticks(12)
        _, _, _, depth, pressed = key_state(board, m)
        if pressed:
            break
    assert pressed and depth <= 250, (unit, depth)
    move(board, m, REST, 5)
    board.ticks(40)
    assert [on for on, _ in board.keys_sent] == [True, False], board.keys_sent


def test_pico_curto_nao_aciona():
    """Três vezes o maior pico medido em uma tecla só. Não dura o bastante."""
    board = ready(boot(new_flash()))
    sensitive(board)
    late(board)
    m = KEYS["M"]
    for i in range(40):
        board.adc[m] = REST + 20
        board.tick()
        board.adc[m] = REST
        board.ticks(9)
    assert not board.keys_sent, board.keys_sent


def around(board, key, change):
    """Medido no teclado: apertar uma tecla muda a leitura das vizinhas."""
    for other in (key - 1, key + 1):
        board.adc[other] = REST + change


def test_tecla_que_balanca_nao_aciona():
    """Medido no teclado: digitar forte balança uma tecla solta em até 7 unidades."""
    board = ready(boot(new_flash()))
    sensitive(board)
    late(board)
    f5 = KEYS["F5"]
    for i in range(1500):
        board.adc[f5] = REST + (9 if i % 60 < 30 else -4)
        board.tick(instructions=30_000)
    assert not board.keys_sent, board.keys_sent


def test_vizinha_apertada_nao_muda_o_repouso():
    """10 unidades a menos por 6 s. Se virassem repouso, soltar acionaria as duas."""
    board = ready(boot(new_flash()))
    sensitive(board)
    late(board)
    n = KEYS["N"]
    around(board, n, -10)
    move(board, n, REST + 600, 8)
    board.ticks(6000, instructions=20_000)
    around(board, n, 0)
    move(board, n, REST, 8)
    board.ticks(300)
    assert [on for on, _ in board.keys_sent] == [True, False], board.keys_sent


def test_vizinha_de_tecla_apertada_na_partida():
    """O repouso das vizinhas foi medido 10 unidades abaixo do certo."""
    board = boot(new_flash())
    n = KEYS["N"]
    board.adc[n] = REST + 600
    around(board, n, -10)
    ready(board)
    sensitive(board)
    late(board)
    around(board, n, 0)
    move(board, n, REST, 8)
    board.ticks(500)
    assert not board.keys_sent, board.keys_sent
    board.adc[KEYS["M"]] = REST + 40
    board.ticks(30)
    assert [on for on, _ in board.keys_sent] == [True], "a vizinha volta a ser sensível"


def test_repouso_desce_sozinho():
    """Um repouso alto demais deixaria a tecla menos sensível."""
    board = ready(boot(new_flash()))
    late(board)
    m = KEYS["M"]
    board.adc[m] = REST - 20
    board.ticks(400)
    assert key_state(board, m)[1] <= REST - 14, key_state(board, m)
    assert not board.keys_sent


def test_dedo_tremendo_no_ponto_de_atuacao():
    """Sem Rapid Trigger e com ele, parar o dedo no ponto de atuação é um toque só."""
    board = ready(boot(new_flash()))
    late(board)
    board.rasters = 5
    board.jitter = sensor_noise(4, 1.5)
    m = KEYS["M"]
    for actuation, rapid in ((1600, 0), (2000, 0), (2000, 1)):
        config = struct.pack("<5H4B", actuation, 0, 150, 300, 300, rapid, 0, 9, 0)
        assert board.command(131, 0, m, 1, *config)[0] == 131
        at = 0
        while key_state(board, m)[3] < actuation:
            at += 4
            board.adc[m] = REST + at
            board.ticks(8, **REAL)
        board.adc[m] = REST
        board.ticks(40, **REAL)
        board.keys_sent.clear()
        move(board, m, REST + at, 15)
        for i in range(400):
            board.adc[m] = REST + at + round(4 * math.sin(i / 8))
            board.tick(**REAL)
        move(board, m, REST, 15)
        board.ticks(40, **REAL)
        assert [on for on, _ in board.keys_sent] == [True, False], (actuation, rapid, len(board.keys_sent))


def finest(board, names):
    """O menor ajuste do app, 0,05 mm em tudo, no ritmo do teclado real."""
    for name in names:
        config = struct.pack("<5H4B", 50, 0, 150, 50, 50, 1, 1, 0, 0)
        assert board.command(131, 0, KEYS[name], 1, *config)[0] == 131
        assert bytes(board.command(130, 0, KEYS[name])[1:15]) == config
    late(board)
    board.rasters = 5
    board.ticks(60, instructions=150_000)


REAL = {"instructions": 150_000}


def sensor_noise(seed, size):
    """Ruído de cada leitura, mais ou menos normal, com desvio `size`."""
    random = Random(seed)
    return lambda: round(random.gauss(0, size))


def test_minimo_parado_nao_solta():
    """Ruído em cada leitura e em todas juntas, em várias profundidades."""
    board = ready(boot(new_flash()))
    finest(board, "M")
    m = KEYS["M"]
    board.jitter = sensor_noise(1, 2.5)
    board.ticks(300, **REAL)
    for depth in (150, 300, 500, 640):
        board.keys_sent.clear()
        move(board, m, REST + depth, 8)
        for i in range(250):
            shared = 30 if i % 47 < 9 else 0
            for key in KEYS.values():
                board.adc[key] = REST + shared + (depth if key == m else 0)
            board.tick(**REAL)
        assert [on for on, _ in board.keys_sent] == [True], (depth, board.keys_sent)
        for key in KEYS.values():
            board.adc[key] = REST
        board.ticks(30, **REAL)


def test_minimo_solta_nao_dispara():
    """Solta, com ruído, balanço e a vizinha batendo no fundo."""
    board = ready(boot(new_flash()))
    finest(board, "BNM")
    board.jitter = sensor_noise(2, 2.5)
    board.ticks(300, **REAL)
    n = KEYS["N"]
    board.keys_sent.clear()
    for i in range(700):
        pressed = i % 70 < 35
        for key in KEYS.values():
            board.adc[key] = REST + (25 if i % 97 < 12 else 0)
        board.adc[n] += 600 if pressed else 0
        for other in (n - 1, n + 1):
            board.adc[other] += -10 if pressed else 6
        board.tick(**REAL)
    codes = {code for _, code in board.keys_sent}
    assert len(codes) == 1 and len(board.keys_sent) == 20, board.keys_sent[:8]


def test_minimo_golpe_curto():
    """Vai e volta de 0,1 mm no meio do curso: cada um conta uma vez."""
    board = ready(boot(new_flash()))
    finest(board, "M")
    m = KEYS["M"]
    board.jitter = sensor_noise(3, 2.5)
    board.ticks(300, **REAL)
    move(board, m, REST + 330, 10)
    board.ticks(40, **REAL)
    board.keys_sent.clear()
    for i in range(1000):
        board.adc[m] = REST + 330 - round(10 * (1 - math.cos(2 * math.pi * i / 100)))
        board.tick(**REAL)
    assert [on for on, _ in board.keys_sent] == [False, True] * 10, board.keys_sent


def rapid(board, name, actuation=100, press=100, release=100, mode=1, continuous=1):
    config = struct.pack("<5H4B", actuation, 0, 150, press, release, mode, continuous, 0, 0)
    assert board.command(131, 0, KEYS[name], 1, *config)[0] == 131


def test_varredura_com_linha_prioritaria():
    """Aqui quem escolhe a linha é a interrupção do firmware, e não o teclado virtual."""
    board = ready(boot(new_flash()))
    late(board)
    board.real_scan = True

    def order(ms=12):
        # A escolha olha uma linha por ms, e pode ter começado antes do ajuste.
        board.ticks(16)
        board.rows_read.clear()
        board.ticks(ms)
        return list(board.rows_read)

    def right_keys():
        """Uma tecla de cada linha chega com o código dela, e só ela."""
        for name in ("F5", "Backspace", "Tab", "Enter", "M", "Space"):
            board.adc[KEYS[name]] = REST + SPAN
            board.ticks(12)
            pressed = {n for n, key in KEYS.items() if key_state(board, key)[4]}
            assert pressed == {name}, (name, pressed)
            board.adc[KEYS[name]] = REST
            board.ticks(25)

    rows = order()
    assert board.byte("adc_priority") == 255, "sem Rapid Trigger, todas iguais"
    assert all(b == (a + 1) % 6 for a, b in zip(rows, rows[1:])), rows[:12]
    right_keys()

    for name, row in (("M", 4), ("F5", 0), ("Space", 5)):
        rapid(board, name)
        rows = order()
        assert board.byte("adc_priority") == row, name
        start = rows.index(row)
        assert all((r == row) == ((i - start) % 3 == 0) for i, r in enumerate(rows)), rows[:12]
        others = [r for r in rows if r != row]
        turn = [r for r in range(6) if r != row]
        assert all(turn[(turn.index(a) + 1) % 5] == b for a, b in zip(others, others[1:])), others[:12]
        right_keys()
        rapid(board, name, actuation=1600, mode=0)
    # Vale a linha com mais teclas em Rapid Trigger.
    for name in ("F5", "B", "M"):
        rapid(board, name)
    order()
    assert board.byte("adc_priority") == 4
    # Trocar de perfil troca a linha: os outros não têm Rapid Trigger.
    assert board.command(71, 1)[0] == 71
    order()
    assert board.byte("adc_priority") == 255


def crossing(board, name, target, ms):
    """Desce ou sobe em `ms` e diz quantos ms o envio demora depois de a leitura chegar ao ponto."""
    k = KEYS[name]
    start, sent, reached = board.adc[k], None, None
    was = key_state(board, k)[4]
    point = REST + 224 if target > start else REST + 215
    for i in range(1, ms + 30):
        board.adc[k] = round(start + (target - start) * min(1, i / ms))
        if reached is None and (board.adc[k] >= point if target > start else board.adc[k] <= point):
            reached = i
        board.tick(**REAL)
        if key_state(board, k)[4] != was:
            return i - reached
    raise AssertionError("não mudou")


def test_filtro_rapido_nao_atrasa():
    """Tecla comum em 2 mm: o envio sai junto com o dedo. Até a 1.20, uns 4 ms depois."""
    board = ready(boot(new_flash()))
    late(board)
    rapid(board, "M", actuation=2000, mode=0, continuous=0)
    set_key(board, "K", 9, actuation=2000)
    board.jitter = sensor_noise(5, 2.5)
    board.ticks(150, **REAL)
    for _ in range(3):
        down = crossing(board, "K", REST + 700, 12)
        board.ticks(60, **REAL)
        up = crossing(board, "K", REST, 12)
        board.ticks(60, **REAL)
        assert -2 <= down <= 1 and -2 <= up <= 2, (down, up)


def test_rapid_trigger_parado_nao_repete():
    """Sensibilidade mínima, segurando em várias profundidades, com o ruído do teclado."""
    board = ready(boot(new_flash()))
    late(board)
    for name in "BNM":
        rapid(board, name)
    m = KEYS["M"]
    board.jitter = sensor_noise(6, 2.5)
    board.ticks(200, **REAL)
    for depth in (60, 150, 300, 500, 640):
        board.keys_sent.clear()
        move(board, m, REST + depth, 8)
        for i in range(200):
            shared = 30 if i % 47 < 9 else 0
            for key in KEYS.values():
                board.adc[key] = REST + shared + (depth if key == m else 0)
            board.tick(**REAL)
        assert [on for on, _ in board.keys_sent] == [True], (depth, board.keys_sent)
        for key in KEYS.values():
            board.adc[key] = REST
        board.ticks(30, **REAL)
        assert [on for on, _ in board.keys_sent] == [True, False], (depth, board.keys_sent)


def test_raspada_rapida_e_um_toque_so():
    """A tecla pula, volta um pouco e fica: a leitura filtrada ainda nem viu o pulo."""
    board = ready(boot(new_flash()))
    late(board)
    rapid(board, "B", press=300, release=300)
    rapid(board, "M", actuation=50, press=50, release=50)
    board.ticks(200, **REAL)
    for name in ("B", "M"):
        k = KEYS[name]
        for peak in (28, 34, 45):
            board.keys_sent.clear()
            for at in (peak, 18, 18):
                board.adc[k] = REST + at
                board.read_rows([4])
                for _ in range(3):
                    board.run(board.pc, 0, count=6_000)
                    board.pc = board.uc.reg_read(UC_ARM_REG_PC)
                    board.read_rows([4])
            board.ticks(40, **REAL)
            # Na M, com 0,05 mm, a volta de 45 para 18 já solta. Nunca são dois toques.
            most = ([True], []) if name == "B" else ([True], [], [True, False])
            assert [on for on, _ in board.keys_sent] in most, (name, peak, board.keys_sent)
            board.adc[k] = REST
            board.ticks(40, **REAL)


def test_tecla_que_era_do_direct_trigger():
    """Até a 2.1, o valor 2 era outro modo. Hoje ele vale como o Rapid Trigger, igual."""
    board = ready(boot(new_flash()))
    late(board)
    rapid(board, "B", mode=1)
    rapid(board, "M", mode=2)
    both = [KEYS["B"], KEYS["M"]]
    board.ticks(100, **REAL)
    seen = []
    for i in range(300):
        for key in both:
            board.adc[key] = REST + 330 - round(60 * (1 - math.cos(2 * math.pi * i / 75)))
        board.tick(**REAL)
        now = [key_state(board, key)[4] for key in both]
        assert now[0] == now[1], i
        seen.append(now[0])
    assert sum(a != b for a, b in zip(seen, seen[1:])) >= 7
    bad = struct.pack("<5H4B", 100, 0, 150, 100, 100, 3, 1, 0, 0)
    assert board.command(131, 0, KEYS["M"], 1, *bad)[0] == 255


def test_solta_marca_zero():
    """Um empurrão leve, menor que o que o app mostra, não deixa resto depois."""
    board = ready(boot(new_flash()))
    late(board)
    k = KEYS["K"]
    distance = lambda: board.uc.mem_read(board.word_address("key_matrix") + k * SIZE + 16, 1)[0]
    for peak in (26, 30, 40, 80):
        for speed in (1, 6):
            move(board, k, REST + peak, speed)
            board.ticks(4)
            move(board, k, REST, speed)
            board.ticks(60)
            assert (distance(), key_state(board, k)[3:]) == (0, (0, 0)), (peak, speed)


def test_balanco_depois_de_soltar():
    """A tecla solta balança até 7 unidades, medido no teclado, e não aciona de novo."""
    board = ready(boot(new_flash()))
    late(board)
    for name in "BN":
        rapid(board, name)
    rapid(board, "M", actuation=50, press=50, release=50)
    board.jitter = sensor_noise(7, 2)
    board.ticks(200, **REAL)
    for name in ("B", "M"):
        k = KEYS[name]
        for speed in (3, 8):
            board.keys_sent.clear()
            move(board, k, REST + 640, speed)
            board.ticks(25, **REAL)
            move(board, k, REST, speed)
            for i in range(60):
                board.adc[k] = REST + round(7 * math.exp(-i / 25) * math.sin(i * 0.9))
                board.tick(**REAL)
            assert [on for on, _ in board.keys_sent] == [True, False], (name, speed, board.keys_sent)


def test_leituras_sem_filtro():
    board = ready(boot(new_flash()))
    m = KEYS["M"]
    board.adc[m] = REST + 123
    board.ticks(2)
    reply = board.command(72, m)
    assert reply[0] == 72 and reply[63] == m and struct.unpack_from("<H", reply, 1)[0] == REST + 123


LED_BUFFER, LED_SIZE = "leds_buffer", 86 * 24
WHITE, BLACK = (255, 170, 127), (0, 0, 0)


def usb(board, mounted=True, suspended=False):
    """O estado do USB que o TinyUSB guarda."""
    # O computador busca cada relatório na hora: `movs r0, #1` e `bx lr`.
    for name in ("tud_hid_n_ready", "tud_hid_n_report"):
        board.uc.mem_write(SYM[name] & ~1, b"\x01\x20\x70\x47")
    at = SYM["_usbd_dev"]
    board.uc.mem_write(at, bytes([1 | 2 | suspended << 2, mounted]))


def leds(board):
    """As cores no fio, de volta em vermelho, verde e azul."""
    data = bytes(board.uc.mem_read(SYM[LED_BUFFER], LED_SIZE))
    assert set(data) <= {0xC0, 0xF0}, set(data)
    values = [sum((b == 0xF0) << 7 - i for i, b in enumerate(data[n : n + 8])) for n in range(0, LED_SIZE, 8)]
    return [(values[i + 1], values[i], values[i + 2]) for i in range(0, len(values), 3)]


def settles(board, want, ms=2500):
    """As cores chegam a `want`? O tempo simulado é mais lento que o do teclado."""
    for _ in range(ms // 10):
        if leds(board) == want:
            return True
        board.ticks(10, instructions=20_000)
    return False


def host_leds(board, state):
    at = RAM + 0x1F000
    board.uc.mem_write(at, bytes([state]))
    board.uc.mem_write(at + 0x100, struct.pack("<II", at, 1))
    board.call_stack("tud_hid_set_report_cb", (0, 0, 2, at), (1,))


def pin(board, port, number):
    """Um pino como o firmware da Akko e o nosso o deixam: modo, tipo, força, resistor e função."""
    r = lambda at: board.regs.get(port + at, 0)
    two = lambda at: r(at) >> 2 * number & 3
    return two(0), r(4) >> number & 1, two(8), two(0xC), r(0x20 + number // 8 * 4) >> number % 8 * 4 & 15


def test_leds_iguais_aos_da_akko():
    """Pinos, SPI, DMA e codificação das cores, comparados com o código da Akko rodando."""
    akko = Board(bytearray(OFFICIAL.read_bytes().ljust(0x40000, b"\xff")), SYM)
    akko.uc.reg_write(UC_ARM_REG_SP, RAM + 0x18000)
    akko.call_at(0x080157FC)
    ours = ready(boot(new_flash()))
    gpioa, gpiob = 0x40020000, 0x40020400
    assert pin(akko, gpioa, 10) == pin(ours, gpioa, 10) == (2, 0, 2, 1, 5)
    assert pin(akko, gpiob, 13)[:4] == pin(ours, gpiob, 13)[:4]
    assert akko.regs[gpiob + 0x18] == ours.regs[gpiob + 0x18] == 1 << 13, "liga a energia"
    for at in (0x40003800, 0x40003804, 0x4000381C):
        assert akko.regs[at] == ours.regs[at], f"SPI2 {at:#x}: {akko.regs[at]:#x} {ours.regs[at]:#x}"
    # A Akko usa o canal 1 da DMA1; aqui ele é dos sensores, e os LEDs usam o 2.
    # A prioridade, nos bits 12 e 13, é a única diferença.
    channel = lambda b, at: [b.regs[at + i] for i in (0, 4, 8)]
    mine, theirs = channel(ours, 0x4002601C), channel(akko, 0x40026008)
    assert mine[0] & ~0x3000 == theirs[0] & ~0x3000 and mine[1] == theirs[1] == LED_SIZE and mine[2] == theirs[2]
    assert ours.regs[0x40026020 + 8] == SYM[LED_BUFFER]
    assert ours.regs[0x40026108] & 0x7F == akko.regs[0x40026104] & 0x7F == 0x0D
    assert ours.regs[0x4002601C] >> 12 & 3 < ours.regs[0x40026008] >> 12 & 3, "os sensores passam na frente"
    # A mesma cor, no máximo, dá os mesmos bytes.
    for color in ((255, 255, 255), (255, 0, 0), (0, 255, 0), (0, 0, 255)):
        akko.call_stack(0x0800717C, (0, 100, color[0], color[1]), (color[2],))
        wire = bytes(akko.uc.mem_read(0x20000C9C, 24))
        byte = lambda n: sum((wire[n + i] == 0xF0) << 7 - i for i in range(8))
        usb(ours)
        assert ours.command(74, *color, 100, 0)[0] == 74
        want = (byte(8), byte(0), byte(16))
        weights = [round(c * w) for c, w in zip(color, (1, 2 / 3, 0.498))]
        assert all(0 <= g - w <= 1 for g, w in zip(weights, want)), (color, weights, want)
        assert settles(ours, [tuple(weights)] * 83 + [BLACK] * 3), (color, leds(ours)[0], weights)


def test_luz():
    """Uma cor em todas as teclas, sem salto, e gravada só quando pedido."""
    flash = new_flash()
    board = ready(boot(flash))
    board.command(65)
    assert board.command(73)[:5] == bytes([73, 255, 255, 255, 0]), "sai de fábrica apagada"
    usb(board)
    board.ticks(50)
    assert leds(board) == [BLACK] * 86
    assert board.command(74, 255, 0, 0, 101, 1)[0] == 255, "brilho acima do máximo"
    assert board.command(74, 255, 128, 0, 50, 0)[0] == 74
    last, biggest = 0, 0
    for _ in range(3000):
        if last == 127:
            break
        board.tick(instructions=20_000)
        red = leds(board)[82][0]
        biggest, last = max(biggest, abs(red - last)), red
    # Meia luz, e o 128 da tela é um quarto da luz, com o peso do verde.
    assert settles(board, [(127, 21, 0)] * 83 + [BLACK] * 3), leds(board)
    assert biggest <= 127 // 8 + 1, biggest
    board.off()
    board = ready(boot(flash, fast=True))
    assert board.command(73)[1:5] == bytes([255, 255, 255, 0]), "sem gravar, vale até desligar"
    assert board.command(74, 10, 20, 30, 40, 1)[0] == 74
    board.off()
    board = ready(boot(flash, fast=True))
    assert board.command(73)[1:5] == bytes([10, 20, 30, 40])
    assert board.command(3)[0] == 3
    assert board.command(73)[1:5] == bytes([255, 255, 255, 0]), "volta ao padrão de fábrica"
    assert not board.errors, board.errors


def test_leds_brancos():
    """Caps Lock, modo digitação e a trava do Windows, também com a luz apagada."""
    board = ready(boot(new_flash()))
    usb(board)
    for state, want in ((2, (1, 0, 0)), (4, (0, 0, 0)), (1, (0, 0, 0)), (6, (1, 0, 0)), (0, (0, 0, 0))):
        host_leds(board, state)
        assert settles(board, [BLACK] * 83 + [WHITE if on else BLACK for on in want]), state

    def tap(*names):
        for name in names:
            board.adc[KEYS[name]] = REST + SPAN
            board.ticks(25)
        for name in reversed(names):
            board.adc[KEYS[name]] = REST
            board.ticks(25)

    def sent(name):
        board.keys_sent.clear()
        tap(name)
        return len(board.keys_sent)

    usb(board, mounted=False)
    assert board.keys_sent == [] and sent("Win") == 2
    board.keys_sent.clear()
    tap("Fn", "Win")
    assert board.keys_sent == []
    board.adc[KEYS["Win"]] = REST + SPAN
    board.ticks(25)
    assert board.keys_sent == [], "a tecla Windows está travada"
    board.adc[KEYS["Win"]] = REST
    board.ticks(25)
    assert sent("B") == 2
    usb(board)
    assert settles(board, [BLACK] * 85 + [WHITE])
    usb(board, mounted=False)
    tap("Fn", "Win")
    board.keys_sent.clear()
    tap("Win")
    assert board.keys_sent[0][0], "destravou"
    usb(board)
    assert settles(board, [BLACK] * 86)
    usb(board, mounted=False)
    tap("Fn", "RightCtrl")
    usb(board)
    assert settles(board, [BLACK] * 84 + [WHITE, BLACK]), "modo digitação"
    usb(board, mounted=False)
    tap("Fn", "RightCtrl")
    usb(board)
    assert settles(board, [BLACK] * 86)


def test_fn_l_liga_e_desliga_a_luz():
    """O atalho apaga e devolve o mesmo brilho, também depois de desligar o teclado."""
    flash = new_flash()
    board = ready(boot(flash))
    board.command(65)

    def shortcut(board):
        for name, to in (("Fn", SPAN), ("L", SPAN), ("L", 0), ("Fn", 0)):
            board.adc[KEYS[name]] = REST + to
            board.ticks(25)
        return tuple(board.command(73)[1:5])

    assert shortcut(board) == (255, 255, 255, 50), "a primeira vez liga pela metade"
    assert board.command(74, 9, 8, 7, 80, 1)[0] == 74
    assert shortcut(board) == (9, 8, 7, 0)
    board.off()
    board = ready(boot(flash, fast=True))
    assert tuple(board.command(73)[1:5]) == (9, 8, 7, 0), "continua apagada"
    assert shortcut(board) == (9, 8, 7, 80)
    assert not board.keys_sent, "o atalho não digita"
    board.adc[KEYS["L"]] = REST + SPAN
    board.ticks(25)
    assert len(board.keys_sent) == 1 and tuple(board.command(73)[1:5]) == (9, 8, 7, 80), "sem Fn, é só a letra"
    assert not board.errors, board.errors


def sends(board, ms):
    """Quantas vezes as cores saem para os LEDs em `ms`."""
    count = [0]
    at = SYM["leds_send"]
    hook = board.uc.hook_add(UC_HOOK_CODE, lambda *_: count.__setitem__(0, count[0] + 1), None, at, at)
    board.ticks(ms)
    board.uc.hook_del(hook)
    return count[0]


def test_luz_nao_atrapalha_as_teclas():
    """Com uma tecla apertada nada sai para os LEDs, e o preparo é aos pedaços."""
    board = ready(boot(new_flash()))
    usb(board, mounted=False)
    board.command(74, 255, 255, 255, 100, 0)
    board.ticks(600)
    repeats = sends(board, 3100)
    assert 2 <= repeats <= 4, f"repete uma vez por segundo, e não {repeats} em 3"
    board.adc[KEYS["D"]] = REST + SPAN
    board.ticks(30)
    assert sends(board, 2500) == 0
    board.adc[KEYS["D"]] = REST
    board.ticks(30)
    # Instruções de cada volta que mexe na luz.
    costs, count, start = [], [0], [0]
    task, main = SYM["light_task"], SYM["guard_task"]
    hooks = [board.uc.hook_add(UC_HOOK_CODE, lambda *_: count.__setitem__(0, count[0] + 1)),
             board.uc.hook_add(UC_HOOK_CODE, lambda *_: start.__setitem__(0, count[0]), None, task, task),
             board.uc.hook_add(UC_HOOK_CODE, lambda *_: costs.append(count[0] - start[0]) if start[0] else None, None,
                               main, main)]
    usb(board)
    host_leds(board, 2)
    board.ticks(30)
    for hook in hooks:
        board.uc.hook_del(hook)
    print(f"        light_task: no máximo {max(costs)} instruções por volta")
    # 1000 instruções são uns 5 µs.
    assert max(costs) < 1000, max(costs)


def test_acender_a_luz_nao_aciona():
    """A corrente dos LEDs pode mexer com todos os sensores juntos, no tempo da troca de cor."""
    board = ready(boot(new_flash()))
    sensitive(board)
    board.ticks(300)
    board.keys_sent.clear()
    rest = list(board.adc)
    for shift in (40, 0, -40, 0):
        before = board.adc[KEYS["B"]] - rest[KEYS["B"]]
        for ms in range(1, 401):
            now = before + (shift - before) * ms / 400
            board.adc = [r + round(now) if key in KEYS.values() else r for key, r in enumerate(rest)]
            board.tick(instructions=25_000)
        board.ticks(600, instructions=25_000)
        assert not board.keys_sent, (shift, board.keys_sent[:6])
    move(board, KEYS["B"], REST + SPAN, 10)
    board.ticks(20)
    move(board, KEYS["B"], REST, 10)
    board.ticks(20)
    assert [on for on, _ in board.keys_sent] == [True, False], board.keys_sent


def powered_by_leds(board, on=40, light=167):
    """Os sensores dividem a energia com os LEDs. `light` é o deslocamento com o branco a 100%.

    Medido no teclado: 33 unidades a 10%, 54 a 20% e 72 a 30%, com até 15% de diferença entre
    as teclas. A curva 167 × x^0,7 passa pelas três.
    """
    state = {"on": 0.0}
    write, read = board.write, board.read_sensors
    rest = list(board.adc)
    board.pressing = {}

    def watch(uc, access, address, size, value, _):
        if value == 1 << 13:
            state["on"] = 1.0 if address == 0x40020418 else -1.0

    board.uc.hook_add(UC_HOOK_MEM_WRITE, watch, None, 0x40020418, 0x4002042B)

    def current():
        data = bytes(board.uc.mem_read(SYM[LED_BUFFER], LED_SIZE))
        bits = [data[i::8].count(0xF0) << 7 - i for i in range(8)]
        return sum(bits) / (86 * 552)

    def read_sensors():
        drawn = current()
        for key in KEYS.values():
            share = 0.85 + 0.3 * (key * 37 % 90) / 90
            shift = (state["on"] * on + drawn**0.7 * light) * share
            board.adc[key] = round(rest[key] + shift + board.pressing.get(key, 0))
        read()

    board.read_sensors = read_sensors
    return state


def test_energia_dos_leds_nao_prende_teclas():
    """O defeito da 1.07 no teclado real: depois de ligar, quase todas as teclas ficaram apertadas."""
    board = boot(new_flash())
    powered_by_leds(board)
    ready(board)
    sensitive(board)
    usb(board)
    board.ticks(2500, instructions=20_000)
    usb(board, mounted=False)
    pressed = lambda: [n for n, key in KEYS.items() if key_state(board, key)[4]]
    assert not pressed() and not board.keys_sent, (len(pressed()), board.keys_sent[:4])


def lit_board():
    board = boot(new_flash())
    powered_by_leds(board)
    ready(board)
    sensitive(board)
    usb(board)
    board.ticks(2500, instructions=20_000)
    return board


def tap(board, key, ms=10):
    """Um toque por cima do que a luz faz com a leitura."""
    for part in range(1, ms + 1):
        board.pressing[key] = SPAN * part // ms
        board.tick()
    board.ticks(25)
    for part in range(1, ms + 1):
        board.pressing[key] = SPAN - SPAN * part // ms
        board.tick()
    board.ticks(40)


def test_acender_forte_nao_prende_teclas():
    """Acender e apagar no máximo, várias vezes, com a energia dos sensores sentindo tudo."""
    board = lit_board()
    for brightness in (100, 0, 55, 100):
        assert board.command(74, 255, 255, 255, brightness, 0)[0] == 74
        board.ticks(1500, instructions=20_000)
        assert not board.keys_sent, (brightness, board.keys_sent[:4])
    depths = [key_state(board, key)[3] for key in KEYS.values()]
    assert max(depths) == 0, sorted(depths)[-4:]
    for name in ("B", "M", "N"):
        board.keys_sent.clear()
        tap(board, KEYS[name])
        assert [on for on, _ in board.keys_sent] == [True, False], (name, board.keys_sent)


def test_tecla_segurada_enquanto_a_luz_muda():
    """A tecla no fundo continua apertada, e solta na hora certa."""
    board = lit_board()
    b = KEYS["B"]
    board.pressing[b] = SPAN
    board.ticks(30)
    for brightness in (100, 0, 100):
        board.command(74, 255, 255, 255, brightness, 0)
        board.ticks(1200, instructions=20_000)
        assert [on for on, _ in board.keys_sent] == [True], (brightness, board.keys_sent)
        assert key_state(board, b)[3] > 3500, key_state(board, b)
    board.pressing[b] = 0
    # Sem quem busque os relatórios, cada volta do laço espera 10 ms.
    board.ticks(300)
    assert [on for on, _ in board.keys_sent] == [True, False], board.keys_sent


def held_through(key, others, times):
    """Segura `key` até a luz terminar de mudar, solta e devolve o que ficou."""
    board = lit_board()
    code = KEYS[key]
    light = 0
    for turn in range(times):
        board.pressing[code] = SPAN
        board.ticks(15, instructions=20_000)
        if others:
            for to in (SPAN, 0):
                board.pressing[KEYS[others]] = to
                board.ticks(25, instructions=20_000)
        else:
            light = 0 if light else 100
            board.command(74, 255, 255, 255, light, 0)
        # Até a cor parar e o repouso voltar ao passo normal.
        last = None
        while last != (last := leds(board)[0]) or board.uc.mem_read(SYM["supply_changing"], 1)[0]:
            board.ticks(60, instructions=20_000)
        board.pressing[code] = 0
        board.ticks(250)
        state = key_state(board, code)
        true = board.adc[code]
        assert not state[4], f"volta {turn}: {key} ficou presa, repouso {state[1]}, leitura {true}"
        assert abs(state[1] - true) <= 12, f"volta {turn}: repouso {state[1]}, leitura {true}"
    return board


def test_fn_segurado_enquanto_a_luz_muda():
    """O defeito da 1.09: Fn + L deixava o Fn preso, e cada L digitado depois trocava a luz de novo."""
    held_through("Fn", "L", 4)


def test_tecla_segurada_ate_a_luz_parar():
    board = held_through("M", None, 4)
    board.keys_sent.clear()
    tap(board, KEYS["M"])
    assert [on for on, _ in board.keys_sent] == [True, False], board.keys_sent


def test_liga_com_a_luz_ja_gravada():
    """Ligar o teclado com a luz salva no máximo: nada dispara, e as teclas funcionam."""
    flash = new_flash()
    board = ready(boot(flash))
    board.command(65)
    sensitive(board)
    assert board.command(74, 255, 255, 255, 100, 1)[0] == 74
    board.off()
    board = boot(flash, fast=True)
    powered_by_leds(board)
    ready(board)
    usb(board)
    board.ticks(3000, instructions=20_000)
    assert settles(board, [WHITE] * 83 + [BLACK] * 3), leds(board)[0]
    assert not board.keys_sent, board.keys_sent[:4]
    for name in ("Fn", "L", "B", "Fn"):
        board.keys_sent.clear()
        tap(board, KEYS[name])
        state = key_state(board, KEYS[name])
        assert not state[4] and abs(state[1] - board.adc[KEYS[name]]) <= 12, (name, state, board.adc[KEYS[name]])
        assert len(board.keys_sent) == (0 if name == "Fn" else 2), (name, board.keys_sent)


def test_queda_de_energia_sem_aviso():
    """Todas as teclas sobem de uma vez, sem a luz ter mudado: nada fica preso."""
    board = ready(boot(new_flash()))
    sensitive(board)
    board.ticks(2600, instructions=20_000)
    for shift in (90, 200, 0, 150):
        board.adc = [REST + shift if key in KEYS.values() else 4095 for key in range(90)]
        board.ticks(700, instructions=30_000)
        stuck = [n for n, key in KEYS.items() if key_state(board, key)[4]]
        assert not stuck, (shift, len(stuck))


def test_computador_dormindo_apaga_os_leds():
    board = ready(boot(new_flash()))
    usb(board)
    host_leds(board, 2)
    board.command(74, 0, 0, 255, 100, 0)
    lit = [(0, 0, 127)] * 83 + [WHITE, BLACK, BLACK]
    assert settles(board, lit)
    off_at = []
    state = {"on": True}
    write = board.write

    def watch(uc, offset, size, value, user):
        if offset == 0x20428 and value == 1 << 13:
            state["on"] = False
            off_at.append(leds(board))
        if offset == 0x20418 and value == 1 << 13:
            state["on"] = True
        write(uc, offset, size, value, user)

    # Só nestes endereços: observar toda a memória desarruma o próprio simulador.
    board.uc.hook_add(UC_HOOK_MEM_WRITE, lambda u, t, a, s, v, x: watch(u, a - 0x40000000, s, v, x), None,
                      0x40020418, 0x4002042B)
    usb(board, suspended=True)
    board.ticks(900)
    assert not state["on"] and off_at == [[BLACK] * 86], "apaga antes de cortar a energia"
    usb(board)
    assert settles(board, lit) and state["on"]


def transfer(board, image):
    blocks = [image[i : i + 64].ljust(64, b"\xff") for i in range(0, len(image), 64)]
    total = sum(map(sum, blocks)) & 0xFFFFFF
    board.boot_send(struct.pack("<BBHI", 0xBA, 0xC0, len(blocks), len(blocks) * 64).ljust(64, b"\0"))
    assert board.boot_get()[:4] == struct.pack("<BBH", 0xAB, 0xC0, len(blocks))
    for block in blocks:
        yield
        board.boot_send(block)
    board.boot_send(struct.pack("<BBHI", 0xBA, 0xC2, len(blocks), total).ljust(64, b"\0"))
    assert board.boot_get()[4] == 0x55


def update_board(flash):
    flash[MAILBOX - FLASH : MAILBOX - FLASH + 4] = b"\xaa\x55\xaa\x55"
    board = Board(flash, SYM)
    board.update_mode()
    return board


def test_gravar_pelo_bootloader_original():
    """Do firmware da Akko ao nosso, com o bootloader inteiro rodando."""
    image = bytes(new_flash()[0x5000:0x28000]).rstrip(b"\xff")
    flash = new_flash(b"\x11" * 0x8000)
    add_calibration(flash)
    before = bytes(flash)
    board = update_board(flash)
    try:
        for _ in transfer(board, image):
            pass
        board.boot_loop(5)
        raise AssertionError("o bootloader não reiniciou")
    except Reset:
        board.off()
    assert not board.errors, board.errors
    assert flash[0x5000 : 0x5000 + len(image)] == image
    assert flash[:0x4800] == before[:0x4800] and flash[0x28000:] == before[0x28000:]
    ready(boot(flash))


def test_volta_para_a_5_02():
    """O bootloader original grava a 5.02 por cima da nossa, inteira, e a liga."""
    flash = new_flash()
    add_calibration(flash)
    calibration_pages = bytes(flash[0x32000:0x33000])
    official = OFFICIAL.read_bytes()
    board = update_board(flash)
    try:
        for _ in transfer(board, official[0x5000:]):
            pass
        board.boot_loop(5)
        raise AssertionError("devia reiniciar no fim")
    except Reset:
        board.off()
    assert flash[: len(official)] == official, "bootloader e 5.02 iguais ao arquivo oficial"
    assert flash[0x32000:0x33000] == calibration_pages, "a calibração da Akko continua"
    assert not board.errors, board.errors
    assert Board(flash, SYM).bootloader() == "aplicativo"


def test_transferencia_interrompida():
    """Cabo ou programa parando no meio, em pontos variados: sempre dá para repetir."""
    image = bytes(new_flash()[0x5000:0x28000]).rstrip(b"\xff")
    for stop in (1, 2, 300):
        flash = new_flash()
        board = update_board(flash)
        for count, _ in enumerate(transfer(board, image)):
            if count == stop:
                break
        if stop != 2:
            try:
                board.boot_silence()
                raise AssertionError("não reiniciou depois de 2 s")
            except Reset:
                pass
        board.off()
        assert flash[0x5000:0x500E] == b"AT32F405 8KMKB", "o começo já foi gravado"
        assert Board(flash, SYM).bootloader() == "atualizar", stop


def test_tudo_que_se_grava_volta():
    """Gravações de 1 a 14 bytes, em posições variadas, até o registro dar a volta."""
    flash = new_flash()
    board = ready(boot(flash))
    board.command(65)
    seed = 1
    for boots in range(4):
        for i in range(150):
            seed = seed * 1103515245 + 12345 & 0x7FFFFFFF
            key = seed >> 8
            profile, key = key % 4, KEYS[list(KEYS)[key // 4 % 83]]
            actuation = 200 + seed % 3000
            fields = (actuation, seed % 7 * 10, 150, 50 + seed % 500, 50 + seed % 300)
            config = struct.pack("<5H4B", *(fields if i % 3 else (actuation, 0, 150, 400, 400)), i % 2, 0, i % 8, 0)
            assert board.command(131, profile, key, 1, *config)[0] == 131, (fields, i)
        cache = bytes(board.uc.mem_read(SYM["wl_cache"], 0x4000))
        board.off()
        assert not board.errors, board.errors
        board = ready(boot(flash, fast=True))
        assert bytes(board.uc.mem_read(SYM["wl_cache"], 0x4000)) == cache, f"rodada {boots}"


def set_key(board, key, switch, spacer=0, actuation=1600, profile=0):
    """Ajuste de uma tecla. `spacer` em passos de 0,05 mm."""
    config = struct.pack("<5H4B", actuation, 0, 150, 400, 400, 0, 0, switch, spacer)
    return board.command(131, profile, KEYS[key], 1, *config)[0] == 131


def bottom_out(board, key, span):
    move(board, KEYS[key], REST + span, 8)
    board.ticks(20)
    depth = key_state(board, KEYS[key])[3]
    move(board, KEYS[key], REST, 8)
    board.ticks(20)
    return depth


def auto_calibration(board, on=True):
    """Muda só essa opção, como o app."""
    options = struct.unpack_from("<H", board.command(9), 1)[0]
    options = options | 8 if on else options & ~8
    assert board.command(10, *struct.pack("<H", options))[0] == 10
    assert struct.unpack_from("<H", board.command(9), 1)[0] == options


def full_presses(board, key, bottom, times):
    """Apertos até uma parada dura, com força um pouco diferente em cada um."""
    k = KEYS[key]
    for n in range(times):
        at = bottom - 8 + n * 7 % 17
        for to, ms in ((at + 40, 5), (at, 3)):
            move(board, k, REST + to, ms)
        # O filtro demora mais aqui: são menos varreduras por ms que no teclado.
        board.ticks(85)
        move(board, k, REST, 5)
        board.ticks(45)


def span_of(board, key):
    state = key_state(board, KEYS[key])
    return state[2] - state[1]


def test_fundo_aprendido_no_uso():
    flash = new_flash()
    board = ready(boot(flash))
    late(board)
    before = span_of(board, "K")
    full_presses(board, "K", 850, 6)
    assert span_of(board, "K") == before, "vem desligado"
    auto_calibration(board)
    board.keys_sent.clear()
    full_presses(board, "K", 850, 6)
    learned = span_of(board, "K")
    assert 830 <= learned <= 860, learned
    assert [on for on, _ in board.keys_sent] == [True, False] * 6, "um aperto continua sendo um"
    assert span_of(board, "J") == before, "as outras não mudam"
    # Só é salvo com o teclado parado.
    saved = lambda: struct.unpack("<H", board.uc.mem_read(SYM["wl_cache"] + 10 + 2 * KEYS["K"], 2))[0]
    assert saved() != learned
    board.ticks(1000)
    assert saved() != learned, "ainda não passou o tempo"
    board.uc.mem_write(SYM["learn_tick"], struct.pack("<I", (board.word("counter") - 30_000) & 0xFFFFFFFF))
    board.ticks(10)
    assert saved() == learned
    assert not board.errors, board.errors
    board.off()
    board = ready(boot(flash))
    assert abs(span_of(board, "K") - learned) <= 1, "continua depois de desligar"
    # Desligar congela, e a volta de fábrica apaga o aprendido.
    auto_calibration(board, on=False)
    late(board)
    full_presses(board, "K", 950, 6)
    assert abs(span_of(board, "K") - learned) <= 1
    assert board.command(3)[0] == 3
    board.ticks(20)
    assert span_of(board, "K") == before


def test_apertos_leves_nao_mudam_o_fundo():
    board = ready(boot(new_flash()))
    late(board)
    auto_calibration(board)
    before = span_of(board, "K")
    random = Random(9)
    for n in range(30):
        full_presses(board, "K", before if n % 8 == 0 else round(before * random.uniform(0.7, 0.97)), 1)
    assert span_of(board, "K") == before


def test_switches_misturados():
    """Cada tecla usa o curso do seu switch, também depois de desligar."""
    flash = new_flash()
    board = ready(boot(flash))
    board.command(65)
    travels = {"Q": (0, 4000), "W": (11, 3200), "E": (21, 4100), "R": (40, 3800), "T": (36, 3300), "Y": (53, 3500)}
    for key, (switch, _) in travels.items():
        assert set_key(board, key, switch), key
    assert not set_key(board, "U", 54), "switch que não existe"
    assert not set_key(board, "U", 11, actuation=3100), "atuação depois do fundo deste switch"
    for again in range(2):
        for key, (_, travel) in travels.items():
            assert bottom_out(board, key, SPAN) == travel, (again, key)
        board.off()
        board = ready(boot(flash, fast=True))


def test_espacador():
    """Com 1 mm de espaçador, a tecla para antes e o fundo passa a ser 3 mm."""
    flash = new_flash()
    board = ready(boot(flash))
    board.command(65)
    assert not set_key(board, "M", 0, 41), "deixaria menos de 2 mm"
    assert set_key(board, "M", 0, 20)
    m, short = KEYS["M"], 430
    # Sem calibrar de novo, a tecla ainda funciona, só não marca o fundo.
    assert 1600 < bottom_out(board, "M", short) < 3000
    board.keys_sent.clear()
    board.command(66)
    press(board, m, short + 40, short)
    assert (board.command(67)[1 + m // 2] >> m % 2 * 4) & 15 == 1, "o aperto mais curto vale"
    assert board.command(68)[0] == 68
    assert bottom_out(board, "M", short) == 3000
    assert [on for on, _ in board.keys_sent] == [True, False]
    # Outra tecla, com o mesmo aperto curto e sem espaçador, não chega ao fundo.
    assert bottom_out(board, "N", short) < 3500

    # Tirar o espaçador não pode deixar a tecla muda até a próxima calibração.
    assert set_key(board, "M", 0)
    board.keys_sent.clear()
    assert bottom_out(board, "M", SPAN) == 4000
    assert [on for on, _ in board.keys_sent] == [True, False]


LAST, FIRST, SECOND, NEITHER, DEEPEST = range(5)
CODES = {"W": 24, "A": 2, "S": 20, "D": 5}


def pair(board, first, second, rule=LAST, slot=0, profile=0):
    """Um par de SOCD, como o app grava."""
    item = bytes([0, KEYS[first], 1, KEYS[second], rule]).ljust(12, b"\0")
    assert board.command(133, profile, *struct.pack("<H", slot * 12), 12, *item)[0] == 133
    reply = board.command(132, profile, *struct.pack("<H", slot * 12))
    assert reply[2:14] == item and reply[63] == slot * 12


def hold(board, down, name, depth, ms=15):
    """Põe a tecla nessa profundidade e devolve as letras apertadas para o computador."""
    board.adc[KEYS[name]] = REST + depth
    names = {code: letter for letter, code in CODES.items()}
    for _ in range(ms):
        board.keys_sent.clear()
        board.tick()
        for on, code in board.keys_sent:
            assert (names[code] in down) != on, (on, names[code], down)
            (down.add if on else down.discard)(names[code])
    return "".join(sorted(down))


def test_snap_tap():
    """Vale a última tecla, e a outra volta sozinha se continuar apertada."""
    flash = new_flash()
    board = ready(boot(flash))
    pair(board, "A", "D")
    pair(board, "W", "S", slot=1)
    for again in range(2):
        for one, two in ("AD", "DA", "WS", "SW"):
            down = set()
            assert hold(board, down, one, SPAN) == one
            assert hold(board, down, two, SPAN) == two
            assert hold(board, down, two, 0, 25) == one, "a primeira volta"
            assert hold(board, down, two, SPAN) == two
            assert hold(board, down, one, 0, 25) == two, "soltar a que não valia não muda nada"
            assert hold(board, down, two, 0, 25) == ""
        # Um par não mexe no outro.
        down = set()
        hold(board, down, "W", SPAN)
        hold(board, down, "A", SPAN)
        assert hold(board, down, "D", SPAN) == "DW"
        for name in "WAD":
            hold(board, down, name, 0, 25)
        assert not down
        if not again:
            board.off()
            assert not board.errors, board.errors
            board = ready(boot(flash))


def test_socd_por_perfil():
    """Só o perfil que tem o par junta as teclas. Sem par, valem as duas."""
    board = ready(boot(new_flash()))
    pair(board, "A", "D", profile=1)
    for profile, both in ((0, "AD"), (1, "D"), (0, "AD")):
        assert board.command(71, profile)[0] == 71
        down = set()
        hold(board, down, "A", SPAN)
        assert hold(board, down, "D", SPAN) == both, profile
        hold(board, down, "A", 0, 25)
        assert hold(board, down, "D", 0, 25) == ""


def test_socd_outras_regras():
    board = ready(boot(new_flash()))
    for rule, a_then_d, d_then_a in ((FIRST, "A", "A"), (SECOND, "D", "D"), (NEITHER, "", "")):
        pair(board, "A", "D", rule)
        for (one, two), both in (("AD", a_then_d), ("DA", d_then_a)):
            down = set()
            assert hold(board, down, one, SPAN) == one
            assert hold(board, down, two, SPAN) == both, (rule, one)
            assert hold(board, down, one, 0, 25) == two
            assert hold(board, down, two, 0, 25) == ""


def test_socd_mais_funda():
    """Vale a mais funda. Iguais, a última, sem ficar trocando com o ruído."""
    board = ready(boot(new_flash()))
    late(board)
    pair(board, "A", "D", DEEPEST)
    for one, two in ("AD", "DA"):
        down = set()
        assert hold(board, down, one, 450, 30) == one
        assert hold(board, down, two, 350, 30) == one, "ainda mais rasa"
        assert hold(board, down, two, 550, 30) == two
        assert hold(board, down, two, 350, 30) == one
        assert hold(board, down, one, SPAN, 30) == one
        assert hold(board, down, two, SPAN, 30) == two, "as duas no fundo: a última"
        assert hold(board, down, two, 0, 30) == one
        assert hold(board, down, one, 0, 30) == ""
    # Lado a lado no meio do curso, com o dedo tremendo.
    down, random, changes = set(), Random(7), 0
    hold(board, down, "A", 420, 40)
    before = hold(board, down, "D", 420, 40)
    for _ in range(400):
        board.adc[KEYS["A"]] = REST + 420 + random.randint(-4, 4)
        now = hold(board, down, "D", 420 + random.randint(-4, 4), 1)
        assert len(now) == 1, now
        changes += now != before
        before = now
    assert changes <= 1, changes


def test_socd_nao_prende_tecla():
    """Trocar o perfil ou o par com as teclas apertadas solta o que estava no computador."""
    for held in ("A", "AD"):
        for change in ("perfil", "par", "regra"):
            board = ready(boot(new_flash()))
            pair(board, "A", "D")
            down = set()
            for name in held:
                hold(board, down, name, SPAN)
            assert down == {held[-1]}
            board.keys_sent.clear()
            if change == "perfil":
                assert board.command(71, 1)[0] == 71
            elif change == "par":
                assert board.command(133, 0, 0, 0, 12, *bytes(12))[0] == 133
            else:
                pair(board, "W", "S")
            for name in held:
                board.adc[KEYS[name]] = REST
                board.ticks(25)
            for on, code in board.keys_sent:
                letter = next(n for n, c in CODES.items() if c == code)
                (down.add if on else down.discard)(letter)
            assert not down, (held, change, down)
            # E as duas voltam a funcionar.
            for name in "AD":
                down = set()
                assert hold(board, down, name, SPAN) == name
                assert hold(board, down, name, 0, 25) == ""


def test_socd_com_rapid_trigger():
    """Troca rápida de lado: a cada momento só uma vale, e a que desce por último ganha."""
    board = ready(boot(new_flash()))
    late(board)
    for name in "AD":
        rapid(board, name, actuation=1000, press=200, release=200, continuous=0)
    pair(board, "A", "D")
    down = set()
    assert hold(board, down, "A", 500, 20) == "A"
    for _ in range(6):
        assert hold(board, down, "D", 500, 12) == "D"
        assert hold(board, down, "D", 380, 12) == "A", "subir um pouco já devolve a outra"
    assert hold(board, down, "A", 380, 12) == ""
    assert hold(board, down, "A", 500, 12) == "A"


def typing_shortcut(board):
    for name, to in (("Fn", SPAN), ("RightCtrl", SPAN), ("RightCtrl", 0), ("Fn", 0)):
        board.adc[KEYS[name]] = REST + to
        board.ticks(25)


def wobble(board, name, low, high, times=6):
    """Quantas vezes a tecla é enviada enquanto o dedo sobe e desce sem soltar."""
    move(board, KEYS[name], REST + high, 6)
    board.ticks(12)
    board.keys_sent.clear()
    for _ in range(times):
        move(board, KEYS[name], REST + low, 6)
        board.ticks(12)
        move(board, KEYS[name], REST + high, 6)
        board.ticks(12)
    count = sum(on for on, _ in board.keys_sent)
    move(board, KEYS[name], REST, 6)
    board.ticks(25)
    return count


def test_modo_digitacao():
    """Desliga o Rapid Trigger e o SOCD, e devolve tudo como estava."""
    flash = new_flash()
    board = ready(boot(flash))
    late(board)
    rapid(board, "B")
    rapid(board, "M", actuation=50, press=50, release=50)
    rapid(board, "K", actuation=2400, continuous=0)
    pair(board, "A", "D")
    saved = bytes(board.uc.mem_read(SYM["wl_cache"], 0x4000))

    def normal():
        board.ticks(20)
        for name in "BM":
            assert wobble(board, name, 420, 560) == 6, name
            board.adc[KEYS[name]] = REST + 60
            board.ticks(15)
            assert key_state(board, KEYS[name])[4] == 1, "raso"
            board.adc[KEYS[name]] = REST
            board.ticks(25)
        down = set()
        hold(board, down, "A", SPAN)
        assert hold(board, down, "D", SPAN) == "D"
        hold(board, down, "A", 0, 25)
        assert hold(board, down, "D", 0, 25) == ""
        assert board.byte("adc_priority") == 4

    normal()
    board.keys_sent.clear()
    typing_shortcut(board)
    assert not board.keys_sent, "o atalho não digita"
    for profile in (0, 1, 0):
        assert board.command(71, profile)[0] == 71
        board.ticks(20)
        assert board.byte("adc_priority") == 255
        for name in "BMK":
            assert wobble(board, name, 520, 640) == 0, (profile, name)
        down = set()
        hold(board, down, "A", SPAN)
        assert hold(board, down, "D", SPAN) == "AD", "sem SOCD, valem as duas"
        hold(board, down, "A", 0, 25)
        assert hold(board, down, "D", 0, 25) == ""
    # B e M acionam em 1,6 mm e a K, que já era mais funda, continua no ponto dela.
    for name, point in (("B", 1600), ("M", 1600), ("K", 2400)):
        for reading in range(20, 650, 5):
            board.adc[KEYS[name]] = REST + reading
            board.ticks(6)
            if key_state(board, KEYS[name])[4]:
                break
        depth = key_state(board, KEYS[name])[3]
        assert point - 60 <= depth <= point + 120, (name, depth)
        board.adc[KEYS[name]] = REST
        board.ticks(25)
    typing_shortcut(board)
    normal()
    assert bytes(board.uc.mem_read(SYM["wl_cache"], 0x4000)) == saved, "nada é gravado"

    # Desligar o cabo com o modo ligado volta ao normal.
    typing_shortcut(board)
    board.off()
    assert not board.errors, board.errors
    board = ready(boot(flash))
    late(board)
    board.ticks(20)
    assert wobble(board, "B", 420, 560) == 6


def test_modo_digitacao_nao_prende_tecla():
    """Ligar e desligar com teclas apertadas não deixa nenhuma presa nem cria toque."""
    for start in (False, True):
        board = ready(boot(new_flash()))
        late(board)
        rapid(board, "B")
        pair(board, "A", "D")
        if start:
            typing_shortcut(board)
        down = set()
        hold(board, down, "A", SPAN)
        hold(board, down, "D", SPAN)
        board.adc[KEYS["B"]] = REST + 60
        board.ticks(20)
        board.keys_sent.clear()
        typing_shortcut(board)
        for name in "ADB":
            board.adc[KEYS[name]] = REST
            board.ticks(25)
        b = [on for on, code in board.keys_sent if code == 3]
        for on, code in board.keys_sent:
            if code != 3:
                (down.add if on else down.discard)(next(n for n, c in CODES.items() if c == code))
        assert not down, (start, down)
        assert b in ([False], [True, False]), (start, b)
        for name in "AD":
            assert hold(board, down, name, SPAN) == name
            assert hold(board, down, name, 0, 25) == ""


def test_atalho_da_digitacao_respeita_o_que_ja_havia():
    """Vindo de outra versão, só entra onde Fn + Ctrl direito não fazia nada. E uma vez só."""
    flash = new_flash()
    flash[CONFIRM - FLASH :] = zlib.decompress((Path(__file__).parent / "memoria-1.08.z").read_bytes())
    board = ready(boot(flash))
    key = KEYS["RightCtrl"]
    read = lambda profile: board.command(128, profile, 1, key)[1]
    assert [read(p) for p in range(4)] == [0xD7] * 4
    for profile, code in ((0, 1), (1, 5)):
        assert board.command(129, profile, 1, key, 1, code)[0] == 129
    board.off()
    board = ready(boot(flash))
    assert [read(p) for p in range(4)] == [1, 5, 0xD7, 0xD7], "quem tirou o atalho fica sem ele"


def test_vem_da_1_03():
    comes_from("1.03")


def test_vem_da_1_04():
    comes_from("1.04")


def test_vem_da_1_05():
    comes_from("1.05")


def test_vem_da_1_06():
    comes_from("1.06")


def test_vem_da_1_08():
    comes_from("1.08", light=(10, 20, 30, 40))


def comes_from(version, light=(255, 255, 255, 0)):
    """Ajustes, calibração e perfis gravados por outra versão continuam nesta.

    `memoria-*.z` é a flash a partir de 0x08027000, escrita por aquela versão
    rodando neste mesmo teclado virtual.
    """
    flash = new_flash()
    flash[CONFIRM - FLASH :] = zlib.decompress((Path(__file__).parent / f"memoria-{version}.z").read_bytes())
    board = ready(boot(flash))
    assert board.command(0)[1:3] == b"\x20\x02"
    changed = struct.pack("<5H4B", 1230, 100, 200, 300, 250, 1, 1, 3, 0)
    for profile in range(4):
        for key in ("K", "Z"):
            assert bytes(board.command(130, profile, KEYS[key])[1:15]) == changed, (profile, key)
    m = key_state(board, KEYS["M"])
    assert 610 <= m[2] - m[1] <= 627, "a calibração guiada continua"
    assert bottom_out(board, "K", SPAN) == 3450
    # A luz de antes continua, ou começa apagada. Os atalhos novos entram em todos os perfis.
    assert board.command(73)[1:5] == bytes(light)
    for profile in range(4):
        assert board.command(128, profile, 1, KEYS["Win"])[1] == 0xD5, profile
        assert board.command(128, profile, 1, KEYS["L"])[1] == 0xD6, profile
        assert board.command(128, profile, 1, KEYS["RightCtrl"])[1] == 0xD7, profile
    assert not board.errors, board.errors


def test_cabe_no_espaco():
    app = (BUILD / "firmware.bin").read_bytes()[:-16]
    assert APP + len(app) <= 0x08025800
    assert len(HEADER) == 512
    sp, reset = struct.unpack_from("<II", app)
    assert 0x20000000 < sp <= 0x20019800 and APP < reset < APP + len(app) and reset & 1


if __name__ == "__main__":
    names = sys.argv[1:] or [n for n in dir() if n.startswith("test_")]
    failed = 0
    for name in names:
        started = time.time()
        try:
            globals()[name]()
            print(f"ok      {name} ({time.time() - started:.1f} s)", flush=True)
        except (AssertionError, RuntimeError, Reset) as error:
            failed += 1
            line = error.__traceback__
            while line.tb_next and "testar" in line.tb_next.tb_frame.f_code.co_filename:
                line = line.tb_next
            print(f"FALHOU  {name}, linha {line.tb_lineno}: {type(error).__name__} {error}", flush=True)
    sys.exit(failed > 0)
