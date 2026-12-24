// Só para os testes no PC: expõe as curvas, que no chip são constantes locais.

#include "curvas.h"

const curve_t *curve_at(uint8_t index) { return index < CURVE_COUNT ? &curves[index] : 0; }
