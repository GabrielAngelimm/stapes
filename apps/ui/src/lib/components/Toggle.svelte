<!--
  Uma chave de ligar com o nome e o que ela faz. Dá para clicar em qualquer ponto da linha, e ela muda na hora,
  sem esperar o motor gravar.
-->
<script lang="ts">
  import { Optimistic } from "../optimistic.svelte";

  interface Props {
    label: string;
    about: string;
    checked: boolean;
    onchange: (checked: boolean) => void;
  }
  let { label, about, checked, onchange }: Props = $props();

  const id = $props.id();
  const on = new Optimistic(() => checked);

  function toggle() {
    const next = !on.current;
    on.choose(next);
    onchange(next);
  }
</script>

<label class="switch">
  <span class="text">
    <span id="{id}-label">{label}</span>
    <span class="caption muted" id="{id}-about">{about}</span>
  </span>
  <button
    class="st-toggle"
    type="button"
    role="switch"
    aria-checked={on.current}
    aria-labelledby="{id}-label"
    aria-describedby="{id}-about"
    onclick={toggle}
  ></button>
</label>

<style>
  .switch {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-6);
  }
  .text {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
</style>
