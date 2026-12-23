// Ações sobre dispositivos e grupos, iguais na árvore, na tabela e no detalhe.
import { get } from "svelte/store";

import { api } from "./api/client";
import type { Device, Group } from "./api/types";
import { askConfirm, askText, type MenuItem } from "./stores/dialogs";
import { inventory, mutate } from "./stores/inventory";
import { connect } from "./stores/sessions";
import { editDevice, newDevice, selection } from "./stores/ui";

export function toggleFavorite(device: Device) {
  return mutate(() => api.setFavorite(device.id, !device.favorite));
}

export function duplicate(device: Device) {
  return mutate(async () => {
    const copy = await api.duplicateDevice(device.id);
    selection.set({ kind: "device", id: copy.id });
  }, "Dispositivo duplicado");
}

export async function removeDevice(device: Device) {
  const confirmed = await askConfirm({
    title: "Excluir dispositivo",
    message: `"${device.name}" (${device.host}) será excluído${
      device.hasSecret ? ", junto com a senha guardada no cofre" : ""
    }.`,
    confirmLabel: "Excluir",
    danger: true,
  });
  if (!confirmed) return;
  if (await mutate(() => api.deleteDevice(device.id), "Dispositivo excluído")) {
    selection.set({ kind: "none" });
  }
}

export async function createGroup(parent: Group | null) {
  const name = await askText({
    title: parent ? `Novo subgrupo em "${parent.name}"` : "Novo grupo",
    label: "Nome do grupo",
    confirmLabel: "Criar",
    maxLength: 64,
  });
  if (name === null) return;
  await mutate(async () => {
    const group = await api.createGroup(name, parent?.id ?? null);
    selection.set({ kind: "group", id: group.id });
  });
}

export async function renameGroup(group: Group) {
  const name = await askText({
    title: "Renomear grupo",
    label: "Nome do grupo",
    value: group.name,
    confirmLabel: "Renomear",
    maxLength: 64,
  });
  if (name !== null) await mutate(() => api.renameGroup(group.id, name));
}

export async function removeGroup(group: Group) {
  const parent = get(inventory).groups.find((g) => g.id === group.parentId);
  const confirmed = await askConfirm({
    title: "Excluir grupo",
    message: `Excluir o grupo "${group.name}"? Os dispositivos e subgrupos dele não são apagados: passam para ${
      parent ? `"${parent.name}"` : "a raiz"
    }.`,
    confirmLabel: "Excluir grupo",
    danger: true,
  });
  if (!confirmed) return;
  if (await mutate(() => api.deleteGroup(group.id), "Grupo excluído")) {
    selection.set({ kind: "none" });
  }
}

export function deviceMenu(device: Device): MenuItem[] {
  return [
    { label: "Conectar", run: () => connect(device) },
    { label: "Editar", run: () => editDevice(device), separator: true },
    { label: "Duplicar", run: () => void duplicate(device) },
    {
      label: device.favorite ? "Remover dos favoritos" : "Adicionar aos favoritos",
      run: () => void toggleFavorite(device),
    },
    { label: "Excluir", run: () => void removeDevice(device), danger: true, separator: true },
  ];
}

export function groupMenu(group: Group): MenuItem[] {
  return [
    { label: "Novo dispositivo aqui", run: () => newDevice(group.id) },
    { label: "Novo subgrupo", run: () => void createGroup(group) },
    { label: "Renomear", run: () => void renameGroup(group) },
    ...(group.parentId
      ? [{ label: "Mover para a raiz", run: () => void mutate(() => api.moveGroup(group.id, null)) }]
      : []),
    { label: "Excluir grupo", run: () => void removeGroup(group), danger: true, separator: true },
  ];
}
