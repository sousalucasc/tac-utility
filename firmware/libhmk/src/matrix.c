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

#include "matrix.h"

// Roda em toda tecla, em toda varredura: velocidade vale mais que tamanho.
#pragma GCC optimize("O2")

#include "../../nucleo/tecla.c"
#include "tusb.h"

#include "../../nucleo/curvas.h"
#include "eeconfig.h"
#include "hardware/hardware.h"
#include "lib/bitmap.h"

__attribute__((always_inline)) static inline uint16_t
matrix_analog_read(uint8_t key) {
#if defined(MATRIX_INVERT_ADC_VALUES)
  return ADC_MAX_VALUE - analog_read(key);
#else
  return analog_read(key);
#endif
}

key_state_t key_matrix[NUM_KEYS];

// Média móvel exponencial. Guarda a fração: arredondando a cada passo, como na
// libhmk original, a leitura para até 15 unidades antes do valor ao subir.
static inline uint16_t matrix_filter(uint8_t key) {
  uint32_t *const filter = &key_matrix[key].filter;
  *filter += matrix_analog_read(key) - (*filter >> MATRIX_EMA_ALPHA_EXPONENT);
  return (uint16_t)(*filter >> MATRIX_EMA_ALPHA_EXPONENT);
}

// Fundos em uso, contados do repouso. Os aprendidos só são salvos depois.
static uint16_t bottom_spans[NUM_KEYS];
static learn_t learns[NUM_KEYS];
// Teclas fora do repouso nesta varredura
static uint8_t moving_keys[NUM_KEYS];
static uint8_t moving_count;
// Teclas com um aperto em andamento, para aprender ao soltar
static uint8_t open_keys[NUM_KEYS];
static uint8_t open_count;
static bool is_open[NUM_KEYS];

// Fundo medido ou, sem ele, o valor típico da placa.
static uint16_t matrix_bottom_out_value(uint8_t key, uint16_t rest_value) {
  const uint16_t measured = bottom_spans[key];
  return (uint16_t)M_MIN(
      rest_value + (measured ? measured
                             : eeconfig->calibration.initial_bottom_out_threshold),
      ADC_MAX_VALUE);
}

uint16_t matrix_raw_reading(uint8_t key) { return matrix_analog_read(key); }

// Leitura leve de cada tecla: segue o dedo rápido sem atraso
static reader_t readers[NUM_KEYS];
// Última leitura processada de cada linha
static uint8_t row_seen[ANALOG_ROWS];
static uint8_t priority_row = ANALOG_NO_ROW;
// Tecla com Rapid Trigger: o ruído dela é medido o tempo todo
static bool sensitive[NUM_KEYS];
// Solta e parada, com tudo zerado: não há o que recalcular
static bool settled[NUM_KEYS];
static bool pressed_changed;

// Bitmap for tracking which keys have Rapid Trigger disabled
static bitmap_t rapid_trigger_disabled[] = MAKE_BITMAP(NUM_KEYS);

// Menor atuação, no modo digitação, de uma tecla que usa o Rapid Trigger. Sem ele,
// um ponto raso acionaria com o dedo só apoiado. É a atuação de fábrica.
#define TYPING_ACTUATION 1600

static bool typing;

void matrix_set_typing(bool on) { typing = on; }

void matrix_load_bottoms(void) {
  memcpy(bottom_spans, eeconfig->bottom_out_threshold, sizeof(bottom_spans));
  memset(learns, 0, sizeof(learns));
  memset(is_open, 0, sizeof(is_open));
  open_count = 0;
  for (uint32_t i = 0; i < NUM_KEYS; i++)
    key_matrix[i].adc_bottom_out_value =
        matrix_bottom_out_value((uint8_t)i, key_matrix[i].adc_rest_value);
}

void matrix_init(void) { matrix_recalibrate(false); }

