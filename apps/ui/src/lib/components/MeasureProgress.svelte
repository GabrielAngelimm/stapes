<!-- Quanto do jogo o Stapes já ouviu: cada traço é um segundo de som de verdade. -->
<script lang="ts">
  /** Um jogo tocando avança um traço por segundo. Parado por este tempo, ele está mudo: muitos silenciam ao sair da frente. */
  const SILENT_AFTER_MS = 2500;

  let { heardSeconds, neededSeconds }: { heardSeconds: number; neededSeconds: number } = $props();
  const heard = $derived(Math.min(heardSeconds, neededSeconds));
  let silent = $state(false);

  $effect(() => {
    void heard;
    silent = false;
    const timer = setTimeout(() => (silent = true), SILENT_AFTER_MS);
    return () => clearTimeout(timer);
  });
</script>

<div class="st-progress">
  <div class="st-progress__head caption">
    <span>{silent ? "Esperando o jogo tocar" : "Medindo o volume"}</span>
    <span class="muted">{heard} de {neededSeconds} s</span>
  </div>
  <div
    class="st-progress__bar"
    role="progressbar"
    aria-label="Medindo o volume do jogo"
    aria-valuemin="0"
    aria-valuemax={neededSeconds}
    aria-valuenow={heard}
  >
    {#each { length: neededSeconds }, second}
      <i class:on={second < heard}></i>
    {/each}
  </div>
</div>
