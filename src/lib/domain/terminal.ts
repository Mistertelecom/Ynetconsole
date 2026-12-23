// Regras do terminal que não dependem de tela.
import type { Key } from "../i18n";

/** Estado de uma aba. */
export type TabState = "connecting" | "connected" | "reconnecting" | "closed";

export const STATE_LABELS: Record<TabState, Key> = {
  connecting: "Conectando",
  connected: "Conectado",
  reconnecting: "Reconectando",
  closed: "Desconectado",
};

/** Colar uma quebra de linha executa comandos sem chance de revisar. */
/** Tempo de conexão: `04:07` ou `2:04:07`. */
export function formatDuration(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const two = (n: number) => String(n).padStart(2, "0");
  const hours = Math.floor(total / 3600);
  const rest = `${two(Math.floor(total / 60) % 60)}:${two(total % 60)}`;
  return hours > 0 ? `${hours}:${rest}` : rest;
}

export function isMultiline(text: string): boolean {
  return /[\r\n]/.test(text);
}

export function lineCount(text: string): number {
  return text.replace(/(\r\n|\r|\n)$/, "").split(/\r\n|\r|\n/).length;
}

/** Só endereços de navegação comuns podem ser abertos a partir da saída. */
export function isWebLink(uri: string): boolean {
  try {
    const { protocol } = new URL(uri);
    return protocol === "http:" || protocol === "https:";
  } catch {
    return false;
  }
}

/** Move o item de `from` para a posição de `to`. */
export function reorder<T>(items: readonly T[], from: number, to: number): T[] {
  const next = [...items];
  if (from < 0 || from >= next.length || to < 0 || to >= next.length) return next;
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved as T);
  return next;
}

/** Aba vizinha, dando a volta. `step` é 1 ou -1. */
export function cycle(keys: readonly number[], current: number | null, step: number): number | null {
  if (keys.length === 0) return null;
  const index = current === null ? -1 : keys.indexOf(current);
  return keys[(index + step + keys.length) % keys.length] ?? null;
}
