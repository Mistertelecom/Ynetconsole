<script lang="ts">
  import Pencil from "@lucide/svelte/icons/pencil";
  import Plus from "@lucide/svelte/icons/plus";
  import Trash2 from "@lucide/svelte/icons/trash-2";

  import { api } from "../../api/client";
  import type { Credential } from "../../api/types";
  import { askConfirm } from "../../stores/dialogs";
  import { appInfo, inventory, mutate } from "../../stores/inventory";
  import { credentialEditor } from "../../stores/ui";

  async function remove(credential: Credential) {
    const confirmed = await askConfirm({
      title: "Excluir credencial",
      message: `"${credential.name}" e o segredo guardado no cofre serão excluídos.`,
      confirmLabel: "Excluir",
      danger: true,
    });
    if (confirmed) await mutate(() => api.deleteCredential(credential.id), "Credencial excluída");
  }
</script>

<header class="flex h-11 flex-none items-center gap-3 border-b border-line px-4">
  <h2 class="text-sm font-semibold">Credenciais salvas</h2>
  <span class="text-faint tabular-nums">{$inventory.credentials.length}</span>
  <button type="button" class="btn ml-auto" onclick={() => credentialEditor.set({ credential: null })}>
    <Plus size={14} /> Nova credencial
  </button>
</header>

<div class="min-h-0 flex-1 overflow-auto">
  <p class="max-w-2xl px-4 pt-3 text-faint">
    Um mesmo acesso para vários equipamentos. Senhas e frases ficam no {$appInfo?.vault ??
      "cofre do sistema"}.
  </p>
  {#if $inventory.credentials.length === 0}
    <p class="px-4 py-6 text-dim">Nenhuma credencial salva.</p>
  {:else}
    <table class="mt-3 w-full table-fixed text-left">
      <thead class="text-[12px] text-dim">
        <tr class="border-b border-line">
          <th class="px-4 py-1.5 font-medium">Nome</th>
          <th class="px-2 py-1.5 font-medium">Usuário</th>
          <th class="px-2 py-1.5 font-medium">Autenticação</th>
          <th class="px-2 py-1.5 font-medium">Cofre</th>
          <th class="w-28 px-2 py-1.5 font-medium">Dispositivos</th>
          <th class="w-20"><span class="sr-only">Ações</span></th>
        </tr>
      </thead>
      <tbody>
        {#each $inventory.credentials as credential (credential.id)}
          <tr class="h-9 border-b border-line/60 hover:bg-surface">
            <td class="truncate px-4 font-medium" title={credential.name}>{credential.name}</td>
            <td class="truncate px-2 font-mono text-[12px]">{credential.username}</td>
            <td class="truncate px-2 text-dim">
              {credential.authMethod === "private_key" ? "Chave privada" : "Senha"}
            </td>
            <td class="truncate px-2 text-dim">
              {credential.hasSecret ? "Guardado" : "Sem segredo"}
            </td>
            <td class="px-2 text-dim tabular-nums">{credential.deviceCount}</td>
            <td class="pr-3 text-right whitespace-nowrap">
              <button
                type="button"
                class="icon-btn"
                aria-label="Editar {credential.name}"
                title="Editar"
                onclick={() => credentialEditor.set({ credential })}
              >
                <Pencil size={14} />
              </button>
              <button
                type="button"
                class="icon-btn"
                aria-label="Excluir {credential.name}"
                title={credential.deviceCount ? "Em uso: não pode ser excluída" : "Excluir"}
                onclick={() => remove(credential)}
              >
                <Trash2 size={14} />
              </button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</div>
