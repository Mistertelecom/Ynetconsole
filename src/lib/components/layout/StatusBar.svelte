<script lang="ts">
  import { t, type Key } from "../../i18n";
  import { pick } from "../../i18n/plural";
  import { appInfo, inventory, loadState } from "../../stores/inventory";
  import { tabs } from "../../stores/sessions";

  const telnet = $derived($inventory.devices.filter((d) => d.protocol === "telnet").length);
  const favorites = $derived($inventory.devices.filter((d) => d.favorite).length);
  const active = $derived($tabs.filter((tab) => tab.state === "connected").length);
  const plural = (n: number, one: Key, many: Key) => $t(pick(n, one, many), { n });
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
    {$loadState === "ready" ? $t("Dados carregados") : $loadState === "error" ? $t("Falha ao abrir os dados") : $t("Abrindo…")}
  </span>
  {#if $loadState === "ready"}
    <span>{plural($inventory.devices.length, "{n} dispositivo", "{n} dispositivos")}</span>
    <span>{plural($inventory.groups.length, "{n} grupo", "{n} grupos")}</span>
    <span>{plural(favorites, "{n} favorito", "{n} favoritos")}</span>
    {#if active}
      <span class="text-ok">{plural(active, "{n} sessão ativa", "{n} sessões ativas")}</span>
    {/if}
    {#if telnet}
      <span class="text-warn" title={$t("Telnet trafega usuário e senha sem criptografia")}>
        {$t("{n} em Telnet, sem criptografia", { n: telnet })}
      </span>
    {/if}
  {/if}
  <span class="ml-auto">Ynetconsole {$appInfo?.version ?? ""}</span>
</footer>
