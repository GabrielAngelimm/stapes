<!--
  "Seu volume" num fader: dá para arrastar, clicar no trilho ou usar o teclado. O trilho é a escala
  inteira, de 0 a 100, e o que o controle não alcança fica pontilhado.
-->
<script lang="ts">
  import { pull, walk } from "../fader";
  import { LEVEL_MAX, YOUR_VOLUME, clampTo, levelAfter, type Step } from "../levels";
  import type { YourVolume } from "../tuning.svelte";

  let { volume, labelledby }: { volume: YourVolume; labelledby: string } = $props();

  const levelAt = (at: number) => clampTo(YOUR_VOLUME, Math.round(at * LEVEL_MAX));

  function onstep(step: Step, held: boolean) {
    const level = levelAfter(volume.level, step);
    if (level === volume.level) return;
    if (held) volume.hold(level);
    else volume.choose(level);
  }
  function onsettle() {
    if (volume.held) volume.choose(volume.level);
  }
</script>

<div
  class="st-slider st-rail"
  style:--v={volume.level / LEVEL_MAX}
  style:--from={YOUR_VOLUME.min / LEVEL_MAX}
  style:--to={YOUR_VOLUME.max / LEVEL_MAX}
  role="presentation"
  use:pull={{
    onmove: (at) => volume.hold(levelAt(at)),
    ondrop: (at) => volume.choose(levelAt(at)),
    oncancel: () => volume.release(),
  }}
>
  <div class="st-slider__track"></div>
  <div class="st-slider__fill"></div>
  <button
    class="st-cap"
    type="button"
    role="slider"
    aria-labelledby={labelledby}
    aria-valuemin={YOUR_VOLUME.min}
    aria-valuemax={YOUR_VOLUME.max}
    aria-valuenow={volume.level}
    use:walk={{ onstep, onsettle }}
  ></button>
</div>
