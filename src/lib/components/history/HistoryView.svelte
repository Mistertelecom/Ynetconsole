<script lang="ts">
  import { onMount } from "svelte";

  import { api, asCommandError } from "../../api/client";
  import type { HistoryEntry } from "../../api/types";
  import { localeTag, t, type Key } from "../../i18n";
  import { askConfirm } from "../../stores/dialogs";
  import { inventory } from "../../stores/inventory";
  import { connect } from "../../stores/sessions";
  import { notify } from "../../stores/toasts";

  import DeviceMark from "../devices/DeviceMark.svelte";

  let entries = $state<HistoryEntry[] | null>(null);

  async function load() {
    try {
      entries = await api.history();
    } catch (error) {
      entries = [];
      notify(asCommandError(error).message, "error");
    }
  }
  onMount(() => void load());

  async function clear() {
    const confirmed = await askConfirm({
      title: $t("Limpar histórico"),
      message: $t("O registro das conexões será apagado. Os dispositivos não mudam."),
      confirmLabel: $t("Limpar"),
      danger: true,
    });
    if (!confirmed) return;
    try {
      await api.clearHistory();
    } catch (error) {
      notify(asCommandError(error).message, "error");
    }
    await load();
  }

  const date = $derived(new Intl.DateTimeFormat($localeTag, { dateStyle: "short", timeStyle: "medium" }));

  function duration(entry: HistoryEntry): string {
    if (!entry.connectedAt || !entry.endedAt) return "—";
    const seconds = Math.max(0, Math.round((entry.endedAt - entry.connectedAt) / 1000));
    const h = Math.floor(seconds / 3600);
    const m = Math.floor((seconds % 3600) / 60);
    return h ? `${h} h ${m} min` : m ? `${m} min ${seconds % 60} s` : `${seconds} s`;
  }

  const outcomes: Record<NonNullable<HistoryEntry["outcome"]>, { label: Key; color: string }> = {
    closed: { label: "Encerrada", color: "text-dim" },
    dropped: { label: "Caiu", color: "text-warn" },
    auth_failed: { label: "Acesso recusado", color: "text-err" },
    failed: { label: "Falhou", color: "text-err" },
  };
</script>

<header class="flex h-11 flex-none items-center gap-3 border-b border-line px-4">
  <h2 class="text-sm font-semibold">{$t("Histórico de conexões")}</h2>
  <button type="button" class="btn ml-auto" onclick={clear} disabled={!entries?.length}>{$t("Limpar")}</button>
</header>

{#if entries === null}
  <p class="m-auto text-faint">{$t("Carregando…")}</p>
{:else if entries.length === 0}
  <p class="m-auto text-faint">{$t("Nenhuma conexão registrada.")}</p>
{:else}
  <div class="min-h-0 flex-1 overflow-auto">
    <table class="w-full table-fixed border-collapse text-left">
      <thead class="sticky top-0 bg-bg text-[12px] text-dim">
        <tr class="border-b border-line">
          <th class="w-[180px] px-4 py-1.5 font-medium">{$t("Início")}</th>
          <th class="px-2 py-1.5 font-medium">{$t("Dispositivo")}</th>
          <th class="px-2 py-1.5 font-medium">{$t("Endereço")}</th>
          <th class="w-[100px] px-2 py-1.5 font-medium">{$t("Duração")}</th>
          <th class="px-2 py-1.5 font-medium">{$t("Resultado")}</th>
          <th class="w-[96px]"><span class="sr-only">{$t("Ações")}</span></th>
        </tr>
      </thead>
      <tbody>
        {#each entries as entry (entry.id)}
          {const device = $derived($inventory.devices.find((d) => d.id === entry.deviceId))}
          {const outcome = $derived(entry.outcome ? outcomes[entry.outcome] : null)}
          <tr class="h-9 border-b border-line/60 hover:bg-surface">
            <td class="px-4 text-dim tabular-nums">{date.format(entry.startedAt)}</td>
            <td class="px-2 font-medium" title={entry.deviceName}>
              <span class="flex items-center gap-2">
                <DeviceMark {device} size={14} />
                <span class="min-w-0 truncate">{entry.deviceName}</span>
              </span>
            </td>
            <td class="truncate px-2 font-mono text-[12px] text-dim">{entry.host}:{entry.port}</td>
            <td class="px-2 text-dim tabular-nums">{duration(entry)}</td>
            <td class="truncate px-2 {outcome?.color ?? 'text-ok'}" title={entry.errorMessage ?? ""}>
              {outcome ? $t(outcome.label) : $t("Em andamento")}{entry.errorMessage ? `: ${entry.errorMessage}` : ""}
            </td>
            <td class="pr-3 text-right">
              {#if device}
                <button type="button" class="btn !h-6" onclick={() => connect(device)}>{$t("Conectar")}</button>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}
