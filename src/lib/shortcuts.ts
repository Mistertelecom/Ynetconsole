import { get } from "svelte/store";

import { loadState } from "./stores/inventory";
import { activeTab, closeTab, duplicateTab, stepTab } from "./stores/sessions";
import { newDevice, selection, view } from "./stores/ui";

export const SEARCH_INPUT_ID = "tree-search";

export function globalShortcuts(event: KeyboardEvent) {
  const key = event.key.toLowerCase();
  const mod = event.ctrlKey || event.metaKey;

  if (mod && get(view) === "terminal" && !document.querySelector("dialog[open]")) {
    const tab = get(activeTab);
    if (key === "tab") {
      event.preventDefault();
      stepTab(event.shiftKey ? -1 : 1);
      return;
    }
    if (event.shiftKey && tab !== null && (key === "w" || key === "d")) {
      event.preventDefault();
      if (key === "w") void closeTab(tab);
      else duplicateTab(tab);
      return;
    }
  }
  // Dentro do terminal, Ctrl+K, Ctrl+W e companhia pertencem ao equipamento.
  if (event.target instanceof Element && event.target.closest(".xterm")) return;

  // Atalhos do navegador que não fazem sentido numa janela de aplicativo.
  if (event.key === "F5" || (mod && ["r", "p", "f", "g", "n", "k"].includes(key))) {
    event.preventDefault();
  }
  if (!mod || get(loadState) !== "ready" || document.querySelector("dialog[open]")) return;
  // Na barra de abas ou na busca do terminal, Ctrl+F e companhia não saem dele.
  if (event.target instanceof Element && event.target.closest("[data-terminal-area]")) return;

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
