<script lang="ts">
  import { tick } from "svelte";

  import { contextMenu, type MenuItem } from "../../stores/dialogs";

  let menu: HTMLDivElement | undefined = $state();
  let position = $state({ x: 0, y: 0 });
  let previous: Element | null = null;

  $effect(() => {
    const request = $contextMenu;
    if (!request) return;
    previous = document.activeElement;
    position = { x: request.x, y: request.y };
    void tick().then(() => {
      if (!menu) return;
      // Mantém o menu dentro da janela.
      const { width, height } = menu.getBoundingClientRect();
      position = {
        x: Math.min(request.x, window.innerWidth - width - 6),
        y: Math.min(request.y, window.innerHeight - height - 6),
      };
      menu.querySelector("button")?.focus();
    });
  });

  function close(restore = true) {
    contextMenu.set(null);
    if (restore && previous instanceof HTMLElement && previous.isConnected) previous.focus();
  }

  function choose(item: MenuItem) {
    close();
    item.run();
  }

  function onKey(event: KeyboardEvent) {
    const items = [...(menu?.querySelectorAll("button") ?? [])];
    const index = items.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      close();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      items[(index + step + items.length) % items.length]?.focus();
    }
    event.stopPropagation();
  }
</script>

<svelte:window
  onpointerdown={(e) => {
    if ($contextMenu && !menu?.contains(e.target as Node)) close(false);
  }}
  onblur={() => close(false)}
  onresize={() => close(false)}
/>

{#if $contextMenu}
  <div
    bind:this={menu}
    class="fixed z-50 min-w-48 rounded-md border border-edge bg-raised p-1"
    style:left="{position.x}px"
    style:top="{position.y}px"
    role="menu"
    tabindex="-1"
    onkeydown={onKey}
  >
    {#each $contextMenu.items as item (item.label)}
      {#if item.separator}<div class="my-1 h-px bg-edge"></div>{/if}
      <button
        type="button"
        role="menuitem"
        class="block w-full rounded px-2.5 py-1 text-left outline-none hover:bg-accent-soft focus:bg-accent-soft
          {item.danger ? 'text-err' : ''}"
        onclick={() => choose(item)}
      >
        {item.label}
      </button>
    {/each}
  </div>
{/if}
