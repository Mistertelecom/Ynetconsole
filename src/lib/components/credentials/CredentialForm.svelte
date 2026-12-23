<script lang="ts">
  import { untrack } from "svelte";

  import { api, asCommandError } from "../../api/client";
  import type { AuthMethod, Credential } from "../../api/types";
  import { t } from "../../i18n";
  import { pick } from "../../i18n/plural";
  import { refresh } from "../../stores/inventory";
  import { notify } from "../../stores/toasts";
  import { credentialEditor } from "../../stores/ui";
  import Dialog from "../ui/Dialog.svelte";
  import Field from "../ui/Field.svelte";
  import SecretFields from "./SecretFields.svelte";

  let { credential }: { credential: Credential | null } = $props();

  const current = untrack(() => credential);
  const draft = $state({
    name: current?.name ?? "",
    username: current?.username ?? "",
    authMethod: (current?.authMethod ?? "password") as AuthMethod,
    privateKeyPath: current?.privateKeyPath ?? "",
    password: "",
    clearPassword: false,
  });

  let errors = $state<Record<string, string>>({});
  let failure = $state("");
  let saving = $state(false);

  const close = () => credentialEditor.set(null);

  async function save() {
    if (saving) return;
    saving = true;
    errors = {};
    failure = "";
    const input = {
      ...draft,
      privateKeyPath: draft.privateKeyPath || null,
      password: draft.password || null,
    };
    try {
      if (current) await api.updateCredential(current.id, input);
      else await api.createCredential(input);
      await refresh();
      close();
      notify(current ? $t("Credencial atualizada") : $t("Credencial criada"));
    } catch (error) {
      const { message, field } = asCommandError(error);
      if (field) errors = { [field]: message };
      else failure = message;
    } finally {
      saving = false;
    }
  }
</script>

<Dialog title={current ? $t("Editar credencial") : $t("Nova credencial")} onclose={close} onsubmit={save}>
  <div class="flex flex-col gap-3">
    <Field label={$t("Nome da credencial")} error={errors.name} hint={$t("Ex.: NOC roteadores, suporte OLTs")}>
      {#snippet children(invalid)}
        <input class="input" data-autofocus bind:value={draft.name} aria-invalid={invalid} maxlength="64" autocomplete="off" />
      {/snippet}
    </Field>
    <Field label={$t("Usuário")} error={errors.username}>
      {#snippet children(invalid)}
        <input class="input font-mono" bind:value={draft.username} aria-invalid={invalid} spellcheck="false" autocomplete="off" />
      {/snippet}
    </Field>
    <Field label={$t("Autenticação")} error={errors.authMethod}>
      {#snippet children(invalid)}
        <select class="input" bind:value={draft.authMethod} aria-invalid={invalid} onchange={() => (draft.clearPassword = false)}>
          <option value="password">{$t("Senha")}</option>
          <option value="private_key">{$t("Chave privada SSH")}</option>
        </select>
      {/snippet}
    </Field>
    <SecretFields
      authMethod={draft.authMethod}
      hasStored={!!current?.hasSecret && current.authMethod === draft.authMethod}
      bind:password={draft.password}
      bind:clearPassword={draft.clearPassword}
      bind:privateKeyPath={draft.privateKeyPath}
      {errors}
    />
    {#if current && current.deviceCount > 0}
      <p class="text-dim">
        {$t(
          pick(
            current.deviceCount,
            "Usada por {n} dispositivo: a mudança vale para todos.",
            "Usada por {n} dispositivos: a mudança vale para todos.",
          ),
          { n: current.deviceCount },
        )}
      </p>
    {/if}
    {#if failure}<p class="text-err" role="alert">{failure}</p>{/if}
  </div>
  {#snippet footer()}
    <button type="button" class="btn" onclick={close}>{$t("Cancelar")}</button>
    <button type="submit" class="btn btn-primary" disabled={saving}>
      {saving ? $t("Salvando…") : $t("Salvar")}
    </button>
  {/snippet}
</Dialog>
