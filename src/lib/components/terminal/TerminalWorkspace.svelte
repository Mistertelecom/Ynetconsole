<script lang="ts">
  // Fica sempre montado: esconder não pode destruir os terminais abertos.
  import BookOpen from "@lucide/svelte/icons/book-open";

  import { measure } from "../../domain/layout";
  import { t } from "../../i18n";
  import { inventory } from "../../stores/inventory";
  import { activeTab, connect, currentLayout, tabs } from "../../stores/sessions";
  import { bookOpen, dragging } from "../../stores/ui";
  import CommandBook from "./CommandBook.svelte";
  import DropZone from "./DropZone.svelte";
  import SplitDivider from "./SplitDivider.svelte";
  import TabBar from "./TabBar.svelte";
  import TerminalPane from "./TerminalPane.svelte";

  let { visible }: { visible: boolean } = $props();

  let area: HTMLDivElement | undefined = $state();
  const grid = $derived($currentLayout === null ? null : measure($currentLayout));
  const current = $derived($tabs.find((tab) => tab.key === $activeTab));
  const droppable = $derived($dragging?.kind === "device" || $dragging?.kind === "tab");

  /** Sem sessão aberta, o dispositivo solto ocupa a área toda. */
  function dropFirst(event: DragEvent) {
    event.preventDefault();
    const source = $dragging;
    dragging.set(null);
    const device = source?.kind === "device" && $inventory.devices.find((d) => d.id === source.id);
    if (device) connect(device);
  }
</script>

<section class="min-h-0 flex-1 flex-col {visible ? 'flex' : 'hidden'}" aria-label={$t("Terminais")} data-terminal-area>
  {#if $tabs.length === 0}
    <div
      class="m-3 flex flex-1 rounded border border-dashed
        {$dragging?.kind === 'device' ? 'border-accent bg-accent-soft/40' : 'border-transparent'}"
      role="presentation"
      ondragover={(e) => $dragging?.kind === "device" && e.preventDefault()}
      ondrop={dropFirst}
    >
      <div class="pointer-events-none m-auto flex max-w-sm flex-col items-center gap-2 p-6 text-center">
        <p class="text-sm font-semibold">{$t("Nenhuma sessão aberta")}</p>
        <p class="text-faint">
          {$t("Dê um duplo clique num dispositivo da lista, ou selecione-o e tecle Enter, para conectar.")}
          {$t("Ou arraste um dispositivo da lista para cá.")}
        </p>
      </div>
    </div>
  {:else}
    <div class="flex flex-none">
      <button
        type="button"
        class="grid h-10 w-11 flex-none place-items-center border-r border-b border-line
          {$bookOpen ? 'bg-accent-soft text-accent' : 'bg-rail text-dim hover:bg-surface hover:text-ink'}"
        aria-label={$t("Comandos do equipamento")}
        title={$bookOpen ? $t("Fechar os comandos") : $t("Comandos do equipamento")}
        aria-expanded={$bookOpen}
        aria-controls="command-book"
        onclick={() => bookOpen.update((open) => !open)}
      >
        <BookOpen size={17} strokeWidth={1.75} />
      </button>
      <TabBar />
    </div>
    <div class="flex min-h-0 flex-1">
      {#if $bookOpen && current}<CommandBook tab={current} />{/if}
      <div class="relative min-h-0 min-w-0 flex-1 overflow-hidden" bind:this={area}>
        <!-- Ordem fixa no DOM: reordenar abas ou dividir a tela não move os terminais. -->
        {#each [...$tabs].sort((a, b) => a.key - b.key) as tab (tab.key)}
          <TerminalPane
            {tab}
            active={visible && tab.key === $activeTab}
            rect={grid?.panes.get(tab.key)}
            split={(grid?.panes.size ?? 0) > 1}
          />
        {/each}
        {#each grid?.dividers ?? [] as divider (divider.path)}
          <SplitDivider {divider} {area} />
        {/each}
        {#if droppable && grid}
          {#each [...grid.panes] as [key, rect] (key)}
            <DropZone target={key} {rect} />
          {/each}
        {/if}
      </div>
    </div>
  {/if}
</section>