void matrix_recalibrate(bool reset_bottom_out_threshold) {
  if (reset_bottom_out_threshold) {
    uint16_t bottom_out_threshold[NUM_KEYS] = {0};
    EECONFIG_WRITE(bottom_out_threshold, bottom_out_threshold);
  }
  matrix_load_bottoms();

  for (uint32_t i = 0; i < NUM_KEYS; i++) {
    key_matrix[i].adc_filtered = eeconfig->calibration.initial_rest_value;
    key_matrix[i].filter = (uint32_t)eeconfig->calibration.initial_rest_value
                           << MATRIX_EMA_ALPHA_EXPONENT;
    key_matrix[i].adc_rest_value = eeconfig->calibration.initial_rest_value;
    key_matrix[i].adc_bottom_out_value =
        matrix_bottom_out_value((uint8_t)i, eeconfig->calibration.initial_rest_value);
    key_matrix[i].depth = 0;
    key_matrix[i].distance = 0;
    key_matrix[i].moving = false;
    key_matrix[i].trigger = (trigger_state_t){0};
    key_matrix[i].is_pressed = false;
    readers[i].started = false;
    settled[i] = false;
  }
  pressed_changed = true;

  // We only calibrate the rest value. The bottom-out value will be updated
  // during the scan process.
  const uint32_t calibration_start = timer_read();
  while (timer_elapsed(calibration_start) < MATRIX_CALIBRATION_DURATION) {
    // Run the analog task to possibly update the ADC values
    analog_task();

    for (uint32_t i = 0; i < NUM_KEYS; i++) {
      const uint16_t new_adc_filtered = matrix_filter((uint8_t)i);

      key_matrix[i].adc_filtered = new_adc_filtered;

      if (new_adc_filtered + MATRIX_CALIBRATION_EPSILON <=
          key_matrix[i].adc_rest_value)
        // Only update the rest value if the new value is smaller and the
        // difference is at least the calibration epsilon
        key_matrix[i].adc_rest_value = new_adc_filtered;

      // Update the bottom-out value to be the minimum bottom-out value based on
      // the updated rest value
      key_matrix[i].adc_bottom_out_value =
          matrix_bottom_out_value((uint8_t)i, key_matrix[i].adc_rest_value);
    }
  }
}

//--------------------------------------------------------------------+
// Repouso
//--------------------------------------------------------------------+

// A leitura sobe umas 30 unidades depois que o USB liga, e varia devagar com a
// temperatura. O repouso medido na partida acompanha essa mudança.

// Fase inicial: até este tempo depois do USB, ou da partida sem USB, em ms
#define REST_START_AFTER_USB 2000
#define REST_START_LIMIT 4000
// Nela, só um aperto de verdade é enviado
#define REST_START_PRESS 150
// Maior diferença tratada como mudança do repouso, e não como aperto
#define REST_DRIFT_MAX 60
// Diferença de leitura que ainda conta como parada
#define REST_NOISE 6
// Portão de ruído, sobre a leitura já sem o ruído comum. No começo da curva, 5
// unidades são 0,1 mm. Medido no teclado: a tecla solta balança até 7 unidades
// quando se digita forte. Acima de ON ela sai do zero na hora; acima de NEAR, se continuar assim
// por HOLD ms, porque um pico não dura. Só volta ao zero até OFF.
#define NOISE_GATE_ON 24
#define NOISE_GATE_NEAR 12
#define NOISE_GATE_HOLD 2
#define NOISE_GATE_OFF 6
// Menor mudança mostrada ao app, em micrômetros
#define SHOWN_STEP 40
// Tempo parada antes de o repouso subir, e tempo por unidade, em ms. Subir
// devagar impede que um dedo apoiado vire repouso.
#define REST_START_QUIET 50
#define REST_START_STEP 1
#define REST_QUIET 500
#define REST_STEP 2000
// Descer é mais rápido: nada solta mais que solta. Mas uma tecla apertada baixa a
// leitura da vizinha em até 10 unidades, e segui-la faria a vizinha disparar
// depois. Por isso, com alguma tecla em uso, só uma queda maior que DROP vale.
// Até MIN, desce tão devagar quanto sobe, para o ruído não puxar o repouso.
#define REST_DOWN_MIN 6
#define REST_DOWN_QUIET 100
#define REST_DOWN_STEP 4
#define REST_DROP 30
// Queda de uma tecla que já estava apertada na partida. O repouso das vizinhas
// foi medido com ela apertada: por RESETTLE ms, vale de novo a fase inicial.
#define REST_HELD_DROP 100
#define REST_RESETTLE 300

static bool rest_starting = true;
static uint32_t rest_tick;
static uint32_t rest_usb_tick;
static uint32_t rest_resettle_tick;
static bool rest_resettling;
// Alguma tecla está fora do repouso
static bool any_moving;
// A energia dos sensores está mudando: a luz acende, apaga ou troca de cor.
static bool supply_changing;
static uint32_t supply_tick;

