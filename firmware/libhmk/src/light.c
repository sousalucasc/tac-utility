/*
 * This program is free software: you can redistribute it and/or modify it under
 * the terms of the GNU General Public License as published by the Free Software
 * Foundation, either version 3 of the License, or (at your option) any later
 * version.
 *
 * This program is distributed in the hope that it will be useful, but WITHOUT
 * ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS
 * FOR A PARTICULAR PURPOSE. See the GNU General Public License for more
 * details.
 *
 * You should have received a copy of the GNU General Public License along with
 * this program. If not, see <https://www.gnu.org/licenses/>.
 */

#include "light.h"

#include "eeconfig.h"
#include "hardware/hardware.h"
#include "layout.h"
#include "matrix.h"
#include "tusb.h"

// Intervalo entre envios, em ms. Cada envio leva 2,5 ms.
#define LIGHT_INTERVAL 10
// Repete as cores de tempos em tempos, caso um LED tenha entendido errado
#define LIGHT_REFRESH 1000
// LEDs preparados por volta do laço, para não atrasar as teclas
#define LIGHT_STEP 4

// No máximo, o branco usa a mesma mistura do firmware da Akko: o verde com dois
// terços da força, e o azul com metade. A corrente nunca passa da dela.
static const uint8_t color_weight[3] = {6, 4, 3};
static const uint8_t light_white[3] = {255, 170, 127};
static const uint8_t light_black[3] = {0, 0, 0};

static light_t light;
// Brilho ao ligar de novo
static uint8_t restore;
static uint8_t host_state;

static uint8_t current[3];
// Os três LEDs brancos, um bit cada: Caps Lock, modo digitação e trava do
// Windows. O segundo é o Scroll Lock da Akko.
static uint8_t indicators;
// Próximo LED a preparar. `LEDS_COUNT` quando não há envio em andamento.
static uint8_t next_led;
static uint32_t last_step;
static uint32_t last_sent;
static bool powered;
static bool stale;

void light_init(void) {
  light = eeconfig->light.value;
  restore = eeconfig->light.restore;
  next_led = LEDS_COUNT;
  leds_init();
}

light_t light_get(void) { return light; }

bool light_set(const light_t *value, bool save) {
  if (value->brightness > 100)
    return false;
  light = *value;
  if (light.brightness)
    restore = light.brightness;
  if (!save)
    return true;
  return EECONFIG_WRITE(light.value, &light) &&
         (eeconfig->light.restore == restore ||
          EECONFIG_WRITE(light.restore, &restore));
}

void light_toggle(void) {
  light_t value = light;
  value.brightness = light.brightness ? 0 : restore;
  light_set(&value, true);
}

void light_host_state(uint8_t state) { host_state = state; }

/**
 * @brief Move the current color a bit closer to the chosen one
 *
 * A troca é gradual porque a corrente dos LEDs desloca todos os sensores juntos, e
 * o repouso das teclas precisa acompanhar.
 *
 * @return true if the color changed
 */
static bool light_fade(bool dark) {
  bool changed = false;
  for (uint32_t i = 0; i < 3; i++) {
    // O olho vê a metade do valor da tela como um quarto da luz.
    const uint32_t square = (uint32_t)light.color[i] * light.color[i];
    const int32_t target =
        dark ? 0
             : (int32_t)(square * light.brightness / 100 * color_weight[i] /
                         (255 * 6));
    const int32_t distance = target - current[i];
    if (distance == 0)
      continue;
    const int32_t step = distance / 8;
    current[i] += step ? step : (distance > 0 ? 1 : -1);
    changed = true;
  }
  return changed;
}

void light_task(void) {
  if (next_led < LEDS_COUNT) {
    for (uint32_t i = 0; i < LIGHT_STEP && next_led < LEDS_COUNT; i++) {
      const uint8_t *color = current;
      if (next_led >= LEDS_KEYS)
        color = indicators >> (next_led - LEDS_KEYS) & 1 ? light_white
                                                         : light_black;
      leds_set(next_led++, color);
    }
    if (next_led == LEDS_COUNT) {
      leds_send();
      last_step = last_sent = timer_read();
    }
    return;
  }

  if (timer_elapsed(last_step) < LIGHT_INTERVAL)
    return;
  last_step = timer_read();

  // Com o computador dormindo, tudo apaga e os LEDs ficam sem energia.
  const bool asleep = tud_suspended();
  const bool dark = asleep || !tud_mounted();
  if (!asleep && !powered) {
    matrix_supply_change();
    leds_power(true);
    powered = stale = true;
    return;
  }

  uint8_t wanted = 0;
  if (!dark) {
    wanted |= host_state & KEYBOARD_LED_CAPSLOCK ? 1 : 0;
    wanted |= layout_is_typing() ? 2 : 0;
    wanted |= layout_win_locked() ? 4 : 0;
  }
  const bool fading = light_fade(dark);
  if (fading)
    matrix_supply_change();
  const bool changed = fading || wanted != indicators || stale;
  indicators = wanted;

  if (!changed) {
    if (asleep) {
      if (powered) {
        matrix_supply_change();
        leds_power(false);
      }
      powered = false;
      return;
    }
    // Repetir pode esperar. Com uma tecla em movimento, nada sai para os LEDs.
    if (timer_elapsed(last_sent) < LIGHT_REFRESH || matrix_any_moving())
      return;
  }
  stale = false;
  next_led = 0;
}
