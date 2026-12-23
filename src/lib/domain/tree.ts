// Funções puras: busca, caminho de grupo e linhas visíveis da árvore.
import type { Device, Group } from "../api/types";
import { localeTag, tr } from "../i18n";

export type GroupBy = "folder" | "vendor" | "tag";

export interface GroupRow {
  kind: "group";
  /** Chave única da linha, também usada para recolher. */
  key: string;
  /** `null` em agrupamentos por fabricante ou tag, que não são editáveis. */
  groupId: string | null;
  name: string;
  depth: number;
  count: number;
  expanded: boolean;
}

export interface DeviceRow {
  kind: "device";
  key: string;
  device: Device;
  depth: number;
}

export type TreeRow = GroupRow | DeviceRow;

export interface TreeOptions {
  groupBy: GroupBy;
  query: string;
  collapsed: ReadonlySet<string>;
  onlyFavorites: boolean;
}

let collator = new Intl.Collator("pt-BR", { numeric: true, sensitivity: "base" });
// Segue o idioma da interface; recriado só quando ele muda.
localeTag.subscribe((tag) => {
  collator = new Intl.Collator(tag, { numeric: true, sensitivity: "base" });
});

/** Compara textos na ordem do idioma em uso. */
export const compareText = (a: string, b: string) => collator.compare(a, b);

export const byName = <T extends { name: string }>(a: T, b: T) => compareText(a.name, b.name);

export function normalize(text: string): string {
  return text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
}

/** Nomes dos grupos da raiz até `groupId`. */
export function groupPath(groups: readonly Group[], groupId: string | null): string[] {
  const byId = new Map(groups.map((g) => [g.id, g]));
  const path: string[] = [];
  let current = groupId ? byId.get(groupId) : undefined;
  // O limite protege contra um ciclo que o backend não deveria deixar existir.
  while (current && path.length <= groups.length) {
    path.unshift(current.name);
    current = current.parentId ? byId.get(current.parentId) : undefined;
  }
  return path;
}

/** `groupId` e todos os grupos abaixo dele. */
export function subtreeIds(groups: readonly Group[], groupId: string): Set<string> {
  const ids = new Set([groupId]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const g of groups) {
      if (g.parentId && ids.has(g.parentId) && !ids.has(g.id)) {
        ids.add(g.id);
        grew = true;
      }
    }
  }
  return ids;
}

/** Todos os termos precisam aparecer em algum campo do dispositivo. */
export function filterDevices(
  devices: readonly Device[],
  groups: readonly Group[],
  query: string,
): Device[] {
  const terms = normalize(query).split(/\s+/).filter(Boolean);
  if (terms.length === 0) return [...devices];
  return devices.filter((d) => {
    const haystack = normalize(
      [
        d.name,
        d.host,
        `${d.host}:${d.port}`,
        d.protocol,
        d.username,
        d.vendor,
        d.model,
        d.description,
        ...d.tags,
        groupPath(groups, d.groupId).join(" / "),
      ].join("\n"),
    );
    return terms.every((term) => haystack.includes(term));
  });
}

export function buildRows(
  groups: readonly Group[],
  devices: readonly Device[],
  options: TreeOptions,
): TreeRow[] {
  const searching = options.query.trim() !== "";
  const pool = options.onlyFavorites ? devices.filter((d) => d.favorite) : devices;
  const matches = filterDevices(pool, groups, options.query).sort(byName);
  const isOpen = (key: string) => searching || !options.collapsed.has(key);

  return options.groupBy === "folder"
    ? folderRows(groups, matches, isOpen, searching || options.onlyFavorites)
    : facetRows(matches, options.groupBy, isOpen);
}

function folderRows(
  groups: readonly Group[],
  devices: readonly Device[],
  isOpen: (key: string) => boolean,
  hideEmpty: boolean,
): TreeRow[] {
  const childGroups = new Map<string | null, Group[]>();
  for (const g of [...groups].sort(byName)) {
    const list = childGroups.get(g.parentId) ?? [];
    list.push(g);
    childGroups.set(g.parentId, list);
  }
  const known = new Set(groups.map((g) => g.id));
  const childDevices = new Map<string | null, Device[]>();
  for (const d of devices) {
    const parent = d.groupId && known.has(d.groupId) ? d.groupId : null;
    const list = childDevices.get(parent) ?? [];
    list.push(d);
    childDevices.set(parent, list);
  }
  const count = (id: string): number =>
    (childDevices.get(id)?.length ?? 0) +
    (childGroups.get(id) ?? []).reduce((sum, g) => sum + count(g.id), 0);

  const rows: TreeRow[] = [];
  const walk = (parent: string | null, depth: number) => {
    for (const group of childGroups.get(parent) ?? []) {
      const total = count(group.id);
      if (hideEmpty && total === 0) continue;
      const expanded = isOpen(group.id);
      rows.push({
        kind: "group",
        key: group.id,
        groupId: group.id,
        name: group.name,
        depth,
        count: total,
        expanded,
      });
      if (expanded) walk(group.id, depth + 1);
    }
    for (const device of childDevices.get(parent) ?? []) {
      rows.push({ kind: "device", key: device.id, device, depth });
    }
  };
  walk(null, 0);
  return rows;
}

function facetRows(
  devices: readonly Device[],
  facet: "vendor" | "tag",
  isOpen: (key: string) => boolean,
): TreeRow[] {
  const empty = facet === "vendor" ? tr("Sem fabricante") : tr("Sem tag");
  const buckets = new Map<string, { name: string; devices: Device[] }>();
  for (const device of devices) {
    const values = facet === "vendor" ? [device.vendor] : device.tags;
    for (const value of values.length ? values : [""]) {
      const id = value.toLowerCase();
      const bucket = buckets.get(id) ?? { name: value || empty, devices: [] };
      bucket.devices.push(device);
      buckets.set(id, bucket);
    }
  }
  // O grupo sem valor vai para o fim.
  const ordered = [...buckets.entries()].sort(
    ([a, x], [b, y]) => Number(a === "") - Number(b === "") || byName(x, y),
  );
  const rows: TreeRow[] = [];
  for (const [id, bucket] of ordered) {
    const key = `${facet}:${id}`;
    const expanded = isOpen(key);
    rows.push({
      kind: "group",
      key,
      groupId: null,
      name: bucket.name,
      depth: 0,
      count: bucket.devices.length,
      expanded,
    });
    if (expanded) {
      for (const device of bucket.devices) {
        rows.push({ kind: "device", key: `${key}/${device.id}`, device, depth: 1 });
      }
    }
  }
  return rows;
}
