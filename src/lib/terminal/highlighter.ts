// Colore o que está visível com decorações do xterm. Os bytes do equipamento não
// são alterados (copiar e buscar continuam iguais) e cor que ele mandar vale.
import type { IBufferLine, IDecoration, IDisposable, IMarker, Terminal } from "@xterm/xterm";

import { findHighlights } from "../domain/highlight";
import { HIGHLIGHT_COLORS } from "./theme";

/** Intervalo mínimo entre pinturas, para saída volumosa não pesar. */
const INTERVAL_MS = 80;

interface Painted {
  marker: IMarker;
  text: string;
  decorations: IDecoration[];
}

export class Highlighter {
  private painted: Painted[] = [];
  private timer: ReturnType<typeof setTimeout> | undefined;
  private readonly listeners: IDisposable[];

  constructor(
    private readonly term: Terminal,
    private enabled: boolean,
  ) {
    const schedule = () => this.schedule();
    this.listeners = [term.onWriteParsed(schedule), term.onScroll(schedule), term.onResize(schedule)];
  }

  setEnabled(enabled: boolean) {
    this.enabled = enabled;
    if (enabled) this.schedule();
    else this.clear();
  }

  private schedule() {
    if (!this.enabled || this.timer !== undefined) return;
    this.timer = setTimeout(() => {
      this.timer = undefined;
      this.paint();
    }, INTERVAL_MS);
  }

  private paint() {
    const buffer = this.term.buffer.active;
    // Telas cheias (editor, monitor) ficam como o equipamento desenhou.
    if (buffer.type !== "normal") return;
    const first = buffer.viewportY;
    const last = first + this.term.rows - 1;

    const kept = new Map<number, Painted>();
    for (const item of this.painted) {
      const line = item.marker.line;
      if (line >= first && line <= last && !kept.has(line)) kept.set(line, item);
      else discard(item);
    }

    for (let y = first; y <= last; y++) {
      const line = buffer.getLine(y);
      if (!line) continue;
      const { text, columns } = read(line);
      const old = kept.get(y);
      if (old?.text === text) continue;
      if (old) {
        discard(old);
        kept.delete(y);
      }
      const marks = findHighlights(text);
      if (marks.length === 0) continue;
      const marker = this.term.registerMarker(y - (buffer.baseY + buffer.cursorY));
      if (!marker) continue;
      const item: Painted = { marker, text, decorations: [] };
      for (const mark of marks) {
        const x = columns[mark.start] ?? 0;
        const end = columns[mark.start + mark.length] ?? x;
        if (!hasDefaultColor(line, x, end)) continue;
        const decoration = this.term.registerDecoration({
          marker,
          x,
          width: end - x,
          foregroundColor: HIGHLIGHT_COLORS[mark.kind],
        });
        if (decoration) item.decorations.push(decoration);
      }
      kept.set(y, item);
    }
    this.painted = [...kept.values()];
  }

  private clear() {
    this.painted.forEach(discard);
    this.painted = [];
  }

  dispose() {
    clearTimeout(this.timer);
    this.listeners.forEach((listener) => listener.dispose());
    this.clear();
  }
}

function discard(item: Painted) {
  item.decorations.forEach((decoration) => decoration.dispose());
  item.marker.dispose();
}

/** Texto da linha e a coluna de cada caractere (caracteres largos ocupam duas). */
function read(line: IBufferLine) {
  let text = "";
  const columns: number[] = [];
  let end = 0;
  for (let x = 0; x < line.length; x++) {
    const cell = line.getCell(x);
    if (!cell || cell.getWidth() === 0) continue;
    const chars = cell.getChars() || " ";
    for (let i = 0; i < chars.length; i++) columns.push(x);
    text += chars;
    if (chars !== " ") end = text.length;
  }
  // A posição depois do último caractere também precisa de coluna.
  columns.push(line.length);
  return { text: text.slice(0, end), columns };
}

function hasDefaultColor(line: IBufferLine, from: number, to: number) {
  for (let x = from; x < to; x++) {
    if (!line.getCell(x)?.isFgDefault()) return false;
  }
  return true;
}
