<script lang="ts">
  import KeyRound from "@lucide/svelte/icons/key-round";
  import Server from "@lucide/svelte/icons/server";
  import Settings from "@lucide/svelte/icons/settings";
  import Star from "@lucide/svelte/icons/star";

  import { selection, view, type View } from "../../stores/ui";

  const top = [
    { id: "devices", label: "Dispositivos", icon: Server },
    { id: "favorites", label: "Favoritos", icon: Star },
    { id: "credentials", label: "Credenciais", icon: KeyRound },
  ] as const;
  const bottom = [{ id: "settings", label: "Ajustes", icon: Settings }] as const;

  function open(id: View) {
    view.set(id);
    selection.set({ kind: "none" });
  }
</script>

<nav class="flex w-[72px] flex-none flex-col gap-1 border-r border-line bg-rail px-1 py-2" aria-label="Seções">
  {#snippet item(entry: (typeof top)[number] | (typeof bottom)[number])}
    {@const active = $view === entry.id}
    <button
      type="button"
      class="relative flex flex-col items-center gap-1 rounded py-2 text-[10.5px] font-medium
        {active ? 'bg-raised text-ink' : 'text-faint hover:bg-surface hover:text-ink'}"
      aria-current={active ? "page" : undefined}
      onclick={() => open(entry.id)}
    >
      <entry.icon size={18} strokeWidth={1.75} />
      {entry.label}
    </button>
  {/snippet}

  {#each top as entry (entry.id)}
    {@render item(entry)}
  {/each}
  <div class="mt-auto flex flex-col gap-1">
    {#each bottom as entry (entry.id)}
      {@render item(entry)}
    {/each}
  </div>
</nav>
