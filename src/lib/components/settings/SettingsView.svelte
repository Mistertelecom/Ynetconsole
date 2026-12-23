<script lang="ts">
  import { get } from "svelte/store";

  import { api, asCommandError } from "../../api/client";
  import { t } from "../../i18n";
  import { appInfo, settings } from "../../stores/inventory";
  import { notify } from "../../stores/toasts";
  import Field from "../ui/Field.svelte";
  import DataTools from "./DataTools.svelte";
  import KnownHosts from "./KnownHosts.svelte";

  const draft = $state({ ...get(settings) });
  let errors = $state<Record<string, string>>({});

  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify($settings));

  async function save(event: SubmitEvent) {
    event.preventDefault();
    errors = {};
    try {
      settings.set(
        await api.saveSettings({
          defaultUsername: draft.defaultUsername,
          defaultConnectTimeoutSecs: Math.max(0, Math.trunc(draft.defaultConnectTimeoutSecs ?? 0)),
          defaultKeepaliveSecs: Math.max(0, Math.trunc(draft.defaultKeepaliveSecs ?? 0)),
          terminalFontSize: Math.max(0, Math.trunc(draft.terminalFontSize ?? 0)),
          scrollbackLines: Math.max(0, Math.trunc(draft.scrollbackLines ?? 0)),
          autoReconnect: draft.autoReconnect,
          confirmMultilinePaste: draft.confirmMultilinePaste,
          copyOnSelect: draft.copyOnSelect,
          highlightOutput: draft.highlightOutput,
          language: draft.language,
        }),
      );
      Object.assign(draft, get(settings));
      notify($t("Ajustes salvos"));
    } catch (error) {
      const { message, field } = asCommandError(error);
      if (field) errors = { [field]: message };
      else notify(message, "error");
    }
  }
</script>

<header class="flex h-11 flex-none items-center border-b border-line px-4">
  <h2 class="text-sm font-semibold">{$t("Ajustes")}</h2>
</header>

<div class="min-h-0 flex-1 overflow-y-auto">
  <div class="flex max-w-xl flex-col gap-8 p-5">
    <form class="flex flex-col gap-3" novalidate onsubmit={save}>
      <h3 class="section-title border-b border-line pb-1">Idioma / Language</h3>
      <select class="input !w-64" bind:value={draft.language} aria-label="Idioma / Language">
        <option value="auto">Automático / Automatic</option>
        <option value="pt">Português</option>
        <option value="en">English</option>
      </select>

      <h3 class="section-title border-b border-line pb-1">{$t("Padrões para um dispositivo novo")}</h3>
      <Field label={$t("Usuário")} error={errors.defaultUsername}>
        {#snippet children(invalid)}
          <input class="input font-mono" bind:value={draft.defaultUsername} aria-invalid={invalid} spellcheck="false" autocomplete="off" />
        {/snippet}
      </Field>
      <div class="grid grid-cols-2 gap-2">
        <Field label={$t("Timeout de conexão (s)")} error={errors.defaultConnectTimeoutSecs}>
          {#snippet children(invalid)}
            <input class="input" type="number" min="1" max="600" bind:value={draft.defaultConnectTimeoutSecs} aria-invalid={invalid} />
          {/snippet}
        </Field>
        <Field label={$t("Keepalive (s, 0 desliga)")} error={errors.defaultKeepaliveSecs}>
          {#snippet children(invalid)}
            <input class="input" type="number" min="0" max="3600" bind:value={draft.defaultKeepaliveSecs} aria-invalid={invalid} />
          {/snippet}
        </Field>
      </div>
      <h3 class="section-title mt-3 border-b border-line pb-1">{$t("Terminal e sessões")}</h3>
      <div class="grid grid-cols-2 gap-2">
        <Field label={$t("Tamanho da fonte")} error={errors.terminalFontSize}>
          {#snippet children(invalid)}
            <input class="input" type="number" min="8" max="32" bind:value={draft.terminalFontSize} aria-invalid={invalid} />
          {/snippet}
        </Field>
        <Field label={$t("Linhas de histórico")} error={errors.scrollbackLines}>
          {#snippet children(invalid)}
            <input class="input" type="number" min="100" max="100000" bind:value={draft.scrollbackLines} aria-invalid={invalid} />
          {/snippet}
        </Field>
      </div>
      <label class="flex items-center gap-2">
        <input type="checkbox" bind:checked={draft.autoReconnect} /> {$t("Reconectar quando a conexão cair")}
      </label>
      <label class="flex items-center gap-2">
        <input type="checkbox" bind:checked={draft.confirmMultilinePaste} /> {$t("Confirmar antes de colar várias linhas")}
      </label>
      <label class="flex items-center gap-2">
        <input type="checkbox" bind:checked={draft.copyOnSelect} /> {$t("Copiar ao selecionar")}
      </label>
      <label class="flex items-center gap-2">
        <input type="checkbox" bind:checked={draft.highlightOutput} /> {$t("Destacar IPs, interfaces e estados no terminal")}
      </label>
      <button type="submit" class="btn btn-primary self-start" disabled={!dirty}>{$t("Salvar ajustes")}</button>
    </form>

    <DataTools />
    <KnownHosts />

    <section>
      <h3 class="section-title border-b border-line pb-1">{$t("Onde ficam os dados")}</h3>
      <dl class="mt-2 grid grid-cols-[110px_minmax(0,1fr)] gap-x-3 gap-y-1.5">
        <dt class="text-faint">{$t("Banco")}</dt>
        <dd class="selectable font-mono text-[12px] break-all">{$appInfo?.dataDir}</dd>
        <dt class="text-faint">{$t("Senhas")}</dt>
        <dd>{$appInfo?.vault}</dd>
        <dt class="text-faint">{$t("Logs")}</dt>
        <dd class="selectable font-mono text-[12px] break-all">{$appInfo?.logDir}</dd>
        <dt class="text-faint">{$t("Versão")}</dt>
        <dd class="tabular-nums">{$appInfo?.version}</dd>
      </dl>
    </section>
  </div>
</div>
