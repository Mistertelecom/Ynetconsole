// Único ponto do frontend que fala com o backend.
import { Channel, invoke } from "@tauri-apps/api/core";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { openUrl } from "@tauri-apps/plugin-opener";
import { open } from "@tauri-apps/plugin-dialog";

import { tr } from "../i18n";

import type {
  AppInfo,
  CommandError,
  Credential,
  CredentialInput,
  Device,
  DeviceInput,
  Group,
  HistoryEntry,
  ImportSummary,
  Inventory,
  KnownHost,
  SessionAnswer,
  SessionEvent,
  Settings,
} from "./types";

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  loadInventory: () => invoke<Inventory>("load_inventory"),

  createDevice: (input: DeviceInput) => invoke<Device>("device_create", { input }),
  updateDevice: (id: string, input: DeviceInput) => invoke<Device>("device_update", { id, input }),
  deleteDevice: (id: string) => invoke<void>("device_delete", { id }),
  duplicateDevice: (id: string) => invoke<Device>("device_duplicate", { id }),
  moveDevice: (id: string, groupId: string | null) => invoke<void>("device_move", { id, groupId }),
  setFavorite: (id: string, favorite: boolean) =>
    invoke<void>("device_set_favorite", { id, favorite }),

  createGroup: (name: string, parentId: string | null) =>
    invoke<Group>("group_create", { name, parentId }),
  renameGroup: (id: string, name: string) => invoke<void>("group_rename", { id, name }),
  moveGroup: (id: string, parentId: string | null) => invoke<void>("group_move", { id, parentId }),
  deleteGroup: (id: string) => invoke<void>("group_delete", { id }),

  createCredential: (input: CredentialInput) =>
    invoke<Credential>("credential_create", { input }),
  updateCredential: (id: string, input: CredentialInput) =>
    invoke<Credential>("credential_update", { id, input }),
  deleteCredential: (id: string) => invoke<void>("credential_delete", { id }),

  getSettings: () => invoke<Settings>("settings_get"),
  saveSettings: (settings: Settings) => invoke<Settings>("settings_save", { settings }),

  /** Abre a sessão; a saída chega em `onData`, o estado em `onEvent`. */
  openSession(
    deviceId: string,
    cols: number,
    rows: number,
    onData: (bytes: Uint8Array) => void,
    onEvent: (event: SessionEvent) => void,
  ) {
    const data = new Channel<ArrayBuffer>((buffer) => onData(new Uint8Array(buffer)));
    const events = new Channel<SessionEvent>(onEvent);
    return invoke<number>("session_open", { deviceId, cols, rows, onData: data, onEvent: events });
  },
  writeSession: (id: number, bytes: Uint8Array) =>
    invoke<void>("session_input", bytes, { headers: { "x-session-id": String(id) } }),
  resizeSession: (id: number, cols: number, rows: number) =>
    invoke<void>("session_resize", { id, cols, rows }),
  ackSession: (id: number, bytes: number) => invoke<void>("session_ack", { id, bytes }),
  answerSession: (id: number, question: number, answer: SessionAnswer) =>
    invoke<void>("session_answer", { id, question, answer }),
  closeSession: (id: number) => invoke<void>("session_close", { id }),
  closeAllSessions: () => invoke<void>("session_close_all"),

  knownHosts: () => invoke<KnownHost[]>("known_hosts_list"),
  forgetHost: (host: string, port: number) => invoke<void>("known_host_forget", { host, port }),
  history: () => invoke<HistoryEntry[]>("history_list"),
  clearHistory: () => invoke<void>("history_clear"),

  exportData: (format: "json" | "csv") => invoke<string | null>("data_export", { format }),
  importData: () => invoke<ImportSummary | null>("data_import"),
  backupData: () => invoke<string | null>("data_backup"),
  restoreData: () => invoke<boolean>("data_restore"),
  cancelRestore: () => invoke<void>("data_restore_cancel"),
  restartApp: () => invoke<void>("app_restart"),

  copyText: (text: string) => writeText(text),
  pasteText: () => readText(),
  openLink: (url: string) => openUrl(url),

  /** Seletor nativo; devolve só o caminho, o arquivo não é lido aqui. */
  async pickPrivateKey(): Promise<string | null> {
    const picked = await open({ multiple: false, directory: false, title: tr("Chave privada SSH") });
    return typeof picked === "string" ? picked : null;
  },
};

export function asCommandError(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "message" in error && "code" in error) {
    return error as CommandError;
  }
  return {
    code: "internal",
    message: error instanceof Error ? error.message : String(error),
    field: null,
  };
}
