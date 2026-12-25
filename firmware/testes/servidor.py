"""Teclado virtual para os testes do app, pela entrada e saída padrão.

Cada mensagem tem uma letra e 64 bytes, e recebe 64 bytes de volta:

    X  comando para o firmware, com a resposta dele
    S  pacote para o bootloader, sem resposta
    G  lê a resposta do bootloader
    C  mexe no teclado:
         F0 tecla lo hi   profundidade da tecla, em unidades do sensor
         F1               desliga e liga
         F2 lo hi         deixa o tempo passar, em ms
         F3               pergunta o modo: 0 firmware, 1 atualização, 2 firmware da Akko
         F4               como se o firmware da Akko pedisse atualização
         F5               2 s sem pacotes no meio da gravação
         F6 posição       lê como se não tivesse tecla
         F7 posição       lê como se tivesse tecla

Quando o teclado reinicia, a resposta é toda EE: o USB caiu.
"""

import sys

from emulador import OFFICIAL, Board, Reset, add_calibration
from testar import FLASH, MAILBOX, SYM, boot, new_flash, ready, real_sensors

GONE = b"\xee" * 64


class Virtual:
    def __init__(self):
        self.rest = real_sensors()
        self.flash = new_flash()
        add_calibration(self.flash)
        self.power_on()

    def power_on(self):
        self.akko = False
        while True:
            try:
                self.updating = Board(self.flash, SYM).bootloader() == "atualizar"
                if self.updating:
                    self.board = Board(self.flash, SYM)
                    self.board.update_mode()
                elif self.flash[0x5000:0x8000] == OFFICIAL.read_bytes()[0x5000:0x8000]:
                    # O teclado simulado só roda o nosso firmware. Da Akko, basta
                    # saber que o bootloader a aceitou.
                    self.akko = True
                    self.board = Board(self.flash, SYM)
                else:
                    self.board = boot(self.flash, fast=True)
                    self.board.adc = list(self.rest)
                    ready(self.board)
                return
            except Reset:
                self.board.off()

    def control(self, m):
        if m[0] == 0xF0:
            self.board.adc[m[1]] = self.rest[m[1]] + m[2] + m[3] * 256
        elif m[0] == 0xF1:
            self.board.off()
            self.power_on()
        elif m[0] == 0xF2:
            self.board.ticks(m[1] + m[2] * 256)
        elif m[0] == 0xF3:
            return bytes([2 if self.akko else self.updating]).ljust(64, b"\0")
        elif m[0] == 0xF4:
            self.board.off()
            self.flash[MAILBOX - FLASH : MAILBOX - FLASH + 4] = b"\xaa\x55\xaa\x55"
            self.power_on()
        elif m[0] == 0xF5:
            self.board.boot_silence()
        elif m[0] == 0xF6:
            self.rest[m[1]] = 3800
        elif m[0] == 0xF7:
            self.rest[m[1]] = 1300
        return m

    def handle(self, kind, m):
        if kind == b"C":
            return self.control(m)
        if kind == b"X" and not self.updating and not self.akko:
            return self.board.command(*m)
        if kind == b"S" and self.updating:
            self.board.boot_send(m)
            return m
        if kind == b"G" and self.updating:
            return self.board.boot_get()
        return GONE


def main():
    keyboard = Virtual()
    read, write = sys.stdin.buffer, sys.stdout.buffer
    while len(message := read.read(65)) == 65:
        try:
            reply = keyboard.handle(message[:1], message[1:])
            if message[:1] == b"G":
                # Depois da resposta final, o bootloader reinicia sozinho.
                write.write(reply)
                write.flush()
                keyboard.board.boot_loop(5)
                continue
        except Reset:
            keyboard.board.off()
            keyboard.power_on()
            if message[:1] == b"G":
                continue
            reply = GONE
        write.write(reply)
        write.flush()


if __name__ == "__main__":
    main()
