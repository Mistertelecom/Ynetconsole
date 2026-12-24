import type { Credential, Device, DeviceInput, Settings } from "../api/types";

/** Estado do formulário: texto onde o usuário digita, convertido só no envio. */
export interface DeviceDraft {
  name: string;
  host: string;
  port: number | null;
  protocol: DeviceInput["protocol"];
  groupId: string;
  credentialId: string;
  username: string;
  authMethod: DeviceInput["authMethod"];
  privateKeyPath: string;
  password: string;
  clearPassword: boolean;
  vendor: string;
  model: string;
  tags: string;
  color: string;
  description: string;
  connectTimeoutSecs: number | null;
  keepaliveSecs: number | null;
  hostKeyPolicy: DeviceInput["hostKeyPolicy"];
  terminalType: string;
  charset: string;
  legacySsh: boolean;
  jumpDeviceId: string;
}

export const DEFAULT_PORTS = { ssh: 22, telnet: 23 } as const;

export function createDraft(
  device: Device | null,
  groupId: string | null,
  settings: Settings,
  credentials: readonly Credential[],
): DeviceDraft {
  if (!device) {
    return {
      name: "",
      host: "",
      port: DEFAULT_PORTS.ssh,
      protocol: "ssh",
      groupId: groupId ?? "",
      credentialId: "",
      username: settings.defaultUsername,
      authMethod: "password",
      privateKeyPath: "",
      password: "",
      clearPassword: false,
      vendor: "",
      model: "",
      tags: "",
      color: "",
      description: "",
      connectTimeoutSecs: settings.defaultConnectTimeoutSecs,
      keepaliveSecs: settings.defaultKeepaliveSecs,
      hostKeyPolicy: "ask",
      terminalType: "xterm-256color",
      charset: "utf-8",
      legacySsh: false,
      jumpDeviceId: "",
    };
  }
  const credential = credentials.find((c) => c.id === device.credentialId);
  return {
    ...device,
    groupId: device.groupId ?? "",
    credentialId: credential?.id ?? "",
    privateKeyPath: device.privateKeyPath ?? "",
    password: "",
    clearPassword: false,
    tags: device.tags.join(", "),
    color: device.color ?? "",
    jumpDeviceId: device.jumpDeviceId ?? "",
  };
}

export function toInput(draft: DeviceDraft): DeviceInput {
  const own = draft.credentialId === "";
  return {
    name: draft.name,
    host: draft.host,
    // Campo vazio vira 0, que o backend recusa com a mensagem do campo.
    port: Math.max(0, Math.trunc(draft.port ?? 0)),
    protocol: draft.protocol,
    groupId: draft.groupId || null,
    credentialId: draft.credentialId || null,
    username: draft.username,
    authMethod: draft.protocol === "telnet" && own ? "password" : draft.authMethod,
    privateKeyPath: draft.privateKeyPath || null,
    password: draft.password || null,
    clearPassword: draft.clearPassword,
    vendor: draft.vendor,
    model: draft.model,
    tags: draft.tags.split(",").map((t) => t.trim()).filter(Boolean),
    color: draft.color || null,
    description: draft.description,
    connectTimeoutSecs: Math.max(0, Math.trunc(draft.connectTimeoutSecs ?? 0)),
    keepaliveSecs: Math.max(0, Math.trunc(draft.keepaliveSecs ?? 0)),
    hostKeyPolicy: draft.hostKeyPolicy,
    terminalType: draft.terminalType,
    charset: draft.charset,
    legacySsh: draft.protocol === "ssh" && draft.legacySsh,
    jumpDeviceId: draft.jumpDeviceId || null,
  };
}
