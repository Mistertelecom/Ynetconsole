<script lang="ts">
  // Cobre uma janela durante o arraste e mostra a metade que a nova vai ocupar.
  import { half, sideAt, type Rect, type Side } from "../../domain/layout";
  import { t } from "../../i18n";
  import { inventory } from "../../stores/inventory";
  import { connect, placeTab, tabs } from "../../stores/sessions";
  import { dragging } from "../../stores/ui";

  let { target, rect }: { target: number; rect: Rect } = $props();

  let over = $state(false);
  let side = $state<Side | null>(null);

  const device = $derived(
    $dragging?.kind === "device" ? $inventory.devices.find((d) => d.id === ($dragging as { id: string }).id) : undefined,
  );
  const tab = $derived($dragging?.kind === "tab" ? $tabs.find((x) => x.key === ($dragging as { key: number }).key) : undefined);
  /** A própria janela não divide consigo mesma. */
  const own = $derived(tab?.key === target);
  const preview = $derived(side ? half(side) : null);
  const label = $derived(
    device ? $t("Abrir {name} aqui", { name: device.name }) : $t("Mover {name} para cá", { name: tab?.title ?? "" }),
  );

  function dragOver(event: DragEvent) {
    if (own) return;
    over = true;
    const area = (event.currentTarget as HTMLElement).getBoundingClientRect();
    side = sideAt(event.clientX - area.left, event.clientY - area.top, area.width, area.height);
    // Sem espaço, o cursor mostra que não dá para soltar.
    if (side) event.preventDefault();
  }

  function drop(event: DragEvent) {
    event.preventDefault();
    const place = side && { target, side };
    const [newDevice, moved] = [device, tab];
    dragging.set(null);
    if (!place) return;
    if (newDevice) connect(newDevice, place);
    else if (moved) placeTab(moved.key, place);
  }
</script>

<div
  class="absolute z-30"
  style:left="{rect.x * 100}%"
  style:top="{rect.y * 100}%"
  style:width="{rect.w * 100}%"
  style:height="{rect.h * 100}%"
  role="presentation"
  ondragover={dragOver}
  ondragleave={() => (over = false)}
  ondrop={drop}
>
  {#if over && !own}
    {#if preview}
      <div
        class="pointer-events-none absolute grid place-items-center border-2 border-accent bg-accent/15 transition-all duration-100"
        style:left="{preview.x * 100}%"
        style:top="{preview.y * 100}%"
        style:width="{preview.w * 100}%"
        style:height="{preview.h * 100}%"
      >
        <span class="max-w-[90%] truncate rounded border border-accent bg-bg px-2 py-1 font-medium text-accent">{label}</span>
      </div>
    {:else}
      <div class="pointer-events-none absolute inset-0 grid place-items-center bg-bg/70">
        <span class="rounded border border-edge bg-panel px-2 py-1 text-dim">{$t("Sem espaço para dividir")}</span>
      </div>
    {/if}
  {/if}
</div>
