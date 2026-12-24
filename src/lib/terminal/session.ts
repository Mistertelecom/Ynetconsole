// Uma sessão: o terminal da tela e o canal com o backend. Vive enquanto a aba
// existir, mesmo quando a conexão cai e é refeita.
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { Terminal } from "@xterm/xterm";

import { api, asCommandError } from "../api/client";
import type { SessionAnswer, SessionEvent, Settings } from "../api/types";
import { isMultiline, isWebLink, lineCount } from "../domain/terminal";
import { tr } from "../i18n";
import { pick } from "../i18n/plural";
import { askConfirm } from "../stores/dialogs";
import { notify } from "../stores/toasts";
import { Highlighter } from "./highlighter";
import { THEME } from "./theme";

/** Bloco máximo por chamada, abaixo do limite do backend. */
const CHUNK = 256 * 1024;

export interface SessionHooks {
  event: (event: SessionEvent) => void;
  output: () => void;
  search: () => void;
}

export class TerminalSession {
  readonly term: Terminal;
  readonly search = new SearchAddon();
  private readonly fit = new FitAddon();
  private readonly highlighter: Highlighter;
  private readonly encoder = new TextEncoder();
  private id: number | null = null;
  /** Ignora o que chega de uma conexão já substituída. */
  private generation = 0;
  private pendingAck = 0;
  private acking = false;
  private queue: Uint8Array[] = [];
  private writing = false;
  private element: HTMLElement | null = null;
  private disposed = false;

  constructor(
    readonly deviceId: string,
    private settings: Settings,
    private readonly hooks: SessionHooks,
  ) {
    this.term = new Terminal({
      allowProposedApi: true,
      cursorBlink: true,
      fontFamily: '"JetBrains Mono", Consolas, monospace',
      fontSize: settings.terminalFontSize,
      fontWeightBold: "700",
      lineHeight: 1.15,
      scrollback: settings.scrollbackLines,
      theme: THEME,
    });
    this.term.loadAddon(this.fit);
    this.term.loadAddon(this.search);
    this.term.loadAddon(new Unicode11Addon());
    this.term.unicode.activeVersion = "11";
    this.term.loadAddon(
      new WebLinksAddon((event, uri) => {
        // Exige Ctrl: a saída vem do equipamento, não é de confiança.
        if ((event.ctrlKey || event.metaKey) && isWebLink(uri)) void api.openLink(uri);
      }),
    );
    this.term.onData((text) => this.type(this.encoder.encode(text)));
    this.term.onBinary((text) => this.type(Uint8Array.from(text, (c) => c.charCodeAt(0))));
    this.term.onResize(({ cols, rows }) => {
      if (this.id !== null) api.resizeSession(this.id, cols, rows).catch(() => {});
    });
    this.term.onSelectionChange(() => {
      if (this.settings.copyOnSelect && this.term.hasSelection()) void this.copy(false);
    });
    this.term.attachCustomKeyEventHandler((event) => this.onKey(event));
    this.highlighter = new Highlighter(this.term, settings.highlightOutput);
  }

  async mount(element: HTMLElement) {
    this.element = element;
    // A fonte precisa estar carregada antes de o terminal medir as células.
    await document.fonts.load(`${this.settings.terminalFontSize}px "JetBrains Mono"`).catch(() => {});
    if (this.disposed) return;
    this.term.open(element);
    element.addEventListener("paste", this.onPasteEvent, true);
    this.refit();
    await this.connect();
  }

  /** Abre (ou reabre) a conexão neste mesmo terminal. */
  async connect() {
    const generation = ++this.generation;
    const current = () => generation === this.generation && !this.disposed;
    this.release();
    this.hooks.event({ type: "connecting" });
    try {
      const id = await api.openSession(
        this.deviceId,
        this.term.cols,
        this.term.rows,
        (bytes) => {
          if (!current()) return;
          this.hooks.output();
          this.term.write(bytes, () => {
            this.pendingAck += bytes.length;
            void this.flushAck();
          });
        },
        (event) => {
          if (!current()) return;
          if (event.type === "closed") this.id = null;
          this.hooks.event(event);
        },
      );
      if (!current()) {
        await api.closeSession(id);
        return;
      }
      this.id = id;
      // O tamanho pode ter mudado enquanto a chamada estava em andamento.
      await api.resizeSession(id, this.term.cols, this.term.rows).catch(() => {});
      await this.flushAck();
    } catch (error) {
      if (current()) {
        this.hooks.event({ type: "closed", message: asCommandError(error).message, failed: true });
      }
    }
  }

