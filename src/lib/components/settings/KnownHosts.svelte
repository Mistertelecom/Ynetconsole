<script lang="ts">
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import { onMount } from "svelte";

  import { api, asCommandError } from "../../api/client";
  import type { KnownHost } from "../../api/types";
  import { askConfirm } from "../../stores/dialogs";
  import { notify } from "../../stores/toasts";

  let hosts = $state<KnownHost[]>([]);

  async function load() {
    try {
      hosts = await api.knownHosts();
    } catch (error) {
      notify(asCommandError(error).message, "error");
    }
  }
  onMount(() => void load());

  async function forget(entry: KnownHost) {
    const confirmed = await askConfirm({
      title: "Esquecer chave do servidor",
      message: `A chave de ${entry.host}:${entry.port} será apagada. Na próxima conexão você vai conferir a nova.`,
      confirmLabel: "Esquecer",
      danger: true,
    });
    if (!confirmed) return;
    try {
      await api.forgetHost(entry.host, entry.port);
    } catch (error) {
      notify(asCommandError(error).message, "error");
    }
    await load();
  }
</script>

<section>
  <h3 class="section-title border-b border-line pb-1">Chaves de servidores SSH</h3>
  {#each hosts as entry (`${entry.host}:${entry.port}`)}
    <div class="flex items-center gap-3 border-b border-line/60 py-1.5">
      <div class="min-w-0 flex-1">
        <p class="truncate font-mono text-[12px]">{entry.host}:{entry.port}</p>
        <p class="selectable truncate font-mono text-[11px] text-faint" title={entry.fingerprint}>
          {entry.algorithm} {entry.fingerprint}
        </p>
      </div>
      <button type="button" class="icon-btn" aria-label="Esquecer a chave de {entry.host}" title="Esquecer" onclick={() => forget(entry)}>
        <Trash2 size={14} />
      </button>
    </div>
  {:else}
    <p class="mt-2 text-faint">Nenhuma chave registrada. Elas aparecem na primeira conexão SSH.</p>
  {/each}
</section>
