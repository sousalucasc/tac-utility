/*
 * This program is free software: you can redistribute it and/or modify it under
 * the terms of the GNU General Public License as published by the Free Software
 * Foundation, either version 3 of the License, or (at your option) any later
 * version.
 */

// Trava contra firmware travado, para nunca precisar abrir o teclado.
//
// O bootloader original só aceita atualização pelo USB se o aplicativo pedir ou
// se ele não existir. Um aplicativo que trava ao ligar não pede nada. Aqui, cada
// partida é anotada na flash antes de qualquer outra coisa. Se várias seguidas
// não derem certo, a próxima pede a atualização e o teclado volta a ser gravável.

#pragma once

#include "common.h"

// Partidas ruins seguidas até pedir atualização. Antes de o app confirmar o
// firmware, toda partida conta como ruim.
#define GUARD_TRIAL_BOOTS 3
#define GUARD_FAILED_BOOTS 10
// Tempo rodando para uma partida contar como boa.
#define GUARD_HEALTHY_MS 2000

// Primeira coisa a rodar. Pode não voltar: reinicia no modo de atualização.
void guard_boot(void);

// Chamada em toda volta do laço principal. Sem ela, o chip reinicia sozinho.
void guard_task(void);

// O app falou com o teclado e o firmware está aprovado.
bool guard_confirm(void);

bool guard_is_confirmed(void);

// Por que o chip ligou desta vez: bits 24 a 31 de CRM_CTRLSTS.
uint8_t guard_reset_reason(void);

// Reinicia no modo de atualização do bootloader original (USB 3151:502A).
void guard_enter_update(void);
