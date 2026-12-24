// Acha, numa linha de saída de equipamento, o que vale a pena colorir. Só lê o
// texto: quem pinta é a camada do terminal.

export type HighlightKind =
  | "prompt"
  | "ip"
  | "mac"
  | "interface"
  | "good"
  | "warn"
  | "bad"
  | "measure";

export interface Highlight {
  start: number;
  length: number;
  kind: HighlightKind;
}

/** Linhas maiores que isto não são analisadas. */
const MAX_LINE = 1000;

/** Rodapé do paginador e legenda do RouterOS: "up", "down" e "DISABLED" ali não são estado. */
const NOT_STATUS = /^\s*(?:-- \[|Flags: )/;

const word = (list: string) => new RegExp(`(?<![\\w-])(?:${list})(?![\\w-])`, "gi");

// A ordem é a prioridade: o primeiro que ocupar um trecho fica com ele.
const RULES: [HighlightKind, RegExp][] = [
  // <Huawei>, [~NE8000], [admin@MikroTik] >, usuario@host:~$, Router(config-if)#
  [
    "prompt",
    /^(?:<[\w.-]{1,40}>|\[[\w.-]{1,32}@[^\]]{1,40}\](?: \/[\w/ -]*?)? ?[>#]|\[[~*]{0,2}[\w.-]{1,40}\]|[\w.-]{1,32}@[\w.-]{1,40}:[^$#]{0,60}[$#]|[\w./-]{1,40}(?:\([\w./-]{1,40}\))?[>#])(?=\s|$)/g,
  ],
  ["mac", /(?<![\w:.-])(?:(?:[\da-f]{2}[:-]){5}[\da-f]{2}|(?:[\da-f]{4}[.-]){2}[\da-f]{4})(?![\w:.-])/gi],
  [
    "ip",
    /(?<![\w.])(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)(?:\/\d{1,2}|:\d{1,5})?(?![\w]|\.\d)/g,
  ],
  [
    "ip",
    /(?<![\w:])(?:(?:[\da-f]{1,4}:){7}[\da-f]{1,4}|(?:[\da-f]{1,4}:){1,6}:(?:[\da-f]{1,4}(?::[\da-f]{1,4}){0,5})?)(?:\/\d{1,3})?(?![\w:])/gi,
  ],
  [
    "interface",
    /(?<![\w-])(?:(?:(?:ten|forty|hundred)?gigabitethernet|fastethernet|ethernet|eth-trunk|port-channel|loopback|tunnel|serial|vlanif|x?ge|[fgt]e|gi|fa|te|hu|po|et|xe)-?\d+(?:\/\d+){0,3}(?::\d+)?(?:\.\d+)?|(?:ether|eth|ens|enp\d+s|wlan|bond|br|vlan|gpon|xpon|epon|sfp-sfpplus|sfpplus|qsfpplus|sfp)\d+(?:\/\d+){0,3}(?:\.\d+)?(?:-[\w-]+)?|pppoe-[\w-]+|bridge\d*|<pppoe-[^>]+>)(?![\w/])/gi,
  ],
  [
    "bad",
    word(
      "administratively down|link down|down|errors?|failed|failure|fail|disabled|offline|inactive|rejected|denied|critical|timeout|timed out|unreachable|invalid|dying-gasp|los|lofi|shutdown",
    ),
  ],
  ["warn", word("warnings?|warn|flapping|degraded|pending|init|exstart|loading|standby|blocking|unknown|idle")],
  [
    "good",
    word("established|up|online|active|running|connected|enabled|ok|success|successful|full|forwarding|working|reachable|synced"),
  ],
  [
    "measure",
    /(?<![\w.-])-?\d+(?:\.\d+)? ?(?:%|[kmgt]?bps|[kmgt]bit\/s|[kmgt]i?b|bytes?|dbm|db|ms|°c)(?![\w/])/gi,
  ],
];

export function findHighlights(line: string): Highlight[] {
  if (line.length > MAX_LINE || NOT_STATUS.test(line)) return [];
  const taken = new Uint8Array(line.length);
  const found: Highlight[] = [];
  for (const [kind, rule] of RULES) {
    for (const match of line.matchAll(rule)) {
      const start = match.index;
      const length = match[0].length;
      if (taken.subarray(start, start + length).some(Boolean)) continue;
      // "no shutdown" é o comando que liga a porta.
      if (kind === "bad" && /\bno $/i.test(line.slice(0, start))) continue;
      taken.fill(1, start, start + length);
      found.push({ start, length, kind });
    }
  }
  return found.sort((a, b) => a.start - b.start);
}