void matrix_supply_change(void) {
  supply_changing = true;
  supply_tick = timer_read();
}

bool matrix_any_moving(void) { return any_moving; }
static uint16_t near_tick[NUM_KEYS];
static struct {
  uint16_t reference;
  uint16_t quiet;
  // Estava apertada enquanto a energia mudava: a mediana das outras acerta o
  // repouso dela só por perto. Até soltar e medir de novo, só vale um aperto de
  // verdade.
  bool doubt;
  uint16_t step;
  // Quanto o repouso já caiu nesta soltura
  uint16_t fallen;
} rest_track[NUM_KEYS];

static void matrix_set_rest(uint8_t key, uint16_t rest) {
  key_matrix[key].adc_rest_value = rest;
  key_matrix[key].adc_bottom_out_value = matrix_bottom_out_value(key, rest);
}

// Posição sem tecla: o pino solto lê perto do máximo, onde nenhuma tecla chega
#define EMPTY_READING 3000

// Chamada uma vez por milissegundo. `common` é o ruído comum desta varredura.
static void matrix_track_rest(int32_t common) {
  if (rest_starting) {
    if (!rest_usb_tick && tud_mounted())
      rest_usb_tick = timer_read() | 1;
    rest_starting = rest_usb_tick
                        ? timer_elapsed(rest_usb_tick) < REST_START_AFTER_USB
                        : timer_read() < REST_START_LIMIT;
  }
  if (rest_resettling)
    rest_resettling = timer_elapsed(rest_resettle_tick) < REST_RESETTLE;
  if (supply_changing)
    supply_changing = timer_elapsed(supply_tick) < REST_RESETTLE;
  const bool fast = rest_starting || rest_resettling || supply_changing;
  const uint16_t quiet = fast ? REST_START_QUIET : REST_QUIET;
  const uint16_t step = fast ? REST_START_STEP : REST_STEP;

  // O que muda em todas juntas e fica (partida, temperatura) vai aos poucos para
  // o repouso. A leitura corrigida não muda com isso.
  static uint16_t shared;
  int32_t shift = 0;
  if (supply_changing) {
    // A mudança é da energia, e não dos dedos: vai inteira para o repouso.
    shared = 0;
    shift = common;
  } else if (common == 0) {
    shared = 0;
  } else if (++shared >= step) {
    shared = 0;
    shift = common > 0 ? 1 : -1;
  }

  for (uint32_t i = 0; i < NUM_KEYS; i++) {
    int32_t rest = key_matrix[i].adc_rest_value;
    if (key_matrix[i].adc_filtered >= EMPTY_READING)
      continue;
    const int32_t reading = M_MAX(0, (int32_t)key_matrix[i].adc_filtered - common);
    const int32_t offset = reading - rest;

    if (supply_changing && key_matrix[i].moving)
      rest_track[i].doubt = true;
    const bool doubt = rest_track[i].doubt;

    if (offset < -REST_DROP) {
      rest_track[i].fallen = (uint16_t)M_MIN(rest_track[i].fallen - offset, UINT16_MAX);
      if (rest_track[i].fallen > REST_HELD_DROP) {
        rest_resettling = true;
        rest_resettle_tick = timer_read();
      }
      rest_track[i].quiet = rest_track[i].step = 0;
      matrix_set_rest((uint8_t)i, (uint16_t)M_MAX(0, reading + shift));
      continue;
    }
    if (reading > rest_track[i].reference + REST_NOISE ||
        reading + REST_NOISE < rest_track[i].reference) {
      rest_track[i].reference = (uint16_t)reading;
      rest_track[i].quiet = 0;
    } else if (rest_track[i].quiet < REST_QUIET) {
      rest_track[i].quiet++;
    }
    if (rest_track[i].quiet >= REST_DOWN_QUIET)
      rest_track[i].fallen = 0;

    if (doubt && !supply_changing && rest_track[i].quiet >= REST_START_QUIET &&
        offset >= -REST_NOISE && offset <= REST_NOISE)
      rest_track[i].doubt = false;

    const bool sink = !fast && offset <= -REST_DOWN_MIN;
    const bool down = offset < 0 && !any_moving &&
                      rest_track[i].quiet >= (sink ? REST_DOWN_QUIET : quiet);
    // Fora da fase inicial, uma tecla acionada só muda o repouso se mal saiu dele:
    // assim um repouso errado por pouco não a deixa presa.
    const bool up = offset > 0 && offset <= (doubt ? REST_START_PRESS : REST_DRIFT_MAX) &&
                    rest_track[i].quiet >= (doubt ? REST_START_QUIET : quiet) &&
                    (fast || !key_matrix[i].is_pressed || offset <= NOISE_GATE_ON);
    if (!up && !down) {
      rest_track[i].step = 0;
    } else if (++rest_track[i].step >= (sink ? REST_DOWN_STEP : doubt ? REST_START_STEP : step)) {
      rest_track[i].step = 0;
      rest += up ? 1 : -1;
    }
    rest += shift;
    if (rest != key_matrix[i].adc_rest_value)
      matrix_set_rest((uint8_t)i, (uint16_t)M_MAX(0, rest));
  }
}

