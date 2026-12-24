import { describe, expect, it } from "vitest";

import { findHighlights } from "./highlight";

const marks = (line: string) =>
  findHighlights(line).map((h) => `${h.kind}:${line.slice(h.start, h.start + h.length)}`);

describe("findHighlights", () => {
  it("marca interface, estado, velocidade e endereço", () => {
    expect(marks("GigabitEthernet0/0/1 is up, 10.0.0.1/30, 1000 Mbps")).toEqual([
      "interface:GigabitEthernet0/0/1",
      "good:up",
      "ip:10.0.0.1/30",
      "measure:1000 Mbps",
    ]);
    expect(marks("ether1-uplink down  rx -23.5 dBm")).toEqual([
      "interface:ether1-uplink",
      "bad:down",
      "measure:-23.5 dBm",
    ]);
  });

  it("reconhece os prompts dos fabricantes", () => {
    for (const prompt of [
      "<HUAWEI-NE8000>",
      "[~NE8000]",
      "[admin@MikroTik] >",
      "root@srv:~#",
      "Router(config-if)#",
      "lab>",
    ]) {
      expect(marks(`${prompt} show version`)[0]).toBe(`prompt:${prompt}`);
    }
  });

  it("marca MAC nos três formatos e IPv6", () => {
    expect(marks("aa:bb:cc:00:11:22 0011-2233-4455 0011.2233.4455 2001:db8::1/64")).toEqual([
      "mac:aa:bb:cc:00:11:22",
      "mac:0011-2233-4455",
      "mac:0011.2233.4455",
      "ip:2001:db8::1/64",
    ]);
  });

  it("não inventa marca dentro de palavras, versões ou horas", () => {
    expect(marks("uptime 12:30:45 supdown 1.2.3.4.5 backup-ok no shutdown")).toEqual([]);
  });

  it("não trata o paginador e a legenda do RouterOS como estado", () => {
    expect(marks("-- [Q quit|D dump|up|down]")).toEqual([]);
    expect(marks("Flags: X - DISABLED, I - INVALID; D - DYNAMIC; S - SLAVE")).toEqual([]);
  });

  it("ignora linha gigante", () => {
    expect(findHighlights("up ".repeat(1000))).toEqual([]);
  });
});
