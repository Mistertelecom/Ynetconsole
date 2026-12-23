<script lang="ts">
  import ArrowDown from "@lucide/svelte/icons/arrow-down";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import Plus from "@lucide/svelte/icons/plus";
  import Star from "@lucide/svelte/icons/star";

  import { deviceMenu, toggleFavorite } from "../../actions";
  import type { Device } from "../../api/types";
  import { byName, compareText, filterDevices, groupPath, subtreeIds } from "../../domain/tree";
  import { localeTag, t, type Key } from "../../i18n";
  import { openMenu } from "../../stores/dialogs";
  import { inventory } from "../../stores/inventory";
  import { connect } from "../../stores/sessions";
  import { newDevice, query, selection, view } from "../../stores/ui";

  let { groupId }: { groupId: string | null } = $props();

  type Column = "name" | "host" | "group" | "vendor";
  let sortBy = $state<Column>("name");
  let ascending = $state(true);

  const inScope = $derived.by(() => {
    let devices = $inventory.devices;
    if ($view === "favorites") devices = devices.filter((d) => d.favorite);
    if (groupId) {
      const ids = subtreeIds($inventory.groups, groupId);
      devices = devices.filter((d) => d.groupId && ids.has(d.groupId));
    }
    return devices;
  });

  const rows = $derived.by(() => {
    void $localeTag;
    const value = (d: Device) =>
      sortBy === "host"
        ? `${d.host}:${d.port}`
        : sortBy === "group"
          ? groupPath($inventory.groups, d.groupId).join(" / ")
          : sortBy === "vendor"
            ? `${d.vendor} ${d.model}`
            : d.name;
    return filterDevices(inScope, $inventory.groups, $query).sort(
      (a, b) => (ascending ? 1 : -1) * (compareText(value(a), value(b)) || byName(a, b)),
    );
  });

  const title = $derived(
    groupId
      ? groupPath($inventory.groups, groupId).join(" / ")
      : $view === "favorites"
        ? $t("Favoritos")
        : $t("Todos os dispositivos"),
  );

  const columns: { id: Column; label: Key; width: string }[] = [
    { id: "name", label: "Nome", width: "26%" },
    { id: "host", label: "Endereço", width: "24%" },
    { id: "group", label: "Grupo", width: "22%" },
    { id: "vendor", label: "Fabricante / modelo", width: "20%" },
  ];

  function sort(column: Column) {
    ascending = sortBy === column ? !ascending : true;
    sortBy = column;
  }

  const open = (d: Device) => selection.set({ kind: "device", id: d.id });
</script>

<header class="flex h-11 flex-none items-center gap-3 border-b border-line px-4">
  <h2 class="min-w-0 truncate text-sm font-semibold">{title}</h2>
  <span class="flex-none text-faint tabular-nums">
    {$query ? $t("{shown} de {total}", { shown: rows.length, total: inScope.length }) : inScope.length}
  </span>
  <button type="button" class="btn ml-auto" onclick={() => newDevice(groupId)}>
    <Plus size={14} /> {$t("Novo dispositivo")}
  </button>
</header>

{#if rows.length === 0}
  <div class="m-auto flex max-w-sm flex-col items-center gap-3 p-6 text-center">
    {#if $query}
      <p class="text-dim">{$t("Nada encontrado para “{query}”.", { query: $query })}</p>
      <button type="button" class="btn" onclick={() => query.set("")}>{$t("Limpar pesquisa")}</button>
    {:else if $view === "favorites"}
      <p class="text-dim">{groupId ? $t("Nenhum favorito neste grupo.") : $t("Nenhum favorito ainda.")}</p>
      <p class="text-faint">{$t("Marque a estrela de um dispositivo para tê-lo sempre à mão.")}</p>
    {:else}
      <p class="text-sm font-semibold">
        {groupId ? $t("Grupo sem dispositivos") : $t("Cadastre o primeiro equipamento")}
      </p>
      <p class="text-faint">
        {$t("Roteadores, OLTs, switches e servidores, por SSH ou Telnet. A senha vai para o cofre do sistema, nunca para o banco.")}
      </p>
      <button type="button" class="btn btn-primary" onclick={() => newDevice(groupId)}>
        <Plus size={14} /> {$t("Novo dispositivo")}
      </button>
    {/if}
  </div>
{:else}
  <div class="min-h-0 flex-1 overflow-auto">
    <table class="w-full table-fixed border-collapse text-left">
      <thead class="sticky top-0 z-10 bg-bg text-[12px] text-dim">
        <tr class="border-b border-line">
          <th class="w-9"><span class="sr-only">{$t("Favorito")}</span></th>
          {#each columns as column (column.id)}
            <th
              class="px-2 py-1.5 font-medium"
              style:width={column.width}
              aria-sort={sortBy === column.id ? (ascending ? "ascending" : "descending") : "none"}
            >
              <button type="button" class="flex items-center gap-1 hover:text-ink" onclick={() => sort(column.id)}>
                {$t(column.label)}
                {#if sortBy === column.id}
                  {#if ascending}<ArrowUp size={12} />{:else}<ArrowDown size={12} />{/if}
                {/if}
              </button>
            </th>
          {/each}
          <th class="w-[76px] px-2 py-1.5 font-medium">{$t("Protocolo")}</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as device (device.id)}
          <tr
            class="h-9 border-b border-line/60 hover:bg-surface"
            tabindex="0"
            onclick={() => open(device)}
            ondblclick={() => connect(device)}
            onkeydown={(e) => e.key === "Enter" && e.target === e.currentTarget && connect(device)}
            oncontextmenu={(e) => openMenu(e, deviceMenu(device))}
          >
            <td class="pl-3">
              <button
                type="button"
                class="icon-btn !h-6 !w-6"
                aria-label={device.favorite ? $t("Remover dos favoritos") : $t("Adicionar aos favoritos")}
                aria-pressed={device.favorite}
                onclick={(e) => {
                  e.stopPropagation();
                  void toggleFavorite(device);
                }}
              >
                <Star size={13} class={device.favorite ? "fill-current text-warn" : "text-faint"} />
              </button>
            </td>
            <td class="truncate px-2 font-medium" title={device.name}>
              <span
                class="mr-2 inline-block h-3 w-[3px] rounded-full align-[-1px]"
                style:background={device.color ?? "var(--color-edge)"}
              ></span>{device.name}
            </td>
            <td class="truncate px-2 font-mono text-[12px] text-dim" title="{device.host}:{device.port}">
              {device.host}<span class="text-faint">:{device.port}</span>
            </td>
            <td class="truncate px-2 text-dim" title={groupPath($inventory.groups, device.groupId).join(" / ")}>
              {groupPath($inventory.groups, device.groupId).join(" / ") || "—"}
            </td>
            <td class="truncate px-2 text-dim">
              {[device.vendor, device.model].filter(Boolean).join(" ") || "—"}
            </td>
            <td class="px-2">
              <span
                class="font-mono text-[11px] {device.protocol === 'telnet' ? 'text-warn' : 'text-accent'}"
              >
                {device.protocol === "telnet" ? "TELNET" : "SSH"}
              </span>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}
