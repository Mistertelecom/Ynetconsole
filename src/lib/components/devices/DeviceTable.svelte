<script lang="ts">
  import ArrowDown from "@lucide/svelte/icons/arrow-down";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import Plus from "@lucide/svelte/icons/plus";
  import Star from "@lucide/svelte/icons/star";

  import { deviceMenu, toggleFavorite } from "../../actions";
  import type { Device } from "../../api/types";
  import { byName, compareText, filterDevices, groupPath, subtreeIds } from "../../domain/tree";
  import { countVendors, vendorKey } from "../../domain/vendors";
  import { localeTag, t, type Key } from "../../i18n";
  import { openMenu } from "../../stores/dialogs";
  import { inventory } from "../../stores/inventory";
  import { connect } from "../../stores/sessions";
  import { newDevice, query, selection, view } from "../../stores/ui";
  import DeviceMark from "./DeviceMark.svelte";
  import VendorStrip from "./VendorStrip.svelte";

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

  const vendors = $derived(countVendors(inScope));
  let picked = $state<string | null>(null);
  // Vale só enquanto o fabricante existe no grupo em vista.
  const vendor = $derived(vendors.some((v) => v.key === picked) ? picked : null);
  const nameOf = $derived(new Map($inventory.devices.map((d) => [d.id, d.name])));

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
    const devices = vendor === null ? inScope : inScope.filter((d) => vendorKey(d) === vendor);
    return filterDevices(devices, $inventory.groups, $query).sort(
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

  const columns: { id: Column; label: Key; width: string; hide?: string }[] = [
    { id: "name", label: "Nome", width: "26%" },
    { id: "host", label: "Endereço", width: "24%" },
    { id: "group", label: "Grupo", width: "22%", hide: "@max-xl:hidden" },
    { id: "vendor", label: "Fabricante / modelo", width: "20%", hide: "@max-lg:hidden" },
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
    {$query || vendor !== null ? $t("{shown} de {total}", { shown: rows.length, total: inScope.length }) : inScope.length}
  </span>
  <button type="button" class="btn ml-auto" onclick={() => newDevice(groupId)}>
    <Plus size={14} /> {$t("Novo dispositivo")}
  </button>
</header>

{#if vendors.length > 1}
  <VendorStrip counts={vendors} bind:value={() => vendor, (value) => (picked = value)} />
{/if}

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
  <div class="@container min-h-0 flex-1 overflow-auto">
    <table class="w-full table-fixed border-collapse text-left">
      <thead class="sticky top-0 z-10 bg-bg text-[12px] text-dim">
        <tr class="border-b border-line">
          <th class="w-9"><span class="sr-only">{$t("Favorito")}</span></th>
          {#each columns as column (column.id)}
            <th
              class="px-2 py-1.5 font-medium {column.hide ?? ''}"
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
              <span class="flex items-center gap-2.5">
                <DeviceMark {device} size={14} tile live />
                <span class="min-w-0 truncate">{device.name}</span>
                {#if device.color}
                  <span class="h-3 w-[3px] flex-none rounded-full" style:background={device.color}></span>
                {/if}
              </span>
            </td>
            <td class="truncate px-2 font-mono text-[12px] text-dim" title="{device.host}:{device.port}">
              {device.host}<span class="text-faint">:{device.port}</span>
              {#if device.jumpDeviceId}
                <span class="ml-1.5 text-[11px] text-accent" title={$t("via {name}", { name: nameOf.get(device.jumpDeviceId) ?? "?" })}
                  >↳ {nameOf.get(device.jumpDeviceId) ?? "?"}</span
                >
              {/if}
            </td>
            <td class="truncate px-2 text-dim @max-xl:hidden" title={groupPath($inventory.groups, device.groupId).join(" / ")}>
              {groupPath($inventory.groups, device.groupId).join(" / ") || "—"}
            </td>
            <td class="truncate px-2 text-dim @max-lg:hidden">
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
