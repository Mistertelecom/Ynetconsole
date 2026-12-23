// Perguntas modais e menu de contexto, chamados de qualquer lugar.
import { writable } from "svelte/store";

export interface PromptRequest {
  title: string;
  message?: string;
  /** Texto mostrado como está, linha a linha. */
  detail?: string;
  confirmLabel: string;
  danger?: boolean;
  /** Presente quando há um campo de texto. */
  input?: { label: string; value: string; maxLength: number };
  resolve: (value: string | null) => void;
}

export const prompt = writable<PromptRequest | null>(null);

function ask(request: Omit<PromptRequest, "resolve">): Promise<string | null> {
  return new Promise((resolve) => prompt.set({ ...request, resolve }));
}

export async function askConfirm(request: {
  title: string;
  message: string;
  detail?: string;
  confirmLabel: string;
  danger?: boolean;
}): Promise<boolean> {
  return (await ask(request)) !== null;
}

export function askText(request: {
  title: string;
  label: string;
  value?: string;
  confirmLabel: string;
  maxLength: number;
}): Promise<string | null> {
  const { label, value = "", maxLength, ...rest } = request;
  return ask({ ...rest, input: { label, value, maxLength } });
}

export interface MenuItem {
  label: string;
  run: () => void;
  danger?: boolean;
  separator?: boolean;
}

export const contextMenu = writable<{ x: number; y: number; items: MenuItem[] } | null>(null);

export function openMenu(event: MouseEvent, items: MenuItem[]) {
  event.preventDefault();
  event.stopPropagation();
  let { clientX: x, clientY: y } = event;
  // Aberto pelo teclado: ancora no elemento.
  if (x === 0 && y === 0 && event.currentTarget instanceof HTMLElement) {
    const rect = event.currentTarget.getBoundingClientRect();
    x = rect.left + 24;
    y = rect.bottom;
  }
  contextMenu.set({ x, y, items });
}
