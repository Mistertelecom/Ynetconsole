<script lang="ts">
  // Símbolo do fabricante. Com `live`, um ponto mostra a sessão aberta nele.
  import type { Device } from "../../api/types";
  import { STATE_LABELS } from "../../domain/terminal";
  import { vendorOf, type Vendor } from "../../domain/vendors";
  import { t } from "../../i18n";
  import { liveDevices } from "../../stores/sessions";

  let {
    device,
    vendor,
    size = 16,
    tile = false,
    live = false,
  }: { device?: Device; vendor?: Vendor; size?: number; tile?: boolean; live?: boolean } = $props();

  const mark = $derived(vendor ?? vendorOf(device));
  const state = $derived(live && device ? $liveDevices.get(device.id) : undefined);
</script>

<span
  class="relative inline-grid flex-none place-items-center {tile ? 'rounded-[5px]' : ''}"
  style:color={mark.color}
  style:width="{tile ? Math.round(size * 1.6) : size}px"
  style:height="{tile ? Math.round(size * 1.6) : size}px"
  style:background={tile ? "color-mix(in srgb, currentColor 13%, transparent)" : undefined}
>
  <svg
    width={size}
    height={size}
    viewBox={mark.box ?? "0 0 24 24"}
    fill={mark.line ? "none" : "currentColor"}
    stroke={mark.line ? "currentColor" : "none"}
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <!-- Desenho fixo de `domain/marks.ts` e `vendors.ts`, nunca do cadastro. -->
    {@html mark.inner}
  </svg>
  {#if state}
    <span
      class="absolute -right-[3px] -bottom-[3px] h-[9px] w-[9px] rounded-full border-2 border-panel
        {state === 'connected' ? 'bg-ok' : 'animate-pulse bg-warn'}"
      role="img"
      aria-label={$t(STATE_LABELS[state])}
    ></span>
  {/if}
</span>
