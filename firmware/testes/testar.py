"""Testes do binário final no TAC75 virtual. Um teste por argumento, ou todos."""

import csv
import math
import struct
import sys
import time
import zlib
from pathlib import Path
from random import Random

from emulador import (
    APP,
    BUILD,
    FLASH,
    HEADER,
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
    for key, (_, rest, bottom) in calibration().items():
        board.adc[key] += (rest - bottom) * 7 // 8
    board.ticks(30)
    assert all(key_state(board, key)[3] == 4000 for key in calibration())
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


def direct(board, names, sensitivity=100):
    """Liga o Direct Trigger, com atuação no mínimo, no ritmo do teclado real."""
    for name in names:
        config = struct.pack("<5H4B", 100, 0, 150, sensitivity, sensitivity, 2, 1, 0, 0)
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


def test_direct_solta_antes():
    """A mesma levantada de dedo, no Rapid Trigger e no Direct Trigger."""
    board = ready(boot(new_flash()))
    direct(board, "M")
    rapid = struct.pack("<5H4B", 100, 0, 150, 100, 100, 1, 1, 0, 0)
    assert board.command(131, 0, KEYS["N"], 1, *rapid)[0] == 131
    both = [KEYS["M"], KEYS["N"]]
    for r in range(0, 400, 25):
        for key in both:
            board.adc[key] = REST + r
        board.ticks(1, **REAL)
    board.ticks(40, **REAL)
    assert [key_state(board, key)[4] for key in both] == [1, 1]
    released = {}
    for ms in range(40):
        for key in both:
            # Começa devagar e acelera, como nas gravações.
            board.adc[key] = REST + max(0, round(375 - ms * ms * 0.8))
        board.ticks(1, **REAL)
        for key in both:
            if not key_state(board, key)[4]:
                released.setdefault(key, ms)
    assert released[both[0]] < released[both[1]], released


def test_direct_parado_nao_solta():
    """Ruído em cada leitura e em todas juntas, em várias profundidades."""
    board = ready(boot(new_flash()))
    direct(board, "M", sensitivity=50)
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


def test_direct_solta_nao_dispara():
    """Solta, com ruído, balanço e a vizinha batendo no fundo."""
    board = ready(boot(new_flash()))
    direct(board, "BNM", sensitivity=50)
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


def test_direct_golpe_curto():
    """Vai e volta de 0,1 mm no meio do curso: cada um conta uma vez."""
    board = ready(boot(new_flash()))
    direct(board, "M", sensitivity=50)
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


def test_leituras_sem_filtro():
    board = ready(boot(new_flash()))
    m = KEYS["M"]
    board.adc[m] = REST + 123
    board.ticks(2)
    reply = board.command(72, m)
    assert reply[0] == 72 and reply[63] == m and struct.unpack_from("<H", reply, 1)[0] == REST + 123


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


def test_vem_da_1_03():
    comes_from("1.03")


def test_vem_da_1_04():
    comes_from("1.04")


def test_vem_da_1_05():
    comes_from("1.05")


def comes_from(version):
    """Ajustes, calibração e perfis gravados por outra versão continuam nesta.

    `memoria-*.z` é a flash a partir de 0x08027000, escrita por aquela versão
    rodando neste mesmo teclado virtual.
    """
    flash = new_flash()
    flash[CONFIRM - FLASH :] = zlib.decompress((Path(__file__).parent / f"memoria-{version}.z").read_bytes())
    board = ready(boot(flash))
    assert board.command(0)[1:3] == b"\x06\x01"
    changed = struct.pack("<5H4B", 1230, 100, 200, 300, 250, 1, 1, 3, 0)
    for profile in range(4):
        for key in ("K", "Z"):
            assert bytes(board.command(130, profile, KEYS[key])[1:15]) == changed, (profile, key)
    m = key_state(board, KEYS["M"])
    assert 610 <= m[2] - m[1] <= 627, "a calibração guiada continua"
    assert bottom_out(board, "K", SPAN) == 3450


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
