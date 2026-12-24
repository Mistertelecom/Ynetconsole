// Ações sobre dispositivos e grupos, iguais na árvore, na tabela e no detalhe.
import { get } from "svelte/store";

import { api } from "./api/client";
import type { Device, Group } from "./api/types";
import { tr } from "./i18n";
import { askConfirm, askText, type MenuItem } from "./stores/dialogs";
import { inventory, mutate } from "./stores/inventory";
import { activeTab, connect } from "./stores/sessions";
import { editDevice, newDevice, selection } from "./stores/ui";

export function toggleFavorite(device: Device) {
  return mutate(() => api.setFavorite(device.id, !device.favorite));
}

export function duplicate(device: Device) {
  return mutate(async () => {
    const copy = await api.duplicateDevice(device.id);
    selection.set({ kind: "device", id: copy.id });
  }, tr("Dispositivo duplicado"));
}

export async function removeDevice(device: Device) {
  const confirmed = await askConfirm({
    title: tr("Excluir dispositivo"),
    message: tr(
      device.hasSecret
        ? '"{name}" ({host}) será excluído, junto com a senha guardada no cofre.'
        : '"{name}" ({host}) será excluído.',
      { name: device.name, host: device.host },
    ),
    confirmLabel: tr("Excluir"),
    danger: true,
  });
  if (!confirmed) return;
  if (await mutate(() => api.deleteDevice(device.id), tr("Dispositivo excluído"))) {
    selection.set({ kind: "none" });
  }
}

export async function createGroup(parent: Group | null) {
  const name = await askText({
    title: parent ? tr('Novo subgrupo em "{name}"', { name: parent.name }) : tr("Novo grupo"),
    label: tr("Nome do grupo"),
    confirmLabel: tr("Criar"),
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
    title: tr("Renomear grupo"),
    label: tr("Nome do grupo"),
    value: group.name,
    confirmLabel: tr("Renomear"),
    maxLength: 64,
  });
  if (name !== null) await mutate(() => api.renameGroup(group.id, name));
}

export async function removeGroup(group: Group) {
  const parent = get(inventory).groups.find((g) => g.id === group.parentId);
  const confirmed = await askConfirm({
    title: tr("Excluir grupo"),
    message: parent
      ? tr(
          'Excluir o grupo "{name}"? Os dispositivos e subgrupos dele não são apagados: passam para "{parent}".',
          { name: group.name, parent: parent.name },
        )
      : tr(
          'Excluir o grupo "{name}"? Os dispositivos e subgrupos dele não são apagados: passam para a raiz.',
          { name: group.name },
        ),
    confirmLabel: tr("Excluir grupo"),
    danger: true,
  });
  if (!confirmed) return;
  if (await mutate(() => api.deleteGroup(group.id), tr("Grupo excluído"))) {
    selection.set({ kind: "none" });
  }
}

export function deviceMenu(device: Device): MenuItem[] {
  const beside = get(activeTab);
  return [
    { label: tr("Conectar"), run: () => connect(device) },
    ...(beside === null
      ? []
      : [{ label: tr("Abrir ao lado da sessão atual"), run: () => connect(device, { target: beside, side: "right" }) }]),
    { label: tr("Editar"), run: () => editDevice(device), separator: true },
    { label: tr("Duplicar"), run: () => void duplicate(device) },
    {
      label: device.favorite ? tr("Remover dos favoritos") : tr("Adicionar aos favoritos"),
      run: () => void toggleFavorite(device),
    },
    { label: tr("Excluir"), run: () => void removeDevice(device), danger: true, separator: true },
  ];
}

export function groupMenu(group: Group): MenuItem[] {
  return [
    { label: tr("Novo dispositivo aqui"), run: () => newDevice(group.id) },
    { label: tr("Novo subgrupo"), run: () => void createGroup(group) },
    { label: tr("Renomear"), run: () => void renameGroup(group) },
    ...(group.parentId
      ? [{ label: tr("Mover para a raiz"), run: () => void mutate(() => api.moveGroup(group.id, null)) }]
      : []),
    { label: tr("Excluir grupo"), run: () => void removeGroup(group), danger: true, separator: true },
  ];
}
