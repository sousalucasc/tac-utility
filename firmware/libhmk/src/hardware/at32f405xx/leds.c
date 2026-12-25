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

#include "hardware/hardware.h"

#include "at32f402_405.h"

// Pinos, tempos e ordem das cores lidos do firmware 5.02 da Akko. A SPI2 manda
// 6,75 Mbit/s pelo PA10, e cada byte dela é um bit do LED: 0xC0 vale 0, e 0xF0
// vale 1. PB13 liga a energia de todos.
#define LED_WORDS 6

static uint32_t leds_buffer[LEDS_COUNT][LED_WORDS];

// Quatro bits do LED, do mais alto para o mais baixo
#define LED_BIT(n, bit) ((n) >> (bit) & 1 ? 0xF0u : 0xC0u)
#define LED_NIBBLE(n)                                                          \
  (LED_BIT(n, 3) | LED_BIT(n, 2) << 8 | LED_BIT(n, 1) << 16 |                  \
   LED_BIT(n, 0) << 24)

static const uint32_t led_nibbles[16] = {
    LED_NIBBLE(0),  LED_NIBBLE(1),  LED_NIBBLE(2),  LED_NIBBLE(3),
    LED_NIBBLE(4),  LED_NIBBLE(5),  LED_NIBBLE(6),  LED_NIBBLE(7),
    LED_NIBBLE(8),  LED_NIBBLE(9),  LED_NIBBLE(10), LED_NIBBLE(11),
    LED_NIBBLE(12), LED_NIBBLE(13), LED_NIBBLE(14), LED_NIBBLE(15),
};

void leds_init(void) {
  crm_periph_clock_enable(CRM_GPIOA_PERIPH_CLOCK, TRUE);
  crm_periph_clock_enable(CRM_GPIOB_PERIPH_CLOCK, TRUE);
  crm_periph_clock_enable(CRM_SPI2_PERIPH_CLOCK, TRUE);
  crm_periph_clock_enable(CRM_DMA1_PERIPH_CLOCK, TRUE);

  leds_power(false);
  gpio_init_type gpio;
  gpio_default_para_init(&gpio);
  gpio.gpio_pins = GPIO_PINS_13;
  gpio.gpio_mode = GPIO_MODE_OUTPUT;
  gpio.gpio_drive_strength = GPIO_DRIVE_STRENGTH_MODERATE;
  gpio_init(GPIOB, &gpio);

  gpio.gpio_pins = GPIO_PINS_10;
  gpio.gpio_mode = GPIO_MODE_MUX;
  gpio.gpio_pull = GPIO_PULL_UP;
  gpio_init(GPIOA, &gpio);
  gpio_pin_mux_config(GPIOA, GPIO_PINS_SOURCE10, GPIO_MUX_5);

  spi_init_type spi;
  spi_default_para_init(&spi);
  spi.transmission_mode = SPI_TRANSMIT_HALF_DUPLEX_TX;
  spi.master_slave_mode = SPI_MODE_MASTER;
  spi.mclk_freq_division = SPI_MCLK_DIV_16;
  spi.clock_phase = SPI_CLOCK_PHASE_2EDGE;
  spi.cs_mode_selection = SPI_CS_SOFTWARE_MODE;
  spi_init(SPI2, &spi);
  spi_hardware_cs_output_enable(SPI2, TRUE);
  spi_i2s_dma_transmitter_enable(SPI2, TRUE);
  spi_enable(SPI2, TRUE);

  // O canal 1 é dos sensores, e passa na frente deste.
  dma_reset(DMA1_CHANNEL2);
  dma_init_type dma;
  dma_default_para_init(&dma);
  dma.buffer_size = sizeof(leds_buffer);
  dma.direction = DMA_DIR_MEMORY_TO_PERIPHERAL;
  dma.memory_base_addr = (uint32_t)leds_buffer;
  dma.memory_inc_enable = TRUE;
  dma.peripheral_base_addr = (uint32_t)&SPI2->dt;
  dma.priority = DMA_PRIORITY_LOW;
  dma_init(DMA1_CHANNEL2, &dma);
  dmamux_enable(DMA1, TRUE);
  dmamux_init(DMA1MUX_CHANNEL2, DMAMUX_DMAREQ_ID_SPI2_TX);
}

void leds_power(bool on) {
  gpio_bits_write(GPIOB, GPIO_PINS_13, on ? TRUE : FALSE);
}

void leds_set(uint8_t led, const uint8_t color[3]) {
  // Nos fios, o verde vem antes do vermelho.
  const uint8_t wire[3] = {color[1], color[0], color[2]};
  for (uint32_t i = 0; i < 3; i++) {
    leds_buffer[led][2 * i] = led_nibbles[wire[i] >> 4];
    leds_buffer[led][2 * i + 1] = led_nibbles[wire[i] & 15];
  }
}

void leds_send(void) {
  dma_channel_enable(DMA1_CHANNEL2, FALSE);
  dma_data_number_set(DMA1_CHANNEL2, sizeof(leds_buffer));
  dma_channel_enable(DMA1_CHANNEL2, TRUE);
}
