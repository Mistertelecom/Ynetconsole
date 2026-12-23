<script lang="ts">
  import FolderPlus from "@lucide/svelte/icons/folder-plus";
  import Plus from "@lucide/svelte/icons/plus";
  import Search from "@lucide/svelte/icons/search";
  import X from "@lucide/svelte/icons/x";

  import { createGroup } from "../../actions";
  import type { GroupBy } from "../../domain/tree";
  import { t, type Key } from "../../i18n";
  import { SEARCH_INPUT_ID } from "../../shortcuts";
  import { groupBy, newDevice, query, selection, sidebarWidth, view } from "../../stores/ui";
  import DeviceTree from "../tree/DeviceTree.svelte";

  const options: { id: GroupBy; label: Key }[] = [
    { id: "folder", label: "Grupos" },
    { id: "vendor", label: "Fabricante" },
    { id: "tag", label: "Tag" },
  ];

  /** Um dispositivo novo nasce no grupo selecionado. */
  const selectedGroupId = $derived($selection.kind === "group" ? $selection.id : null);

  let resizing = $state(false);

  function startResize(event: PointerEvent) {
    resizing = true;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function resize(event: PointerEvent) {
    // 72 px é a largura da barra de seções à esquerda.
    if (resizing) sidebarWidth.set(Math.min(480, Math.max(220, event.clientX - 72)));
  }

  function resizeByKey(event: KeyboardEvent) {
    const step = event.key === "ArrowLeft" ? -16 : event.key === "ArrowRight" ? 16 : 0;
    if (step) sidebarWidth.update((w) => Math.min(480, Math.max(220, w + step)));
  }
</script>

<aside
  class="relative flex min-h-0 flex-none flex-col border-r border-line bg-panel"
  style:width="{$sidebarWidth}px"
>
  <header class="flex h-11 flex-none items-center gap-1 pr-2 pl-3">
    <h1 class="mr-auto truncate text-[13px] font-semibold">
      {$view === "favorites" ? $t("Favoritos") : $t("Dispositivos")}
    </h1>
    <button
      type="button"
      class="icon-btn"
      title={$t("Novo grupo (subgrupo: menu de ações do grupo)")}
      aria-label={$t("Novo grupo")}
      onclick={() => createGroup(null)}
    >
      <FolderPlus size={16} />
    </button>
    <button
      type="button"
      class="icon-btn"
      title={$t("Novo dispositivo (Ctrl+N)")}
      aria-label={$t("Novo dispositivo")}
      onclick={() => newDevice(selectedGroupId)}
    >
      <Plus size={16} />
    </button>
  </header>

  <div class="relative mx-2 flex-none">
    <Search size={14} class="pointer-events-none absolute top-2 left-2.5 text-faint" />
    <input
      id={SEARCH_INPUT_ID}
      class="input !pr-7 !pl-8"
      type="search"
      placeholder={$t("Nome, IP, grupo, tag (Ctrl+K)")}
      aria-label={$t("Pesquisar dispositivos")}
      autocomplete="off"
      spellcheck="false"
      bind:value={$query}
      onkeydown={(e) => e.key === "Escape" && query.set("")}
    />
    {#if $query}
      <button
        type="button"
        class="absolute top-[7px] right-2 text-faint hover:text-ink"
        aria-label={$t("Limpar pesquisa")}
        onclick={() => query.set("")}
      >
        <X size={15} />
      </button>
    {/if}
  </div>

  <div class="mx-2 mt-2 flex flex-none rounded border border-line p-0.5" role="group" aria-label={$t("Organizar por")}>
    {#each options as option (option.id)}
      <button
        type="button"
        class="flex-1 rounded-[3px] py-0.5 text-[11.5px] font-medium
          {$groupBy === option.id ? 'bg-raised text-ink' : 'text-faint hover:text-ink'}"
        aria-pressed={$groupBy === option.id}
        onclick={() => groupBy.set(option.id)}
      >
        {$t(option.label)}
      </button>
    {/each}
  </div>

  <DeviceTree />

  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="absolute top-0 -right-[3px] z-10 h-full w-[6px] cursor-col-resize hover:bg-accent/30
      {resizing ? 'bg-accent/30' : ''}"
    role="separator"
    aria-orientation="vertical"
    aria-label={$t("Largura da lista")}
    aria-valuenow={$sidebarWidth}
    aria-valuemin={220}
    aria-valuemax={480}
    tabindex="0"
    onpointerdown={startResize}
    onpointermove={resize}
    onpointerup={() => (resizing = false)}
    onpointercancel={() => (resizing = false)}
    onkeydown={resizeByKey}
  ></div>
</aside>
