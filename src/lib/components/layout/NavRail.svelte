<script lang="ts">
  import BookOpen from "@lucide/svelte/icons/book-open";
  import History from "@lucide/svelte/icons/history";
  import KeyRound from "@lucide/svelte/icons/key-round";
  import Server from "@lucide/svelte/icons/server";
  import Settings from "@lucide/svelte/icons/settings";
  import SquareTerminal from "@lucide/svelte/icons/square-terminal";
  import Star from "@lucide/svelte/icons/star";

  import { t } from "../../i18n";
  import { liveDevices, tabs } from "../../stores/sessions";
  import { bookOpen, dragging, selection, view, type View } from "../../stores/ui";

  const top = [
    { id: "devices", label: "Dispositivos", icon: Server },
    { id: "favorites", label: "Favoritos", icon: Star },
    { id: "terminal", label: "Sessões", icon: SquareTerminal },
    { id: "credentials", label: "Credenciais", icon: KeyRound },
    { id: "history", label: "Histórico", icon: History },
  ] as const;
  const bottom = [{ id: "settings", label: "Ajustes", icon: Settings }] as const;

  function open(id: View) {
    view.set(id);
    selection.set({ kind: "none" });
  }
</script>

<nav class="flex w-[72px] flex-none flex-col gap-1 border-r border-line bg-rail px-1 py-2" aria-label={$t("Seções")}>
  {#snippet item(entry: (typeof top)[number] | (typeof bottom)[number])}
    {@const active = $view === entry.id}
    <button
      type="button"
      class="relative flex flex-col items-center gap-1 rounded py-2 text-[10.5px] font-medium
        {active ? 'bg-raised text-ink' : 'text-faint hover:bg-surface hover:text-ink'}"
      aria-current={active ? "page" : undefined}
      onclick={() => open(entry.id)}
      ondragenter={() => {
        // Arrastar um dispositivo até aqui mostra as sessões, para soltar nelas.
        if (entry.id === "terminal" && $dragging?.kind === "device") open("terminal");
      }}
    >
      {#if active}<span class="absolute inset-y-2 -left-1 w-[2px] bg-accent" aria-hidden="true"></span>{/if}
      <entry.icon size={18} strokeWidth={1.75} class={active ? "text-accent" : ""} />
      {$t(entry.label)}
      {#if entry.id === "terminal" && $tabs.length}
        <span class="absolute top-1 right-2 rounded-full px-1 text-[10px] tabular-nums
            {[...$liveDevices.values()].includes('connected') ? 'bg-ok/20 text-ok' : 'bg-edge/60 text-dim'}">{$tabs.length}</span>
      {/if}
    </button>
  {/snippet}

  <button
    type="button"
    class="flex flex-col items-center gap-1 rounded py-2 text-[10.5px] font-medium
      {$bookOpen ? 'bg-accent-soft text-ink' : 'text-dim hover:bg-surface hover:text-ink'}"
    title={$bookOpen ? $t("Fechar os comandos") : $t("Comandos do equipamento")}
    aria-expanded={$bookOpen}
    aria-controls="command-book"
    onclick={() => bookOpen.update((open) => !open)}
  >
    <BookOpen size={18} strokeWidth={1.75} class="text-accent" />
    {$t("Comandos")}
  </button>
  <div class="mx-2 my-1 border-t border-line"></div>

  {#each top as entry (entry.id)}
    {@render item(entry)}
  {/each}
  <div class="mt-auto flex flex-col gap-1">
    {#each bottom as entry (entry.id)}
      {@render item(entry)}
    {/each}
  </div>
</nav>
