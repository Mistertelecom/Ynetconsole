// Divisão da área de sessões: uma árvore em que cada folha é uma aba e cada nó
// reparte o espaço entre dois lados. Nada aqui depende de tela.

export type Side = "left" | "right" | "top" | "bottom";

export interface Split {
  /** `row`: um ao lado do outro. `col`: um em cima do outro. */
  dir: "row" | "col";
  /** Parte do espaço que fica com `a`, de 0 a 1. */
  ratio: number;
  a: Layout;
  b: Layout;
}
export type Layout = number | Split;

/** Frações da área toda, de 0 a 1. */
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Divider {
  /** Caminho da raiz até o nó, em `a` e `b`; identifica a divisória. */
  path: string;
  dir: Split["dir"];
  ratio: number;
  /** Espaço que o nó reparte. */
  area: Rect;
}

export const FULL: Rect = { x: 0, y: 0, w: 1, h: 1 };
const MIN_RATIO = 0.12;

export function leaves(node: Layout): number[] {
  return typeof node === "number" ? [node] : [...leaves(node.a), ...leaves(node.b)];
}

/** Põe `key` ao lado de `target`, dividindo o espaço dele ao meio. */
export function insert(node: Layout, target: number, key: number, side: Side): Layout {
  if (typeof node !== "number") {
    return { ...node, a: insert(node.a, target, key, side), b: insert(node.b, target, key, side) };
  }
  if (node !== target || key === target) return node;
  const first = side === "left" || side === "top";
  return {
    dir: side === "left" || side === "right" ? "row" : "col",
    ratio: 0.5,
    a: first ? key : node,
    b: first ? node : key,
  };
}

/** Tira `key`; o vizinho ocupa o espaço que sobrou. */
export function without(node: Layout, key: number): Layout | null {
  if (typeof node === "number") return node === key ? null : node;
  const a = without(node.a, key);
  const b = without(node.b, key);
  if (a === null || b === null) return a ?? b;
  return { ...node, a, b };
}

export function resize(node: Layout, path: string, ratio: number): Layout {
  if (typeof node === "number") return node;
  if (path === "") return { ...node, ratio: Math.min(1 - MIN_RATIO, Math.max(MIN_RATIO, ratio)) };
  const side = path[0] as "a" | "b";
  return { ...node, [side]: resize(node[side], path.slice(1), ratio) };
}

/** Onde fica cada aba e cada divisória. */
export function measure(node: Layout, area: Rect = FULL, path = ""): { panes: Map<number, Rect>; dividers: Divider[] } {
  if (typeof node === "number") return { panes: new Map([[node, area]]), dividers: [] };
  const row = node.dir === "row";
  const w = row ? area.w * node.ratio : area.w;
  const h = row ? area.h : area.h * node.ratio;
  const a = measure(node.a, { x: area.x, y: area.y, w, h }, `${path}a`);
  const b = measure(
    node.b,
    row
      ? { x: area.x + w, y: area.y, w: area.w - w, h: area.h }
      : { x: area.x, y: area.y + h, w: area.w, h: area.h - h },
    `${path}b`,
  );
  return {
    panes: new Map([...a.panes, ...b.panes]),
    dividers: [{ path, dir: node.dir, ratio: node.ratio, area }, ...a.dividers, ...b.dividers],
  };
}

/** Menor janela, em pixels, em que ainda dá para ler a saída de um equipamento. */
const MIN_PANE = { w: 220, h: 130 };

/** Segura a divisória para nenhum dos lados ficar menor que o mínimo, se couber. */
export function keepRoom(ratio: number, size: number, dir: Split["dir"]): number {
  const least = Math.min(0.5, (dir === "row" ? MIN_PANE.w : MIN_PANE.h) / size);
  return Math.min(1 - least, Math.max(least, ratio));
}

/** Lado mais próximo do ponto, entre os que ainda têm espaço para dividir. */
export function sideAt(x: number, y: number, width: number, height: number): Side | null {
  const options: [Side, number][] = [];
  if (width >= MIN_PANE.w * 2) options.push(["left", x / width], ["right", 1 - x / width]);
  if (height >= MIN_PANE.h * 2) options.push(["top", y / height], ["bottom", 1 - y / height]);
  options.sort((p, q) => p[1] - q[1]);
  return options[0]?.[0] ?? null;
}

/** Metade que a janela nova vai ocupar, para mostrar antes de soltar. */
export function half(side: Side): Rect {
  return {
    x: side === "right" ? 0.5 : 0,
    y: side === "bottom" ? 0.5 : 0,
    w: side === "left" || side === "right" ? 0.5 : 1,
    h: side === "top" || side === "bottom" ? 0.5 : 1,
  };
}
