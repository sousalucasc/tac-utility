#include "tecla.h"

enum { IDLE, DOWN, UP };

uint16_t switch_travel(const switch_t *sw, uint8_t spacer) {
  const uint32_t taken = (uint32_t)spacer * SPACER_UNIT;
  return taken < sw->travel ? (uint16_t)(sw->travel - taken) : 0;
}

// Posições na curva têm 8 bits de fração.
#define CURVE_END ((CURVE_POINTS - 1) << 8)

// Onde a curva chega em `um`.
static uint32_t curve_find(const curve_t *curve, uint32_t um) {
  uint32_t low = 0, high = CURVE_POINTS - 1;
  while (high - low > 1) {
    const uint32_t middle = (low + high) / 2;
    if (curve->um[middle] < um)
      low = middle;
    else
      high = middle;
  }
  const uint32_t from = curve->um[low], step = curve->um[high] - from;
  return (low << 8) + (step ? ((um - from) << 8) / step : 0);
}

// Onde o fundo cai na curva. O curso dela é o do switch medido, que pode ser outro.
static uint32_t curve_end(const curve_t *curve, const switch_t *sw, uint8_t spacer) {
  const uint32_t full = curve->um[CURVE_POINTS - 1];
  return spacer ? curve_find(curve, switch_travel(sw, spacer) * full / sw->travel) : CURVE_END;
}

uint16_t switch_span(const curve_t *curve, const switch_t *sw, uint8_t spacer, uint16_t span) {
  return (uint16_t)(span * curve_end(curve, sw, spacer) / CURVE_END);
}

uint16_t key_depth(const curve_t *curve, const switch_t *sw, uint8_t spacer,
                   key_calibration_t calibration, uint16_t reading) {
  const uint32_t end = curve_end(curve, sw, spacer);
  if (calibration.bottom < calibration.rest + MIN_SPAN * end / CURVE_END ||
      reading <= calibration.rest)
    return 0;
  const uint16_t travel = switch_travel(sw, spacer);
  if (reading >= calibration.bottom)
    return travel;

  const uint32_t span = (uint32_t)calibration.bottom - calibration.rest;
  const uint32_t at = (uint32_t)(reading - calibration.rest) * end / span;
  const uint32_t low = curve->um[at >> 8];
  const uint32_t high = curve->um[(at >> 8) + 1];
  const uint32_t um = (low << 8) + (high - low) * (at & 255);
  const uint32_t full = (uint32_t)curve->um[CURVE_POINTS - 1] << 8;
  const uint32_t depth = (uint32_t)((uint64_t)um * sw->travel / full);
  return depth < travel ? (uint16_t)depth : travel;
}

static uint16_t ceiling_of(const trigger_config_t *config, uint16_t travel) {
  return config->bottom_deadzone < travel ? (uint16_t)(travel - config->bottom_deadzone) : 0;
}

uint16_t key_position(const trigger_config_t *config, uint16_t depth, uint16_t travel) {
  const uint16_t ceiling = ceiling_of(config, travel);
  return depth < ceiling ? depth : ceiling;
}

// A tecla aciona no ponto de atuação e só volta ao repouso um pouco acima dele.
// Com um ponto só, um dedo tremendo ali vira vários toques.
#define REST_GAP 100

static bool acts(const trigger_config_t *config, uint16_t position) {
  return position > config->actuation && position > config->top_deadzone;
}

static bool rests(const trigger_config_t *config, uint16_t position) {
  const uint16_t half = config->actuation / 2;
  const uint16_t point = (uint16_t)(config->actuation - (half < REST_GAP ? half : REST_GAP));
  const bool top = config->rapid_trigger && config->continuous && config->top_deadzone < point;
  return position <= (top ? config->top_deadzone : point);
}

uint16_t key_shown(const trigger_config_t *config, uint16_t depth, uint16_t travel) {
  return depth >= ceiling_of(config, travel) ? travel : depth;
}

