<script lang="ts">
  // Comandos usuais do equipamento da janela ativa. Nada aqui executa sozinho:
  // copiar e escrever no terminal deixam o Enter para a pessoa.
  import Check from "@lucide/svelte/icons/check";
  import Copy from "@lucide/svelte/icons/copy";
  import Search from "@lucide/svelte/icons/search";
  import SquareTerminal from "@lucide/svelte/icons/square-terminal";

  import { api } from "../../api/client";
  import { BOOKS, bookOf, fill, parts } from "../../domain/commands";
  import { normalize } from "../../domain/tree";
  import { t, tr } from "../../i18n";
  import { inventory } from "../../stores/inventory";
  import { sessionOf, type Tab } from "../../stores/sessions";
  import { notify } from "../../stores/toasts";
  import { bookChoice, commandValues } from "../../stores/ui";
  import DeviceMark from "../devices/DeviceMark.svelte";

  let { tab }: { tab: Tab } = $props();

  let term = $state("");
  let copied = $state<string | null>(null);
  let timer = 0;

  const device = $derived($inventory.devices.find((d) => d.id === tab.deviceId));
  const book = $derived(BOOKS.find((b) => b.id === $bookChoice[tab.deviceId]) ?? bookOf(device));
  const values = $derived($commandValues[tab.deviceId] ?? {});
  const connected = $derived(tab.state === "connected");
  const sections = $derived.by(() => {
    const wanted = normalize(term).trim();
    return (book?.sections ?? [])
      .map((s) => ({
        ...s,
        commands: s.commands.filter((c) =>
          normalize(`${$t(s.title)} ${$t(c.about)} ${fill(c.text, values)}`).includes(wanted),
        ),
      }))
      .filter((s) => s.commands.length > 0);
  });

  function setValue(name: string, value: string) {
    commandValues.update((all) => ({ ...all, [tab.deviceId]: { ...all[tab.deviceId], [name]: value } }));
  }

  async function copy(text: string) {
    try {
      await api.copyText(fill(text, values));
    } catch {
      notify(tr("Não foi possível acessar a área de transferência"), "error");
      return;
    }
    copied = text;
    clearTimeout(timer);
    timer = window.setTimeout(() => (copied = null), 1500);
    // Já deixa o teclado no equipamento, pronto para colar.
    sessionOf(tab.key)?.focus();
  }

  function insert(text: string) {
    sessionOf(tab.key)?.insert(fill(text, values));
  }

  $effect(() => () => clearTimeout(timer));
</script>

<aside
  id="command-book"
  class="flex w-[340px] max-w-[45%] flex-none flex-col border-r border-line bg-panel"
  aria-label={$t("Comandos do equipamento")}
>
  <header class="flex flex-none flex-col gap-2 border-b border-line p-2.5">
    <div class="flex min-w-0 items-center gap-2">
      {#if device}<DeviceMark {device} size={16} />{/if}
      <h2 class="min-w-0 flex-1 truncate text-[13px] font-semibold">{tab.title}</h2>
      <select
        class="input !h-7 !w-auto max-w-[60%] !px-1.5 text-[12px]"
        aria-label={$t("Sistema do equipamento")}
        title={$t("Sistema do equipamento")}
        value={book?.id ?? ""}
        onchange={(e) => {
          const id = e.currentTarget.value;
          bookChoice.update((all) => ({ ...all, [tab.deviceId]: id }));
        }}
      >
        {#if !book}<option value="" disabled>{$t("Escolher…")}</option>{/if}
        {#each BOOKS as option (option.id)}
          <option value={option.id}>{option.name}</option>
        {/each}
      </select>
    </div>
    {#if book}
      <div class="relative">
        <Search size={13} class="pointer-events-none absolute top-[7px] left-2 text-faint" />
        <input
          class="input !h-7 !pl-7 text-[12px]"
          type="search"
          placeholder={$t("Buscar comando")}
          aria-label={$t("Buscar comando")}
          autocomplete="off"
          spellcheck="false"
          bind:value={term}
          onkeydown={(e) => e.key === "Escape" && (term = "")}
        />
      </div>
    {/if}
  </header>

  <div class="min-h-0 flex-1 overflow-y-auto pb-3">
    {#if !book}
      <p class="p-4 text-dim">
        {$t("Ainda não há comandos para o fabricante deste equipamento. Se ele usa um dos sistemas da lista acima, escolha-o.")}
      </p>
    {:else if sections.length === 0}
      <p class="p-4 text-dim">{$t("Nenhum comando encontrado.")}</p>
    {/if}
    {#each sections as group (group.title)}
      <section>
        <h3
          class="sticky top-0 z-10 bg-panel px-3 pt-3 pb-1 text-[12px] leading-[18px] font-semibold
            {group.changes ? 'text-warn' : 'text-accent'}"
        >
          {$t(group.title)}
        </h3>
        {#each group.commands as command (command.text)}
          <!-- O clique na linha é um atalho do botão Copiar, que atende o teclado. -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div
            class="flex cursor-pointer items-start gap-1 py-1.5 pr-1.5 pl-3 hover:bg-surface"
            onclick={(e) => !(e.target as Element).closest("input, button") && copy(command.text)}
          >
            <div class="min-w-0 flex-1">
              <p class="text-[12px] leading-[18px] text-dim">{$t(command.about)}</p>
              <p class="font-mono text-[12px] leading-5 [overflow-wrap:anywhere] text-ink">
                {#each parts(command.text) as part, i (i)}{#if "text" in part}{part.text}{:else}<input
                      class="max-w-full rounded-sm border-b border-dashed border-accent/60 bg-accent-soft/50 px-0.5 text-accent placeholder:text-accent/80 focus:border-solid focus:outline-none"
                      style:width="calc({(values[part.variable] || part.example).length}ch + 6px)"
                      aria-label={part.variable}
                      title={$t("Digite para trocar; vale para todos os comandos deste equipamento")}
                      placeholder={part.example}
                      autocomplete="off"
                      spellcheck="false"
                      value={values[part.variable] ?? ""}
                      oninput={(e) => setValue(part.variable, e.currentTarget.value)}
                      onkeydown={(e) => e.key === "Enter" && copy(command.text)}
                    />{/if}{/each}
              </p>
            </div>
            <div class="flex flex-none">
              <button
                type="button"
                class="icon-btn {copied === command.text ? '!text-ok' : ''}"
                aria-label={$t("Copiar {name}", { name: fill(command.text, values) })}
                title={copied === command.text ? $t("Copiado") : $t("Copiar")}
                onclick={() => copy(command.text)}
              >
                {#if copied === command.text}<Check size={14} />{:else}<Copy size={14} />{/if}
              </button>
              <button
                type="button"
                class="icon-btn disabled:opacity-35"
                disabled={!connected}
                aria-label={$t("Escrever {name} no terminal", { name: fill(command.text, values) })}
                title={$t("Escrever no terminal, sem enviar")}
                onclick={() => insert(command.text)}
              >
                <SquareTerminal size={14} />
              </button>
            </div>
          </div>
        {/each}
      </section>
    {/each}
  </div>
  <p class="sr-only" role="status">{copied === null ? "" : $t("Copiado")}</p>
</aside>
