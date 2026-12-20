<!-- Cada janela do Stapes abre esta mesma página, e o nome dela diz qual é. -->
<script lang="ts">
  import type { EngineLink } from "./lib/engine";
  import { windowName } from "./lib/native";
  import FlyoutWindow from "./windows/FlyoutWindow.svelte";
  import MainWindow from "./windows/MainWindow.svelte";
  import NoticeWindow from "./windows/NoticeWindow.svelte";

  let { engine }: { engine: EngineLink } = $props();

  const Window = { flyout: FlyoutWindow, notice: NoticeWindow, main: MainWindow }[windowName()];
</script>

<Window {engine} />
