// Abas abertas. O terminal de cada uma vive aqui, fora dos componentes.
import { derived, get, writable } from "svelte/store";

import type { Device, SessionAnswer, SessionEvent } from "../api/types";
import { insert, leaves, resize, without, type Layout, type Side } from "../domain/layout";
import { cycle, reorder, type TabState } from "../domain/terminal";
import { tr } from "../i18n";
import { pick } from "../i18n/plural";
import { TerminalSession } from "../terminal/session";
import { askConfirm } from "./dialogs";
import { inventory, settings } from "./inventory";
import { view } from "./ui";

export interface Tab {
  key: number;
  deviceId: string;
  title: string;
  protocol: Device["protocol"];
  state: TabState;
  message: string;
  failed: boolean;
  unread: boolean;
  searching: boolean;
  /** Desde quando a conexão atual está no ar; `null` fora dela. */
  connectedAt: number | null;
}

export type QuestionEvent = Extract<SessionEvent, { type: "hostKey" | "input" }>;

export const tabs = writable<Tab[]>([]);
/** Dispositivos com sessão no ar ou a caminho; conectado vale mais. */
export const liveDevices = derived(tabs, (list) => {
  const live = new Map<string, Exclude<TabState, "closed">>();
  for (const tab of list) {
    if (tab.state !== "closed" && live.get(tab.deviceId) !== "connected") live.set(tab.deviceId, tab.state);
  }
  return live;
});
export const activeTab = writable<number | null>(null);
/** Telas: cada aba está em exatamente uma, sozinha ou dividindo o espaço com outras. */
export const layouts = writable<Layout[]>([]);
/** A tela em exibição: a que tem a aba ativa. */
export const currentLayout = derived([layouts, activeTab], ([list, active]) =>
  active === null ? null : (list.find((l) => leaves(l).includes(active)) ?? null),
);
/** Abas à vista agora. */
export const visibleTabs = derived(currentLayout, (layout) => new Set(layout === null ? [] : leaves(layout)));

/** Onde abrir: do lado `side` da aba `target`. */
export interface Place {
  target: number;
  side: Side;
}
/** Perguntas pendentes, uma na tela de cada vez. */
export const questions = writable<{ key: number; event: QuestionEvent }[]>([]);

const sessions = new Map<number, TerminalSession>();
let nextKey = 0;

export const sessionOf = (key: number) => sessions.get(key);

function patch(key: number, changes: Partial<Tab>) {
  tabs.update((list) => list.map((t) => (t.key === key ? { ...t, ...changes } : t)));
}

function dropQuestions(key: number) {
  questions.update((list) => list.filter((q) => q.key !== key));
}

function onEvent(key: number, event: SessionEvent) {
  switch (event.type) {
    case "hostKey":
    case "input":
      questions.update((list) => [...list, { key, event }]);
      activate(key);
      return;
    case "connecting":
      patch(key, { state: "connecting", message: "", failed: false, connectedAt: null });
      break;
    case "connected":
      patch(key, { state: "connected", message: "", connectedAt: Date.now() });
      break;
    case "reconnecting":
      patch(key, {
        state: "reconnecting",
        connectedAt: null,
        message: tr("{reason}. Tentativa {attempt} em {delay} s", {
          reason: event.reason,
          attempt: event.attempt,
          delay: event.delaySecs,
        }),
        failed: true,
      });
      break;
    case "closed":
      patch(key, { state: "closed", message: event.message, failed: event.failed, connectedAt: null });
      break;
  }
  dropQuestions(key);
}

/** Tira a aba da tela em que está e devolve o resto. */
const removed = (list: readonly Layout[], key: number) =>
  list.map((l) => without(l, key)).filter((l): l is Layout => l !== null);

/** Põe a aba na tela de `place`, ou numa só dela. */
function arrange(key: number, place?: Place) {
  layouts.update((list) => {
    const rest = removed(list, key);
    if (!place || place.target === key) return [...rest, key];
    return rest.map((l) => insert(l, place.target, key, place.side));
  });
}

/** Abre uma aba nova; o mesmo dispositivo pode ter várias. */
export function connect(device: Device, place?: Place) {
  const key = ++nextKey;
  const session = new TerminalSession(device.id, get(settings), {
    event: (event) => onEvent(key, event),
    output: () => {
      if (!get(visibleTabs).has(key)) {
        const tab = get(tabs).find((t) => t.key === key);
        if (tab && !tab.unread) patch(key, { unread: true });
      }
    },
    search: () => openSearch(key),
  });
  sessions.set(key, session);
  // A aba pode ter fechado enquanto o equipamento era arrastado.
  const beside = place && get(tabs).some((t) => t.key === place.target) ? place : undefined;
  arrange(key, beside);
  const tab: Tab = {
    key,
    deviceId: device.id,
    title: device.name,
    protocol: device.protocol,
    state: "connecting",
    message: "",
    failed: false,
    unread: false,
    searching: false,
    connectedAt: null,
  };
  tabs.update((list) => {
    // Na barra, fica junto da aba com que divide a tela.
    const at = beside ? list.findIndex((t) => t.key === beside.target) + 1 : list.length;
    return [...list.slice(0, at), tab, ...list.slice(at)];
  });
  view.set("terminal");
  activate(key);
}

