<script lang="ts">
  // Chave de servidor desconhecida ou dados que o equipamento pede.
  import ShieldAlert from "@lucide/svelte/icons/shield-alert";

  import { t } from "../../i18n";
  import { answer, tabs, type QuestionEvent } from "../../stores/sessions";
  import Dialog from "../ui/Dialog.svelte";

  let { tabKey, event }: { tabKey: number; event: QuestionEvent } = $props();

  let values = $state<string[]>([]);
  const title = $derived($tabs.find((t) => t.key === tabKey)?.title ?? "");

  const cancel = () =>
    answer(
      tabKey,
      event.question,
      event.type === "hostKey" ? { kind: "hostKey", trust: false } : { kind: "input", values: null },
    );

  function submit() {
    if (event.type === "hostKey") {
      answer(tabKey, event.question, { kind: "hostKey", trust: true });
    } else {
      answer(tabKey, event.question, {
        kind: "input",
        values: event.prompts.map((_, i) => values[i] ?? ""),
      });
    }
  }
</script>

<Dialog
  title={event.type === "hostKey" ? $t("Chave do servidor desconhecida") : `${title}: ${event.title}`}
  onclose={cancel}
  onsubmit={submit}
>
  {#if event.type === "hostKey"}
    <div class="flex gap-3">
      <ShieldAlert size={22} class="flex-none text-warn" />
      <div class="min-w-0">
        <p>
          {$t("Primeira conexão com")} <span class="font-mono">{event.host}:{event.port}</span>. {$t(
            "Confira a impressão digital no próprio equipamento antes de confiar.",
          )}
        </p>
        <dl class="mt-3 grid grid-cols-[80px_minmax(0,1fr)] gap-y-1">
          <dt class="text-faint">{$t("Tipo")}</dt>
          <dd class="font-mono text-[12px]">{event.algorithm}</dd>
          <dt class="text-faint">{$t("Impressão")}</dt>
          <dd class="selectable font-mono text-[12px] break-all">{event.fingerprint}</dd>
        </dl>
      </div>
    </div>
  {:else}
    <div class="flex flex-col gap-3">
      {#if event.instructions}
        <p class="whitespace-pre-wrap text-dim">{event.instructions}</p>
      {/if}
      {#each event.prompts as prompt, i (i)}
        <label class="block">
          <span class="mb-1 block text-dim">{prompt.label}</span>
          <input
            class="input font-mono"
            type={prompt.echo ? "text" : "password"}
            autocomplete="off"
            spellcheck="false"
            data-autofocus={i === 0 ? true : undefined}
            bind:value={values[i]}
          />
        </label>
      {/each}
    </div>
  {/if}

  {#snippet footer()}
    <button type="button" class="btn" data-autofocus={event.type === "hostKey" ? true : undefined} onclick={cancel}>
      {$t("Cancelar")}
    </button>
    <button type="submit" class="btn btn-primary">
      {event.type === "hostKey" ? $t("Confiar e conectar") : $t("Enviar")}
    </button>
  {/snippet}
</Dialog>
