<!--
  Controle deslizante do design system: arrastar, clicar na trilha ou usar o teclado
  (setas, Page Up/Down, Home/End). `oncommit` só dispara quando o jogador solta,
  para o motor não receber um comando a cada pixel. `scale` é a escala desenhada, quando ela
  vai além do que o controle alcança: o que sobra fica pontilhado.
-->
<script lang="ts">
  import { clampTo, type Range } from "../levels";

  interface Props {
    value: number;
    range: Range;
    scale?: { min: number; max: number };
    labelledby: string;
    valuetext: (value: number) => string;
    oninput?: (value: number) => void;
    oncommit: (value: number) => void;
  }
  let { value, range, scale = range, labelledby, valuetext, oninput, oncommit }: Props = $props();

  let track = $state<HTMLElement | null>(null);
  let dragging = false;

  const { min, max, step } = $derived(range);
  const place = (at: number) => (at - scale.min) / (scale.max - scale.min);
  const snap = (raw: number) => clampTo(range, Math.round(raw / step) * step);

  function fromPointer(event: PointerEvent): number {
    const box = track?.getBoundingClientRect();
    if (!box || box.width === 0) return value;
    return snap(scale.min + ((event.clientX - box.left) / box.width) * (scale.max - scale.min));
  }

  function down(event: PointerEvent) {
    dragging = true;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    oninput?.(fromPointer(event));
  }
  function move(event: PointerEvent) {
    if (dragging) oninput?.(fromPointer(event));
  }
  function up(event: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    oncommit(fromPointer(event));
  }

  function key(event: KeyboardEvent) {
    const big = step * 5;
    const next =
      event.key === "ArrowRight" || event.key === "ArrowUp"
        ? value + step
        : event.key === "ArrowLeft" || event.key === "ArrowDown"
          ? value - step
          : event.key === "PageUp"
            ? value + big
            : event.key === "PageDown"
              ? value - big
              : event.key === "Home"
                ? min
                : event.key === "End"
                  ? max
                  : null;
    if (next === null) return;
    event.preventDefault();
    const snapped = snap(next);
    if (snapped === value) return;
    oninput?.(snapped);
    oncommit(snapped);
  }
</script>

<div
  class="st-slider"
  style:--v={place(value)}
  style:--from={place(min)}
  style:--to={place(max)}
  bind:this={track}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  role="presentation"
>
  <div class="st-slider__track"></div>
  <div class="st-slider__fill"></div>
  <button
    class="st-slider__cap"
    type="button"
    role="slider"
    aria-labelledby={labelledby}
    aria-valuemin={min}
    aria-valuemax={max}
    aria-valuenow={value}
    aria-valuetext={valuetext(value)}
    onkeydown={key}
  ></button>
</div>

<style>
  .st-slider {
    touch-action: none;
    cursor: pointer;
  }
  .st-slider__cap:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
</style>
