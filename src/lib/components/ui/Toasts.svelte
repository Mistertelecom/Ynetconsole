<script lang="ts">
  import CircleAlert from "@lucide/svelte/icons/circle-alert";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import X from "@lucide/svelte/icons/x";

  import { t } from "../../i18n";
  import { dismiss, toasts } from "../../stores/toasts";
</script>

<div class="pointer-events-none fixed right-3 bottom-9 z-40 flex w-80 flex-col gap-2" aria-live="polite">
  {#each $toasts as toast (toast.id)}
    <div
      class="pointer-events-auto flex items-start gap-2 rounded-md border bg-raised px-3 py-2
        {toast.kind === 'error' ? 'border-err/50' : 'border-edge'}"
      role={toast.kind === "error" ? "alert" : "status"}
    >
      {#if toast.kind === "error"}
        <CircleAlert size={15} class="mt-0.5 flex-none text-err" />
      {:else}
        <CircleCheck size={15} class="mt-0.5 flex-none text-ok" />
      {/if}
      <p class="min-w-0 flex-1 break-words">{toast.message}</p>
      <button type="button" class="text-faint hover:text-ink" aria-label={$t("Dispensar")} onclick={() => dismiss(toast.id)}>
        <X size={14} />
      </button>
    </div>
  {/each}
</div>
