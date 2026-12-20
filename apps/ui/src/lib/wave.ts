// O desenho do som de um jogo abrindo: quase nada, um susto, e a música com mais batidas. É sempre
// o mesmo desenho, em qualquer largura. Cada barra tem o miolo, que é o que o jogador ouve, e as
// pontas, que são o que o Stapes tira.

/** De uma barra até a próxima, e a espessura de cada uma, em pixels. */
export const PITCH = 5;
export const STROKE = 3;
/** Do centro da onda até a barra mais alta. */
export const HALF = 62;
/** O respiro entre o miolo e as pontas, já com as pontas redondas dos dois. */
const GAP = STROKE + 1.5;
/** Uma ponta menor que isso seria só um ponto solto. */
const SHORTEST_TIP = 2;

/** Onde cada batida começa (de 0 a 1), a altura dela e quão rápido ela some. */
const HITS = [
  { at: 0.07, height: 0.97, fade: 9 },
  { at: 0.25, height: 0.5, fade: 8 },
  { at: 0.37, height: 0.8, fade: 10 },
  { at: 0.52, height: 0.58, fade: 7 },
  { at: 0.64, height: 0.7, fade: 12 },
  { at: 0.8, height: 1, fade: 8 },
] as const;
/** Quanto uma batida leva para chegar ao topo: pouco, por isso o susto. */
const ATTACK = 0.012;
/** A música por baixo das batidas. */
const MUSIC = 0.2;
/** O silêncio de antes do primeiro som, e a menor barra. */
const QUIET = 0.02;

/** Uma sequência irregular, mas sempre igual, de 0 a 1. */
const grain = (index: number) => {
  const noise = Math.sin(index * 12.9898) * 43758.5453;
  return noise - Math.floor(noise);
};
/** A mesma sequência sem degraus: barras vizinhas se parecem, como num som de verdade. */
const ripple = (at: number) => {
  const index = Math.floor(at);
  const between = (at - index) ** 2 * (3 - 2 * (at - index));
  return grain(index) * (1 - between) + grain(index + 1) * between;
};

const hit = ({ at, height, fade }: (typeof HITS)[number], now: number) =>
  now < at ? Math.max(0, 1 - (at - now) / ATTACK) * height : height * Math.exp((at - now) * fade);

/** A altura de cada barra, de 0 a 1. A mais alta ocupa o desenho inteiro. */
export function waveOf(bars: number): number[] {
  const heights = Array.from({ length: Math.max(0, bars) }, (_, index) => {
    const at = index / bars;
    const loudest = Math.max(...HITS.map((each) => hit(each, at)));
    const music = at < HITS[0].at ? 0 : MUSIC * (0.6 + 0.8 * ripple(index / 9));
    // A batida sai limpa, e a irregularidade aparece conforme ela some.
    const texture = 0.5 + 0.35 * ripple(index / 2.6) + 0.15 * grain(index);
    return Math.max(music, loudest * (loudest > 0.9 ? 1 : texture));
  });
  const highest = Math.max(...heights);
  return heights.map((height) => Math.max(QUIET, height / highest));
}

/** O caminho do miolo e o das pontas, com a parte do som que sobra em cada barra. */
export function drawWave(heights: number[], keep: (bar: number) => number): { heard: string; cut: string } {
  let heard = "";
  let cut = "";
  const line = (x: number, from: number, to: number) => `M${x} ${from.toFixed(1)}V${to.toFixed(1)}`;
  heights.forEach((height, bar) => {
    const x = (bar + 0.5) * PITCH;
    const full = height * HALF;
    const core = full * keep(bar);
    heard += line(x, -core, core);
    if (full - core > GAP + SHORTEST_TIP) cut += line(x, -full, -core - GAP) + line(x, core + GAP, full);
  });
  return { heard, cut };
}
