// O desenho do som de um jogo abrindo: quase nada, um susto, e a música com mais batidas. É sempre
// o mesmo desenho, em qualquer largura.

/** Onde cada batida começa (de 0 a 1), a altura dela e quão rápido ela some. */
const HITS = [
  { at: 0.05, height: 1, fade: 9 },
  { at: 0.27, height: 0.66, fade: 10 },
  { at: 0.42, height: 0.94, fade: 8 },
  { at: 0.63, height: 0.6, fade: 12 },
  { at: 0.76, height: 1, fade: 7 },
] as const;
/** A música por baixo das batidas. */
const MUSIC = 0.3;
/** O silêncio de antes do primeiro som, e a menor barra. */
const QUIET = 0.05;

/** Uma sequência irregular, mas sempre igual, de 0 a 1. */
const grain = (index: number) => {
  const noise = Math.sin(index * 12.9898) * 43758.5453;
  return noise - Math.floor(noise);
};

/** A altura de cada barra, de 0 a 1. A mais alta ocupa o desenho inteiro. */
export function waveOf(bars: number): number[] {
  const heights = Array.from({ length: Math.max(0, bars) }, (_, index) => {
    const at = index / bars;
    if (at < HITS[0].at) return 0;
    const loudest = HITS.filter((hit) => at >= hit.at).map((hit) => hit.height * Math.exp((hit.at - at) * hit.fade));
    return Math.max(MUSIC, ...loudest) * (0.55 + 0.45 * grain(index));
  });
  const highest = Math.max(...heights);
  return heights.map((height) => Math.max(QUIET, height / highest));
}
