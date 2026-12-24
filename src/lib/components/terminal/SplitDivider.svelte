<script lang="ts">
  // Linha entre duas janelas: arrasta para redimensionar, duplo clique iguala.
  import { keepRoom, type Divider } from "../../domain/layout";
  import { t } from "../../i18n";
  import { resizeSplit } from "../../stores/sessions";

  let { divider, area }: { divider: Divider; area: HTMLElement | undefined } = $props();

  const row = $derived(divider.dir === "row");
  const x = $derived(divider.area.x + (row ? divider.area.w * divider.ratio : 0));
  const y = $derived(divider.area.y + (row ? 0 : divider.area.h * divider.ratio));
  let moving = $state(false);

  function move(event: PointerEvent) {
    if (!moving || !area) return;
    const box = area.getBoundingClientRect();
    const ratio = row
      ? ((event.clientX - box.left) / box.width - divider.area.x) / divider.area.w
      : ((event.clientY - box.top) / box.height - divider.area.y) / divider.area.h;
    const size = row ? box.width * divider.area.w : box.height * divider.area.h;
    resizeSplit(divider.path, keepRoom(ratio, size, divider.dir));
  }

  function onKey(event: KeyboardEvent) {
    const step = { ArrowLeft: -0.03, ArrowUp: -0.03, ArrowRight: 0.03, ArrowDown: 0.03 }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    resizeSplit(divider.path, divider.ratio + step);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="group absolute z-10 touch-none {row ? '-ml-[4px] w-[9px] cursor-col-resize' : '-mt-[4px] h-[9px] cursor-row-resize'}"
  style:left="{x * 100}%"
  style:top="{y * 100}%"
  style:height={row ? `${divider.area.h * 100}%` : undefined}
  style:width={row ? undefined : `${divider.area.w * 100}%`}
  role="separator"
  tabindex="0"
  aria-label={$t("Redimensionar janelas")}
  aria-orientation={row ? "vertical" : "horizontal"}
  aria-valuenow={Math.round(divider.ratio * 100)}
  onpointerdown={(e) => {
    if (e.button !== 0) return;
    // Sem isto o terminal perderia o teclado ao arrastar.
    e.preventDefault();
    moving = true;
    e.currentTarget.setPointerCapture(e.pointerId);
  }}
  onpointermove={move}
  onpointerup={() => (moving = false)}
  onpointercancel={() => (moving = false)}
  ondblclick={() => resizeSplit(divider.path, 0.5)}
  onkeydown={onKey}
>
  <span
    class="absolute {row ? 'inset-y-0 left-[4px] w-px' : 'inset-x-0 top-[4px] h-px'}
      {moving ? 'bg-accent' : 'bg-edge group-hover:bg-accent group-focus-visible:bg-accent'}"
  ></span>
</div>
