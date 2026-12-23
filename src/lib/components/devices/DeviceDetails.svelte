<script lang="ts">
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import Copy from "@lucide/svelte/icons/copy";
  import CopyPlus from "@lucide/svelte/icons/copy-plus";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Play from "@lucide/svelte/icons/play";
  import Star from "@lucide/svelte/icons/star";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";

  import { duplicate, removeDevice, toggleFavorite } from "../../actions";
  import { api } from "../../api/client";
  import type { Device } from "../../api/types";
  import { groupPath } from "../../domain/tree";
  import { localeTag, t, type Key } from "../../i18n";
  import { inventory } from "../../stores/inventory";
  import { connect } from "../../stores/sessions";
  import { notify } from "../../stores/toasts";
  import { editDevice, selection } from "../../stores/ui";

  let { device }: { device: Device } = $props();

  const credential = $derived($inventory.credentials.find((c) => c.id === device.credentialId));
  const username = $derived(credential?.username ?? device.username);
  const hasSecret = $derived(credential?.hasSecret ?? device.hasSecret);
  const keyPath = $derived(credential?.privateKeyPath ?? device.privateKeyPath);
  const group = $derived(groupPath($inventory.groups, device.groupId).join(" / "));

  /**
   * Comando equivalente, para colar num terminal. Nunca inclui a senha; um
   * usuário com caracteres que o shell interpretaria fica de fora.
   */
  const command = $derived(
    device.protocol === "telnet"
      ? `telnet ${device.host} ${device.port}`
      : `ssh -p ${device.port} ${/^[\p{L}\p{N}_.@+][\p{L}\p{N}_.@+-]*$/u.test(username) ? `-l ${username} ` : ""}${device.host}`,
  );

  async function copy(text: string, done: Key) {
    try {
      await api.copyText(text);
      notify($t(done));
    } catch {
      notify($t("Não foi possível acessar a área de transferência"), "error");
    }
  }

  const date = (ms: number) =>
    new Intl.DateTimeFormat($localeTag, { dateStyle: "short", timeStyle: "short" }).format(ms);

  const authentication = $derived(
    device.authMethod === "private_key" ? $t("Chave privada") : $t("Senha"),
  );
</script>

<header class="flex h-11 flex-none items-center gap-2 border-b border-line px-3">
  <button
    type="button"
    class="icon-btn"
    aria-label={$t("Voltar à lista")}
    title={$t("Voltar à lista")}
    onclick={() => selection.set({ kind: "none" })}
  >
    <ArrowLeft size={16} />
  </button>
  <span class="h-4 w-1 flex-none rounded-full" style:background={device.color ?? "var(--color-edge)"}></span>
  <h2 class="min-w-0 truncate text-sm font-semibold" title={device.name}>{device.name}</h2>
  <span
    class="flex-none rounded border px-1.5 font-mono text-[10.5px]
      {device.protocol === 'telnet' ? 'border-warn/50 text-warn' : 'border-edge text-accent'}"
  >
    {device.protocol.toUpperCase()}
  </span>
  <button
    type="button"
    class="icon-btn"
    aria-pressed={device.favorite}
    aria-label={device.favorite ? $t("Remover dos favoritos") : $t("Adicionar aos favoritos")}
    title={device.favorite ? $t("Remover dos favoritos") : $t("Adicionar aos favoritos")}
    onclick={() => toggleFavorite(device)}
  >
    <Star size={15} class={device.favorite ? "fill-current text-warn" : ""} />
  </button>

  <div class="ml-auto flex flex-none gap-1.5">
    <button type="button" class="btn btn-primary" onclick={() => connect(device)}>
      <Play size={13} /> {$t("Conectar")}
    </button>
    <button type="button" class="btn" onclick={() => editDevice(device)}>
      <Pencil size={13} /> {$t("Editar")}
    </button>
    <button type="button" class="btn" onclick={() => duplicate(device)}>
      <CopyPlus size={13} /> {$t("Duplicar")}
    </button>
    <button type="button" class="btn btn-danger" onclick={() => removeDevice(device)}>
      <Trash2 size={13} /> {$t("Excluir")}
    </button>
  </div>
</header>

