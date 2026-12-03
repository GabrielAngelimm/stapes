<!-- Quanto do jogo o Stapes já ouviu: cada traço é um segundo de som de verdade. -->
<script lang="ts">
  let { heardSeconds, neededSeconds }: { heardSeconds: number; neededSeconds: number } = $props();
  const heard = $derived(Math.min(heardSeconds, neededSeconds));
</script>

<div class="st-progress">
  <div class="st-progress__head caption">
    <span>Medindo o volume</span>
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
