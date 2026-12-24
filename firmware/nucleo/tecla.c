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
  if (depth <= config->top_deadzone)
    return 0;
  return depth < ceiling ? depth : ceiling;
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

  if (!config->rapid_trigger)
    return go(state, position >= config->actuation ? DOWN : IDLE, position);

  if (state->phase == IDLE)
    return position > config->actuation && go(state, DOWN, position);
  if (position <= (config->continuous ? 0 : config->actuation))
    return go(state, IDLE, position);

  if (state->phase == DOWN) {
    if ((uint32_t)position + config->release < state->extremum)
      return go(state, UP, position);
    if (position > state->extremum)
      state->extremum = position;
    return true;
  }
  if ((uint32_t)state->extremum + config->press < position)
    return go(state, DOWN, position);
  if (position < state->extremum)
    state->extremum = position;
  return false;
}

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