static const switch_t *matrix_switch(const actuation_t *actuation) {
  return &switches[actuation->switch_type < SWITCH_COUNT ? actuation->switch_type : 0];
}

// Um espaçador que deixaria a tecla sem curso não vale.
static uint8_t matrix_spacer(const actuation_t *actuation) {
  return switch_travel(matrix_switch(actuation), actuation->spacer) >= MIN_TRAVEL
             ? actuation->spacer
             : 0;
}

static uint16_t matrix_span(const actuation_t *actuation, uint16_t span) {
  const switch_t *sw = matrix_switch(actuation);
  return switch_span(&curves[sw->curve], sw, matrix_spacer(actuation), span);
}

// Diferença de leitura que ainda conta como tecla parada
#define CALIBRATION_NOISE 8
// Tempo parada para o aperto valer, em ms
#define CALIBRATION_HOLD 40
// Sem apertos por este tempo, a calibração é cancelada e o teclado volta
#define CALIBRATION_TIMEOUT 120000

static bottom_calibration_t bottoms[NUM_KEYS];
static bool calibrating;
static uint32_t calibration_tick;
static uint32_t calibration_activity;

void matrix_calibration_start(void) {
  for (uint32_t i = 0; i < NUM_KEYS; i++) {
    // Um aperto que não passa de 3/4 do fundo atual não foi até o fim. O fundo
    // atual pode ser de antes do espaçador.
    const actuation_t *actuation = &CURRENT_PROFILE.actuation_map[i];
    const uint16_t minimum = (uint16_t)((key_matrix[i].adc_bottom_out_value -
                                         key_matrix[i].adc_rest_value) *
                                        3 / 4);
    bottom_start(&bottoms[i], key_matrix[i].adc_rest_value, matrix_span(actuation, MIN_SPAN),
                 matrix_span(actuation, minimum), CALIBRATION_NOISE, CALIBRATION_HOLD);
  }
  calibration_tick = calibration_activity = timer_read();
  calibrating = true;
}

bool matrix_is_calibrating(void) { return calibrating; }

uint8_t matrix_calibration_presses(uint8_t key) {
  return (uint8_t)M_MIN(bottoms[key].presses, 15);
}

void matrix_calibration_cancel(void) { calibrating = false; }

bool matrix_calibration_finish(void) {
  uint16_t bottom_out_threshold[NUM_KEYS];

  calibrating = false;
  for (uint32_t i = 0; i < NUM_KEYS; i++) {
    const uint16_t bottom = bottom_result(&bottoms[i]);
    bottom_out_threshold[i] =
        bottom ? (uint16_t)(bottom - bottoms[i].rest) : eeconfig->bottom_out_threshold[i];
  }
  const bool success = EECONFIG_WRITE(bottom_out_threshold, bottom_out_threshold);
  matrix_load_bottoms();
  return success;
}

// Uma leitura por milissegundo, para o tempo não depender da varredura.
static void matrix_calibration_task(void) {
  if (timer_elapsed(calibration_activity) >= CALIBRATION_TIMEOUT) {
    matrix_calibration_cancel();
    return;
  }
  if (timer_read() == calibration_tick)
    return;
  calibration_tick = timer_read();
  for (uint32_t i = 0; i < NUM_KEYS; i++) {
    if (bottom_feed(&bottoms[i], key_matrix[i].adc_filtered))
      calibration_activity = calibration_tick;
  }
}

