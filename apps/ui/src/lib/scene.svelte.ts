// A cena que o jogador ouve para escolher "Seu volume". Só toca quando ele clica, e entra aos
// poucos: ninguém leva susto com o app que protege de sustos.

import sceneUrl from "../assets/cena.ogg";
import type { Sound } from "./levels";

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

/** O caminho do som: a cena, o medidor, o volume do jogador e a entrada aos poucos. */
interface Playback {
  context: AudioContext;
  meter: AnalyserNode;
  volume: GainNode;
  entrance: GainNode;
}

export class ScenePlayer {
  playing = $state(false);
  #playback: Playback | null = null;
  readonly #samples = new Float32Array(METER_SAMPLES);

  /** Começa a cena do silêncio até este volume, e a repete até `stop`. */
  async play(lufs: number): Promise<void> {
    if (this.#playback) return;
    const context = new AudioContext();
    const meter = new AnalyserNode(context, { fftSize: METER_SAMPLES });
    const volume = new GainNode(context, { gain: amplitude(lufs) });
    const entrance = new GainNode(context, { gain: 0 });
    meter.connect(volume).connect(entrance).connect(context.destination);
    const playback = { context, meter, volume, entrance };
    this.#playback = playback;
    this.playing = true;
    try {
      const file = await fetch(sceneUrl);
      const buffer = await context.decodeAudioData(await file.arrayBuffer());
      // Parou enquanto o arquivo abria.
      if (this.#playback !== playback) return;
      const source = new AudioBufferSourceNode(context, { buffer, loop: true });
      source.connect(meter);
      source.start();
      entrance.gain.setValueAtTime(0, context.currentTime);
      entrance.gain.linearRampToValueAtTime(1, context.currentTime + FADE_IN_S);
    } catch (error) {
      if (this.#playback !== playback) return;
      console.error("Stapes: a cena não tocou", error);
      this.stop();
    }
  }

  /** O jogador mexeu no controle: o som acompanha na hora, mesmo que a cena ainda esteja entrando. */
  follow(lufs: number): void {
    if (!this.#playback) return;
    const { context, volume } = this.#playback;
    volume.gain.setTargetAtTime(amplitude(lufs), context.currentTime, FOLLOW_S);
  }

  /** O que toca agora, ou `null` em silêncio. */
  sound(): Sound | null {
    if (!this.#playback) return null;
    const { meter, volume, entrance } = this.#playback;
    meter.getFloatTimeDomainData(this.#samples);
    const power = this.#samples.reduce((sum, sample) => sum + sample * sample, 0) / METER_SAMPLES;
    const inputLufs = 10 * Math.log10(power) + METER_OFFSET_DB;
    return { inputLufs, outputLufs: inputLufs + 20 * Math.log10(volume.gain.value * entrance.gain.value) };
  }

  /** Para a cena e devolve a saída de som ao Windows. */
  stop(): void {
    if (!this.#playback) return;
    const { context, entrance } = this.#playback;
    this.#playback = null;
    this.playing = false;
    const now = context.currentTime;
    entrance.gain.cancelScheduledValues(now);
    entrance.gain.setValueAtTime(entrance.gain.value, now);
    entrance.gain.linearRampToValueAtTime(0, now + FADE_OUT_S);
    setTimeout(() => void context.close(), FADE_OUT_S * 1000 + 50);
  }
}

/** A amplitude que toca a cena neste volume. O controle nunca passa do volume da gravação. */
function amplitude(lufs: number): number {
  return Math.min(1, 10 ** ((lufs - SCENE_LUFS) / 20));
}
