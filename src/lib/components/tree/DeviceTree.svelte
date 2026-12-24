<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import Folder from "@lucide/svelte/icons/folder";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Star from "@lucide/svelte/icons/star";
  import TagIcon from "@lucide/svelte/icons/tag";
  import { tick } from "svelte";

  import { api } from "../../api/client";
  import {
    createGroup,
    deviceMenu,
    groupMenu,
    removeDevice,
    removeGroup,
    renameGroup,
  } from "../../actions";
  import { buildRows, subtreeIds, type TreeRow } from "../../domain/tree";
  import { vendorOf } from "../../domain/vendors";
  import { localeTag, t } from "../../i18n";
  import { openMenu } from "../../stores/dialogs";
  import { inventory, mutate } from "../../stores/inventory";
  import { connect } from "../../stores/sessions";
  import {
    collapsed,
    dragging,
    editDevice,
    groupBy,
    newDevice,
    query,
    selection,
    toggleCollapsed,
    view,
  } from "../../stores/ui";

  import DeviceMark from "../devices/DeviceMark.svelte";

  const DRAG_TYPE = "application/x-ynetconsole";

  const rows = $derived.by(() => {
    // Os nomes dos agrupamentos sem valor e a ordem dependem do idioma.
    void $localeTag;
    return buildRows($inventory.groups, $inventory.devices, {
      groupBy: $groupBy,
      query: $query,
      collapsed: $collapsed,
      onlyFavorites: $view === "favorites",
    });
  });
  const folders = $derived($groupBy === "folder");

  let tree: HTMLElement | undefined = $state();
  let focusKey = $state<string | null>(null);
  /** Linha sob o arraste: chave do grupo ou "root". */
  let dropKey = $state<string | null>(null);

  // Uma única linha entra na ordem do Tab.
  const tabKey = $derived(rows.some((r) => r.key === focusKey) ? focusKey : (rows[0]?.key ?? null));

  function isSelected(row: TreeRow) {
    return row.kind === "device"
      ? $selection.kind === "device" && $selection.id === row.device.id
      : $selection.kind === "group" && $selection.id === row.groupId;
  }

  function select(row: TreeRow) {
    focusKey = row.key;
    if (row.kind === "device") selection.set({ kind: "device", id: row.device.id });
    else if (row.groupId) selection.set({ kind: "group", id: row.groupId });
    else toggleCollapsed(row.key);
  }

  const groupOf = (row: TreeRow) =>
    row.kind === "group" ? $inventory.groups.find((g) => g.id === row.groupId) : undefined;

  function menu(event: MouseEvent, row: TreeRow) {
    select(row);
    if (row.kind === "device") return openMenu(event, deviceMenu(row.device));
    const group = groupOf(row);
    if (group) openMenu(event, groupMenu(group));
  }

  function backgroundMenu(event: MouseEvent) {
    openMenu(event, [
      { label: $t("Novo dispositivo"), run: () => newDevice() },
      { label: $t("Novo grupo"), run: () => void createGroup(null) },
    ]);
  }

  async function focusRow(index: number) {
    const row = rows[Math.max(0, Math.min(rows.length - 1, index))];
    if (!row) return;
    focusKey = row.key;
    await tick();
    tree?.querySelector<HTMLElement>('[tabindex="0"]')?.focus();
  }

  function onKey(event: KeyboardEvent, row: TreeRow, index: number) {
    const handled = () => event.preventDefault();
    switch (event.key) {
      case "ArrowDown":
        handled();
        return void focusRow(index + 1);
      case "ArrowUp":
        handled();
        return void focusRow(index - 1);
      case "Home":
        handled();
        return void focusRow(0);
      case "End":
        handled();
        return void focusRow(rows.length - 1);
      case "ArrowRight":
        handled();
        if (row.kind === "group" && !row.expanded) return toggleCollapsed(row.key);
        return void focusRow(index + 1);
      case "ArrowLeft": {
        handled();
        if (row.kind === "group" && row.expanded) return toggleCollapsed(row.key);
        const parent = rows.slice(0, index).findLastIndex((r) => r.depth < row.depth);
        if (parent >= 0) void focusRow(parent);
        return;
      }
      case "Enter":
      case " ":
        handled();
        if (row.kind === "device" && event.key === "Enter") return connect(row.device);
        select(row);
        if (row.kind === "group" && row.groupId) toggleCollapsed(row.key);
        return;
      case "F2": {
        handled();
        if (row.kind === "device") return editDevice(row.device);
        const group = groupOf(row);
        if (group) void renameGroup(group);
        return;
      }
      case "Delete": {
        handled();
        if (row.kind === "device") return void removeDevice(row.device);
        const group = groupOf(row);
        if (group) void removeGroup(group);
        return;
      }
    }
  }

  function dragStart(event: DragEvent, row: TreeRow) {
    const id = row.kind === "device" ? row.device.id : row.groupId;
    if (!id) return;
    dragging.set({ kind: row.kind, id });
    event.dataTransfer?.setData(DRAG_TYPE, id);
    // Mover na árvore ou abrir na área de sessões.
    if (event.dataTransfer) event.dataTransfer.effectAllowed = "copyMove";
  }

  /** Grupo de destino ao soltar em `row` (`null` = raiz), ou `undefined` se não pode. */
  function dropTarget(row: TreeRow | null): string | null | undefined {
    const source = $dragging;
    if (!source || source.kind === "tab" || !folders) return undefined;
    const target = !row ? null : row.kind === "group" ? row.groupId : row.device.groupId;
    if (source.kind === "device") {
      const device = $inventory.devices.find((d) => d.id === source.id);
      return device && device.groupId !== target ? target : undefined;
    }
    const group = $inventory.groups.find((g) => g.id === source.id);
    const inside = target !== null && subtreeIds($inventory.groups, source.id).has(target);
    return group && !inside && group.parentId !== target ? target : undefined;
  }

  function dragOver(event: DragEvent, row: TreeRow | null) {
    event.stopPropagation();
    const target = dropTarget(row);
    if (target === undefined) {
      dropKey = null;
      return;
    }
    event.preventDefault();
    dropKey = target ?? "root";
  }

  async function drop(event: DragEvent, row: TreeRow | null) {
    event.preventDefault();
    event.stopPropagation();
    const target = dropTarget(row);
    const source = $dragging;
    dragging.set(null);
    dropKey = null;
    if (target === undefined || !source || source.kind === "tab") return;
    await mutate(() =>
      source.kind === "device" ? api.moveDevice(source.id, target) : api.moveGroup(source.id, target),
    );
  }

  function dragEnd() {
    dragging.set(null);
    dropKey = null;
  }