static bool go(trigger_state_t *state, uint8_t phase, uint16_t position) {
  state->phase = phase;
  state->extremum = position;
  return phase == DOWN;
}

bool key_update(trigger_state_t *state, const trigger_config_t *config, uint16_t depth, uint16_t travel) {
  const uint16_t position = key_position(config, depth, travel);

  if (state->phase == IDLE)
    return acts(config, position) && go(state, DOWN, position);
  if (rests(config, position))
    return go(state, IDLE, position);
  if (!config->rapid_trigger)
    return state->phase == DOWN;

  if (state->phase == DOWN) {
    if ((uint32_t)position + config->release < state->extremum)
      return go(state, UP, position);
    if (position > state->extremum)
      state->extremum = position;
    return true;
  }
  if ((uint32_t)state->extremum + config->press < position && (config->continuous || acts(config, position)))
    return go(state, DOWN, position);
  if (position < state->extremum)
    state->extremum = position;
  return false;
}

static uint16_t median(uint16_t a, uint16_t b, uint16_t c) {
  const uint16_t low = a < b ? a : b;
  const uint16_t high = a < b ? b : a;
  return c < low ? low : c > high ? high : c;
}

// Ruído médio aceito, em unidades com 8 bits de fração. Começa no maior, até a
// tecla solta mostrar o dela.
#define DIRECT_NOISE_MIN (2 << 8)
#define DIRECT_NOISE_MAX (12 << 8)

uint16_t direct_filter(direct_t *direct, uint16_t reading, bool resting) {
  if (!direct->started) {
    *direct = (direct_t){.last = {reading, reading},
                         .value = (uint32_t)reading << 8,
                         .noise = DIRECT_NOISE_MAX,
                         .started = true};
    return reading;
  }
  // Uma leitura errada sozinha some na mediana.
  const uint32_t now = (uint32_t)median(direct->last[0], direct->last[1], reading) << 8;
  direct->last[0] = direct->last[1];
  direct->last[1] = reading;
  const uint32_t distance = now > direct->value ? now - direct->value : direct->value - now;
  if (resting) {
    const int32_t seen = (int32_t)(distance < DIRECT_NOISE_MAX ? distance : DIRECT_NOISE_MAX);
    const int32_t noise = direct->noise + (seen - direct->noise) / 128;
    direct->noise = (uint16_t)(noise > DIRECT_NOISE_MIN ? noise : DIRECT_NOISE_MIN);
  }
  // Quanto mais longe do ruído, menos filtro.
  const uint8_t weight = distance <= 3u * direct->noise ? 3 : distance <= 8u * direct->noise ? 2 : 1;
  if (now > direct->value)
    direct->value += distance >> weight;
  else
    direct->value -= distance >> weight;
  return (uint16_t)((direct->value + 128) >> 8);
}

void direct_restart(direct_t *direct, uint16_t reading) {
  if (!direct->started) {
    direct_filter(direct, reading, false);
    return;
  }
  direct->last[0] = direct->last[1] = reading;
  direct->value = (uint32_t)reading << 8;
}

bool direct_is_settled(const direct_t *direct) { return direct->trail < 256; }

uint16_t direct_margin(const direct_t *direct) { return (uint16_t)((4u * direct->noise + 255) >> 8); }

// Menor sensibilidade do Direct Trigger, com o dedo rápido, em µm
#define DIRECT_LEAST 40
// Leituras até o limiar voltar ao normal depois de um toque, uns 10 ms. Um dedo
// não vai e volta nesse tempo.
#define DIRECT_MASK 46
#define DIRECT_MASK_QUICK 115
// Quanto o rastro anda por leitura, em 1/60 da distância. Dá o mesmo tempo nos dois
// ritmos.
#define DIRECT_TRAIL 15
#define DIRECT_TRAIL_QUICK 6

static uint8_t direct_mask(const direct_t *direct) {
  return direct->quick ? DIRECT_MASK_QUICK : DIRECT_MASK;
}

