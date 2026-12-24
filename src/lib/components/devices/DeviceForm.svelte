<script lang="ts">
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import { tick, untrack } from "svelte";
  import { get } from "svelte/store";

  import { api, asCommandError } from "../../api/client";
  import type { Device } from "../../api/types";
  import { createDraft, DEFAULT_PORTS, toInput } from "../../domain/draft";
  import { jumpCandidates } from "../../domain/path";
  import { byName, groupPath } from "../../domain/tree";
  import { t, type Key } from "../../i18n";
  import { askConfirm } from "../../stores/dialogs";
  import { inventory, refresh, settings } from "../../stores/inventory";
  import { notify } from "../../stores/toasts";
  import { deviceEditor, selection } from "../../stores/ui";
  import SecretFields from "../credentials/SecretFields.svelte";
  import Dialog from "../ui/Dialog.svelte";
  import Field from "../ui/Field.svelte";

  let { editor }: { editor: { device: Device | null; groupId: string | null } } = $props();

  // O formulário é uma cópia do momento em que abriu.
  const device = untrack(() => editor.device);
  const initial = createDraft(
    device,
    untrack(() => editor.groupId),
    get(settings),
    get(inventory).credentials,
  );
  const draft = $state({ ...initial });

  let errors = $state<Record<string, string>>({});
  let failure = $state("");
  let saving = $state(false);
  let content: HTMLElement | undefined = $state();

  const colors: { value: string; label: Key }[] = [
    { value: "", label: "Sem cor" },
    { value: "#84b4d8", label: "Azul" },
    { value: "#45c486", label: "Verde" },
    { value: "#deae4b", label: "Amarelo" },
    { value: "#e86b63", label: "Vermelho" },
    { value: "#b497d6", label: "Lilás" },
    { value: "#d9945a", label: "Laranja" },
  ];

  const credential = $derived($inventory.credentials.find((c) => c.id === draft.credentialId));
  const telnet = $derived(draft.protocol === "telnet");
  const hasStored = $derived(
    !!device && device.hasSecret && !device.credentialId && device.authMethod === draft.authMethod,
  );
  const groupOptions = $derived(
    $inventory.groups
      .map((g) => ({ id: g.id, name: groupPath($inventory.groups, g.id).join(" / ") }))
      .sort(byName),
  );
  const jumpOptions = $derived(
    jumpCandidates($inventory.devices, device?.id ?? null)
      .map((d) => ({
        id: d.id,
        // Nome repetido entre clientes é comum: o grupo e o endereço desempatam.
        name: `${[...groupPath($inventory.groups, d.groupId), d.name].join(" / ")} (${d.host})`,
      }))
      .sort(byName),
  );
  const vendors = $derived([...new Set($inventory.devices.map((d) => d.vendor).filter(Boolean))].sort());

  function setProtocol(protocol: "ssh" | "telnet") {
    // Acompanha a porta padrão, sem tocar numa porta escolhida à mão.
    if (draft.port === DEFAULT_PORTS[draft.protocol]) draft.port = DEFAULT_PORTS[protocol];
    draft.protocol = protocol;
    if (protocol === "telnet") draft.authMethod = "password";
  }

  async function close() {
    if (JSON.stringify(draft) !== JSON.stringify(initial)) {
      const discard = await askConfirm({
        title: $t("Descartar alterações?"),
        message: $t("O que você preencheu neste formulário não foi salvo."),
        confirmLabel: $t("Descartar"),
        danger: true,
      });
      if (!discard) return;
    }
    deviceEditor.set(null);
  }

  async function save() {
    if (saving) return;
    saving = true;
    errors = {};
    failure = "";
    try {
      const input = toInput(draft);
      const saved = device
        ? await api.updateDevice(device.id, input)
        : await api.createDevice(input);
      await refresh();
      selection.set({ kind: "device", id: saved.id });
      deviceEditor.set(null);
      notify(device ? $t("Alterações salvas") : $t("Dispositivo cadastrado"));
    } catch (error) {
      const { message, field } = asCommandError(error);
      if (field) errors = { [field]: message };
      else failure = message;
      await tick();
      const invalid = content?.querySelector<HTMLElement>('[aria-invalid="true"]');
      invalid?.closest("details")?.setAttribute("open", "");
      invalid?.scrollIntoView({ block: "center" });
      invalid?.focus();
      // Campo sem marcação própria: a mensagem aparece no rodapé.
      if (field && !invalid) failure = message;
    } finally {
      saving = false;
    }
  }
</script>

