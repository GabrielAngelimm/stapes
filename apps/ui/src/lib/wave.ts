// O desenho do som de um jogo abrindo: silêncio, um susto, e a música com mais batidas. É sempre o
// mesmo desenho, em qualquer largura.

/** De uma barra até a próxima, e a largura de cada uma, em pixels. */
export const PITCH = 8;
export const BAR = 5;
/** Do centro da onda até a barra mais alta. */
export const HALF = 56;

/** Onde cada batida começa (de 0 a 1), a altura dela e quão rápido ela some. */
const HITS = [
  { at: 0.08, height: 1, fade: 7 },
  { at: 0.34, height: 0.62, fade: 6 },
  { at: 0.56, height: 0.46, fade: 5 },
  { at: 0.76, height: 0.7, fade: 6 },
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

/** Quantas barras vêm antes do primeiro som: nelas não há o que tirar. */
export function silentBars(heights: number[]): number {
  return Math.max(0, heights.findIndex((height) => height > MUSIC / 2));
}

/** As barras de um trecho da onda, num caminho só. */
export function drawBars(heights: number[], first = 0, last = heights.length): string {
  return heights
    .slice(first, last)
    .map((height, index) => `M${(first + index + 0.5) * PITCH} ${(-height * HALF).toFixed(1)}v${(2 * height * HALF).toFixed(1)}`)
    .join("");
}
