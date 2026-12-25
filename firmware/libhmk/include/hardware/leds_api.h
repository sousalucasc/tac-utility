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
// LEDs
//--------------------------------------------------------------------+

// Um LED por tecla e, no fim da cadeia, os três brancos
#define LEDS_KEYS 83
#define LEDS_COUNT (LEDS_KEYS + 3)

/**
 * @brief Configure the pins and the transfer. The LEDs stay without power.
 *
 * @return None
 */
void leds_init(void);

/**
 * @brief Turn the power of the LEDs on or off
 *
 * @param on Whether the LEDs have power
 *
 * @return None
 */
void leds_power(bool on);

/**
 * @brief Set the color of a LED for the next transfer
 *
 * @param led LED index
 * @param color Red, green and blue
 *
 * @return None
 */
void leds_set(uint8_t led, const uint8_t color[3]);

/**
 * @brief Start sending the colors, in the background
 *
 * The transfer takes 2.5 ms. The next `leds_set` must wait for it.
 *
 * @return None
 */
void leds_send(void);