<Dialog title={device ? $t("Editar {name}", { name: device.name }) : $t("Novo dispositivo")} drawer onclose={close} onsubmit={save}>
  <div bind:this={content} class="flex flex-col gap-3">
    <h3 class="section-title">{$t("Conexão")}</h3>
    <Field label={$t("Nome")} error={errors.name}>
      {#snippet children(invalid)}
        <input class="input" data-autofocus bind:value={draft.name} aria-invalid={invalid} maxlength="100" autocomplete="off" />
      {/snippet}
    </Field>

    <div>
      <span class="mb-1 block text-dim" id="protocol-label">{$t("Protocolo")}</span>
      <div class="flex w-48 rounded border border-edge p-0.5" role="group" aria-labelledby="protocol-label">
        {#each ["ssh", "telnet"] as const as protocol (protocol)}
          <button
            type="button"
            class="flex-1 rounded-[3px] py-0.5 font-mono text-[12px] uppercase
              {draft.protocol === protocol ? 'bg-raised text-ink' : 'text-faint hover:text-ink'}"
            aria-pressed={draft.protocol === protocol}
            onclick={() => setProtocol(protocol)}
          >
            {protocol}
          </button>
        {/each}
      </div>
    </div>

    {#if telnet}
      <div class="flex gap-2 rounded border border-warn/40 bg-warn/10 p-2.5" role="alert">
        <TriangleAlert size={15} class="mt-px flex-none text-warn" />
        <p class="text-[12px]">
          <strong class="font-semibold text-warn">{$t("Telnet não é criptografado:")}</strong>
          {$t("usuário e senha passam em texto puro pela rede.")}
        </p>
      </div>
    {/if}

    <div class="grid grid-cols-[minmax(0,1fr)_96px] gap-2">
      <Field label={$t("IP ou hostname")} error={errors.host}>
        {#snippet children(invalid)}
          <input class="input font-mono" bind:value={draft.host} aria-invalid={invalid} spellcheck="false" autocomplete="off" />
        {/snippet}
      </Field>
      <Field label={$t("Porta")} error={errors.port}>
        {#snippet children(invalid)}
          <input class="input font-mono" type="number" min="1" max="65535" bind:value={draft.port} aria-invalid={invalid} />
        {/snippet}
      </Field>
    </div>

    <Field label={$t("Grupo")} error={errors.groupId}>
      {#snippet children(invalid)}
        <select class="input" bind:value={draft.groupId} aria-invalid={invalid}>
          <option value="">{$t("Sem grupo")}</option>
          {#each groupOptions as option (option.id)}
            <option value={option.id}>{option.name}</option>
          {/each}
        </select>
      {/snippet}
    </Field>

    <Field
      label={$t("Salto SSH")}
      error={errors.jumpDeviceId}
      hint={draft.jumpDeviceId
        ? $t("Entra primeiro neste equipamento e, por dentro dele, chega ao destino. Ele precisa permitir encaminhamento TCP.")
        : undefined}
    >
      {#snippet children(invalid)}
        <select class="input" bind:value={draft.jumpDeviceId} aria-invalid={invalid}>
          <option value="">{$t("Conexão direta, sem salto")}</option>
          {#each jumpOptions as option (option.id)}
            <option value={option.id}>{option.name}</option>
          {/each}
        </select>
      {/snippet}
    </Field>

    <h3 class="section-title mt-2 border-t border-line pt-3">{$t("Acesso")}</h3>
    <Field label={$t("Credencial")} error={errors.credentialId}>
      {#snippet children(invalid)}
        <select class="input" bind:value={draft.credentialId} aria-invalid={invalid}>
          <option value="">{$t("Própria deste dispositivo")}</option>
          {#each $inventory.credentials as option (option.id)}
            <option value={option.id} disabled={telnet && option.authMethod === "private_key"}>
              {option.name} ({option.username})
            </option>
          {/each}
        </select>
      {/snippet}
    </Field>

    {#if credential}
      <p class="rounded border border-line bg-surface px-2.5 py-2 text-dim">
        {$t("Usuário")} <span class="font-mono text-ink">{credential.username}</span>{credential.authMethod === "private_key"
          ? $t(", por chave privada. Para mudar, edite a credencial.")
          : $t(", por senha. Para mudar, edite a credencial.")}
      </p>
    {:else}
      <div class="grid gap-2 {telnet ? '' : 'grid-cols-2'}">
        <Field label={$t("Usuário")} error={errors.username}>
          {#snippet children(invalid)}
            <input class="input font-mono" bind:value={draft.username} aria-invalid={invalid} spellcheck="false" autocomplete="off" />
          {/snippet}
        </Field>
        {#if !telnet}
          <Field label={$t("Autenticação")} error={errors.authMethod}>
            {#snippet children(invalid)}
              <select class="input" bind:value={draft.authMethod} aria-invalid={invalid} onchange={() => (draft.clearPassword = false)}>
                <option value="password">{$t("Senha")}</option>
                <option value="private_key">{$t("Chave privada SSH")}</option>
              </select>
            {/snippet}
          </Field>
        {/if}
      </div>
      <SecretFields
        authMethod={draft.authMethod}
        {hasStored}
        bind:password={draft.password}
        bind:clearPassword={draft.clearPassword}
        bind:privateKeyPath={draft.privateKeyPath}
        {errors}
      />
    {/if}

    <h3 class="section-title mt-2 border-t border-line pt-3">{$t("Identificação")}</h3>
    <div class="grid grid-cols-2 gap-2">
      <Field label={$t("Fabricante")} error={errors.vendor}>
        {#snippet children(invalid)}
          <input class="input" bind:value={draft.vendor} list="vendor-list" aria-invalid={invalid} autocomplete="off" />
        {/snippet}
      </Field>
      <Field label={$t("Modelo")} error={errors.model}>
        {#snippet children(invalid)}
          <input class="input" bind:value={draft.model} aria-invalid={invalid} autocomplete="off" />
        {/snippet}
      </Field>
    </div>
    <datalist id="vendor-list">
      {#each vendors as vendor (vendor)}<option value={vendor}></option>{/each}
    </datalist>

    <Field label={$t("Tags")} error={errors.tags} hint={$t("Separadas por vírgula. Ex.: borda, gpon, pop-norte")}>
      {#snippet children(invalid)}
        <input class="input" bind:value={draft.tags} aria-invalid={invalid} autocomplete="off" />
      {/snippet}
    </Field>

    <div>
      <span class="mb-1 block text-dim" id="color-label">{$t("Cor de identificação")}</span>
      <div class="flex gap-1.5" role="radiogroup" aria-labelledby="color-label">
        {#each colors as color (color.value)}
          <button
            type="button"
            role="radio"
            aria-checked={draft.color === color.value}
            aria-label={$t(color.label)}
            title={$t(color.label)}
            class="h-5 w-5 rounded-full border
              {draft.color === color.value ? 'outline-2 outline-offset-2 outline-ink' : ''}
              {color.value ? 'border-transparent' : 'border-dashed border-faint'}"
            style:background={color.value || "transparent"}
            onclick={() => (draft.color = color.value)}
          ></button>
        {/each}
      </div>
    </div>

    <Field label={$t("Descrição")} error={errors.description}>
      {#snippet children(invalid)}
        <textarea class="input" rows="3" maxlength="2000" bind:value={draft.description} aria-invalid={invalid}></textarea>
      {/snippet}
    </Field>

    <details class="mt-2 border-t border-line pt-3">
      <summary class="section-title cursor-default">{$t("Avançado")}</summary>
      <div class="mt-3 grid grid-cols-2 gap-x-2 gap-y-3">
        <Field label={$t("Timeout de conexão (s)")} error={errors.connectTimeoutSecs}>
          {#snippet children(invalid)}
            <input class="input" type="number" min="1" max="600" bind:value={draft.connectTimeoutSecs} aria-invalid={invalid} />
          {/snippet}
        </Field>
        <Field label={$t("Keepalive (s, 0 desliga)")} error={errors.keepaliveSecs}>
          {#snippet children(invalid)}
            <input class="input" type="number" min="0" max="3600" bind:value={draft.keepaliveSecs} aria-invalid={invalid} />
          {/snippet}
        </Field>
        {#if !telnet}
          <Field label={$t("Chave do servidor (fingerprint)")} class="col-span-2">
            {#snippet children()}
              <select class="input" bind:value={draft.hostKeyPolicy}>
                <option value="ask">{$t("Perguntar na primeira conexão, bloquear se mudar")}</option>
                <option value="strict">{$t("Somente chaves já registradas")}</option>
              </select>
            {/snippet}
          </Field>
          <div class="col-span-2">
            <label class="flex items-center gap-2">
              <input type="checkbox" bind:checked={draft.legacySsh} /> {$t("Permitir algoritmos SSH antigos")}
            </label>
            <p class="mt-1 text-[11.5px] text-faint">
              {$t("Para equipamentos que só falam SHA-1, CBC ou DH group1. Enfraquece a segurança desta conexão: ligue só onde precisar.")}
            </p>
          </div>
        {/if}
        <Field label={$t("Tipo de terminal")} error={errors.terminalType}>
          {#snippet children()}
            <select class="input" bind:value={draft.terminalType}>
              {#each ["xterm-256color", "xterm", "vt100", "vt220", "ansi"] as type (type)}
                <option value={type}>{type}</option>
              {/each}
            </select>
          {/snippet}
        </Field>
        <Field label={$t("Charset")} error={errors.charset}>
          {#snippet children()}
            <select class="input" bind:value={draft.charset}>
              <option value="utf-8">UTF-8</option>
              <option value="iso-8859-1">ISO-8859-1 (Latin-1)</option>
              <option value="windows-1252">Windows-1252</option>
            </select>
          {/snippet}
        </Field>
      </div>
    </details>
  </div>

  {#snippet footer()}
    {#if failure}
      <p class="mr-auto self-center text-err" role="alert">{failure}</p>
    {/if}
    <button type="button" class="btn" onclick={close}>{$t("Cancelar")}</button>
    <button type="submit" class="btn btn-primary" disabled={saving}>
      {saving ? $t("Salvando…") : device ? $t("Salvar") : $t("Cadastrar")}
    </button>
  {/snippet}
</Dialog>
