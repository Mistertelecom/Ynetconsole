// Regras do terminal que não dependem de tela.

/** Estado de uma aba. */
export type TabState = "connecting" | "connected" | "reconnecting" | "closed";

export const STATE_LABELS: Record<TabState, string> = {
  connecting: "Conectando",
  connected: "Conectado",
  reconnecting: "Reconectando",
  closed: "Desconectado",
};

/** Colar uma quebra de linha executa comandos sem chance de revisar. */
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
