import "@xterm/xterm/css/xterm.css";
import "@fontsource-variable/inter";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/500.css";
import "./app.css";

import { mount } from "svelte";

import App from "./App.svelte";
import { tr } from "./lib/i18n";

const target = document.getElementById("app");
if (!target) throw new Error(tr("elemento #app ausente"));

export default mount(App, { target });
