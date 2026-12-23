<script lang="ts">
  // Base dos diálogos modais sobre o <dialog> nativo: foco preso e Esc de graça.
  import X from "@lucide/svelte/icons/x";
  import { onMount, type Snippet } from "svelte";

  import { t } from "../../i18n";

  let {
    title,
    drawer = false,
    onclose,
    onsubmit,
    children,
    footer,
  }: {
    title: string;
    /** Painel lateral direito em vez de caixa central. */
    drawer?: boolean;
    onclose: () => void;
    onsubmit: () => void;
    children: Snippet;
    footer: Snippet;
  } = $props();

  let dialog: HTMLDialogElement;
  const titleId = $props.id();

  onMount(() => {
    const previous = document.activeElement;
    dialog.showModal();
    dialog.querySelector<HTMLElement>("[data-autofocus]")?.focus();
    return () => {
      dialog.close();
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
    };
  });
</script>

<dialog
  bind:this={dialog}
  aria-labelledby={titleId}
  class="border-edge bg-panel p-0 text-ink backdrop:bg-black/55
    {drawer
    ? 'mr-0 ml-auto h-full max-h-full w-[520px] max-w-full border-l'
    : 'm-auto w-[420px] max-w-[92vw] rounded-md border'}"
  oncancel={(e) => {
    // Quem manda é o estado: o componente sai quando o dono desmontar.
    e.preventDefault();
    onclose();
  }}
  onkeydown={(e) => {
    // Sem isto, um segundo Esc faz o Chromium fechar o diálogo à força,
    // ignorando o `cancel`, e o estado continuaria dizendo que está aberto.
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    onclose();
  }}
>
  <form
    class="flex flex-col {drawer ? 'h-full' : 'max-h-[86vh]'}"
    novalidate
    onsubmit={(e) => {
      e.preventDefault();
      onsubmit();
    }}
  >
    <header class="flex h-11 flex-none items-center border-b border-line pr-2 pl-4">
      <h2 id={titleId} class="mr-auto truncate text-sm font-semibold">{title}</h2>
      <button type="button" class="icon-btn" aria-label={$t("Fechar")} onclick={onclose}>
        <X size={16} />
      </button>
    </header>
    <div class="min-h-0 flex-1 overflow-y-auto p-4">
      {@render children()}
    </div>
    <footer class="flex flex-none justify-end gap-2 border-t border-line px-4 py-3">
      {@render footer()}
    </footer>
  </form>
</dialog>
