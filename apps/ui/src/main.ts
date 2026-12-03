import "@fontsource-variable/archivo/wdth.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
import "@stapes/design-tokens/tokens.css";
import "@stapes/ui-kit/stapes.css";

import { isTauri } from "@tauri-apps/api/core";
import { mount } from "svelte";

import App from "./App.svelte";
import { PipeEngine } from "./lib/engine";
import { followTheme } from "./lib/theme";

followTheme();

const target = document.getElementById("app");
if (!target) throw new Error("O elemento #app não existe em index.html");

// No app, o motor de verdade; no navegador (desenvolvimento), dados de exemplo.
const engine = isTauri() ? new PipeEngine() : new (await import("./lib/sample")).SampleEngine();

export default mount(App, { target, props: { engine } });