// A configuração salva tem o mesmo formato que o núcleo usa, então a varredura
// lê direto dela, sem copiar.
_Static_assert(offsetof(actuation_t, release) == offsetof(trigger_config_t, release) &&
                   offsetof(actuation_t, rapid_trigger) ==
                       offsetof(trigger_config_t, rapid_trigger) &&
                   offsetof(actuation_t, continuous) ==
                       offsetof(trigger_config_t, continuous) &&
                   sizeof(bool) == 1,
               "actuation_t e trigger_config_t precisam começar iguais");
_Static_assert(offsetof(eeconfig_t, profiles) % 2 == 0 &&
                   offsetof(eeconfig_profile_t, actuation_map) % 2 == 0 &&
                   sizeof(eeconfig_profile_t) % 2 == 0 && sizeof(actuation_t) % 2 == 0,
               "actuation_map precisa ficar em endereço par");

static const trigger_config_t *matrix_config(const actuation_t *actuation) {
  return (const trigger_config_t *)(const void *)actuation;
}

bool matrix_actuation_valid(const actuation_t *actuation) {
  // Os bytes são conferidos antes de serem lidos como `bool`.
  if (actuation->switch_type >= SWITCH_COUNT || actuation->rapid_trigger > 2 ||
      actuation->continuous > 1 || matrix_spacer(actuation) != actuation->spacer)
    return false;
  // Cópia: no pacote do USB, o endereço pode ser ímpar.
  trigger_config_t config;
  memcpy(&config, actuation, sizeof(config));
  return key_config_valid(&config, switch_travel(matrix_switch(actuation), actuation->spacer));
}

// Teclas soltas necessárias para confiar na média, e maior correção
#define COMMON_MIN_KEYS 20
#define COMMON_MAX 60
// Maior deslocamento de todas as teclas juntas. Medido no teclado: com a luz
// branca, todas sobem 33 unidades a 10% do brilho, 54 a 20% e 72 a 30%, o que
// dá umas 170 a 100%.
#define SUPPLY_MAX 500

/**
 * @brief Get the median distance of all the keys from their rest value
 *
 * Os dedos nunca movem metade das teclas, então a mediana é só da energia.
 *
 * @return Median distance
 */
static int32_t matrix_median_offset(void) {
  int32_t low = -SUPPLY_MAX, high = SUPPLY_MAX;
  while (low < high) {
    const int32_t middle = low + (high - low) / 2;
    int32_t balance = 0;
    for (uint32_t i = 0; i < NUM_KEYS; i++) {
      const key_state_t *key = &key_matrix[i];
      if (key->adc_filtered < EMPTY_READING)
        balance += (int32_t)key->adc_filtered - key->adc_rest_value <= middle ? 1 : -1;
    }
    if (balance >= 0)
      high = middle;
    else
      low = middle + 1;
  }
  return low;
}

// Filtra uma leitura nova de cada tecla e diz quanto todas as teclas soltas subiram
// ou desceram juntas. É ruído da
// alimentação dos sensores: medido no teclado, 20 unidades em todas ao mesmo
// tempo, o bastante para acionar uma tecla sensível.
static int32_t matrix_common_noise(void) {
  any_moving = false;
  int32_t sum = 0;
  int32_t count = 0;
  int32_t still = 0;
  moving_count = 0;
  for (uint32_t i = 0; i < NUM_KEYS; i++) {
    key_state_t *const key = &key_matrix[i];
    key->adc_filtered = matrix_filter((uint8_t)i);
    if (key->adc_filtered >= EMPTY_READING)
      continue;
    const int32_t offset = (int32_t)key->adc_filtered - key->adc_rest_value;
    if (key->moving) {
      any_moving = true;
      moving_keys[moving_count++] = (uint8_t)i;
      continue;
    }
    still++;
    if (offset >= -2 * COMMON_MAX && offset <= 2 * COMMON_MAX) {
      sum += offset;
      count++;
    }
  }
  // Mais da metade das teclas saindo do lugar juntas é a energia, mesmo que
  // ninguém tenha avisado.
  if (moving_count > still)
    matrix_supply_change();
  if (supply_changing)
    return matrix_median_offset();
  if (count < COMMON_MIN_KEYS)
    return 0;
  return M_MAX(-COMMON_MAX, M_MIN(sum / count, COMMON_MAX));
}

