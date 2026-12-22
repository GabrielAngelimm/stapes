<!--
  Leve, Médio e Forte: quanto um jogo novo abre mais baixo. Com espaço, as três teclas ficam lado a lado;
  numa coluna estreita, uma embaixo da outra. O anel amarelo corre até a escolhida.
-->
<script lang="ts">
  import { FIRST_OPENING, firstOpening } from "../levels";
  import StrengthSign from "./StrengthSign.svelte";

  interface Props {
    blindShieldDb: number;
    labelledby: string;
    onchoose: (db: number) => void;
  }
  let { blindShieldDb, labelledby, onchoose }: Props = $props();

  const chosen = $derived(firstOpening(blindShieldDb));
  const group = $props.id();
</script>

<div class="strength">
  <div class="keys" role="radiogroup" aria-labelledby={labelledby}>
    {#each FIRST_OPENING as option (option.db)}
      <label class="key st-key">
        <input class="st-radio" type="radio" name={group} checked={option === chosen} onchange={() => onchoose(option.db)} />
        <StrengthSign strength={option.strength} />
        <span class="name">{option.label}</span>
        <span class="caption muted">{option.about}</span>
      </label>
    {/each}
    <span class="ring" aria-hidden="true"></span>
  </div>
</div>

<style>
  .strength {
    container: strength / inline-size;
  }
  .keys {
    --gap: var(--space-1);
    position: relative;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--gap);
    padding: var(--gap);
    border-radius: calc(var(--radius-sm) + var(--gap));
    background: var(--control-track);
  }
  /* O anel corre por cima das teclas, sem esconder o que está escrito nelas. */
  .ring {
    position: absolute;
    position-anchor: --strength;
    top: anchor(top);
    left: anchor(left);
    width: anchor-size(width);
    height: anchor-size(height);
    border-radius: var(--radius-sm);
    box-shadow: inset 0 0 0 2px var(--muff-ink);
    pointer-events: none;
    transition:
      top 0.3s var(--ease-settle),
      left 0.3s var(--ease-settle);
  }
  .key {
    display: grid;
    grid-template-columns: auto 1fr;
    column-gap: var(--space-3);
    align-content: center;
    align-items: center;
    padding: 11px 14px 13px;
  }
  .key :global(.st-sign) {
    grid-row: span 2;
    width: 30px;
    height: 30px;
    transition: color 0.2s;
  }
  .key:has(input:checked) {
    --face: var(--control-on);
    anchor-name: --strength;
  }
  .key:has(input:checked) :global(.st-sign) {
    color: var(--muff-ink);
  }
  .key:has(input:checked) .caption {
    color: var(--ink-soft);
  }
  .key:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .name {
    font-weight: 600;
  }
  @container strength (width < 560px) {
    .keys {
      grid-template-columns: minmax(0, 1fr);
    }
    .key {
      grid-template-columns: auto 52px minmax(0, 1fr);
      padding: 8px 14px 10px;
    }
    .key :global(.st-sign) {
      grid-row: auto;
      width: 26px;
      height: 26px;
    }
  }
</style>
