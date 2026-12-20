<!-- A tecla que toca a cena. O som acompanha o volume escolhido e para quando ela sai da tela. -->
<script lang="ts">
  import type { ScenePlayer } from "../scene.svelte";
  import Icon from "./Icon.svelte";

  let { scene, lufs }: { scene: ScenePlayer; lufs: number } = $props();

  $effect(() => scene.follow(lufs));
  $effect(() => () => scene.stop());
</script>

<button class="st-btn" type="button" onclick={() => (scene.playing ? scene.stop() : void scene.play(lufs))}>
  {#if scene.playing}<Icon name="stop" />Parar{:else}<Icon name="play" />Ouvir uma cena{/if}
</button>
