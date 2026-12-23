// Português e inglês. A chave é o próprio texto em português, e o dicionário
// inglês é tipado: chamar `t` com um texto sem tradução não compila.
import { derived, get, writable } from "svelte/store";

import { en } from "./en";

export type Key = keyof typeof en;
export type Language = "pt" | "en";
export type Params = Record<string, string | number>;

export const language = writable<Language>("pt");

export function translate(lang: Language, key: Key, params?: Params): string {
  const text: string = lang === "en" ? en[key] : key;
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => String(params[name] ?? whole));
}

/** Nos componentes: `{$t("Salvar")}`. Muda na hora ao trocar o idioma. */
export const t = derived(language, (lang) => (key: Key, params?: Params) => translate(lang, key, params));

/** Fora dos componentes, para texto produzido no momento (avisos, diálogos). */
export const tr = (key: Key, params?: Params) => translate(get(language), key, params);

/** Para `Intl.DateTimeFormat` e `Intl.Collator`. */
export const localeTag = derived(language, (lang) => (lang === "en" ? "en-US" : "pt-BR"));
