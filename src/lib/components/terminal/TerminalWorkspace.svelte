<script lang="ts">
  // Fica sempre montado: esconder não pode destruir os terminais abertos.
  import { t } from "../../i18n";
  import { activeTab, tabs } from "../../stores/sessions";
  import TabBar from "./TabBar.svelte";
  import TerminalPane from "./TerminalPane.svelte";

  let { visible }: { visible: boolean } = $props();
</script>

<section class="min-h-0 flex-1 flex-col {visible ? 'flex' : 'hidden'}" aria-label={$t("Terminais")} data-terminal-area>
  {#if $tabs.length === 0}
    <div class="m-auto flex max-w-sm flex-col items-center gap-2 p-6 text-center">
      <p class="text-sm font-semibold">{$t("Nenhuma sessão aberta")}</p>
      <p class="text-faint">
        {$t("Dê um duplo clique num dispositivo da lista, ou selecione-o e tecle Enter, para conectar.")}
      </p>
    </div>
  {:else}
    <TabBar />
    <div class="relative min-h-0 flex-1">
      <!-- Ordem fixa no DOM: reordenar abas não move os terminais. -->
      {#each [...$tabs].sort((a, b) => a.key - b.key) as tab (tab.key)}
        <TerminalPane {tab} active={visible && tab.key === $activeTab} />
      {/each}
    </div>
  {/if}
</section>
