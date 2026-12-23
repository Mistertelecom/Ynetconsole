<script lang="ts">
  import { get } from "svelte/store";

  import { api, asCommandError } from "../../api/client";
  import { appInfo, settings } from "../../stores/inventory";
  import { notify } from "../../stores/toasts";
  import Field from "../ui/Field.svelte";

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
        }),
      );
      Object.assign(draft, get(settings));
      notify("Ajustes salvos");
    } catch (error) {
      const { message, field } = asCommandError(error);
      if (field) errors = { [field]: message };
      else notify(message, "error");
    }
  }
</script>

<header class="flex h-11 flex-none items-center border-b border-line px-4">
  <h2 class="text-sm font-semibold">Ajustes</h2>
</header>

<div class="min-h-0 flex-1 overflow-y-auto">
  <div class="flex max-w-xl flex-col gap-8 p-5">
    <form class="flex flex-col gap-3" novalidate onsubmit={save}>
      <h3 class="section-title border-b border-line pb-1">Padrões para um dispositivo novo</h3>
      <Field label="Usuário" error={errors.defaultUsername}>
        {#snippet children(invalid)}
          <input class="input font-mono" bind:value={draft.defaultUsername} aria-invalid={invalid} spellcheck="false" autocomplete="off" />
        {/snippet}
      </Field>
      <div class="grid grid-cols-2 gap-2">
        <Field label="Timeout de conexão (s)" error={errors.defaultConnectTimeoutSecs}>
          {#snippet children(invalid)}
            <input class="input" type="number" min="1" max="600" bind:value={draft.defaultConnectTimeoutSecs} aria-invalid={invalid} />
          {/snippet}
        </Field>
        <Field label="Keepalive (s, 0 desliga)" error={errors.defaultKeepaliveSecs}>
          {#snippet children(invalid)}
            <input class="input" type="number" min="0" max="3600" bind:value={draft.defaultKeepaliveSecs} aria-invalid={invalid} />
          {/snippet}
        </Field>
      </div>
      <button type="submit" class="btn btn-primary self-start" disabled={!dirty}>Salvar ajustes</button>
    </form>

    <section>
      <h3 class="section-title border-b border-line pb-1">Onde ficam os dados</h3>
      <dl class="mt-2 grid grid-cols-[110px_minmax(0,1fr)] gap-x-3 gap-y-1.5">
        <dt class="text-faint">Banco</dt>
        <dd class="selectable font-mono text-[12px] break-all">{$appInfo?.dataDir}</dd>
        <dt class="text-faint">Senhas</dt>
        <dd>{$appInfo?.vault}</dd>
        <dt class="text-faint">Logs</dt>
        <dd class="selectable font-mono text-[12px] break-all">{$appInfo?.logDir}</dd>
        <dt class="text-faint">Versão</dt>
        <dd class="tabular-nums">{$appInfo?.version}</dd>
      </dl>
    </section>
  </div>
</div>
