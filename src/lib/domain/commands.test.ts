import { describe, expect, it } from "vitest";

import { BOOKS, bookOf, fill, parts } from "./commands";

const id = (vendor: string, model = "") => bookOf({ vendor, model })?.id;

describe("livro de comandos", () => {
  it("acha o livro pelo fabricante e pelo modelo", () => {
    expect(id("Cisco", "NX-OS")).toBe("cisco-nxos");
    expect(id("Cisco", "IOS-XE")).toBe("cisco-iosxe");
    expect(id("Cisco")).toBe("cisco-iosxe");
    expect(id("MikroTik", "CCR2004")).toBe("mikrotik");
    expect(id("Huawei", "VRP")).toBe("huawei-vrp");
    expect(id("Parks")).toBe("parks");
    expect(id("FiberHome")).toBe("fiberhome");
    expect(id("Proxmox")).toBe("proxmox");
  });

  it("não inventa livro para quem não conhece", () => {
    expect(id("")).toBeUndefined();
    expect(id("Microsoft", "Windows")).toBeUndefined();
    expect(id("Huawei", "MA5800 OLT")).toBeUndefined();
    expect(bookOf(undefined)).toBeUndefined();
  });

  it("separa a parte que muda", () => {
    expect(parts("show ip route {ip=8.8.8.8}")).toEqual([
      { text: "show ip route " },
      { variable: "ip", example: "8.8.8.8" },
    ]);
  });

  it("preenche com o digitado e, sem ele, com o exemplo", () => {
    const text = "show interface {interface=ethernet1/3} | include rate|errors";
    expect(fill(text, {})).toBe("show interface ethernet1/3 | include rate|errors");
    expect(fill(text, { interface: "  " })).toBe("show interface ethernet1/3 | include rate|errors");
    expect(fill(text, { interface: " ethernet1/7 " })).toBe("show interface ethernet1/7 | include rate|errors");
  });

  it("todo comando sai completo, numa linha e sem repetir", () => {
    for (const book of BOOKS) {
      const all = book.sections.flatMap((s) => s.commands.map((c) => fill(c.text, {})));
      expect(new Set(all).size, book.id).toBe(all.length);
      for (const command of all) expect(command, book.id).not.toMatch(/[{}\r\n]/);
    }
  });

  it("a mesma variável tem o mesmo exemplo no livro inteiro", () => {
    for (const book of BOOKS) {
      const seen = new Map<string, string>();
      for (const part of book.sections.flatMap((s) => s.commands).flatMap((c) => parts(c.text))) {
        if ("text" in part) continue;
        expect(seen.get(part.variable) ?? part.example, `${book.id} ${part.variable}`).toBe(part.example);
        seen.set(part.variable, part.example);
      }
    }
  });
});
