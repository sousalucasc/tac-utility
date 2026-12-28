"""TAC75 HE virtual: roda o binário real do firmware com o bootloader original.

Simula flash, sensores e tempo. Não simula USB: o computador é representado por
chamadas diretas a `command_enqueue`.
"""

import csv
import os
import struct
import subprocess
from pathlib import Path

from unicorn import UC_ARCH_ARM, UC_HOOK_CODE, UC_MODE_MCLASS, UC_MODE_THUMB, UC_PROT_ALL, UC_PROT_EXEC, UC_PROT_READ, Uc, UcError
from unicorn.arm_const import *

ROOT = Path(__file__).resolve().parents[2]
BUILD = Path(os.environ.get("TAC75_BUILD", ROOT / "firmware/libhmk/.pio/build/tac75he"))
OFFICIAL = ROOT / "tac75-specs/firmware-oficial/2782_v502.bin"
NM = ROOT / ".ferramentas/pio/packages/toolchain-gccarmnoneeabi/bin/arm-none-eabi-nm.exe"
HEADER = b"AT32F405 8KMKB  ".ljust(512, b"\0")

FLASH, FLASH_SIZE, PAGE = 0x08000000, 0x40000, 0x800
RAM, RAM_SIZE = 0x20000000, 0x19800
APP = 0x08005200
STOP = 0x1FFF0000
# Bootloader original: laço principal, variáveis e função do tempo esgotado.
BOOT_LOOP, BOOT_STATE, BOOT_TIMEOUT = 0x08001312, 0x200004F4, 0x0800044C
SAVED = [UC_ARM_REG_R0, UC_ARM_REG_R1, UC_ARM_REG_R2, UC_ARM_REG_R3, UC_ARM_REG_R12, UC_ARM_REG_LR,
         UC_ARM_REG_PC, UC_ARM_REG_SP, UC_ARM_REG_XPSR] + [UC_ARM_REG_S0 + i for i in range(16)]


def symbols():
    out = subprocess.run([NM, BUILD / "firmware.elf"], capture_output=True, text=True, check=True).stdout
    # Variáveis dentro de funções ganham um número no fim do nome.
    return {p[2].split(".")[0]: int(p[0], 16) for p in (line.split() for line in out.splitlines()) if len(p) == 3}


def calibration():
    """Calibração real do teclado do usuário: posição → (repouso, fundo)."""
    rows = list(csv.reader(open(ROOT / "tac75-specs/dados/calibracao-lida-2026-12-24.csv", encoding="utf8")))[1:]
    return {int(r[0]) - 1: (int(r[1]), int(r[2]), int(r[3])) for r in rows}


def add_calibration(flash):
    """Tabelas de repouso e fundo da Akko, como estão no teclado."""
    rest, bottom = [0] * 126, [0xFE0C] * 126
    for slot, high, low in calibration().values():
        rest[slot], bottom[slot] = high, low
    for at, table in ((0x32000, rest), (0x32800, bottom)):
        flash[at : at + 0x800] = struct.pack("<126H", *table).ljust(0x7FD, b"\0") + b"\x01\x55\xaa"


def new_flash(app=None):
    """Flash como fica logo depois de o bootloader gravar o firmware pelo USB."""
    app = app or (BUILD / "firmware.bin").read_bytes()[:-16]
    flash = bytearray(b"\xff" * FLASH_SIZE)
    flash[:0x5000] = OFFICIAL.read_bytes()[:0x5000]
    flash[0x5000 : 0x5200 + len(app)] = HEADER + app
    return flash


def crc_entry(i):
    i <<= 24
    for _ in range(8):
        i = i << 1 ^ (0x04C11DB7 if i & 0x80000000 else 0)
    return i & 0xFFFFFFFF


CRC_TABLE = [crc_entry(i) for i in range(256)]


class Reset(Exception):
    pass


