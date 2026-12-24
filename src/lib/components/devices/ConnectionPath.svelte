<script lang="ts">
  // Por onde a conexão passa: este computador, cada salto SSH e o equipamento.
  import Monitor from "@lucide/svelte/icons/monitor";

  import type { Device } from "../../api/types";
  import { jumpsOf } from "../../domain/path";
  import { t } from "../../i18n";
  import { inventory } from "../../stores/inventory";
  import { selection } from "../../stores/ui";
  import DeviceMark from "./DeviceMark.svelte";

  let { device }: { device: Device } = $props();

  const jumps = $derived(jumpsOf($inventory.devices, device));
</script>

{#snippet wire(protocol: Device["protocol"])}
  <!-- Traço cheio: criptografado. Tracejado: texto puro. -->
  <span
    class="mt-[17px] flex min-w-12 flex-1 items-center gap-1.5 {protocol === 'telnet' ? 'text-warn' : 'text-accent'}"
  >
    <span class="h-0 flex-1 border-t {protocol === 'telnet' ? 'border-dashed' : ''} border-current opacity-60"></span>
    <span class="font-mono text-[10px]">{protocol.toUpperCase()}</span>
    <span class="h-0 flex-1 border-t {protocol === 'telnet' ? 'border-dashed' : ''} border-current opacity-60"></span>
  </span>
{/snippet}

{#snippet label(name: string, detail: string)}
  <span class="mt-1.5 block max-w-full truncate text-[12px] font-medium" title={name}>{name}</span>
  <span class="block max-w-full truncate font-mono text-[11px] text-faint" title={detail}>{detail}</span>
{/snippet}

<div class="mb-4 flex items-start overflow-x-auto pb-1" role="group" aria-label={$t("Caminho da conexão")}>
  <span class="flex w-32 flex-none flex-col items-center text-center">
    <span class="grid h-[35px] w-[35px] place-items-center rounded-[5px] bg-raised text-dim"><Monitor size={20} /></span>
    {@render label($t("Este computador"), jumps.length ? $t("por salto SSH") : $t("conexão direta"))}
  </span>
  {#each jumps as jump (jump.id)}
    {@render wire("ssh")}
    <button
      type="button"
      class="flex w-28 flex-none flex-col items-center rounded text-center hover:text-accent"
      title={$t("Abrir {name}", { name: jump.name })}
      onclick={() => selection.set({ kind: "device", id: jump.id })}
    >
      <DeviceMark device={jump} size={22} tile live />
      {@render label(jump.name, `${jump.host}:${jump.port}`)}
    </button>
  {/each}
  {@render wire(device.protocol)}
  <span class="flex w-28 flex-none flex-col items-center text-center">
    <DeviceMark {device} size={22} tile live />
    {@render label(device.name, `${device.host}:${device.port}`)}
  </span>
</div>
