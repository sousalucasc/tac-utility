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

#include "eeconfig.h"

#include "hardware/hardware.h"

#include "keycodes.h"

const eeconfig_t *eeconfig;

// Default configuration values
static eeconfig_options_t default_options = DEFAULT_OPTIONS;
static eeconfig_calibration_t default_calibration = DEFAULT_CALIBRATION;
static const uint8_t default_keymaps[NUM_PROFILES][NUM_LAYERS][NUM_KEYS] =
    DEFAULT_KEYMAPS;
static const macro_node_t default_macro = {
    .keycode = KC_NO,
    .action = MACRO_ACTION_NONE,
    .delay = 0,
    .next = MACRO_NODE_NONE,
};
static eeconfig_profile_t default_profile = {
    .gamepad_options = DEFAULT_GAMEPAD_OPTIONS,
    .tick_rate = DEFAULT_TICK_RATE,
};

static bool eeconfig_write_default_profile(uint8_t profile) {
  if (profile >= NUM_PROFILES)
    return false;

  memcpy(default_profile.keymap, default_keymaps[profile],
         sizeof(default_profile.keymap));
  for (uint32_t i = 0; i < NUM_MACRO_NODES; i++)
    default_profile.macros[i] = default_macro;
  return EECONFIG_WRITE(profiles[profile], &default_profile);
}

static bool eeconfig_is_latest_version(void) {
  return eeconfig->magic_start == EECONFIG_MAGIC_START &&
         eeconfig->magic_end == EECONFIG_MAGIC_END &&
         eeconfig->version == EECONFIG_VERSION;
}

static bool eeconfig_reset_light(void) {
  const light_t light = DEFAULT_LIGHT;
  const uint8_t mark = EECONFIG_LIGHT_MARK;
  return EECONFIG_WRITE(light.value, &light) &&
         EECONFIG_WRITE(light.mark, &mark);
}

/**
 * @brief Give a function to Fn + a key, in the profiles where it has none
 *
 * @param key_code What the key does in the main layer
 * @param fn_code What Fn + the key will do
 *
 * @return None
 */
static void eeconfig_add_shortcut(uint8_t key_code, uint8_t fn_code) {
  for (uint32_t i = 0; i < NUM_PROFILES; i++) {
    for (uint32_t key = 0; key < NUM_KEYS; key++) {
      if (eeconfig->profiles[i].keymap[0][key] == key_code &&
          eeconfig->profiles[i].keymap[1][key] == KC_TRANSPARENT)
        EECONFIG_WRITE(profiles[i].keymap[1][key], &fn_code);
    }
  }
}

/**
 * @brief Add the typing mode shortcut to the settings of an older version
 */
static void eeconfig_add_typing(void) {
  if (eeconfig->typing_mark == EECONFIG_TYPING_MARK)
    return;
  const uint8_t mark = EECONFIG_TYPING_MARK;
  eeconfig_add_shortcut(KC_RIGHT_CTRL, SP_TYPING);
  EECONFIG_WRITE(typing_mark, &mark);
}

/**
 * @brief Add what versions 1.08 and 1.09 brought to the settings of an older one
 *
 * A marca de cada versão é gravada por último: uma queda de energia no meio só
 * repete o trabalho.
 */
static void eeconfig_add_light(void) {
  if (eeconfig->light.mark != EECONFIG_LIGHT_MARK ||
      eeconfig->light.value.brightness > 100) {
    eeconfig_add_shortcut(KC_LEFT_GUI, SP_WIN_LOCK);
    eeconfig_reset_light();
  }
  if (eeconfig->light.restore > 100) {
    const uint8_t brightness = eeconfig->light.value.brightness;
    const uint8_t restore = brightness ? brightness : DEFAULT_BRIGHTNESS;
    eeconfig_add_shortcut(KC_L, SP_LIGHT_TOGGLE);
    EECONFIG_WRITE(light.restore, &restore);
  }
}

