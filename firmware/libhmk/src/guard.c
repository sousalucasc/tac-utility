/*
 * This program is free software: you can redistribute it and/or modify it under
 * the terms of the GNU General Public License as published by the Free Software
 * Foundation, either version 3 of the License, or (at your option) any later
 * version.
 */

#include "guard.h"

#include "at32f402_405.h"
#include "hardware/hardware.h"

// Aviso que o bootloader lê ao ligar. O firmware da Akko escreve o mesmo valor.
#define MAILBOX_ADDR 0x08004800u
#define MAILBOX_UPDATE 0x55AA55AAu

// Duas páginas no fim do espaço do aplicativo. Toda atualização apaga as duas,
// então um firmware novo sempre começa sem aprovação.
#define CONFIRM_ADDR 0x08027000u
#define LOG_ADDR 0x08027800u
#define LOG_BOOTS (FLASH_SECTOR_SIZE / 8)

#define CONFIRMED 0xC0F1C0F1u
#define STARTED 0x57A27ED0u
#define HEALTHY 0x600D600Du
#define ERASED 0xFFFFFFFFu

// Uma palavra na partida e outra quando ela dá certo.
typedef struct {
  uint32_t started;
  uint32_t healthy;
} boot_record_t;

static volatile const boot_record_t *const boot_log =
    (volatile const boot_record_t *)LOG_ADDR;
static volatile const uint32_t *const confirm_word =
    (volatile const uint32_t *)CONFIRM_ADDR;

static uint8_t reset_reason;
static uint32_t current_boot;
static bool healthy_recorded;

static uint32_t sector_of(uint32_t addr) {
  return (addr - FLASH_BASE) / FLASH_SECTOR_SIZE;
}

static bool write_word(uint32_t addr, uint32_t value) {
  return flash_write(addr - FLASH_BASE, &value, 1) &&
         *(volatile const uint32_t *)addr == value;
}

bool guard_is_confirmed(void) { return *confirm_word == CONFIRMED; }

void guard_enter_update(void) {
  volatile const uint32_t *const mailbox =
      (volatile const uint32_t *)MAILBOX_ADDR;

  __disable_irq();
  for (uint32_t i = 0; i < 10 && *mailbox != MAILBOX_UPDATE; i++) {
    // Só apaga se for preciso: a página fica logo depois do bootloader.
    if (*mailbox != ERASED)
      flash_erase(sector_of(MAILBOX_ADDR));
    write_word(MAILBOX_ADDR, MAILBOX_UPDATE);
  }
  NVIC_SystemReset();
}

uint8_t guard_reset_reason(void) { return reset_reason; }

void guard_boot(void) {
  uint32_t next = 0;
  uint32_t failures = 0;
  while (next < LOG_BOOTS && boot_log[next].started != ERASED) {
    failures = boot_log[next].healthy == HEALTHY ? 0 : failures + 1;
    next++;
  }

  if (failures >= (guard_is_confirmed() ? GUARD_FAILED_BOOTS : GUARD_TRIAL_BOOTS))
    guard_enter_update();

  if (next == LOG_BOOTS) {
    flash_erase(sector_of(LOG_ADDR));
    next = 0;
  }
  current_boot = next;
  healthy_recorded = false;
  write_word(LOG_ADDR + next * sizeof(boot_record_t), STARTED);

  // Cerca de 6 s, com o relógio interno de 40 kHz. Não dá mais para desligar.
  wdt_register_write_enable(TRUE);
  wdt_divider_set(WDT_CLK_DIV_64);
  wdt_reload_value_set(0xFFF);
  wdt_counter_reload();
  wdt_enable();

  // Nada antes daqui pode esperar pelo hardware: sem o cão de guarda, uma espera
  // sem fim não teria volta. `crm_flag_clear` espera, então não é usada.
  reset_reason = (uint8_t)(CRM->ctrlsts >> 24);
  CRM->ctrlsts_bit.rstfc = TRUE;
}

static bool record_healthy(void) {
  healthy_recorded = true;
  return write_word(LOG_ADDR + current_boot * sizeof(boot_record_t) + 4, HEALTHY);
}

void guard_task(void) {
  wdt_counter_reload();
  if (!healthy_recorded && guard_is_confirmed() && timer_read() >= GUARD_HEALTHY_MS)
    record_healthy();
}

bool guard_confirm(void) {
  if (!guard_is_confirmed() && !write_word(CONFIRM_ADDR, CONFIRMED))
    return false;
  return healthy_recorded || record_healthy();
}
