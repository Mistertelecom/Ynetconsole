import { get } from "svelte/store";

import { loadState } from "./stores/inventory";
import { newDevice, selection, view } from "./stores/ui";

export const SEARCH_INPUT_ID = "tree-search";

export function globalShortcuts(event: KeyboardEvent) {
  const key = event.key.toLowerCase();
  const mod = event.ctrlKey || event.metaKey;

  // Atalhos do navegador que não fazem sentido numa janela de aplicativo.
  if (event.key === "F5" || (mod && ["r", "p", "f", "g", "n", "k"].includes(key))) {
    event.preventDefault();
  }
  if (!mod || get(loadState) !== "ready" || document.querySelector("dialog[open]")) return;

  if (key === "n") {
    const current = get(selection);
    newDevice(current.kind === "group" ? current.id : null);
  } else if (key === "k" || key === "f") {
    if (get(view) !== "favorites") view.set("devices");
    requestAnimationFrame(() => document.getElementById(SEARCH_INPUT_ID)?.focus());
  }
}

/** O menu do WebView (Recarregar, Inspecionar) só aparece em campos de texto. */
export function suppressWebviewMenu(event: MouseEvent) {
  const target = event.target;
  if (!(target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement)) {
    event.preventDefault();
  }
}