</script>

<div
  bind:this={tree}
  class="mt-2 min-h-0 flex-1 overflow-y-auto px-1 pb-6 {dropKey === 'root' ? 'bg-accent-soft/50' : ''}"
  role="tree"
  tabindex="-1"
  aria-label={$t("Árvore de dispositivos")}
  oncontextmenu={backgroundMenu}
  ondragover={(e) => dragOver(e, null)}
  ondrop={(e) => drop(e, null)}
>
  {#each rows as row, index (row.key)}
    {const selected = $derived(isSelected(row))}
    {const device = $derived(row.kind === "device" ? row.device : null)}
    <div
      class="group relative flex h-[30px] items-center gap-1.5 rounded pr-1
        {selected ? 'bg-accent-soft text-ink' : 'hover:bg-surface'}
        {dropKey === row.key ? 'outline-1 outline-accent -outline-offset-1' : ''}"
      style:padding-left="{row.depth * 14 + 4}px"
      role="treeitem"
      aria-level={row.depth + 1}
      aria-selected={selected}
      aria-expanded={row.kind === "group" ? row.expanded : undefined}
      tabindex={row.key === tabKey ? 0 : -1}
      title={device ? `${device.name} — ${device.host}:${device.port}` : undefined}
      draggable={row.kind === "device" || (folders && row.groupId !== null)}
      onclick={() => select(row)}
      ondblclick={() => (row.kind === "device" ? connect(row.device) : toggleCollapsed(row.key))}
      onkeydown={(e) => onKey(e, row, index)}
      onfocus={() => (focusKey = row.key)}
      oncontextmenu={(e) => menu(e, row)}
      ondragstart={(e) => dragStart(e, row)}
      ondragover={(e) => dragOver(e, row)}
      ondrop={(e) => drop(e, row)}
      ondragend={dragEnd}
    >
      <!-- Linhas-guia: a que grupo cada linha pertence. -->
      {#each { length: row.depth } as _, level (level)}
        <span class="absolute inset-y-0 w-px bg-line" style:left="{level * 14 + 12}px" aria-hidden="true"></span>
      {/each}
      {#if row.kind === "group"}
        <button
          type="button"
          class="grid h-5 w-4 flex-none place-items-center text-faint hover:text-ink"
          tabindex="-1"
          aria-label={row.expanded ? $t("Recolher") : $t("Expandir")}
          onclick={(e) => {
            e.stopPropagation();
            toggleCollapsed(row.key);
          }}
        >
          {#if row.expanded}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}
        </button>
        {#if $groupBy === "vendor"}
          <DeviceMark vendor={vendorOf({ vendor: row.name, model: "" })} size={14} />
        {:else if $groupBy === "tag"}
          <TagIcon size={13} class="flex-none text-dim" />
        {:else if row.expanded}
          <FolderOpen size={14} class="flex-none text-accent" />
        {:else}
          <Folder size={14} class="flex-none text-dim" />
        {/if}
        <span class="min-w-0 flex-1 truncate font-medium">{row.name}</span>
        <span class="flex-none pr-1 text-[11px] text-faint tabular-nums">{row.count}</span>
      {:else}
        <span class="ml-1.5 flex flex-none"><DeviceMark device={row.device} size={15} live /></span>
        <span class="ml-0.5 min-w-0 flex-1 truncate">{row.device.name}</span>
        {#if row.device.color}
          <span class="h-3 w-[3px] flex-none rounded-full" style:background={row.device.color} aria-hidden="true"></span>
        {/if}
        {#if row.device.favorite && $view !== "favorites"}
          <Star size={11} class="flex-none fill-current text-warn" />
        {/if}
        <span
          class="flex-none font-mono text-[10px] {row.device.protocol === 'telnet' ? 'text-warn' : 'text-faint'}"
        >
          {row.device.protocol === "telnet" ? "TEL" : "SSH"}
        </span>
      {/if}
      {#if row.kind === "device" || row.groupId}
        <button
          type="button"
          class="icon-btn !h-5 !w-5 {selected ? '' : 'invisible group-hover:visible'}"
          tabindex="-1"
          aria-label={$t("Ações")}
          onclick={(e) => menu(e, row)}
        >
          <Ellipsis size={14} />
        </button>
      {/if}
    </div>
  {:else}
    <p class="px-3 py-6 text-center text-faint">
      {#if $query}
        {$t("Nada encontrado para “{query}”.", { query: $query })}
      {:else if $view === "favorites"}
        {$t("Nenhum favorito. Marque a estrela de um dispositivo para vê-lo aqui.")}
      {:else}
        {$t("Nenhum dispositivo cadastrado.")}
      {/if}
    </p>
  {/each}
</div>
