// Inventário, preferências e informações do aplicativo.
import { get, writable } from "svelte/store";

import { api, asCommandError } from "../api/client";
import type { AppInfo, Inventory, Settings } from "../api/types";
import { language } from "../i18n";
import { notify } from "./toasts";

export const inventory = writable<Inventory>({ groups: [], devices: [], credentials: [] });
export const settings = writable<Settings>({
  defaultUsername: "",
  defaultConnectTimeoutSecs: 15,
  defaultKeepaliveSecs: 30,
  terminalFontSize: 14,
  scrollbackLines: 5000,
  autoReconnect: true,
  confirmMultilinePaste: true,
  copyOnSelect: false,
  highlightOutput: true,
  language: "auto",
});
export const appInfo = writable<AppInfo | null>(null);
export const loadState = writable<"loading" | "ready" | "error">("loading");
export const loadError = writable("");

// O idioma em uso segue a preferência; em "auto", o do sistema. Antes de o
// backend responder, vale o do WebView.
let system: "pt" | "en" = navigator.language.toLowerCase().startsWith("pt") ? "pt" : "en";
const applyLanguage = () => {
  const chosen = get(settings).language;
  const current = chosen === "auto" ? system : chosen;
  language.set(current);
  document.documentElement.lang = current === "pt" ? "pt-BR" : "en";
};
settings.subscribe(applyLanguage);
appInfo.subscribe((info) => {
  if (!info) return;
  system = info.systemLanguage;
  applyLanguage();
});

export async function refresh() {
  inventory.set(await api.loadInventory());
}

export async function initialize() {
  loadState.set("loading");
  try {
    const info = await api.appInfo();
    appInfo.set(info);
    if (info.startupError) throw new Error(info.startupError);
    const [loaded, preferences] = await Promise.all([api.loadInventory(), api.getSettings()]);
    inventory.set(loaded);
    settings.set(preferences);
    loadState.set("ready");
    const restore = info.restoreNotice;
    if (restore) notify(restore.message, restore.failed ? "error" : undefined);
  } catch (error) {
    loadError.set(asCommandError(error).message);
    loadState.set("error");
  }
}

/** Executa uma alteração, relê o inventário e avisa o resultado. */
export async function mutate(action: () => Promise<unknown>, success?: string): Promise<boolean> {
  try {
    await action();
    if (success) notify(success);
    return true;
  } catch (error) {
    notify(asCommandError(error).message, "error");
    return false;
  } finally {
    // Também depois de erro: a tela pode estar desatualizada.
    if (get(loadState) === "ready") {
      await refresh().catch((error: unknown) => notify(asCommandError(error).message, "error"));
    }
  }
}
