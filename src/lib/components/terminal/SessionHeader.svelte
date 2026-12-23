<script lang="ts">
  import Copy from "@lucide/svelte/icons/copy";
  import Eraser from "@lucide/svelte/icons/eraser";
  import Search from "@lucide/svelte/icons/search";

  import { formatDuration, STATE_LABELS } from "../../domain/terminal";
  import { t } from "../../i18n";
  import { inventory } from "../../stores/inventory";
  import { duplicateTab, sessionOf, type Tab } from "../../stores/sessions";

  let { tab, active, onsearch }: { tab: Tab; active: boolean; onsearch: () => void } = $props();

  const device = $derived($inventory.devices.find((d) => d.id === tab.deviceId));
  const username = $derived(
    $inventory.credentials.find((c) => c.id === device?.credentialId)?.username ?? device?.username ?? "",
  );
  const model = $derived([device?.vendor, device?.model].filter(Boolean).join(" "));

  let now = $state(Date.now());
  $effect(() => {
    // O relógio só anda na aba visível e conectada.
    if (!active || tab.connectedAt === null) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  const stateColor = $derived(
    tab.state === "connected" ? "text-ok" : tab.state === "closed" ? (tab.failed ? "text-err" : "text-dim") : "text-warn",
  );
</script>

<div
  class="flex h-9 flex-none items-center gap-3 border-b border-line bg-panel pr-2 pl-3"
  style:border-left="3px solid {device?.color ?? (tab.protocol === 'telnet' ? 'var(--color-warn)' : 'var(--color-ok)')}"
>
  <span
    class="rounded px-1.5 py-0.5 font-mono text-[10px] font-bold tracking-wide
      {tab.protocol === 'telnet' ? 'bg-warn/15 text-warn' : 'bg-ok/15 text-ok'}"
    title={tab.protocol === "telnet" ? $t("Telnet: sem criptografia") : $t("SSH: criptografado")}
  >
    {tab.protocol.toUpperCase()}
  </span>
  {#if device}
    <span class="selectable min-w-0 truncate font-mono text-[12px]">
      {#if username}<span class="text-ok">{username}</span><span class="text-faint">@</span>{/if}<span
        class="text-ink">{device.host}</span
      ><span class="text-faint">:{device.port}</span>
    </span>
    {#if model}<span class="hidden truncate text-[12px] text-dim md:inline">{model}</span>{/if}
  {/if}

  <span class="ml-auto flex flex-none items-center gap-1.5 text-[12px] {stateColor}">
    <span class="h-1.5 w-1.5 rounded-full bg-current {tab.state === 'connecting' || tab.state === 'reconnecting' ? 'animate-pulse' : ''}"></span>
    {#if tab.connectedAt !== null}
      <span class="font-mono" title={$t("Tempo conectado")}>{formatDuration(now - tab.connectedAt)}</span>
    {:else}
      {$t(STATE_LABELS[tab.state])}
    {/if}
  </span>

  <span class="flex flex-none items-center gap-0.5">
    <button type="button" class="icon-btn" aria-label={$t("Buscar no terminal")} title={$t("Buscar (Ctrl+Shift+F)")} onclick={onsearch}>
      <Search size={14} />
    </button>
    <button type="button" class="icon-btn" aria-label={$t("Duplicar sessão")} title={$t("Duplicar sessão (Ctrl+Shift+D)")} onclick={() => duplicateTab(tab.key)}>
      <Copy size={14} />
    </button>
    <button
      type="button"
      class="icon-btn"
      aria-label={$t("Limpar tela")}
      title={$t("Limpar tela")}
      onclick={() => {
        sessionOf(tab.key)?.term.clear();
        sessionOf(tab.key)?.focus();
      }}
    >
      <Eraser size={14} />
    </button>
  </span>
</div>
