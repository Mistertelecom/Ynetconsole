<script lang="ts">
  // Rótulo, controle e mensagem de erro de um campo de formulário.
  import type { Snippet } from "svelte";

  let {
    label,
    error,
    hint,
    class: extra = "",
    children,
  }: {
    label: string;
    error?: string | undefined;
    hint?: string | undefined;
    class?: string;
    children: Snippet<[boolean]>;
  } = $props();
</script>

<div class="min-w-0 {extra}">
  <label class="block">
    <span class="mb-1 block text-dim">{label}</span>
    {@render children(!!error)}
  </label>
  {#if error}
    <p class="mt-1 text-[12px] text-err" role="alert">{error}</p>
  {:else if hint}
    <p class="mt-1 text-[11.5px] text-faint">{hint}</p>
  {/if}
</div>
