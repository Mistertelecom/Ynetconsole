<script lang="ts">
  import { appInfo, inventory, loadState } from "../../stores/inventory";

  const telnet = $derived($inventory.devices.filter((d) => d.protocol === "telnet").length);
  const favorites = $derived($inventory.devices.filter((d) => d.favorite).length);
  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
</script>

<footer
  class="flex h-[26px] flex-none items-center gap-4 border-t border-line bg-rail px-3 text-[11.5px] text-dim tabular-nums"
>
  <span class="flex items-center gap-1.5">
    <span
      class="h-2 w-2 rounded-full {$loadState === 'ready'
        ? 'bg-ok'
        : $loadState === 'error'
          ? 'bg-err'
          : 'bg-warn'}"
    ></span>
    {$loadState === "ready" ? "Dados carregados" : $loadState === "error" ? "Falha ao abrir os dados" : "Abrindo…"}
  </span>
  {#if $loadState === "ready"}
    <span>{plural($inventory.devices.length, "dispositivo", "dispositivos")}</span>
    <span>{plural($inventory.groups.length, "grupo", "grupos")}</span>
    <span>{plural(favorites, "favorito", "favoritos")}</span>
    {#if telnet}
      <span class="text-warn" title="Telnet trafega usuário e senha sem criptografia">
        {telnet} em Telnet, sem criptografia
      </span>
    {/if}
  {/if}
  <span class="ml-auto">Ynetconsole {$appInfo?.version ?? ""}</span>
</footer>