class Board:
    """Uma partida, do reset até desligar ou reiniciar."""

    def __init__(self, flash, sym):
        self.flash, self.sym = flash, sym
        self.reset = False
        self.watchdog = False
        self.fed = 0
        self.now = 0
        self.crc = 0xFFFFFFFF
        # O teclado faz umas 5 varreduras por milissegundo. Uma só é mais rápida de
        # simular, e basta para quase tudo.
        self.rasters = 4
        self.jitter = lambda: 0
        self.rows_read = []
        self.real_scan = False
        self.errors, self.touched = [], set()
        self.unlocked, self.programming, self.before = False, False, None
        self.adc = [0] * 90
        self.keys_sent = []
        self.regs = {}
        uc = self.uc = Uc(UC_ARCH_ARM, UC_MODE_THUMB | UC_MODE_MCLASS)
        uc.ctl_set_cpu_model(UC_CPU_ARM_CORTEX_M4)
        uc.mem_map(FLASH, FLASH_SIZE, UC_PROT_READ | UC_PROT_EXEC)
        uc.mem_write(FLASH, bytes(flash))
        uc.mem_map(RAM, 0x20000)
        uc.mem_map(0x1FFF0000, 0x10000)
        uc.mmio_map(0x40000000, 0x100000, self.read, None, self.write, None)
        uc.mmio_map(0xE0000000, 0x100000, self.read_core, None, self.write_core, None)
        for name, on in (("hid_keycode_add", True), ("hid_keycode_remove", False)):
            at = sym[name]
            uc.hook_add(UC_HOOK_CODE, lambda u, a, s, on: self.keys_sent.append((on, u.reg_read(UC_ARM_REG_R0) & 0xFF)),
                        on, at, at)

    # Periféricos

    def read(self, uc, offset, size, _):
        a = 0x40000000 + offset
        v = self.regs.get(a & ~3, 0)
        if a & ~3 == 0x40023800:  # relógios sempre estáveis
            v |= (v & 1) << 1 | (v & 0x10000) << 1 | (v & 0x1000000) << 1 | 0x2 | 0x20000 | 0x2000000 | 0x4000000
        elif a & ~3 == 0x40023808:  # fonte de relógio escolhida
            v = v & ~0xC | (v & 3) << 2
        elif a & ~3 == 0x40023C0C:
            v = 0x20  # flash livre, última operação concluída
        elif a & ~3 == 0x40023C10:
            v = v & ~0x80 | (0 if self.unlocked else 0x80)
        elif a & ~3 == 0x40023000:
            v = self.crc
        elif a & ~3 == 0x40040010:  # USB: reset concluído
            v = v & ~0x31 | 0x80000000
        elif a & ~3 == 0x40026000:  # DMA terminou
            v = 0xFFFFFFFF
        elif a & ~3 == 0x40012008:  # calibração do ADC concluída
            v &= ~0xC
        return v >> (a & 3) * 8 & (1 << size * 8) - 1

    def write(self, uc, offset, size, value, _):
        a = 0x40000000 + offset
        word, shift = a & ~3, (a & 3) * 8
        mask = (1 << size * 8) - 1 << shift
        self.regs[word] = value = self.regs.get(word, 0) & ~mask | value << shift & mask
        if word == 0x40023C04:
            self.unlocked |= value == 0xCDEF89AB
        elif word == 0x40023C10:
            if value & 0x80:
                self.unlocked = False
            if value & 0x42 == 0x42:
                self.erase(self.regs[0x40023C14])
                self.regs[word] &= ~0x40
            if bool(value & 1) != self.programming:
                self.program(bool(value & 1))
        elif word == 0x40023008 and value & 1:
            self.crc = 0xFFFFFFFF
        elif word == 0x40023000:
            for byte in struct.pack(">I", value):
                self.crc = (self.crc << 8 & 0xFFFFFFFF) ^ CRC_TABLE[self.crc >> 24 ^ byte]
        elif word == 0x40003000:
            self.fed = self.now if value == 0xAAAA else self.fed
            self.watchdog |= value == 0xCCCC

    def read_core(self, uc, offset, size, _):
        value = self.regs.get(0xE0000000 + offset, 0)
        if offset == 0xE010:  # o bootloader conta tempo por aqui
            value |= 0x10000
        return value & (1 << size * 8) - 1

    def write_core(self, uc, offset, size, value, _):
        self.regs[0xE0000000 + offset] = value
        if offset == 0xED0C and value & 4:
            self.reset = True
            uc.emu_stop()

    def erase(self, at):
        page = (at - FLASH) // PAGE * PAGE
        if not self.unlocked:
            self.errors.append(f"apagou trancada {at:#x}")
        self.touched.add(FLASH + page)
        self.uc.mem_protect(FLASH, FLASH_SIZE, UC_PROT_ALL)
        self.uc.mem_write(FLASH + page, b"\xff" * PAGE)
        self.uc.mem_protect(FLASH, FLASH_SIZE, UC_PROT_READ | UC_PROT_EXEC)

    def program(self, on):
        """Só se grava com a flash destrancada, e só em palavras apagadas."""
        self.programming = on
        if on:
            self.before = bytes(self.uc.mem_read(FLASH, FLASH_SIZE))
            if not self.unlocked:
                self.errors.append("gravou trancada")
            self.uc.mem_protect(FLASH, FLASH_SIZE, UC_PROT_ALL)
            return
        self.uc.mem_protect(FLASH, FLASH_SIZE, UC_PROT_READ | UC_PROT_EXEC)
        after = bytes(self.uc.mem_read(FLASH, FLASH_SIZE))
        if after != self.before:
            page = next(i for i in range(0, FLASH_SIZE, PAGE) if after[i : i + PAGE] != self.before[i : i + PAGE])
            at = next(i for i in range(page, page + PAGE, 4) if after[i : i + 4] != self.before[i : i + 4])
            if self.before[at : at + 4] != b"\xff" * 4:
                self.errors.append(f"gravou por cima em {FLASH + at:#x}")
            self.touched.add(FLASH + at // PAGE * PAGE)

    # Execução

    def run(self, pc, until, count=0):
        try:
            self.uc.emu_start(pc | 1, until, count=count)
        except UcError as error:
            raise RuntimeError(f"{error} em {self.uc.reg_read(UC_ARM_REG_PC):#x}") from None
        if self.reset:
            raise Reset

    def call(self, name, *args):
        return self.call_at(self.sym[name], *args)

    def call_at(self, address, *args):
        """Chama uma função, como uma interrupção faria, e volta de onde parou."""
        uc = self.uc
        saved = [uc.reg_read(r) for r in SAVED]
        uc.reg_write(UC_ARM_REG_SP, (saved[7] - 256) & ~7)
        uc.reg_write(UC_ARM_REG_XPSR, 0x01000000)
        for register, value in zip(SAVED, args):
            uc.reg_write(register, value)
        uc.reg_write(UC_ARM_REG_LR, STOP | 1)
        self.run(address, STOP)
        result = uc.reg_read(UC_ARM_REG_R0)
        for register, value in zip(SAVED, saved):
            uc.reg_write(register, value)
        return result

    def call_stack(self, target, args, more):
        """Como `call`, com os argumentos depois do quarto na pilha."""
        address = self.sym[target] if isinstance(target, str) else target
        sp = self.uc.reg_read(UC_ARM_REG_SP)
        self.uc.mem_write((sp - 256) & ~7, struct.pack(f"<{len(more)}I", *more))
        return self.call_at(address, *args)

    def bootloader(self):
        """Roda o bootloader original até ele decidir."""
        sp, pc = struct.unpack("<II", self.uc.mem_read(FLASH, 8))
        self.uc.reg_write(UC_ARM_REG_SP, sp)
        seen = []
        hooks = [self.uc.hook_add(UC_HOOK_CODE, lambda u, a, s, _: (seen.append(a), u.emu_stop()), None, at, at)
                 for at in (0x080012D8, 0x08001214)]
        self.run(pc, 0, count=20_000_000)
        for hook in hooks:
            self.uc.hook_del(hook)
        assert seen, f"o bootloader não decidiu, parou em {self.uc.reg_read(UC_ARM_REG_PC):#x}"
        return "atualizar" if seen[0] == 0x080012D8 else "aplicativo"

    def update_mode(self):
        """Liga o bootloader original até ele esperar o primeiro pacote."""
        sp, self.pc = struct.unpack("<II", self.uc.mem_read(FLASH, 8))
        self.uc.reg_write(UC_ARM_REG_SP, sp)
        self.arrived = self.leaving = False

        def arrive(uc, *_):
            if self.leaving:
                self.leaving = False
                return
            self.arrived = True
            uc.emu_stop()

        self.uc.hook_add(UC_HOOK_CODE, arrive, None, BOOT_LOOP, BOOT_LOOP)
        self.boot_loop()

    def boot_loop(self, turns=3):
        """Voltas do laço do bootloader. Levanta `Reset` se ele reiniciar."""
        for _ in range(turns):
            self.arrived, self.leaving = False, self.pc & ~1 == BOOT_LOOP
            for _ in range(20):
                self.run(self.pc, 0, count=2_000_000)
                self.pc = self.uc.reg_read(UC_ARM_REG_PC)
                if self.arrived:
                    break
            assert self.arrived, f"o bootloader parou em {self.pc:#x}"

    def boot_send(self, packet):
        self.uc.mem_write(BOOT_STATE + 0x60, bytes(packet))
        self.uc.mem_write(BOOT_STATE + 2, b"\1")
        self.boot_loop()

    def boot_get(self):
        """O computador lê a resposta. Só depois disso o bootloader reinicia."""
        reply = bytes(self.uc.mem_read(BOOT_STATE + 0x20, 64))
        self.uc.mem_write(BOOT_STATE + 3, b"\0")
        return reply

    def boot_silence(self):
        """Dois segundos sem pacotes no meio da transferência."""
        self.uc.mem_write(BOOT_STATE + 6, struct.pack("<H", 2000))
        self.uc.mem_write(BOOT_STATE + 4, b"\1")
        self.call_at(BOOT_TIMEOUT)
        self.boot_loop()

    def start(self):
        sp, self.pc = struct.unpack("<II", self.uc.mem_read(APP, 8))
        self.uc.reg_write(UC_ARM_REG_SP, sp)

    def tick(self, instructions=60_000):
        """Um milissegundo: o programa anda, e as interrupções chegam."""
        for part in range(self.rasters):
            priority = self.byte("adc_priority")
            steps = 1 if priority > 5 or self.real_scan else 3
            for step in range(steps):
                self.run(self.pc, 0, count=instructions // self.rasters // steps)
                self.pc = self.uc.reg_read(UC_ARM_REG_PC)
                if step < steps - 1:
                    self.read_rows([priority])
            if part == self.rasters - 1:
                self.now += 1
                if self.regs.get(0xE000E010, 0) & 1:
                    self.call("SysTick_Handler")
            self.read_sensors()
        if self.watchdog and self.now - self.fed > 6500:
            self.reset = True
            raise Reset

    def read_sensors(self):
        """Uma volta dos sensores. `jitter` é o ruído de cada leitura.

        Com `real_scan`, quem escolhe as linhas é a interrupção do firmware. Sem ele,
        o resultado dela é posto direto na memória, que é bem mais rápido.
        """
        if not self.regs.get(0x40026008, 0) & 1:  # DMA desligado
            return
        cycle = self.byte("adc_cycle")
        if not self.real_scan and self.byte("adc_initialized"):
            self.read_rows(range(6))
            self.uc.mem_write(self.sym["adc_cycle"], bytes([cycle + 1 & 0xFF]))
            return
        while self.byte("adc_cycle") == cycle:
            row = self.byte("current_mux_channel")
            self.uc.mem_write(self.sym["adc_buffer"], self.sampled(row))
            self.call("DMA1_Channel1_IRQHandler")
            self.rows_read.append(row)

    def sampled(self, row):
        values = [4095 - min(4095, max(0, v + self.jitter())) for v in self.adc[row * 15 : row * 15 + 15]]
        return struct.pack("<15H", *values)

    def read_rows(self, rows):
        if not self.byte("adc_initialized"):
            return
        for row in rows:
            self.uc.mem_write(self.sym["adc_values"] + row * 30, self.sampled(row))
            at = self.sym["adc_sequence"] + row
            self.uc.mem_write(at, bytes([self.uc.mem_read(at, 1)[0] + 1 & 0xFF]))

    def ticks(self, n, **kw):
        for _ in range(n):
            self.tick(**kw)

    def off(self):
        self.flash[:] = self.uc.mem_read(FLASH, FLASH_SIZE)

    def byte(self, name):
        return self.uc.mem_read(self.sym[name], 1)[0]

    def word(self, name):
        return struct.unpack("<I", self.uc.mem_read(self.sym[name], 4))[0]

    def command(self, *data):
        """Manda um comando pelo USB e devolve a resposta."""
        buffer = RAM + 0x1F000
        self.uc.mem_write(buffer, bytes(data).ljust(64, b"\0"))
        assert self.call("command_enqueue", buffer, 64)
        for _ in range(3000):
            self.tick()
            # A resposta fica pronta quando o pedido acaba, mesmo que já tenha sido enviada.
            if not self.uc.mem_read(self.sym["command_request_pending"], 1)[0]:
                break
        else:
            raise AssertionError("o firmware não respondeu")
        reply = bytes(self.uc.mem_read(self.sym["out_buf"], 64))
        self.uc.mem_write(self.sym["command_response_pending"], b"\0")
        return reply
