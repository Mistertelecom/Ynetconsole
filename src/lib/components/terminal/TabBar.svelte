<script lang="ts">
  import Columns2 from "@lucide/svelte/icons/columns-2";
  import X from "@lucide/svelte/icons/x";

  import { STATE_LABELS } from "../../domain/terminal";
  import { t } from "../../i18n";
  import { openMenu } from "../../stores/dialogs";
  import { inventory } from "../../stores/inventory";
  import {
    activate,
    activeTab,
    closeOthers,
    closeTab,
    detachTab,
    duplicateTab,
    moveTab,
    reconnect,
    sessionOf,
    tabs,
    visibleTabs,
    type Tab,
  } from "../../stores/sessions";
  import { dragging } from "../../stores/ui";

  import DeviceMark from "../devices/DeviceMark.svelte";

  // Cor do dispositivo, quando ele tem uma; senão a do protocolo.
  const accentOf = (tab: Tab) =>
    $inventory.devices.find((d) => d.id === tab.deviceId)?.color ??
    (tab.protocol === "telnet" ? "var(--color-warn)" : "var(--color-ok)");

  const dot = { connected: "bg-ok", connecting: "bg-warn", reconnecting: "bg-warn", closed: "bg-faint" };

  function menu(event: MouseEvent, tab: Tab) {
    openMenu(event, [
      { label: $t("Duplicar aba"), run: () => duplicateTab(tab.key) },
      { label: $t("Reconectar"), run: () => reconnect(tab.key) },
      ...($visibleTabs.has(tab.key) && $visibleTabs.size > 1
        ? [{ label: $t("Deixar sozinha na tela"), run: () => detachTab(tab.key) }]
        : []),
      { label: $t("Fechar as outras"), run: () => void closeOthers(tab.key), separator: true },
      { label: $t("Fechar"), run: () => void closeTab(tab.key), danger: true },
    ]);
  }
</script>

<div class="flex h-10 min-w-0 flex-1 items-stretch overflow-x-auto border-b border-line bg-rail" role="tablist" aria-label={$t("Sessões")}>
  {#each $tabs as tab (tab.key)}
    {@const selected = tab.key === $activeTab}
    {@const shown = $visibleTabs.has(tab.key)}
    <div
      class="group flex max-w-56 min-w-36 flex-none items-center gap-2 border-t-2 border-r border-r-line pr-1 pl-3
        {selected ? 'bg-panel text-ink' : shown ? 'border-t-edge bg-panel text-dim hover:bg-surface' : 'border-t-transparent text-dim hover:bg-surface'}"
      style:border-top-color={selected ? accentOf(tab) : undefined}
      role="presentation"
      draggable="true"
      ondragstart={(e) => {
        dragging.set({ kind: "tab", key: tab.key });
        e.dataTransfer?.setData("application/x-ynetconsole", String(tab.key));
      }}
      ondragover={(e) => $dragging?.kind === "tab" && e.preventDefault()}
      ondrop={(e) => {
        e.preventDefault();
        if ($dragging?.kind === "tab") moveTab($dragging.key, tab.key);
        dragging.set(null);
      }}
      ondragend={() => dragging.set(null)}
      oncontextmenu={(e) => menu(e, tab)}
    >
      <button
        type="button"
        role="tab"
        aria-selected={selected}
        class="flex h-full min-w-0 flex-1 items-center gap-2 text-left"
        title="{tab.title} · {$t(STATE_LABELS[tab.state])}"
        onclick={() => {
          activate(tab.key);
          // Clicar na aba já ativa também devolve o teclado ao equipamento.
          sessionOf(tab.key)?.focus();
        }}
        onauxclick={(e) => e.button === 1 && void closeTab(tab.key)}
      >
        <span
          class="h-2 w-2 flex-none rounded-full {tab.failed && tab.state === 'closed' ? 'bg-err' : dot[tab.state]}
            {tab.state === 'connected' ? 'shadow-[0_0_6px_var(--color-ok)]' : ''}
            {tab.state === 'connecting' || tab.state === 'reconnecting' ? 'animate-pulse' : ''}"
        ></span>
        <DeviceMark device={$inventory.devices.find((d) => d.id === tab.deviceId)} size={13} />
        <span class="min-w-0 flex-1 truncate {tab.unread ? 'font-semibold text-accent' : ''}">{tab.title}</span>
        {#if shown && $visibleTabs.size > 1}<Columns2 size={12} class="flex-none text-faint" />{/if}
        {#if tab.protocol === "telnet"}<span class="font-mono text-[10px] text-warn">TEL</span>{/if}
      </button>
      <button
        type="button"
        class="icon-btn !h-5 !w-5 {selected ? '' : 'invisible group-hover:visible'}"
        aria-label={$t("Fechar {name}", { name: tab.title })}
        onclick={() => closeTab(tab.key)}
      >
        <X size={13} />
      </button>
    </div>
  {/each}
</div>