export function activate(key: number) {
  activeTab.set(key);
  // Tudo o que está na mesma tela passou a ser visto.
  const seen = get(visibleTabs);
  if (get(tabs).some((t) => t.unread && seen.has(t.key))) {
    tabs.update((list) => list.map((t) => (t.unread && seen.has(t.key) ? { ...t, unread: false } : t)));
  }
}

/** Leva uma aba já aberta para o lado de outra. A conexão não muda. */
export function placeTab(key: number, place: Place) {
  if (key === place.target) return;
  arrange(key, place);
  activate(key);
}

/** Tira a aba da divisão e a deixa sozinha na tela. */
export function detachTab(key: number) {
  arrange(key);
  activate(key);
  sessions.get(key)?.focus();
}

export function resizeSplit(path: string, ratio: number) {
  const current = get(currentLayout);
  layouts.update((list) => list.map((l) => (l === current ? resize(l, path, ratio) : l)));
}

export const closeSearch = (key: number) => {
  patch(key, { searching: false });
  sessions.get(key)?.focus();
};

export function reconnect(key: number) {
  void sessions.get(key)?.connect();
  sessions.get(key)?.focus();
}

export function answer(key: number, question: number, reply: SessionAnswer) {
  dropQuestions(key);
  void sessions.get(key)?.answer(question, reply);
  // O diálogo devolve o teclado a quem o tinha antes, que pode ser outra janela.
  requestAnimationFrame(() => {
    if (get(activeTab) === key && !document.querySelector("dialog[open]")) sessions.get(key)?.focus();
  });
}

function remove(key: number) {
  const list = get(tabs);
  const index = list.findIndex((t) => t.key === key);
  if (index < 0) return;
  dropQuestions(key);
  sessions.get(key)?.dispose();
  sessions.delete(key);
  const rest = list.filter((t) => t.key !== key);
  // Fechada uma janela da divisão, o foco vai para outra da mesma tela.
  const mate = [...get(visibleTabs)].find((k) => k !== key);
  layouts.update((all) => removed(all, key));
  tabs.set(rest);
  if (get(activeTab) === key) {
    const next = mate ?? rest[Math.min(index, rest.length - 1)]?.key;
    if (next !== undefined) activate(next);
    else {
      activeTab.set(null);
      view.set("devices");
    }
  }
}

export async function closeTab(key: number) {
  const tab = get(tabs).find((t) => t.key === key);
  if (!tab) return;
  if (tab.state === "connected") {
    const confirmed = await askConfirm({
      title: tr("Fechar sessão"),
      message: tr('A conexão com "{name}" está ativa e será encerrada.', { name: tab.title }),
      confirmLabel: tr("Fechar sessão"),
      danger: true,
    });
    if (!confirmed) return;
  }
  remove(key);
}

export async function closeOthers(key: number) {
  const others = get(tabs).filter((t) => t.key !== key);
  const active = others.filter((t) => t.state === "connected").length;
  if (active > 0) {
    const confirmed = await askConfirm({
      title: tr("Fechar as outras abas"),
      message: tr(pick(active, "{n} sessão ativa será encerrada.", "{n} sessões ativas serão encerradas."), {
        n: active,
      }),
      confirmLabel: tr("Fechar"),
      danger: true,
    });
    if (!confirmed) return;
  }
  activate(key);
  for (const tab of others) remove(tab.key);
}

export function duplicateTab(key: number) {
  const tab = get(tabs).find((t) => t.key === key);
  const device = get(inventory).devices.find((d) => d.id === tab?.deviceId);
  if (device) connect(device);
}

export function moveTab(fromKey: number, toKey: number) {
  tabs.update((list) =>
    reorder(
      list,
      list.findIndex((t) => t.key === fromKey),
      list.findIndex((t) => t.key === toKey),
    ),
  );
}

export function openSearch(key: number) {
  patch(key, { searching: true });
}

export function stepTab(step: number) {
  const next = cycle(
    get(tabs).map((t) => t.key),
    get(activeTab),
    step,
  );
  if (next !== null) activate(next);
}

settings.subscribe((value) => {
  for (const session of sessions.values()) session.apply(value);
});
