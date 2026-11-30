<!-- Ícones do Stapes: grade de 16px, traço 1.5, pontas retas, sempre em currentColor. -->
<script lang="ts" module>
  export type IconName = "sliders" | "pause" | "plus" | "minus" | "open" | "refresh";

  const PATHS: Record<IconName, string> = {
    sliders: "M2 4.5h12M2 11.5h12M5.5 2.5v4M10.5 9.5v4",
    pause: "M5.5 3.5v9M10.5 3.5v9",
    plus: "M8 3.5v9M3.5 8h9",
    minus: "M3.5 8h9",
    open: "M9.5 3H13v3.5M13 3 7.5 8.5M11 10v3H3V5h3",
    refresh: "M13 8a5 5 0 1 1-1.5-3.6M13 2.5v2.5h-2.5",
  };
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg class="st-ico" viewBox="0 0 16 16" aria-hidden="true"><path d={PATHS[name]} /></svg>
