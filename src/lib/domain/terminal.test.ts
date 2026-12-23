import { describe, expect, it } from "vitest";

import { cycle, formatDuration, isMultiline, isWebLink, lineCount, reorder } from "./terminal";

describe("formatDuration", () => {
  it("mostra horas só quando passa de uma", () => {
    expect(formatDuration(247_000)).toBe("04:07");
    expect(formatDuration(7_447_000)).toBe("2:04:07");
  });
});

describe("colar no terminal", () => {
  it("pede confirmação quando algo seria executado", () => {
    expect(isMultiline("show version")).toBe(false);
    expect(isMultiline("show version\n")).toBe(true);
    expect(isMultiline("conf t\r\nshutdown")).toBe(true);
    expect(lineCount("a\r\nb\n")).toBe(2);
  });
});

describe("links da saída", () => {
  it("abre só http e https", () => {
    expect(isWebLink("https://exemplo.com/a")).toBe(true);
    expect(isWebLink("file:///etc/passwd")).toBe(false);
    expect(isWebLink("javascript:alert(1)")).toBe(false);
    expect(isWebLink("isto não é url")).toBe(false);
  });
});

describe("abas", () => {
  it("reordena sem perder itens", () => {
    expect(reorder([1, 2, 3], 0, 2)).toEqual([2, 3, 1]);
    expect(reorder([1, 2, 3], 0, 9)).toEqual([1, 2, 3]);
  });

  it("alterna dando a volta", () => {
    expect(cycle([4, 5, 6], 6, 1)).toBe(4);
    expect(cycle([4, 5, 6], 4, -1)).toBe(6);
    expect(cycle([], null, 1)).toBeNull();
  });
});
