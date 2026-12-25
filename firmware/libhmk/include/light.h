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

#pragma once

#include "common.h"

//--------------------------------------------------------------------+
// Light
//--------------------------------------------------------------------+

// Uma cor para todas as teclas
typedef struct __attribute__((packed)) {
  uint8_t color[3];
  // De 0, apagada, a 100, o máximo da Akko
  uint8_t brightness;
} light_t;

/**
 * @brief Initialize the light module with the saved color
 *
 * @return None
 */
void light_init(void);

/**
 * @brief Send the next colors to the LEDs, a few LEDs per call
 *
 * @return None
 */
void light_task(void);

/**
 * @brief Get the current color
 *
 * @return Color
 */
light_t light_get(void);

/**
 * @brief Change the color
 *
 * @param light New color
 * @param save Whether the color survives a power cycle
 *
 * @return true if successful, false otherwise
 */
bool light_set(const light_t *light, bool save);

/**
 * @brief Turn the light off, or back on with the last brightness
 *
 * @return None
 */
void light_toggle(void);

/**
 * @brief Handle the lock state sent by the computer
 *
 * @param state HID keyboard LED report
 *
 * @return None
 */
void light_host_state(uint8_t state);
