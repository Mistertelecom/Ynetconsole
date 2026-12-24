import { describe, expect, it } from "vitest";

import type { Credential, Device } from "../api/types";
import { commandOf, jumpCandidates, jumpsOf } from "./path";
import { countVendors, vendorOf } from "./vendors";

const make = (id: string, extra: Partial<Device> = {}) =>
  ({
    id,
    name: id,
    host: `${id}.lab`,
    port: 22,
    protocol: "ssh",
    username: "noc",
    credentialId: null,
    jumpDeviceId: null,
    vendor: "",
    model: "",
    ...extra,
  }) as Device;

const gw = make("gw", { port: 2222 });
const core = make("core", { jumpDeviceId: "gw", credentialId: "c" });
const olt = make("olt", { jumpDeviceId: "core", protocol: "telnet", port: 23 });
const devices = [olt, core, gw];
const credentials = [{ id: "c", username: "admin" }] as Credential[];

describe("caminho por saltos", () => {
  it("lista os saltos na ordem da conexão", () => {
    expect(jumpsOf(devices, olt).map((d) => d.id)).toEqual(["gw", "core"]);
    expect(jumpsOf(devices, gw)).toEqual([]);
  });

  it("não trava com ciclo nem com salto que sumiu", () => {
    const a = make("a", { jumpDeviceId: "b" });
    const b = make("b", { jumpDeviceId: "a" });
    expect(jumpsOf([a, b], a).map((d) => d.id)).toEqual(["b"]);
    expect(jumpsOf([], a)).toEqual([]);
  });

  it("só oferece SSH que não dependa do próprio dispositivo", () => {
    expect(jumpCandidates(devices, "gw")).toEqual([]);
    expect(jumpCandidates(devices, null).map((d) => d.id)).toEqual(["core", "gw"]);
  });

  it("monta o comando com -J e passa Telnet pelo último salto", () => {
    const command = (d: Device) => commandOf(d, jumpsOf(devices, d), credentials);
    expect(command(gw)).toBe("ssh -p 2222 -l noc gw.lab");
    expect(command(core)).toBe("ssh -J noc@gw.lab:2222 -p 22 -l admin core.lab");
    expect(command(olt)).toBe("ssh -t -J noc@gw.lab:2222 -p 22 -l admin core.lab telnet olt.lab 23");
  });

  it("deixa fora um usuário que o shell interpretaria", () => {
    const bad = make("x", { username: "a;reboot" });
    expect(commandOf(make("y", { jumpDeviceId: "x" }), [bad], [])).toBe("ssh -J x.lab:22 -p 22 -l noc y.lab");
  });
});

describe("fabricante", () => {
  it("reconhece o texto livre do cadastro", () => {
    const id = (vendor: string, model = "") => vendorOf({ vendor, model }).id;
    expect(id("MikroTik", "CCR2004")).toBe("mikrotik");
    expect(id("Linux", "Ubuntu 24.04")).toBe("ubuntu");
    expect(id("linux")).toBe("linux");
    expect(id("HP")).toBe("hp");
    expect(id("fiberhome_olt")).toBe("fiberhome");
    expect(id("Intelbras")).toBe("intelbras");
    expect(id("ZTE", "C320")).toBe("zte");
    expect(id("V-SOL")).toBe("vsol");
    expect(id("TP-Link")).toBe("tplink");
    expect(id("Windows Server")).toBe("microsoft");
    expect(id("Marca Nova")).toBe("generic");
    expect(id("")).toBe("generic");
  });

  it("conta do maior para o menor, com os sem fabricante no fim", () => {
    const list = ["", "", "", "Cisco", "MikroTik", "mikrotik"].map((vendor, n) => make(String(n), { vendor }));
    expect(countVendors(list).map((v) => [v.key, v.count])).toEqual([
      ["mikrotik", 2],
      ["cisco", 1],
      ["", 3],
    ]);
  });
});