  async answer(question: number, answer: SessionAnswer) {
    if (this.id === null) return;
    try {
      await api.answerSession(this.id, question, answer);
    } catch (error) {
      notify(asCommandError(error).message, "error");
    }
  }

  private async flushAck() {
    if (this.acking) return;
    this.acking = true;
    while (this.id !== null && this.pendingAck > 0) {
      const bytes = this.pendingAck;
      this.pendingAck = 0;
      await api.ackSession(this.id, bytes).catch(() => {});
    }
    this.acking = false;
  }

  private type(bytes: Uint8Array) {
    if (this.id === null) return;
    this.queue.push(bytes);
    void this.drain();
  }

  /** Uma chamada por vez: chamadas concorrentes poderiam trocar a ordem. */
  private async drain() {
    if (this.writing) return;
    this.writing = true;
    while (this.id !== null && this.queue.length > 0) {
      const parts = this.queue.splice(0);
      const joined = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
      let offset = 0;
      for (const part of parts) {
        joined.set(part, offset);
        offset += part.length;
      }
      for (let start = 0; start < joined.length && this.id !== null; start += CHUNK) {
        await api
          .writeSession(this.id, joined.subarray(start, start + CHUNK))
          .catch((error: unknown) => {
            const { code, message } = asCommandError(error);
            if (code !== "gone") notify(message, "error");
          });
      }
    }
    this.writing = false;
  }

  private onKey(event: KeyboardEvent): boolean {
    if (event.type !== "keydown") return true;
    const key = event.key.toLowerCase();
    const mod = event.ctrlKey || event.metaKey;
    // Atalhos das abas sobem até a janela.
    if (mod && (key === "tab" || (event.shiftKey && (key === "w" || key === "d")))) return false;
    if (mod && key === "c" && (event.shiftKey || this.term.hasSelection())) {
      event.preventDefault();
      void this.copy(!event.shiftKey);
      return false;
    }
    // O próprio navegador dispara o evento `paste`, tratado abaixo.
    if ((mod && key === "v") || (event.shiftKey && key === "insert")) return false;
    if (mod && event.shiftKey && key === "f") {
      event.preventDefault();
      this.hooks.search();
      return false;
    }
    return true;
  }

  private readonly onPasteEvent = (event: ClipboardEvent) => {
    event.preventDefault();
    event.stopPropagation();
    void this.paste(event.clipboardData?.getData("text/plain") ?? "");
  };

  async copy(clear: boolean) {
    const text = this.term.getSelection();
    if (!text) return;
    try {
      await api.copyText(text);
      if (clear) this.term.clearSelection();
    } catch {
      notify(tr("Não foi possível acessar a área de transferência"), "error");
    }
  }

  async pasteClipboard() {
    try {
      await this.paste((await api.pasteText()) ?? "");
    } catch {
      notify(tr("Não foi possível ler a área de transferência"), "error");
    }
  }

  private async paste(text: string) {
    if (!text) return;
    if (this.settings.confirmMultilinePaste && isMultiline(text)) {
      const lines = lineCount(text);
      const preview = text.length > 4000 ? `${text.slice(0, 4000)}\n…` : text;
      const confirmed = await askConfirm({
        title: tr(pick(lines, "Colar {n} linha no terminal?", "Colar {n} linhas no terminal?"), { n: lines }),
        message: tr("Cada quebra de linha envia um comando ao equipamento."),
        detail: preview.replace(/\r\n?/g, "\n"),
        confirmLabel: tr("Colar"),
      });
      this.focus();
      if (!confirmed) return;
    }
    this.term.paste(text);
  }

  /** Escreve na linha de comando, sem Enter: quem envia é a pessoa. */
  insert(text: string) {
    this.focus();
    this.term.paste(text.replace(/[\r\n]+/g, " "));
  }

  apply(settings: Settings) {
    this.settings = settings;
    this.term.options.fontSize = settings.terminalFontSize;
    this.term.options.scrollback = settings.scrollbackLines;
    this.highlighter.setEnabled(settings.highlightOutput);
    this.refit();
  }

  refit() {
    // Aba escondida não tem tamanho; ajustar aqui encolheria o terminal remoto.
    if (this.element?.offsetParent) this.fit.fit();
  }

  focus() {
    this.term.focus();
  }

  private release() {
    if (this.id !== null) api.closeSession(this.id).catch(() => {});
    this.id = null;
    this.pendingAck = 0;
    this.queue = [];
  }

  dispose() {
    this.disposed = true;
    this.release();
    this.element?.removeEventListener("paste", this.onPasteEvent, true);
    this.highlighter.dispose();
    this.term.dispose();
  }
}
