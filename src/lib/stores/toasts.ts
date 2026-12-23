import { writable } from "svelte/store";

export interface Toast {
  id: number;
  kind: "ok" | "error";
  message: string;
}

export const toasts = writable<Toast[]>([]);

let nextId = 0;

export function dismiss(id: number) {
  toasts.update((list) => list.filter((t) => t.id !== id));
}

export function notify(message: string, kind: Toast["kind"] = "ok") {
  const id = ++nextId;
  toasts.update((list) => [...list.slice(-3), { id, kind, message }]);
  setTimeout(() => dismiss(id), kind === "error" ? 9000 : 3500);
}
