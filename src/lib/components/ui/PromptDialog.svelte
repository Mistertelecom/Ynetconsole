<script lang="ts">
  import { t } from "../../i18n";
  import { prompt, type PromptRequest } from "../../stores/dialogs";
  import Dialog from "./Dialog.svelte";

  let value = $state("");

  $effect.pre(() => {
    value = $prompt?.input?.value ?? "";
  });

  function answer(request: PromptRequest, result: string | null) {
    prompt.set(null);
    request.resolve(result);
  }

  function submit(request: PromptRequest) {
    if (request.input && !value.trim()) return;
    answer(request, request.input ? value : "");
  }
</script>

{#if $prompt}
  {const request = $derived($prompt)}
  <Dialog title={request.title} onclose={() => answer(request, null)} onsubmit={() => submit(request)}>
    {#if request.message}
      <p class="break-words text-dim">{request.message}</p>
    {/if}
    {#if request.detail}
      <pre class="selectable max-h-60 overflow-auto rounded border border-line bg-bg p-2 font-mono text-[12px]">{request.detail}</pre>
    {/if}
    {#if request.input}
      <label class="block">
        <span class="mb-1 block text-dim">{request.input.label}</span>
        <input
          class="input"
          data-autofocus
          maxlength={request.input.maxLength}
          autocomplete="off"
          bind:value
        />
      </label>
    {/if}
    {#snippet footer()}
      <button
        type="button"
        class="btn"
        data-autofocus={request.danger || request.detail ? true : undefined}
        onclick={() => answer(request, null)}
      >
        {$t("Cancelar")}
      </button>
      <button
        type="submit"
        class="btn {request.danger ? 'btn-danger' : 'btn-primary'}"
        disabled={!!request.input && !value.trim()}
      >
        {request.confirmLabel}
      </button>
    {/snippet}
  </Dialog>
{/if}
