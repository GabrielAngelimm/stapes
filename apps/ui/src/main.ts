import "@fontsource-variable/archivo/wdth.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
import "@stapes/design-tokens/tokens.css";
import "@stapes/ui-kit/stapes.css";

import { mount } from "svelte";

import App from "./App.svelte";
import { ignoreStrayClicks } from "./lib/clicks";
import { PipeEngine } from "./lib/engine";
import { isNative, leaveBrowserOut } from "./lib/native";
import { followTheme } from "./lib/theme";

if (import.meta.env.PROD) leaveBrowserOut();
ignoreStrayClicks();
followTheme();

const target = document.getElementById("app");
if (!target) throw new Error("O elemento #app não existe em index.html");

// No app, o motor de verdade. No navegador, com `npm run ui:dev`, uma biblioteca de exemplo, que nem entra no app.
const engine = import.meta.env.DEV && !isNative ? (await import("./dev/library")).openScene() : new PipeEngine();

export default mount(App, { target, props: { engine } });
