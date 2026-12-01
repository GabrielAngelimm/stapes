<!--
  Ajuste fino por jogo em passos de 0,5 dB, de −12 a +6 dB. `canRaise` falso trava o "+":
  sem corte, o Stapes não tem para onde subir (ele nunca passa do volume do jogador).
-->
<script lang="ts">
  import { formatAdjustment } from "../format";
  import Icon from "./Icon.svelte";

  interface Props {
    value: number;
    label: string;
    onchange: (db: number) => void;
    canRaise?: boolean;
  }
  let { value, label, onchange, canRaise = true }: Props = $props();

  const STEP = 0.5;
  const MIN = -12;
  const MAX = 6;
  const step = (direction: 1 | -1) => onchange(Math.min(MAX, Math.max(MIN, value + direction * STEP)));
</script>

<div class="st-step" role="group" aria-label={label}>
  <button type="button" aria-label="Diminuir 0,5 dB" disabled={value <= MIN} onclick={() => step(-1)}><Icon name="minus" /></button>
  <output aria-live="polite">{formatAdjustment(value)}</output>
  <button type="button" aria-label="Aumentar 0,5 dB" disabled={value >= MAX || !canRaise} onclick={() => step(1)}><Icon name="plus" /></button>
</div>
