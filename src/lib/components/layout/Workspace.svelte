<script lang="ts">
  // Área principal: escolhe o que mostrar conforme a seção e a seleção.
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";

  import { t } from "../../i18n";
  import { initialize, appInfo, inventory, loadError, loadState } from "../../stores/inventory";
  import { selection, view } from "../../stores/ui";
  import CredentialsView from "../credentials/CredentialsView.svelte";
  import DeviceDetails from "../devices/DeviceDetails.svelte";
  import DeviceTable from "../devices/DeviceTable.svelte";
  import SettingsView from "../settings/SettingsView.svelte";
  import HistoryView from "../history/HistoryView.svelte";
  import TerminalWorkspace from "../terminal/TerminalWorkspace.svelte";

  const device = $derived(
    $selection.kind === "device"
      ? $inventory.devices.find((d) => d.id === ($selection as { id: string }).id)
      : undefined,
  );
  const groupId = $derived(
    $selection.kind === "group" && $inventory.groups.some((g) => g.id === ($selection as { id: string }).id)
      ? $selection.id
      : null,
  );
</script>

<main class="flex min-h-0 min-w-0 flex-1 flex-col bg-bg">
  <TerminalWorkspace visible={$loadState === "ready" && $view === "terminal"} />
  {#if $loadState === "loading"}
    <p class="m-auto text-faint">{$t("Carregando…")}</p>
  {:else if $loadState === "error"}
    <div class="m-auto flex max-w-lg flex-col items-center gap-3 p-6 text-center" role="alert">
      <TriangleAlert size={28} class="text-err" />
      <h2 class="text-base font-semibold">{$t("O Ynetconsole não conseguiu abrir os dados")}</h2>
      <p class="selectable text-dim">{$loadError}</p>
      {#if $appInfo}
        <p class="selectable font-mono text-[11px] text-faint">{$t("Log: {dir}", { dir: $appInfo.logDir })}</p>
      {/if}
      {#if $appInfo?.startupError}
        <!-- O banco só abre na inicialização: tentar de novo aqui não mudaria nada. -->
        <p class="text-dim">{$t("Corrija o problema e abra o Ynetconsole novamente.")}</p>
      {:else}
        <button type="button" class="btn" onclick={() => initialize()}>{$t("Tentar novamente")}</button>
      {/if}
    </div>
  {:else if $view === "terminal"}
    <!-- Os terminais acima continuam montados nas outras seções. -->
  {:else if $view === "history"}
    <HistoryView />
  {:else if $view === "credentials"}
    <CredentialsView />
  {:else if $view === "settings"}
    <SettingsView />
  {:else if device}
    <DeviceDetails {device} />
  {:else}
    <DeviceTable {groupId} />
  {/if}
</main>
