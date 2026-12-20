<!-- Ícones do Stapes: grade de 16px, traço 1.5, pontas retas, sempre em currentColor. -->
<script lang="ts" module>
  export type IconName =
    | "sliders"
    | "pause"
    | "plus"
    | "minus"
    | "open"
    | "refresh"
    | "library"
    | "headphones"
    | "speaker"
    | "play"
    | "stop"
    | "arrow"
    | "chevron"
    | "search"
    | "close"
    | "maximize"
    | "restore";

  const PATHS: Record<IconName, string> = {
    sliders: "M2 4.5h12M2 11.5h12M5.5 2.5v4M10.5 9.5v4",
    pause: "M5.5 3.5v9M10.5 3.5v9",
    plus: "M8 3.5v9M3.5 8h9",
    minus: "M3.5 8h9",
    open: "M9.5 3H13v3.5M13 3 7.5 8.5M11 10v3H3V5h3",
    refresh: "M13 8a5 5 0 1 1-1.5-3.6M13 2.5v2.5h-2.5",
    library: "M3 3v10M6.5 3v10M9.8 3.6l2.9 9",
    headphones: "M2.5 10.5V8a5.5 5.5 0 0 1 11 0v2.5M2.5 9.5h2.5v4H2.5zM11 9.5h2.5v4H11z",
    speaker: "M2.5 6h2.5L8.5 3v10L5 10H2.5zM11 6.2a2.6 2.6 0 0 1 0 3.6M12.8 4.2a5.4 5.4 0 0 1 0 7.6",
    play: "M5 3v10l8-5z",
    stop: "M4 4h8v8H4z",
    arrow: "M2.5 8h11M9.5 4l4 4-4 4",
    chevron: "m6 4 4 4-4 4",
    search: "M7 11.5a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9zM10.5 10.5 13.5 13.5",
    close: "m4.5 4.5 7 7M11.5 4.5l-7 7",
    maximize: "M4.5 4.5h7v7h-7z",
    restore: "M4.5 6.5h5v5h-5zM6.5 6.5v-2h5v5h-2",
  };
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg class="st-ico" viewBox="0 0 16 16" aria-hidden="true"><path d={PATHS[name]} /></svg>
