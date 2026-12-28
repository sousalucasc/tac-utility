// Do sensor até "tecla acionada". Não depende do chip: compila também no PC,
// onde é testado por app/crates/nucleo.
//
// Leituras crescem ao apertar; quem chama inverte o ADC. Distâncias em µm.

#pragma once

#include <stdbool.h>
#include <stdint.h>

#define CURVE_POINTS 257

// Profundidade em posições igualmente espaçadas entre repouso e fundo.
// O último ponto é o curso do switch.
typedef struct {
  uint16_t um[CURVE_POINTS];
} curve_t;

typedef struct {
  // Índice da curva: diz a forma, e não o curso
  uint8_t curve;
  uint16_t travel;
} switch_t;

typedef struct {
  uint16_t rest;
  uint16_t bottom;
} key_calibration_t;

typedef struct {
  uint16_t actuation;
  uint16_t top_deadzone;
  // Folga no fundo: a esta distância do fim do curso, a tecla já está no fundo.
  uint16_t bottom_deadzone;
  uint16_t press;
  uint16_t release;
  // TRIGGER_*
  uint8_t rapid_trigger;
  bool continuous;
} trigger_config_t;

enum { TRIGGER_FIXED, TRIGGER_RAPID, TRIGGER_DIRECT, TRIGGER_COUNT };

typedef struct {
  uint16_t extremum;
  uint8_t phase;
} trigger_state_t;

// Menor diferença aceita entre repouso e fundo, com o curso inteiro. Abaixo
// disso é defeito ou calibração incompleta.
#define MIN_SPAN 500

// Unidade do espaçador, e menor curso que ele pode deixar.
#define SPACER_UNIT 50
#define MIN_TRAVEL 2000

// Curso com o espaçador, que faz a tecla bater no fundo antes.
uint16_t switch_travel(const switch_t *sw, uint8_t spacer);

// `span`, medido no curso inteiro, para o curso que o espaçador deixa.
uint16_t switch_span(const curve_t *curve, const switch_t *sw, uint8_t spacer, uint16_t span);

// Profundidade de uma leitura. Nunca muda a calibração: passar do fundo dá o
// curso inteiro, e só. Calibração inválida dá 0, para a tecla não disparar.
//
// `curve` é a de `sw`. Com espaçador, o fundo calibrado é um ponto no meio da
// curva, e não o fim dela.
uint16_t key_depth(const curve_t *curve, const switch_t *sw, uint8_t spacer,
                   key_calibration_t calibration, uint16_t reading);

// Posição usada pelo acionamento, já com a folga do fundo.
uint16_t key_position(const trigger_config_t *config, uint16_t depth, uint16_t travel);

// Profundidade para mostrar no app: dentro da folga, o curso inteiro.
uint16_t key_shown(const trigger_config_t *config, uint16_t depth, uint16_t travel);

// Processa uma leitura e diz se a tecla está acionada.
bool key_update(trigger_state_t *state, const trigger_config_t *config, uint16_t depth, uint16_t travel);

// Direct Trigger: a mesma regra, com um filtro que acompanha o dedo e uma
// sensibilidade que depende da velocidade. Só reage a movimento já feito.
//
// Como em um trigger de bateria, logo depois de um toque o limiar sobe e cai em
// poucos ms. Isso evita o toque duplo sem engolir um toque de verdade.

typedef struct {
  // Duas leituras anteriores, para a mediana
  uint16_t last[2];
  // Leitura filtrada, com 8 bits de fração
  uint32_t value;
  // Profundidade que segue a atual com atraso, com 8 bits de fração. A distância
  // entre as duas cresce com a velocidade.
  uint32_t trail;
  // Quanto a leitura solta varia, em média, com 8 bits de fração
  uint16_t noise;
  // Leituras que faltam para o limiar voltar ao normal
  uint8_t mask;
  bool started;
  // A tecla é lida 2 a 3 vezes mais. O que é contado em leituras se ajusta.
  bool quick;
} direct_t;

// Uma leitura nova, já sem o ruído comum. Devolve a filtrada. `resting` diz que
// a tecla está solta: é quando o ruído dela é medido.
uint16_t direct_filter(direct_t *direct, uint16_t reading, bool resting);

// Recomeça de uma leitura vinda de outro lugar. O ruído medido continua valendo.
void direct_restart(direct_t *direct, uint16_t reading);

// Nada pendente: com a tecla parada no repouso, dá para pular a leitura.
bool direct_is_settled(const direct_t *direct);

// Unidades do sensor que ainda podem ser ruído.
uint16_t direct_margin(const direct_t *direct);

// Como `key_update`. Chamada uma vez por leitura nova. `margin` é quanto
// `direct_margin` vale em µm nesta profundidade.
bool key_update_direct(trigger_state_t *state, direct_t *direct, const trigger_config_t *config,
                     uint16_t depth, uint16_t travel, uint16_t margin);

// Rapid Trigger com a leitura leve: como `key_update`, mas nunca reage a menos
// que `margin`, o ruído em µm nesta profundidade.
bool key_update_light(trigger_state_t *state, const trigger_config_t *config, uint16_t depth,
                      uint16_t travel, uint16_t margin);

// A tecla está no repouso, sem Rapid Trigger em andamento?
bool key_is_idle(const trigger_state_t *state);

// A tecla estava acionada na última leitura?
bool key_is_down(const trigger_state_t *state);

// Recusa combinações em que a tecla nunca acionaria ou nunca soltaria.
bool key_config_valid(const trigger_config_t *config, uint16_t travel);

// Calibração do fundo de uma tecla. Um aperto completo basta; apertar de novo
// só melhora.

typedef struct {
  uint16_t rest;
  // Abaixo da metade disto, a tecla está solta. Ver `MIN_SPAN`.
  uint16_t floor;
  // Menor curso aceito, a partir do repouso. Separa aperto de meio aperto.
  uint16_t minimum;
  // Diferença que ainda conta como leitura parada.
  uint16_t noise;
  // Leituras paradas seguidas para o aperto valer.
  uint16_t hold;

  uint16_t reference;
  uint16_t steady;
  uint16_t settled;
  uint16_t shallowest;
  uint16_t deepest;
  uint8_t presses;
} bottom_calibration_t;

void bottom_start(bottom_calibration_t *b, uint16_t rest, uint16_t floor, uint16_t minimum,
                  uint16_t noise, uint16_t hold);

// Processa uma leitura. Verdadeiro quando um aperto válido acaba de terminar.
bool bottom_feed(bottom_calibration_t *b, uint16_t reading);

// Fundo medido, ou 0 se a tecla ainda não foi apertada até o fim.
uint16_t bottom_result(const bottom_calibration_t *b);

// Fundo aprendido no uso. Um fundo é uma parada dura: apertos completos assentam
// sempre no mesmo lugar, e meio aperto cada vez em um. Por isso só vale uma
// sequência de apertos parecidos, sem nenhum mais fundo no meio.

typedef struct {
  uint16_t reference;
  uint16_t settled;
  // O mais fundo da sequência, e quanto os outros ficaram acima dele, somados
  uint16_t top;
  uint16_t deficit;
  uint8_t steady;
  uint8_t hits;
  uint8_t misses;
} learn_t;

// Uma leitura por milissegundo, contada do repouso. `span` é o fundo em uso e
// `least` o menor aceito. Devolve o fundo novo, ou 0 se nada muda. Só muda com a
// tecla solta (`resting`).
uint16_t learn_feed(learn_t *l, uint16_t offset, bool resting, uint16_t span, uint16_t least);

// Esquece o aperto em andamento, mas não a sequência.
void learn_skip(learn_t *l);