void eeconfig_init(void) {
  // Update default profile with its default values
  for (uint32_t i = 0; i < NUM_KEYS; i++)
    default_profile.actuation_map[i] = (actuation_t)DEFAULT_ACTUATION;

  eeconfig = (const eeconfig_t *)wl_cache;
  // Nenhuma versão antiga deste formato existe em teclados TAC75.
  if (!eeconfig_is_latest_version()) {
    eeconfig_reset();
  } else {
    eeconfig_add_light();
    eeconfig_add_typing();
  }
}

// Helper macro for writing rvalue
#define EECONFIG_WRITE_LOCAL(field, value)                                     \
  do {                                                                         \
    typeof(((eeconfig_t *)0)->field) _value = value;                           \
    status &= EECONFIG_WRITE(field, &_value);                                  \
  } while (0)

// Calibração do firmware da Akko. O bootloader original não apaga esta área, e
// este firmware nunca escreve nela. Cada tabela tem 126 leituras de 16 bits, por
// coluna, e termina em 01 55 AA.
#define AKKO_REST_ADDR 0x32000
#define AKKO_BOTTOM_ADDR 0x32800
#define AKKO_COLUMN 6
#define AKKO_MARK_ADDR 0x7FC
#define AKKO_MARK 0xAA550100u

static bool eeconfig_akko_table(uint32_t addr, uint32_t *table) {
  uint32_t mark;
  return flash_read(addr + AKKO_MARK_ADDR, &mark, 1) && mark == AKKO_MARK &&
         flash_read(addr, table, 63);
}

/**
 * @brief Start from the calibration made with the stock firmware, if there is one
 *
 * Keys without a plausible value are left as not measured.
 */
static void eeconfig_import_calibration(uint16_t *bottom_out_threshold) {
  uint32_t rest[63], bottom[63];

  if (!eeconfig_akko_table(AKKO_REST_ADDR, rest) ||
      !eeconfig_akko_table(AKKO_BOTTOM_ADDR, bottom))
    return;
  for (uint32_t i = 0; i < NUM_KEYS; i++) {
    const uint32_t slot = i % 15 * AKKO_COLUMN + i / 15;
    const uint32_t shift = slot % 2 * 16;
    const uint32_t high = rest[slot / 2] >> shift & 0xFFFF;
    const uint32_t low = bottom[slot / 2] >> shift & 0xFFFF;
    if (low + 550 <= high && high <= low + 1500) {
      // Neste firmware o sensor lê 7/8 do que lê no da Akko, medido nas 83
      // teclas. E a Akko guarda o pico da batida; a tecla assenta antes.
      const uint32_t span = (high - low) * 7 / 8;
      const uint32_t threshold = span - span / 20;
      if (threshold >= 520)
        bottom_out_threshold[i] = (uint16_t)threshold;
    }
  }
}

bool eeconfig_reset(void) {
  uint16_t bottom_out_threshold[NUM_KEYS] = {0};
  eeconfig_import_calibration(bottom_out_threshold);

  // We must not perform any action here that requires reading from
  // the configuration as it may be in an invalid state.
  bool status = true;
  EECONFIG_WRITE_LOCAL(magic_start, EECONFIG_MAGIC_START);
  EECONFIG_WRITE_LOCAL(version, EECONFIG_VERSION);
  status &= EECONFIG_WRITE(calibration, &default_calibration);
  status &= EECONFIG_WRITE(bottom_out_threshold, bottom_out_threshold);
  status &= EECONFIG_WRITE(options, &default_options);
  EECONFIG_WRITE_LOCAL(current_profile, 0);
  EECONFIG_WRITE_LOCAL(last_non_default_profile, M_MIN(1, NUM_PROFILES - 1));
  for (uint32_t i = 0; i < NUM_PROFILES; i++)
    status &= eeconfig_write_default_profile(i);
  status &= eeconfig_reset_light();
  EECONFIG_WRITE_LOCAL(light.restore, DEFAULT_BRIGHTNESS);
  EECONFIG_WRITE_LOCAL(typing_mark, EECONFIG_TYPING_MARK);
  EECONFIG_WRITE_LOCAL(magic_end, EECONFIG_MAGIC_END);

  return status;
}

#undef EECONFIG_WRITE_LOCAL

bool eeconfig_reset_profile(uint8_t profile) {
  if (profile >= NUM_PROFILES)
    return false;

  return eeconfig_write_default_profile(profile);
}
