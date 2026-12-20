// A cena que o jogador ouve para escolher "Seu volume". Só toca quando ele clica, e entra aos
// poucos: ninguém leva susto com o app que protege de sustos.

import sceneUrl from "../assets/cena.ogg";

/** O volume em que a cena foi gravada. `tools/scene/scene.py` a deixa exatamente aqui. */
const SCENE_LUFS = -11.5;
/** Quanto a cena leva do silêncio até o volume escolhido. */
const FADE_IN_S = 2.5;
const FADE_OUT_S = 0.25;
/** Quão rápido o som acompanha o controle, sem estalar. */
const FOLLOW_S = 0.06;
/** Quanto som entra em cada leitura do volume: perto de 0,4 s, o tempo de um medidor de mesa. */
const METER_SAMPLES = 16_384;
/** O que a média simples das amostras dá a menos que a medição da cena em LUFS. */
const METER_OFFSET_DB = 0.3;

/** O som da cena num instante: como ela foi gravada, e como o jogador a ouve. */
export interface SceneSound {
  inputLufs: number;
  outputLufs: number;
}

export class ScenePlayer {
  playing = $state(false);
  #context: AudioContext | null = null;
  #meter: AnalyserNode | null = null;
  #gain: GainNode | null = null;
  readonly #samples = new Float32Array(METER_SAMPLES);

  /** Começa a cena do silêncio até este volume, e a repete até `stop`. */
  async play(lufs: number): Promise<void> {
    if (this.#context) return;
    const context = new AudioContext();
    const meter = new AnalyserNode(context, { fftSize: METER_SAMPLES });
    const gain = new GainNode(context, { gain: 0 });
    meter.connect(gain).connect(context.destination);
    this.#context = context;
    this.#meter = meter;
    this.#gain = gain;
    this.playing = true;
    try {
      const file = await fetch(sceneUrl);
      const source = context.createBufferSource();
      source.buffer = await context.decodeAudioData(await file.arrayBuffer());
      source.loop = true;
      source.connect(meter);
      // Parou enquanto o arquivo abria.
      if (this.#context !== context) return;
      source.start();
      gain.gain.setValueAtTime(0, context.currentTime);
      gain.gain.linearRampToValueAtTime(amplitude(lufs), context.currentTime + FADE_IN_S);
    } catch (error) {
      console.error("a cena não tocou", error);
      this.stop();
    }
  }

  /** O jogador mexeu no controle: o som acompanha na hora. */
  follow(lufs: number): void {
    if (!this.#context || !this.#gain) return;
    const now = this.#context.currentTime;
    this.#gain.gain.cancelAndHoldAtTime(now);
    this.#gain.gain.setTargetAtTime(amplitude(lufs), now, FOLLOW_S);
  }

  /** O que toca agora, ou `null` em silêncio. */
  sound(): SceneSound | null {
    if (!this.#meter || !this.#gain) return null;
    this.#meter.getFloatTimeDomainData(this.#samples);
    const power = this.#samples.reduce((sum, sample) => sum + sample * sample, 0) / METER_SAMPLES;
    const inputLufs = 10 * Math.log10(power) + METER_OFFSET_DB;
    return { inputLufs, outputLufs: inputLufs + 20 * Math.log10(this.#gain.gain.value) };
  }

  /** Para a cena e devolve a saída de som ao Windows. */
  stop(): void {
    const [context, gain] = [this.#context, this.#gain];
    this.#context = null;
    this.#meter = null;
    this.#gain = null;
    this.playing = false;
    if (!context || !gain) return;
    gain.gain.cancelAndHoldAtTime(context.currentTime);
    gain.gain.linearRampToValueAtTime(0, context.currentTime + FADE_OUT_S);
    setTimeout(() => void context.close(), FADE_OUT_S * 1000 + 50);
  }
}

/** A amplitude que toca a cena neste volume. O controle nunca passa do volume da gravação. */
function amplitude(lufs: number): number {
  return Math.min(1, 10 ** ((lufs - SCENE_LUFS) / 20));
}
