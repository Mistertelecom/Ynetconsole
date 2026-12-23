import { get } from "svelte/store";
import { afterEach, describe, expect, it } from "vitest";

import { en } from "./en";
import { language, localeTag, t, tr, translate, type Key } from "./index";
import { pick } from "./plural";

const params = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

afterEach(() => language.set("pt"));

describe("translate", () => {
  it("devolve o próprio texto em português, com os parâmetros no lugar", () => {
    expect(translate("pt", "Salvar")).toBe("Salvar");
    expect(translate("pt", "{n} dispositivos", { n: 3 })).toBe("3 dispositivos");
  });

  it("traduz para o inglês e interpola", () => {
    expect(translate("en", "Salvar")).toBe("Save");
    expect(translate("en", "{n} dispositivos", { n: 3 })).toBe("3 devices");
    expect(translate("en", "Editar {name}", { name: "core-01" })).toBe("Edit core-01");
  });

  it("mantém o marcador quando falta o parâmetro", () => {
    expect(translate("en", "{n} grupos", {})).toBe("{n} groups");
  });

  it("troca na hora com o idioma: store, tr e localeTag", () => {
    expect(get(t)("Cancelar")).toBe("Cancelar");
    expect(tr("Cancelar")).toBe("Cancelar");
    expect(get(localeTag)).toBe("pt-BR");
    language.set("en");
    expect(get(t)("Cancelar")).toBe("Cancel");
    expect(tr("Cancelar")).toBe("Cancel");
    expect(get(localeTag)).toBe("en-US");
  });

  it("escolhe singular e plural nos dois idiomas", () => {
    for (const [lang, one, many] of [
      ["pt", "1 dispositivo", "2 dispositivos"],
      ["en", "1 device", "2 devices"],
    ] as const) {
      const text = (n: number) => translate(lang, pick(n, "{n} dispositivo", "{n} dispositivos"), { n });
      expect(text(1)).toBe(one);
      expect(text(2)).toBe(many);
      expect(text(0)).toBe(lang === "pt" ? "0 dispositivos" : "0 devices");
    }
  });
});

describe("dicionário inglês", () => {
  const entries = Object.entries(en) as [Key, string][];

  it("não tem tradução vazia", () => {
    for (const [key, value] of entries) expect(value.trim(), key).not.toBe("");
  });

  it("todo {parâmetro} da chave aparece na tradução, e só eles", () => {
    for (const [key, value] of entries) expect(params(value), key).toEqual(params(key));
  });
});
