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
}

export interface AppInfo {
  version: string;
  dataDir: string;
  logDir: string;
  vault: string | null;
  startupError: string | null;
}

export interface CommandError {
  code: "validation" | "not_found" | "conflict" | "vault" | "database" | "startup" | "internal";
  message: string;
  field: string | null;
}
