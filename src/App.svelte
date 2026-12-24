<script lang="ts">
  // Só monta as partes da janela; o comportamento fica em cada uma.
  import { onMount } from "svelte";

  import NavRail from "./lib/components/layout/NavRail.svelte";
  import Sidebar from "./lib/components/layout/Sidebar.svelte";
  import StatusBar from "./lib/components/layout/StatusBar.svelte";
  import Workspace from "./lib/components/layout/Workspace.svelte";
  import CredentialForm from "./lib/components/credentials/CredentialForm.svelte";
  import CommandBook from "./lib/components/terminal/CommandBook.svelte";
  import DeviceForm from "./lib/components/devices/DeviceForm.svelte";
  import QuestionDialog from "./lib/components/terminal/QuestionDialog.svelte";
  import ContextMenu from "./lib/components/ui/ContextMenu.svelte";
  import PromptDialog from "./lib/components/ui/PromptDialog.svelte";
  import Toasts from "./lib/components/ui/Toasts.svelte";
  import { api } from "./lib/api/client";
  import { initialize, loadState } from "./lib/stores/inventory";
  import { questions } from "./lib/stores/sessions";
  import { bookOpen, credentialEditor, deviceEditor, view } from "./lib/stores/ui";
  import { globalShortcuts, suppressWebviewMenu } from "./lib/shortcuts";

  onMount(() => {
    // Depois de um recarregamento, sessões antigas não têm mais aba.
    api.closeAllSessions().catch(() => {});
    void initialize();
  });

  const showTree = $derived($view === "devices" || $view === "favorites" || $view === "terminal");
</script>

<svelte:window onkeydown={globalShortcuts} oncontextmenu={suppressWebviewMenu} />

<div class="flex h-full flex-col">
  <div class="flex min-h-0 flex-1">
    <NavRail />
    {#if showTree && $loadState === "ready"}
      <Sidebar />
    {/if}
    {#if $bookOpen && $loadState === "ready"}<CommandBook />{/if}
    <Workspace />
  </div>
  <StatusBar />
</div>

{#if $deviceEditor}
  <DeviceForm editor={$deviceEditor} />
{/if}
{#if $credentialEditor}
  <CredentialForm credential={$credentialEditor.credential} />
{/if}
{#if $questions[0]}
  {#key `${$questions[0].key}:${$questions[0].event.question}`}
    <QuestionDialog tabKey={$questions[0].key} event={$questions[0].event} />
  {/key}
{/if}
<PromptDialog />
<ContextMenu />
<Toasts />
