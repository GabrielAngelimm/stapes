<!-- Um estado escrito, sem caixa em volta: três barras como um medidor em miniatura. -->
<script lang="ts">
  import type { Status } from "../format";

  let { text, tone }: Status = $props();
</script>

<span class={["st-state", `st-state--${tone}`]}>
  <span class="st-bars" aria-hidden="true"><i></i><i></i><i></i></span>
  {text}
</span>
