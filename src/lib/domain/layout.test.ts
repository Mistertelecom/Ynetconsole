import { describe, expect, it } from "vitest";

import { insert, keepRoom, leaves, measure, resize, sideAt, without, type Layout } from "./layout";

const three = insert(insert(1, 1, 2, "right"), 2, 3, "bottom");

describe("divisão da tela", () => {
  it("põe a aba no lado pedido", () => {
    expect(leaves(insert(1, 1, 2, "right"))).toEqual([1, 2]);
    expect(leaves(insert(1, 1, 2, "left"))).toEqual([2, 1]);
    expect(leaves(insert(1, 1, 2, "top"))).toEqual([2, 1]);
    expect(leaves(three)).toEqual([1, 2, 3]);
  });

  it("não muda quando o alvo não existe ou é a própria aba", () => {
    expect(insert(1, 9, 2, "left")).toBe(1);
    expect(insert(1, 1, 1, "left")).toBe(1);
  });

  it("cobre a área toda, sem sobrepor", () => {
    const { panes, dividers } = measure(three);
    expect(panes.get(1)).toEqual({ x: 0, y: 0, w: 0.5, h: 1 });
    expect(panes.get(2)).toEqual({ x: 0.5, y: 0, w: 0.5, h: 0.5 });
    expect(panes.get(3)).toEqual({ x: 0.5, y: 0.5, w: 0.5, h: 0.5 });
    expect(dividers.map((d) => [d.path, d.dir])).toEqual([
      ["", "row"],
      ["b", "col"],
    ]);
  });

  it("devolve o espaço ao vizinho quando uma aba sai", () => {
    expect(without(three, 2)).toEqual({ dir: "row", ratio: 0.5, a: 1, b: 3 });
    expect(without(without(three, 2) as Layout, 1)).toBe(3);
    expect(without(1, 1)).toBeNull();
  });

  it("redimensiona só a divisória pedida e mantém um mínimo", () => {
    const next = measure(resize(three, "b", 0.7)).panes;
    expect(next.get(1)?.w).toBe(0.5);
    expect(next.get(2)?.h).toBeCloseTo(0.35 * 2);
    expect(measure(resize(three, "", 0)).panes.get(1)?.w).toBe(0.12);
  });

  it("não deixa a divisória espremer uma janela", () => {
    expect(keepRoom(0.01, 1000, "row")).toBeCloseTo(0.22);
    expect(keepRoom(0.99, 1000, "row")).toBeCloseTo(0.78);
    expect(keepRoom(0.6, 1000, "row")).toBe(0.6);
    expect(keepRoom(0.9, 100, "col")).toBe(0.5);
  });

  it("escolhe o lado mais próximo que ainda cabe", () => {
    expect(sideAt(20, 300, 800, 600)).toBe("left");
    expect(sideAt(780, 300, 800, 600)).toBe("right");
    expect(sideAt(400, 590, 800, 600)).toBe("bottom");
    // Estreito demais para dividir na largura.
    expect(sideAt(5, 300, 300, 600)).toBe("top");
    expect(sideAt(50, 50, 200, 200)).toBeNull();
  });
});
