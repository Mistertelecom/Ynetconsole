<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ChevronUp from "@lucide/svelte/icons/chevron-up";
  import RotateCw from "@lucide/svelte/icons/rotate-cw";
  import X from "@lucide/svelte/icons/x";
  import { onMount } from "svelte";

  import { STATE_LABELS } from "../../domain/terminal";
  import { t } from "../../i18n";
  import { openMenu } from "../../stores/dialogs";
  import { closeSearch, closeTab, openSearch, reconnect, sessionOf, type Tab } from "../../stores/sessions";
  import { TERMINAL_BACKGROUND } from "../../terminal/theme";
  import SessionHeader from "./SessionHeader.svelte";

  let { tab, active }: { tab: Tab; active: boolean } = $props();

  let host: HTMLDivElement;
  let term = $state("");
  let searchInput: HTMLInputElement | undefined = $state();

  const session = () => sessionOf(tab.key);

  onMount(() => {
    void session()?.mount(host);
    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => session()?.refit());
    });
    observer.observe(host);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  });

  $effect(() => {
    if (active) {
      requestAnimationFrame(() => {
        session()?.refit();
        if (!document.querySelector("dialog[open]")) session()?.focus();
      });
    }
  });

  $effect(() => {
    if (tab.searching) searchInput?.select();
  });

  const options = {
    decorations: {
      matchOverviewRuler: "#deae4b",
      activeMatchColorOverviewRuler: "#84b4d8",
      matchBackground: "#5a4a20",
      activeMatchBackground: "#2f6188",
    },
  };

  const find = (back: boolean) => {
    const search = session()?.search;
    if (back) search?.findPrevious(term, options);
    else search?.findNext(term, options);
  };

  function endSearch() {
    session()?.search.clearDecorations();
    closeSearch(tab.key);
  }

  function menu(event: MouseEvent) {
    const current = session();
    if (!current) return;
    openMenu(event, [
      { label: $t("Copiar"), run: () => void current.copy(true) },
      { label: $t("Colar"), run: () => void current.pasteClipboard() },
      { label: $t("Selecionar tudo"), run: () => current.term.selectAll() },
      { label: $t("Limpar tela"), run: () => current.term.clear() },
      { label: $t("Fechar aba"), run: () => void closeTab(tab.key), danger: true, separator: true },
    ]);
  }
</script>

<div class="absolute inset-0 flex flex-col {active ? '' : 'invisible'}" role="tabpanel" aria-label={tab.title}>
  <SessionHeader {tab} {active} onsearch={() => (tab.searching ? searchInput?.select() : openSearch(tab.key))} />

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="min-h-0 flex-1 pt-2 pb-1 pl-3" style:background={TERMINAL_BACKGROUND} oncontextmenu={menu}>
    <div bind:this={host} class="h-full w-full overflow-hidden"></div>
  </div>

  {#if tab.searching}
    <div class="absolute top-11 right-5 z-20 flex items-center gap-1 rounded border border-edge bg-panel p-1 shadow-lg">
      <input
        bind:this={searchInput}
        bind:value={term}
        class="input !h-7 !w-56 font-mono"
        placeholder={$t("Buscar no terminal")}
        aria-label={$t("Buscar no terminal")}
        oninput={() => session()?.search.findNext(term, { ...options, incremental: true })}
        onkeydown={(e) => {
          if (e.key === "Enter") find(e.shiftKey);
          else if (e.key === "Escape") endSearch();
        }}
      />
      <button type="button" class="icon-btn" aria-label={$t("Anterior")} title={$t("Anterior")} onclick={() => find(true)}><ChevronUp size={14} /></button>
      <button type="button" class="icon-btn" aria-label={$t("Próximo")} title={$t("Próximo")} onclick={() => find(false)}><ChevronDown size={14} /></button>
      <button type="button" class="icon-btn" aria-label={$t("Fechar busca")} title={$t("Fechar busca")} onclick={endSearch}><X size={14} /></button>
    </div>
  {/if}

  {#if tab.state !== "connected"}
    <div class="flex flex-none items-center gap-3 border-t border-line bg-panel px-3 py-1.5" role="status">
      <span class="font-medium {tab.failed ? 'text-err' : 'text-dim'}">{$t(STATE_LABELS[tab.state])}</span>
      <span class="selectable min-w-0 flex-1 text-dim">{tab.message}</span>
      {#if tab.state === "closed" || tab.state === "reconnecting"}
        <button type="button" class="btn" onclick={() => reconnect(tab.key)}>
          <RotateCw size={13} /> {tab.state === "closed" ? $t("Reconectar") : $t("Tentar agora")}
        </button>
        <button type="button" class="btn" onclick={() => closeTab(tab.key)}>{$t("Fechar aba")}</button>
      {/if}
    </div>
  {/if}
</div>
