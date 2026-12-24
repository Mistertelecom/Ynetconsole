// Símbolo e cor de cada fabricante, a partir do texto livre do cadastro.
import type { Device } from "../api/types";
import { MARKS } from "./marks";
import { byName, normalize } from "./tree";

export interface Vendor {
  id: string;
  /** Tom da cor da marca que se lê no fundo preto. */
  color: string;
  /** Conteúdo do SVG: texto fixo do código, nunca do cadastro. */
  inner: string;
  /** Grade do desenho; 24 × 24 quando não diz. */
  box?: string;
  /** Desenho em linha, para fabricantes sem símbolo livre e para o genérico. */
  line?: true;
}

interface Rule extends Vendor {
  match: RegExp;
}

/** Equipamento de rack: usado quando o fabricante não é conhecido. */
const GENERIC: Vendor = {
  id: "generic",
  color: "#8b97a8",
  inner: '<path d="M3 8h18v8H3zM6.5 12h.01M10 12h.01M14 12h4"/>',
  line: true,
};

/** Desenhos próprios, para quem não está na coleção. */
const OWN: Rule[] = [
  {
    id: "microsoft",
    match: /microsoft|windows/,
    color: "#6fc3f7",
    inner: '<path d="M3 3h8.4v8.4H3zM12.6 3H21v8.4h-8.4zM3 12.6h8.4V21H3zM12.6 12.6H21V21h-8.4z"/>',
  },
  {
    id: "digistar",
    match: /digistar/,
    color: "#dd9bdc",
    inner: '<path d="M12 3l2.3 6.7L21 12l-6.7 2.3L12 21l-2.3-6.7L3 12l6.7-2.3z"/>',
    line: true,
  },
];

/** Só as barras: o símbolo completo da Cisco, com o nome, some em 14 px. */
const CISCO_BARS = { inner: '<path d="M3 10v4M7.5 6v10M12 10v4M16.5 6v10M21 10v4"/>', line: true } as const;

const RULES: Rule[] = [
  ...OWN,
  ...MARKS.map((mark) => ({
    ...mark,
    ...(mark.id === "cisco" ? CISCO_BARS : {}),
    match: new RegExp(mark.match),
  })),
];

export function vendorOf(device: Pick<Device, "vendor" | "model"> | undefined): Vendor {
  const text = normalize(`${device?.vendor ?? ""} ${device?.model ?? ""}`)
    .replace(/[_\-./()]+/g, " ")
    .trim();
  return RULES.find((rule) => rule.match.test(text)) ?? GENERIC;
}

export interface VendorCount {
  /** Nome em minúsculas; vazio para quem não tem fabricante. */
  key: string;
  name: string;
  vendor: Vendor;
  count: number;
}

export const vendorKey = (device: Pick<Device, "vendor">) => device.vendor.trim().toLowerCase();

/** Quantos equipamentos de cada fabricante, do maior para o menor; sem fabricante no fim. */
export function countVendors(devices: readonly Device[]): VendorCount[] {
  const found = new Map<string, VendorCount>();
  for (const device of devices) {
    const key = vendorKey(device);
    const entry = found.get(key) ?? {
      key,
      name: device.vendor.trim(),
      vendor: vendorOf({ vendor: device.vendor, model: "" }),
      count: 0,
    };
    entry.count++;
    found.set(key, entry);
  }
  return [...found.values()].sort(
    (a, b) => Number(a.key === "") - Number(b.key === "") || b.count - a.count || byName(a, b),
  );
}
