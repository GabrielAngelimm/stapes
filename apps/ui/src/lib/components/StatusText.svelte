<!-- Estado escrito, sem caixa: três barras como um medidor em miniatura. -->
<script lang="ts">
  interface Props {
    text: string;
    tone: "on" | "wait" | "idle" | "loud";
    bars?: boolean;
  }
  let { text, tone, bars = true }: Props = $props();
</script>

<span class="st-state" class:st-state--on={tone === "on"} class:st-state--wait={tone === "wait"} class:st-state--loud={tone === "loud"}>
  {#if bars}<span class="st-bars" aria-hidden="true"><i></i><i></i><i></i></span>{/if}
  {text}
</span>