// Devagar, exige o ajuste. Quanto mais o dedo corre no sentido certo (`lead`),
// menos exige. Velocidade menor que o ruído não conta.
static uint32_t direct_need(const direct_t *direct, uint16_t setting, int32_t lead, uint16_t margin) {
  const int32_t least = margin > DIRECT_LEAST ? margin : DIRECT_LEAST;
  const int32_t need = lead > margin / 2 ? setting - 2 * (lead - margin / 2) : setting;
  return (uint32_t)(need > least ? need : least) + (uint32_t)setting * direct->mask / direct_mask(direct);
}

static bool direct_go(trigger_state_t *state, direct_t *direct, uint8_t phase, uint16_t position) {
  direct->mask = direct_mask(direct);
  return go(state, phase, position);
}

bool key_update_direct(trigger_state_t *state, direct_t *direct, const trigger_config_t *config,
                       uint16_t depth, uint16_t travel, uint16_t margin) {
  const uint16_t position = key_position(config, depth, travel);
  // Positivo descendo, negativo subindo
  const int32_t lead = (int32_t)depth - (int32_t)(direct->trail >> 8);
  direct->trail = (uint32_t)((int32_t)direct->trail +
                             (((int32_t)depth << 8) - (int32_t)direct->trail) / 60 *
                                 (direct->quick ? DIRECT_TRAIL_QUICK : DIRECT_TRAIL));
  if (direct->mask)
    direct->mask--;

  if (state->phase == IDLE)
    return acts(config, position) && direct_go(state, direct, DOWN, position);
  if (rests(config, position))
    return go(state, IDLE, position);

  if (state->phase == DOWN) {
    if (position + direct_need(direct, config->release, -lead, margin) <= state->extremum)
      return direct_go(state, direct, UP, position);
    if (position > state->extremum)
      state->extremum = position;
    return true;
  }
  if (state->extremum + direct_need(direct, config->press, lead, margin) <= position &&
      (config->continuous || acts(config, position)))
    return direct_go(state, direct, DOWN, position);
  if (position < state->extremum)
    state->extremum = position;
  return false;
}

bool key_update_light(trigger_state_t *state, const trigger_config_t *config, uint16_t depth,
                      uint16_t travel, uint16_t margin) {
  if (!config->rapid_trigger || (margin <= config->press && margin <= config->release))
    return key_update(state, config, depth, travel);
  trigger_config_t safe = *config;
  safe.press = safe.press > margin ? safe.press : margin;
  safe.release = safe.release > margin ? safe.release : margin;
  return key_update(state, &safe, depth, travel);
}

bool key_is_idle(const trigger_state_t *state) { return state->phase == IDLE; }

bool key_is_down(const trigger_state_t *state) { return state->phase == DOWN; }

bool key_config_valid(const trigger_config_t *config, uint16_t travel) {
  const uint16_t ceiling = ceiling_of(config, travel);
  if (config->actuation == 0 || config->actuation < config->top_deadzone || config->actuation >= ceiling)
    return false;
  // Com sensibilidade maior que o curso útil, o Rapid Trigger nunca reage.
  return !config->rapid_trigger ||
         (config->press > 0 && config->release > 0 && config->press < ceiling && config->release < ceiling);
}

void bottom_start(bottom_calibration_t *b, uint16_t rest, uint16_t floor, uint16_t minimum,
                  uint16_t noise, uint16_t hold) {
  *b = (bottom_calibration_t){.rest = rest,
                              .floor = floor,
                              .minimum = minimum > floor ? minimum : floor,
                              .noise = noise,
                              .hold = hold};
}

// 85% do aperto mais fundo. Abaixo disso, a tecla não foi até o fim.
static bool incomplete(const bottom_calibration_t *b, uint16_t value) {
  return (uint32_t)(value - b->rest) * 100 < (uint32_t)(b->deepest - b->rest) * 85;
}

