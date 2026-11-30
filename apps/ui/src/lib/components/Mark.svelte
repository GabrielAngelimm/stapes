<!-- O símbolo: o estribo deitado. Abaixo de 20px a cabeça sai do desenho (vira um borrão). -->
<script lang="ts">
  interface Props {
    size?: number;
    /** A platina muda de cor com o estado do Stapes. */
    plate?: "ink" | "muff" | "dim";
  }
  let { size = 20, plate = "ink" }: Props = $props();
  const withHead = $derived(size >= 20);
  const arch = $derived(plate === "dim" ? "var(--ink-muted)" : "var(--ink)");
  const plateFill = $derived(
    plate === "muff" ? "var(--muff)" : plate === "dim" ? "var(--ink-muted)" : "var(--ink)",
  );
</script>

<svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
  {#if withHead}
    <circle cx="9.5" cy="32" r="3.2" fill={arch} />
    <path d="M47 13H35a19 19 0 0 0 0 38h12V40H35a8 8 0 0 1 0-16h12z" fill={arch} />
    <rect x="50" y="8" width="8" height="48" rx="4" fill={plateFill} />
  {:else}
    <path d="M42 13H30a19 19 0 0 0 0 38h12V40H30a8 8 0 0 1 0-16h12z" fill={arch} />
    <rect x="45" y="8" width="8" height="48" rx="4" fill={plateFill} />
  {/if}
</svg>
