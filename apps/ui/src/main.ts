import "@fontsource-variable/archivo/wdth.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
import "@stapes/design-tokens/tokens.css";
import "@stapes/ui-kit/stapes.css";

import { mount } from "svelte";

import App from "./App.svelte";
import { followTheme } from "./lib/theme";

followTheme();

const target = document.getElementById("app");
if (!target) throw new Error("O elemento #app não existe em index.html");

export default mount(App, { target });
