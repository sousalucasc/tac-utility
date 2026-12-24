// Só para os testes no PC: expõe as curvas, que no chip são constantes locais.

#include "curvas.h"

const switch_t *switch_at(uint8_t index) { return index < SWITCH_COUNT ? &switches[index] : 0; }

uint16_t switch_depth(const switch_t *sw, uint8_t spacer, key_calibration_t calibration,
                      uint16_t reading) {
  return key_depth(&curves[sw->curve], sw, spacer, calibration, reading);
}