// Saiu do repouso? Decidido pela leitura filtrada, uma vez por volta dos sensores.
static void matrix_gate(int32_t common) {
  const uint16_t now = (uint16_t)timer_read();
  for (uint32_t i = 0; i < NUM_KEYS; i++) {
    key_state_t *const key = &key_matrix[i];
    const int32_t offset = (int32_t)key->adc_filtered - common - key->adc_rest_value;
    if (offset <= NOISE_GATE_NEAR)
      near_tick[i] = now;
    if (offset > NOISE_GATE_ON || (uint16_t)(now - near_tick[i]) > NOISE_GATE_HOLD)
      key->moving = true;
    else if (offset <= NOISE_GATE_OFF &&
             readers[i].last[1] <= key->adc_rest_value + NOISE_GATE_NEAR)
      // A leitura leve também precisa concordar: a filtrada chega depois dela.
      key->moving = false;
  }
}

// Teclas soltas na linha para confiar nela
#define ROW_MIN_KEYS 6
// Quantas bastam, em uma linha sem tecla sensível
#define ROW_ENOUGH_KEYS 7

// Ruído de uma linha nesta leitura: quanto as teclas soltas dela saíram do repouso.
// As teclas de uma linha são lidas juntas, então o ruído delas é o mesmo. A mediana
// ignora um dedo que acabou de encostar e a vizinha que ele puxou.
static int32_t matrix_row_noise(uint32_t first, const uint16_t *readings, uint32_t enough,
                                int32_t common) {
  int32_t offsets[ADC_NUM_MUX_INPUTS];
  uint32_t count = 0;
  for (uint32_t k = 0; k < ADC_NUM_MUX_INPUTS && count < enough; k++) {
    if (key_matrix[first + k].moving || readings[k] >= EMPTY_READING)
      continue;
    const int32_t offset = (int32_t)readings[k] - key_matrix[first + k].adc_rest_value;
    uint32_t at = count++;
    for (; at > 0 && offsets[at - 1] > offset; at--)
      offsets[at] = offsets[at - 1];
    offsets[at] = offset;
  }
  return count >= ROW_MIN_KEYS ? offsets[count / 2] : common;
}

// Fundo em uso. Tirar um espaçador deixa o fundo antigo raso demais: até calibrar
// de novo, vale o de fábrica, para a tecla não ficar muda.
static uint16_t matrix_bottom(const actuation_t *actuation, const key_state_t *key) {
  if (key->adc_bottom_out_value >= key->adc_rest_value + matrix_span(actuation, MIN_SPAN))
    return key->adc_bottom_out_value;
  return (uint16_t)(key->adc_rest_value + eeconfig->calibration.initial_bottom_out_threshold);
}

// Sem nenhuma tecla em uso por este tempo, em ms, o que foi aprendido é salvo.
// Gravar pode parar o teclado por um instante.
#define LEARN_SAVE 30000

static bool learn_unsaved;
static uint32_t learn_tick;

static void matrix_learn_key(uint8_t i, int32_t common) {
  key_state_t *const key = &key_matrix[i];
  // Com o repouso em dúvida, a distância até ele não diz nada.
  if (rest_starting || rest_resettling || supply_changing || rest_track[i].doubt) {
    learn_skip(&learns[i]);
    return;
  }
  const actuation_t *const actuation = &CURRENT_PROFILE.actuation_map[i];
  const uint16_t rest = key->adc_rest_value;
  const int32_t offset = (int32_t)key->adc_filtered - common - rest;
  const uint16_t found =
      learn_feed(&learns[i], (uint16_t)M_MAX(0, offset), !key->moving,
                 (uint16_t)(matrix_bottom(actuation, key) - rest), matrix_span(actuation, MIN_SPAN));
  if (found) {
    bottom_spans[i] = found;
    key->adc_bottom_out_value = matrix_bottom_out_value(i, rest);
    learn_unsaved = true;
  }
}

// Uma vez por milissegundo, aprende o fundo das teclas em uso. Só passa por elas.
static void matrix_learn(int32_t common) {
  for (uint32_t j = 0; j < moving_count; j++) {
    const uint8_t i = moving_keys[j];
    if (!is_open[i]) {
      is_open[i] = true;
      open_keys[open_count++] = i;
    }
  }
  for (uint32_t j = 0; j < open_count;) {
    const uint8_t i = open_keys[j];
    matrix_learn_key(i, common);
    if (key_matrix[i].moving) {
      j++;
    } else {
      is_open[i] = false;
      open_keys[j] = open_keys[--open_count];
    }
  }
}

