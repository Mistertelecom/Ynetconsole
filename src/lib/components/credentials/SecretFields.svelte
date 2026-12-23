<script lang="ts">
  // Senha e chave privada: os mesmos campos no dispositivo e na credencial.
  import { api, asCommandError } from "../../api/client";
  import type { AuthMethod } from "../../api/types";
  import { t } from "../../i18n";
  import { notify } from "../../stores/toasts";
  import Field from "../ui/Field.svelte";

  let {
    authMethod,
    hasStored,
    password = $bindable(),
    clearPassword = $bindable(),
    privateKeyPath = $bindable(),
    errors,
  }: {
    authMethod: AuthMethod;
    /** Já existe um segredo no cofre para este método. */
    hasStored: boolean;
    password: string;
    clearPassword: boolean;
    privateKeyPath: string;
    errors: Record<string, string>;
  } = $props();

  const isKey = $derived(authMethod === "private_key");

  async function browse() {
    try {
      const path = await api.pickPrivateKey();
      if (path) privateKeyPath = path;
    } catch (error) {
      notify(asCommandError(error).message, "error");
    }
  }
</script>

{#if isKey}
  <Field label={$t("Arquivo da chave privada")} error={errors.privateKeyPath} hint={$t("Só o caminho é salvo; a chave continua no arquivo.")}>
    {#snippet children(invalid)}
      <span class="flex gap-2">
        <input
          class="input font-mono !text-[12px]"
          bind:value={privateKeyPath}
          aria-invalid={invalid}
          spellcheck="false"
          autocomplete="off"
        />
        <button type="button" class="btn !h-[30px]" onclick={browse}>{$t("Procurar…")}</button>
      </span>
    {/snippet}
  </Field>
{/if}

<Field
  label={isKey ? $t("Frase da chave (se houver)") : $t("Senha")}
  error={errors.password}
  hint={hasStored
    ? $t("Já guardada no cofre. Deixe em branco para manter.")
    : $t("Guardada no cofre do sistema. Pode ficar em branco.")}
>
  {#snippet children(invalid)}
    <input
      class="input"
      type="password"
      bind:value={password}
      disabled={clearPassword}
      aria-invalid={invalid}
      placeholder={hasStored ? "••••••••" : ""}
      autocomplete="new-password"
    />
  {/snippet}
</Field>

{#if hasStored}
  <label class="flex items-center gap-2 text-dim">
    <input type="checkbox" bind:checked={clearPassword} onchange={() => (password = "")} />
    {isKey ? $t("Apagar a frase guardada") : $t("Apagar a senha guardada")}
  </label>
{/if}
