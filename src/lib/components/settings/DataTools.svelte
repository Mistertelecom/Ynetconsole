<script lang="ts">
  import { api, asCommandError } from "../../api/client";
  import type { ImportSummary } from "../../api/types";
  import { t } from "../../i18n";
  import { pick } from "../../i18n/plural";
  import { askConfirm } from "../../stores/dialogs";
  import { appInfo, refresh } from "../../stores/inventory";
  import { notify } from "../../stores/toasts";

  let busy = $state(false);
  let pending = $state($appInfo?.restorePending ?? false);
  let summary = $state<ImportSummary | null>(null);

  async function run(action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await action();
    } catch (error) {
      notify(asCommandError(error).message, "error");
    } finally {
      busy = false;
    }
  }

  const exportAs = (format: "json" | "csv") =>
    run(async () => {
      const path = await api.exportData(format);
      if (path) notify($t("Exportado para {path}", { path }));
    });

  // A tela pode ser remontada: o estado vale para o resto da sessão do app.
  function setPending(value: boolean) {
    pending = value;
    appInfo.update((info) => info && { ...info, restorePending: value });
  }

  const cancelRestore = () =>
    run(async () => {
      await api.cancelRestore();
      setPending(false);
      notify($t("Restauração cancelada"));
    });

  const importFile = () =>
    run(async () => {
      summary = null;
      const result = await api.importData();
      if (!result) return;
      summary = result;
      await refresh();
    });

  const backup = () =>
    run(async () => {
      const path = await api.backupData();
      if (path) notify($t("Backup gravado em {path}", { path }));
    });

  const restore = () =>
    run(async () => {
      if (!(await api.restoreData())) return;
      setPending(true);
      const restart = await askConfirm({
        title: $t("Restaurar backup"),
        message: $t(
          "O backup substitui o banco quando o Ynetconsole abrir de novo (o atual é guardado ao lado). Reiniciar agora encerra as sessões abertas.",
        ),
        confirmLabel: $t("Reiniciar agora"),
        danger: true,
      });
      if (restart) await api.restartApp();
      else notify($t("O backup será aplicado na próxima abertura"));
    });
</script>

<section>
  <h3 class="section-title border-b border-line pb-1">{$t("Importar, exportar e backup")}</h3>
  <p class="mt-2 text-faint">
    {$t("Nenhum arquivo leva senhas: elas ficam só no cofre deste computador. O CSV leva apenas os dispositivos.")}
  </p>
  <div class="mt-3 flex flex-wrap gap-2">
    <button type="button" class="btn" disabled={busy} onclick={importFile}>{$t("Importar JSON ou CSV…")}</button>
    <button type="button" class="btn" disabled={busy} onclick={() => exportAs("json")}>{$t("Exportar JSON…")}</button>
    <button type="button" class="btn" disabled={busy} onclick={() => exportAs("csv")}>{$t("Exportar CSV…")}</button>
    <button type="button" class="btn" disabled={busy} onclick={backup}>{$t("Fazer backup…")}</button>
    <button type="button" class="btn" disabled={busy} onclick={restore}>{$t("Restaurar backup…")}</button>
  </div>
  {#if pending}
    <div class="mt-3 flex flex-wrap items-center gap-3 rounded border border-line bg-surface p-3" role="status">
      <p class="flex-1 text-warn">
        {$t("Há um backup esperando: ele substitui o banco na próxima abertura do Ynetconsole.")}
      </p>
      <button type="button" class="btn" disabled={busy} onclick={cancelRestore}>{$t("Cancelar restauração")}</button>
    </div>
  {/if}
  {#if summary}
    <div class="mt-3 rounded border border-line bg-surface p-3" role="status">
      <p>
        {$t("Importado: {devices}, {groups}, {credentials}. Já existentes, ignorados: {skipped}.", {
          devices: $t(pick(summary.devices, "{n} dispositivo", "{n} dispositivos"), { n: summary.devices }),
          groups: $t(pick(summary.groups, "{n} grupo", "{n} grupos"), { n: summary.groups }),
          credentials: $t(pick(summary.credentials, "{n} credencial", "{n} credenciais"), {
            n: summary.credentials,
          }),
          skipped: summary.skipped,
        })}
      </p>
      {#if summary.errors.length}
        <ul class="selectable mt-2 max-h-40 overflow-y-auto text-err">
          {#each summary.errors as error, i (i)}<li>{error}</li>{/each}
        </ul>
      {/if}
    </div>
  {/if}
</section>