static void matrix_save_learned(void) {
  if (any_moving) {
    learn_tick = timer_read();
  } else if (timer_elapsed(learn_tick) >= LEARN_SAVE) {
    // Uma tecla por vez, para não segurar o laço principal
    for (uint32_t i = 0; i < NUM_KEYS; i++) {
      if (bottom_spans[i] != eeconfig->bottom_out_threshold[i]) {
        EECONFIG_WRITE(bottom_out_threshold[i], &bottom_spans[i]);
        return;
      }
    }
    learn_unsaved = false;
  }
}

// Até este ponto de atuação, em micrômetros, a tecla conta mais na escolha
#define PRIORITY_SHALLOW 500

// Escolhe a linha lida mais vezes: a que tem mais teclas em Rapid Trigger. Uma
// linha por milissegundo.
static void matrix_choose_priority(void) {
  static uint8_t row, best_row = ANALOG_NO_ROW;
  static uint16_t best;
  const actuation_t *const map = &CURRENT_PROFILE.actuation_map[row * ADC_NUM_MUX_INPUTS];
  uint16_t score = 0;
  for (uint32_t k = 0; k < ADC_NUM_MUX_INPUTS; k++) {
    const bool rapid = map[k].rapid_trigger && !typing;
    sensitive[(uint32_t)row * ADC_NUM_MUX_INPUTS + k] = rapid;
    if (rapid)
      score += map[k].actuation <= PRIORITY_SHALLOW ? 2 : 1;
  }
  if (score > best) {
    best = score;
    best_row = row;
  }
  if (++row >= ANALOG_ROWS) {
    if (best_row != priority_row) {
      priority_row = best_row;
      analog_set_priority(priority_row);
    }
    row = 0;
    best = 0;
    best_row = ANALOG_NO_ROW;
  }
}