<div class="min-h-0 flex-1 overflow-y-auto">
  <div class="max-w-3xl p-5">
    {#if device.protocol === "telnet"}
      <div class="mb-4 flex gap-2.5 rounded border border-warn/40 bg-warn/10 p-3" role="note">
        <TriangleAlert size={16} class="mt-px flex-none text-warn" />
        <p>
          <strong class="font-semibold text-warn">{$t("Telnet não é criptografado.")}</strong>
          {$t("Usuário, senha e tudo o que for digitado trafegam em texto puro.")}
          {$t("Use só em rede de gerência isolada, e prefira SSH quando o equipamento permitir.")}
        </p>
      </div>
    {/if}

    <div class="mb-5 flex items-center gap-2 rounded border border-line bg-panel px-3 py-2">
      <code class="selectable min-w-0 flex-1 truncate font-mono text-[13px]" title={command}>{command}</code>
      <button type="button" class="btn" onclick={() => copy(device.host, "Endereço copiado")}>
        <Copy size={13} /> {$t("Endereço")}
      </button>
      <button type="button" class="btn" onclick={() => copy(command, "Comando copiado")}>
        <Copy size={13} /> {$t("Comando")}
      </button>
    </div>

    {#snippet field(label: Key, value: string, mono = false)}
      <dt class="text-faint">{$t(label)}</dt>
      <dd class="selectable min-w-0 break-words {mono ? 'font-mono text-[12px]' : ''}">{value || "—"}</dd>
    {/snippet}

    {#snippet section(title: Key)}
      <h3 class="section-title col-span-2 mt-4 border-b border-line pb-1 first:mt-0">{$t(title)}</h3>
    {/snippet}

    <dl class="grid grid-cols-[150px_minmax(0,1fr)] gap-x-4 gap-y-1.5">
      {@render section("Acesso")}
      {@render field("Endereço", device.host, true)}
      {@render field("Porta", String(device.port), true)}
      {@render field("Credencial", credential ? $t("{name} (salva)", { name: credential.name }) : $t("Própria deste dispositivo"))}
      {@render field("Usuário", username, true)}
      {@render field("Autenticação", authentication)}
      {#if device.authMethod === "private_key"}
        {@render field("Arquivo da chave", keyPath ?? "", true)}
        {@render field("Frase da chave", hasSecret ? $t("Guardada no cofre") : $t("Não informada"))}
      {:else}
        {@render field("Senha", hasSecret ? $t("Guardada no cofre") : $t("Não salva"))}
      {/if}

      {@render section("Identificação")}
      {@render field("Grupo", group || $t("Sem grupo"))}
      {@render field("Fabricante", device.vendor)}
      {@render field("Modelo", device.model)}
      <dt class="text-faint">{$t("Tags")}</dt>
      <dd class="flex flex-wrap gap-1">
        {#each device.tags as tag (tag)}
          <span class="rounded border border-edge px-1.5 text-[11.5px] text-dim">{tag}</span>
        {:else}
          —
        {/each}
      </dd>
      <dt class="text-faint">{$t("Descrição")}</dt>
      <dd class="selectable min-w-0 break-words whitespace-pre-wrap">{device.description || "—"}</dd>

      {@render section("Conexão e terminal")}
      {@render field("Timeout", `${device.connectTimeoutSecs} s`)}
      {@render field("Keepalive", device.keepaliveSecs ? $t("a cada {n} s", { n: device.keepaliveSecs }) : $t("desligado"))}
      {#if device.protocol === "ssh"}
        {@render field(
          "Chave do servidor",
          device.hostKeyPolicy === "strict" ? $t("Somente chaves já registradas") : $t("Perguntar na primeira conexão"),
        )}
      {/if}
      {@render field("Terminal", device.terminalType, true)}
      {@render field("Charset", device.charset, true)}
      {#if device.protocol === "ssh" && device.legacySsh}
        <dt class="text-faint">{$t("Compatibilidade")}</dt>
        <dd class="text-warn">{$t("Algoritmos SSH antigos permitidos")}</dd>
      {/if}
    </dl>

    <p class="mt-5 text-[11.5px] text-faint tabular-nums">
      {$t("Cadastrado em {created} · alterado em {updated}", {
        created: date(device.createdAt),
        updated: date(device.updatedAt),
      })}
    </p>
  </div>
</div>
