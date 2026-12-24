<script lang="ts">
  // Composição do parque por fabricante; cada item filtra a tabela.
  import type { VendorCount } from "../../domain/vendors";
  import { t } from "../../i18n";
  import DeviceMark from "./DeviceMark.svelte";

  let { counts, value = $bindable() }: { counts: VendorCount[]; value: string | null } = $props();
</script>

<div class="flex-none border-b border-line bg-panel">
  <div class="flex flex-wrap gap-1 px-3 py-1.5" role="group" aria-label={$t("Filtrar por fabricante")}>
    {#each counts as item (item.key)}
      <button
        type="button"
        class="flex h-6 items-center gap-1.5 rounded px-2 text-[12px]
          {value === item.key ? 'bg-accent-soft text-ink' : value === null ? 'text-dim hover:bg-raised hover:text-ink' : 'text-faint hover:bg-raised hover:text-ink'}"
        aria-pressed={value === item.key}
        onclick={() => (value = value === item.key ? null : item.key)}
      >
        <DeviceMark vendor={item.vendor} size={13} />
        {item.name || $t("Sem fabricante")}
        <span class="text-faint tabular-nums">{item.count}</span>
      </button>
    {/each}
  </div>
  <div class="flex h-[3px] gap-px" aria-hidden="true">
    {#each counts as item (item.key)}
      <span
        class="transition-opacity duration-150"
        style:flex-grow={item.count}
        style:background={item.vendor.color}
        style:opacity={value === null || value === item.key ? 0.85 : 0.18}
      ></span>
    {/each}
  </div>
</div>