// Leitura nova de uma linha
static void matrix_scan_row(uint8_t row, int32_t common) {
  const uint32_t first = (uint32_t)row * ADC_NUM_MUX_INPUTS;
  uint16_t readings[ADC_NUM_MUX_INPUTS];
  uint8_t sequence;
  do {
    // Se chegar uma leitura nova no meio da cópia, copia de novo.
    sequence = analog_sequence((uint8_t)first);
    for (uint32_t k = 0; k < ADC_NUM_MUX_INPUTS; k++)
      readings[k] = matrix_analog_read((uint8_t)(first + k));
  } while (sequence != analog_sequence((uint8_t)first));
  row_seen[row] = sequence;

  bool precise = false;
  for (uint32_t k = 0; k < ADC_NUM_MUX_INPUTS; k++)
    precise = precise || sensitive[first + k];
  const int32_t noise = matrix_row_noise(
      first, readings, precise ? ADC_NUM_MUX_INPUTS : ROW_ENOUGH_KEYS, common);
  const bool unsure = rest_starting || rest_resettling || supply_changing;
  const actuation_t *const actuation_map = CURRENT_PROFILE.actuation_map;

  for (uint32_t k = 0; k < ADC_NUM_MUX_INPUTS; k++) {
    const uint32_t i = first + k;
    key_state_t *const key = &key_matrix[i];
    reader_t *const reader = &readers[i];
    const uint16_t reading = (uint16_t)M_MAX(0, (int32_t)key->adc_filtered - common);
    const uint16_t raw = (uint16_t)M_MAX(0, (int32_t)readings[k] - noise);
    const uint16_t rest = key->adc_rest_value;

    // Com o repouso em dúvida, só a leitura filtrada serve.
    const bool doubtful = unsure || rest_track[i].doubt;
    uint16_t fast = reading;
    if (doubtful) {
      reader_restart(reader, reading);
    } else if (settled[i] && !key->moving && !sensitive[i] && raw <= rest + NOISE_GATE_NEAR) {
      // Tecla comum, solta: basta lembrar a leitura.
      reader_restart(reader, raw);
      continue;
    } else {
      fast = reader_filter(reader, raw, !key->moving);
    }
    if (fast > rest + NOISE_GATE_ON)
      key->moving = true;

    if (!key->moving) {
      if (settled[i])
        continue;
      // A volta anterior já zerou tudo: daqui em diante, nada muda.
      settled[i] = key->depth == 0 && key->distance == 0 && !key->is_pressed &&
                   key_is_idle(&key->trigger);
      if (settled[i])
        continue;
    }
    settled[i] = false;

    const actuation_t *const actuation = &actuation_map[i];
    const switch_t *const sw = matrix_switch(actuation);
    const uint8_t spacer = matrix_spacer(actuation);
    const uint16_t travel = switch_travel(sw, spacer);
    const curve_t *const curve = &curves[sw->curve];
    const key_calibration_t calibration = {rest, matrix_bottom(actuation, key)};
    const trigger_config_t *config = matrix_config(actuation);
    trigger_config_t fixed;
    if (config->rapid_trigger && (typing || bitmap_get(rapid_trigger_disabled, (uint8_t)i))) {
      fixed = *config;
      fixed.rapid_trigger = false;
      if (typing) {
        const int32_t deepest = (int32_t)travel - config->bottom_deadzone - REST_GAP;
        const int32_t point = M_MIN(deepest, TYPING_ACTUATION);
        fixed.actuation = (uint16_t)M_MAX((int32_t)config->actuation, point);
      }
      config = &fixed;
    }

    // No repouso, o balanço da tecla solta não aciona.
    const bool away = key->moving && (!key_is_idle(&key->trigger) || fast > rest + NOISE_GATE_NEAR);
    const uint16_t depth = away ? key_depth(curve, sw, spacer, calibration, fast) : 0;
    uint16_t margin = 0;
    if (config->rapid_trigger) {
      const uint16_t noisy = key_depth(curve, sw, spacer, calibration,
                                       (uint16_t)(fast + reader_margin(reader)));
      margin = noisy > depth ? (uint16_t)(noisy - depth) : 0;
    }
    key_update_light(&key->trigger, config, depth, travel, margin);

    // O valor mostrado só muda quando a tecla anda mais que o ruído. O acionamento
    // usa a leitura completa.
    const uint16_t shown = key_shown(config, depth, travel);
    const uint16_t change = (uint16_t)(shown > key->depth ? shown - key->depth : key->depth - shown);
    if (change >= SHOWN_STEP || shown == 0 || shown == travel)
      key->depth = shown;
    key->distance = (uint8_t)((uint32_t)shown * 255 / travel);
    const bool is_pressed = key_is_down(&key->trigger) && !calibrating &&
                            (!doubtful || reading > rest + REST_START_PRESS);
    pressed_changed = pressed_changed || is_pressed != key->is_pressed;
    key->is_pressed = is_pressed;
  }
}

bool matrix_take_change(void) {
  const bool changed = pressed_changed;
  pressed_changed = false;
  return changed;
}

static void matrix_visit_row(uint32_t row, int32_t common) {
  if (row < ANALOG_ROWS &&
      analog_sequence((uint8_t)(row * ADC_NUM_MUX_INPUTS)) != row_seen[row])
    matrix_scan_row((uint8_t)row, common);
}

void matrix_scan(void) {
  static uint8_t cycle_seen;
  static int32_t common;

  // Quando uma tecla muda, volta na hora, para o toque ser enviado. O que faltou
  // continua novo e fica para a próxima chamada.
  matrix_visit_row(priority_row, common);
  if (pressed_changed)
    return;

  const uint8_t cycle = analog_cycle();
  if (cycle != cycle_seen) {
    // Uma vez por volta dos sensores: assim o filtro não depende da velocidade do
    // laço principal, e a linha prioritária não anda na frente das outras.
    cycle_seen = cycle;
    common = matrix_common_noise();
    matrix_gate(common);
  }
  for (uint32_t row = 0; row < ANALOG_ROWS; row++) {
    matrix_visit_row(priority_row, common);
    matrix_visit_row(row, common);
    if (pressed_changed)
      return;
  }

  if (calibrating) {
    matrix_calibration_task();
  } else if (timer_read() != rest_tick) {
    rest_tick = timer_read();
    matrix_track_rest(common);
    if (eeconfig->options.auto_calibration)
      matrix_learn(common);
    if (learn_unsaved)
      matrix_save_learned();
    matrix_choose_priority();
  }
}

void matrix_disable_rapid_trigger(uint8_t key, bool disable) {
  bitmap_set(rapid_trigger_disabled, key, disable);
}
