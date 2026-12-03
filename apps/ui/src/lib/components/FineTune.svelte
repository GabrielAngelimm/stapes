<!--
  Ajuste fino por jogo em passos de 0,5 dB, de −12 a +6 dB. `canRaise` falso trava o "+":
  sem corte, o Stapes não tem para onde subir (ele nunca passa do volume do jogador).
-->
<script lang="ts">
  import { formatAdjustment } from "../format";
  import { ADJUSTMENT, clampTo } from "../levels";
  import Icon from "./Icon.svelte";

  interface Props {
    value: number;
    label: string;
    onchange: (db: number) => void;
    canRaise?: boolean;
  }
  let { value, label, onchange, canRaise = true }: Props = $props();

  const step = (direction: 1 | -1) => onchange(clampTo(ADJUSTMENT, value + direction * ADJUSTMENT.step));
</script>

<div class="st-step" role="group" aria-label={label}>
  <button type="button" aria-label="Diminuir 0,5 dB" disabled={value <= ADJUSTMENT.min} onclick={() => step(-1)}><Icon name="minus" /></button>
  <output aria-live="polite">{formatAdjustment(value)}</output>
  <button type="button" aria-label="Aumentar 0,5 dB" disabled={value >= ADJUSTMENT.max || !canRaise} onclick={() => step(1)}><Icon name="plus" /></button>
</div>