static bool finish_press(bottom_calibration_t *b) {
  const uint16_t value = b->settled;
  b->settled = 0;
  b->steady = 0;
  if (value < (uint32_t)b->rest + b->minimum || (b->presses > 0 && incomplete(b, value)))
    return false;

  if (value > b->deepest)
    b->deepest = value;
  // Um aperto bem mais fundo mostra que os anteriores não valiam.
  if (b->presses > 0 && incomplete(b, b->shallowest))
    b->presses = 0;
  // O mais raso dos apertos completos: assim todos eles chegam ao fundo.
  if (b->presses == 0 || value < b->shallowest)
    b->shallowest = value;
  if (b->presses < UINT8_MAX)
    b->presses++;
  return true;
}

bool bottom_feed(bottom_calibration_t *b, uint16_t reading) {
  if (reading < (uint32_t)b->rest + b->floor / 2)
    return finish_press(b);

  const uint16_t distance = (uint16_t)(reading > b->reference ? reading - b->reference : b->reference - reading);
  if (distance > b->noise) {
    b->reference = reading;
    b->steady = 0;
  } else if (b->steady < b->hold && ++b->steady == b->hold && b->reference > b->settled) {
    // Só leituras paradas contam. O pico da batida passa rápido e fica de fora.
    b->settled = b->reference;
  }
  return false;
}

uint16_t bottom_result(const bottom_calibration_t *b) {
  return b->presses ? b->shallowest : 0;
}

// Diferença que ainda conta como leitura parada, e tempo parada, em ms
#define LEARN_NOISE 8
#define LEARN_HOLD 20
// Maior fundo aceito, em unidades
#define LEARN_MOST 1500
// Apertos seguidos para mudar o fundo. Bem mais fundo que o atual é prova de que
// ele estava raso. Perto dele, a força do dedo muda o resultado, e a média precisa
// de mais apertos. Bem mais raso pode ser só um dedo leve.
#define LEARN_DEEPER 4
#define LEARN_CLOSE 24
#define LEARN_FAR 40

void learn_skip(learn_t *l) { l->settled = l->steady = 0; }

static void learn_restart(learn_t *l, uint16_t top) {
  l->top = top;
  l->deficit = 0;
  l->hits = top ? 1 : 0;
  l->misses = 0;
}

static uint16_t learn_press(learn_t *l, uint16_t value, uint16_t span) {
  const uint16_t near = value / 20;
  if (value > l->top + near) {
    learn_restart(l, value);
  } else if (value > l->top) {
    l->deficit = (uint16_t)(l->deficit + l->hits * (value - l->top));
    l->top = value;
    l->hits++;
  } else if (l->top - value <= near) {
    l->deficit = (uint16_t)(l->deficit + l->top - value);
    l->hits++;
  } else if (++l->misses * 4 > l->hits + 4) {
    learn_restart(l, 0);
  }
  if (!l->hits)
    return 0;

  const uint16_t found = (uint16_t)(l->top - l->deficit / l->hits);
  const uint8_t needed = found > span + span / 20    ? LEARN_DEEPER
                         : found >= span - span / 10 ? LEARN_CLOSE
                                                     : LEARN_FAR;
  if (l->hits < needed)
    return 0;
  learn_restart(l, 0);
  const uint16_t change = found > span ? found - span : span - found;
  // Pouca diferença é só a força do dedo.
  return change > span / 40 ? found : 0;
}

uint16_t learn_feed(learn_t *l, uint16_t offset, bool resting, uint16_t span, uint16_t least) {
  if (resting) {
    const uint16_t value = l->settled;
    learn_skip(l);
    return value >= least && value <= LEARN_MOST ? learn_press(l, value, span) : 0;
  }
  const uint16_t distance = offset > l->reference ? offset - l->reference : l->reference - offset;
  if (distance > LEARN_NOISE) {
    l->reference = offset;
    l->steady = 0;
  } else if (l->steady < LEARN_HOLD && ++l->steady == LEARN_HOLD && l->reference > l->settled) {
    // O pico da batida passa rápido e fica de fora.
    l->settled = l->reference;
  }
  return 0;
}
