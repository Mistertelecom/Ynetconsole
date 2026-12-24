// Estado da tela. Nada sensível: só o que é visual vai ao localStorage.
import { writable } from "svelte/store";

import type { Credential, Device } from "../api/types";
import type { GroupBy } from "../domain/tree";

/** O que está sendo arrastado: grupo ou dispositivo da árvore, ou uma aba. */
export type Dragging = { kind: "group" | "device"; id: string } | { kind: "tab"; key: number };
export const dragging = writable<Dragging | null>(null);

export type View =
  | "devices"
  | "favorites"
  | "terminal"
  | "credentials"
  | "history"
  | "settings";
export type Selection =
  | { kind: "none" }
  | { kind: "group"; id: string }
  | { kind: "device"; id: string };

export const view = writable<View>("devices");
export const selection = writable<Selection>({ kind: "none" });
export const query = writable("");

/** Formulário de dispositivo aberto: novo (com grupo sugerido) ou edição. */
export const deviceEditor = writable<{ device: Device | null; groupId: string | null } | null>(
  null,
);
export const credentialEditor = writable<{ credential: Credential | null } | null>(null);

function persisted<T>(key: string, initial: T, encode: (v: T) => string, decode: (s: string) => T) {
  let start = initial;
  try {
    const stored = localStorage.getItem(key);
    if (stored !== null) start = decode(stored);
  } catch {
    // Valor ilegível: fica o padrão.
  }
  const store = writable<T>(start);
  store.subscribe((value) => localStorage.setItem(key, encode(value)));
  return store;
}

export const groupBy = persisted<GroupBy>(
  "tree.groupBy",
  "folder",
  String,
  (s) => (s === "vendor" || s === "tag" ? s : "folder"),
);

export const collapsed = persisted<Set<string>>(
  "tree.collapsed",
  new Set(),
  (v) => JSON.stringify([...v]),
  (s) => new Set(JSON.parse(s) as string[]),
);

export const sidebarWidth = persisted<number>(
  "layout.sidebar",
  288,
  String,
  (s) => Math.min(480, Math.max(220, Number(s) || 288)),
);

/** Livro de comandos aberto ao lado do terminal. */
export const bookOpen = persisted<boolean>("commands.open", false, String, (s) => s === "true");

/** Sistema escolhido à mão, por dispositivo, quando o cadastro não diz ou engana. */
export const bookChoice = persisted<Record<string, string>>(
  "commands.book",
  {},
  (v) => JSON.stringify(v),
  (s) => ({ ...(JSON.parse(s) as Record<string, string>) }),
);

/** O que foi digitado nos campos dos comandos, por dispositivo; some ao fechar o programa. */
export const commandValues = writable<Record<string, Record<string, string>>>({});

export function toggleCollapsed(key: string) {
  collapsed.update((set) => {
    const next = new Set(set);
    if (!next.delete(key)) next.add(key);
    return next;
  });
}

export function newDevice(groupId: string | null = null) {
  deviceEditor.set({ device: null, groupId });
}

export function editDevice(device: Device) {
  deviceEditor.set({ device, groupId: device.groupId });
}
