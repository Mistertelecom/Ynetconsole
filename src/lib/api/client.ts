// Único ponto do frontend que fala com o backend.
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

import type {
  AppInfo,
  CommandError,
  Credential,
  CredentialInput,
  Device,
  DeviceInput,
  Group,
  Inventory,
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

  /** Seletor nativo; devolve só o caminho, o arquivo não é lido aqui. */
  async pickPrivateKey(): Promise<string | null> {
    const picked = await open({ multiple: false, directory: false, title: "Chave privada SSH" });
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
