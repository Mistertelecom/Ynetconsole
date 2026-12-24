// Espelho dos tipos de `ynetconsole-core` como chegam pelo IPC.

export type Protocol = "ssh" | "telnet";
export type AuthMethod = "password" | "private_key";
export type HostKeyPolicy = "ask" | "strict";

export interface Group {
  id: string;
  parentId: string | null;
  name: string;
}

export interface Device {
  id: string;
  groupId: string | null;
  credentialId: string | null;
  name: string;
  host: string;
  port: number;
  protocol: Protocol;
  username: string;
  authMethod: AuthMethod;
  privateKeyPath: string | null;
  hasSecret: boolean;
  description: string;
  vendor: string;
  model: string;
  tags: string[];
  color: string | null;
  connectTimeoutSecs: number;
  keepaliveSecs: number;
  hostKeyPolicy: HostKeyPolicy;
  terminalType: string;
  charset: string;
  /** Aceita algoritmos SSH antigos neste dispositivo. */
  legacySsh: boolean;
  /** Dispositivo SSH por dentro do qual este é alcançado. */
  jumpDeviceId: string | null;
  favorite: boolean;
  createdAt: number;
  updatedAt: number;
}

export type DeviceInput = Omit<
  Device,
  "id" | "hasSecret" | "favorite" | "createdAt" | "updatedAt"
> & {
  /** `null` mantém a senha que já está no cofre. */
  password: string | null;
  clearPassword: boolean;
};

export interface Credential {
  id: string;
  name: string;
  username: string;
  authMethod: AuthMethod;
  privateKeyPath: string | null;
  hasSecret: boolean;
  deviceCount: number;
}

export interface CredentialInput {
  name: string;
  username: string;
  authMethod: AuthMethod;
  privateKeyPath: string | null;
  password: string | null;
  clearPassword: boolean;
}

export interface Inventory {
  groups: Group[];
  devices: Device[];
  credentials: Credential[];
}

export interface Settings {
  defaultUsername: string;
  defaultConnectTimeoutSecs: number;
  defaultKeepaliveSecs: number;
  terminalFontSize: number;
  scrollbackLines: number;
  autoReconnect: boolean;
  confirmMultilinePaste: boolean;
  copyOnSelect: boolean;
  highlightOutput: boolean;
  language: "auto" | "pt" | "en";
}

export interface AppInfo {
  systemLanguage: "pt" | "en";
  version: string;
  dataDir: string;
  logDir: string;
  vault: string | null;
  startupError: string | null;
  restoreNotice: { failed: boolean; message: string } | null;
  restorePending: boolean;
}

export interface CommandError {
  code: "validation" | "not_found" | "conflict" | "vault" | "database" | "startup" | "invalid" | "gone" | "internal";
  message: string;
  field: string | null;
}

export interface KnownHost {
  host: string;
  port: number;
  algorithm: string;
  publicKey: string;
  fingerprint: string;
  createdAt: number;
}

export interface HistoryEntry {
  id: number;
  deviceId: string | null;
  deviceName: string;
  host: string;
  port: number;
  protocol: Protocol;
  startedAt: number;
  connectedAt: number | null;
  endedAt: number | null;
  outcome: "closed" | "dropped" | "auth_failed" | "failed" | null;
  errorMessage: string | null;
}

export interface ImportSummary {
  groups: number;
  credentials: number;
  devices: number;
  skipped: number;
  errors: string[];
}

export type SessionEvent =
  | { type: "connecting" }
  | { type: "connected" }
  | {
      type: "hostKey";
      question: number;
      host: string;
      port: number;
      algorithm: string;
      fingerprint: string;
    }
  | {
      type: "input";
      question: number;
      title: string;
      instructions: string;
      prompts: { label: string; echo: boolean }[];
    }
  | { type: "reconnecting"; attempt: number; delaySecs: number; reason: string }
  | { type: "closed"; message: string; failed: boolean };

export type SessionAnswer =
  | { kind: "hostKey"; trust: boolean }
  | { kind: "input"; values: string[] | null };
