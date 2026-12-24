import { describe, expect, it } from "vitest";

import type { Device, Group } from "../api/types";
import { buildRows, filterDevices, groupPath, subtreeIds, type TreeOptions } from "./tree";

const groups: Group[] = [
  { id: "c", parentId: null, name: "Clientes" },
  { id: "n", parentId: "c", name: "POP Norte" },
  { id: "v", parentId: null, name: "Vazio" },
];

function device(id: string, extra: Partial<Device> = {}): Device {
  return {
    id,
    groupId: null,
    credentialId: null,
    name: id,
    host: "192.0.2.1",
    port: 22,
    protocol: "ssh",
    username: "",
    authMethod: "password",
    privateKeyPath: null,
    hasSecret: false,
    description: "",
    vendor: "",
    model: "",
    tags: [],
    color: null,
    connectTimeoutSecs: 15,
    keepaliveSecs: 30,
    hostKeyPolicy: "ask",
    terminalType: "xterm-256color",
    charset: "utf-8",
    legacySsh: false,
    jumpDeviceId: null,
    favorite: false,
    createdAt: 0,
    updatedAt: 0,
    ...extra,
  };
}

const devices = [
  device("olt-10", { groupId: "n", vendor: "Parks", tags: ["gpon"] }),
  device("olt-2", { groupId: "n", vendor: "Huawei", tags: ["gpon", "borda"], favorite: true }),
  device("rb-solta", { host: "10.9.9.9", protocol: "telnet", port: 23 }),
];

const options = (extra: Partial<TreeOptions> = {}): TreeOptions => ({
  groupBy: "folder",
  query: "",
  collapsed: new Set(),
  onlyFavorites: false,
  ...extra,
});

const labels = (rows: ReturnType<typeof buildRows>) =>
  rows.map((r) => `${"  ".repeat(r.depth)}${r.kind === "group" ? `[${r.name} ${r.count}]` : r.device.name}`);

describe("árvore", () => {
  it("ordena números naturalmente e mostra grupos vazios", () => {
    expect(labels(buildRows(groups, devices, options()))).toEqual([
      "[Clientes 2]",
      "  [POP Norte 2]",
      "    olt-2",
      "    olt-10",
      "[Vazio 0]",
      "rb-solta",
    ]);
  });

  it("recolhe um grupo, mas a busca abre tudo e esconde o que não casa", () => {
    const collapsed = new Set(["c"]);
    expect(labels(buildRows(groups, devices, options({ collapsed })))).toEqual([
      "[Clientes 2]",
      "[Vazio 0]",
      "rb-solta",
    ]);
    expect(labels(buildRows(groups, devices, options({ collapsed, query: "huawei" })))).toEqual([
      "[Clientes 1]",
      "  [POP Norte 1]",
      "    olt-2",
    ]);
  });

  it("filtra favoritos", () => {
    const rows = buildRows(groups, devices, options({ onlyFavorites: true }));
    expect(labels(rows).at(-1)).toBe("    olt-2");
  });

  it("agrupa por tag, repetindo quem tem mais de uma, com chaves únicas", () => {
    const rows = buildRows(groups, devices, options({ groupBy: "tag" }));
    expect(labels(rows)).toEqual([
      "[borda 1]",
      "  olt-2",
      "[gpon 2]",
      "  olt-2",
      "  olt-10",
      "[Sem tag 1]",
      "  rb-solta",
    ]);
    expect(new Set(rows.map((r) => r.key)).size).toBe(rows.length);
  });
});

describe("busca", () => {
  it("casa nome, endereço, porta e caminho do grupo, sem acento", () => {
    const names = (query: string) => filterDevices(devices, groups, query).map((d) => d.name);
    expect(names("10.9.9.9:23")).toEqual(["rb-solta"]);
    expect(names("clientes norte")).toEqual(["olt-10", "olt-2"]);
    expect(names("PÓP gpon borda")).toEqual(["olt-2"]);
    expect(names("inexistente")).toEqual([]);
  });

  it("monta caminho e subárvore", () => {
    expect(groupPath(groups, "n")).toEqual(["Clientes", "POP Norte"]);
    expect([...subtreeIds(groups, "c")].sort()).toEqual(["c", "n"]);
  });
});
