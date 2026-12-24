// Livro de comandos: a consulta do dia a dia de cada sistema. Só entra comando
// que já foi aceito por um equipamento real ou que é padrão do sistema.
import type { Device } from "../api/types";
import type { Key } from "../i18n";
import { normalize } from "./tree";

export interface Command {
  /** `{nome=exemplo}` marca a parte que muda. O exemplo vale enquanto nada é digitado. */
  text: string;
  about: Key;
}

export interface Section {
  title: Key;
  commands: Command[];
  /** Grava ou altera algo no equipamento; o resto é só leitura. */
  changes?: true;
}

export interface Book {
  id: string;
  name: string;
  match: RegExp;
  sections: Section[];
}

export type Part = { text: string } | { variable: string; example: string };

const section = (title: Key, ...rows: [text: string, about: Key][]): Section => ({
  title,
  commands: rows.map(([text, about]) => ({ text, about })),
});

const saving = (...rows: [text: string, about: Key][]): Section => ({
  ...section("Salvar a configuração", ...rows),
  changes: true,
});

// A ordem importa: o primeiro que casar com fabricante e modelo é o escolhido.
export const BOOKS: Book[] = [
  {
    id: "cisco-nxos",
    name: "Cisco NX-OS",
    match: /nx ?os|nexus/,
    sections: [
      section(
        "Sinal óptico",
        ["show interface {interface=ethernet1/3} transceiver details | include Power", "Só o sinal TX e RX, em dBm"],
        ["show interface {interface=ethernet1/3} transceiver details", "Sinal, temperatura e limites do módulo"],
      ),
      section(
        "Interfaces",
        ["show interface status", "Estado, VLAN e velocidade de cada porta"],
        ["show interface brief | include up", "Só as portas ativas"],
        ["show interface description", "Descrição de cada porta"],
        ["show interface {interface=ethernet1/3} | include rate", "Tráfego agora"],
        ["show interface {interface=ethernet1/3} counters errors", "Erros e descartes da porta"],
        ["show running-config interface {interface=ethernet1/3}", "Configuração da porta"],
        ["show ip interface brief", "IP e estado das interfaces"],
      ),
      section(
        "VLAN e MAC",
        ["show vlan brief", "VLANs e suas portas"],
        ["show interface trunk", "VLANs liberadas em cada trunk"],
        ["show mac address-table address {mac=789a.1845.50fb}", "Em que porta está um MAC"],
        ["show mac address-table interface {interface=ethernet1/3}", "MACs aprendidos na porta"],
        ["show spanning-tree summary", "Resumo do spanning-tree"],
      ),
      section(
        "Vizinhos",
        ["show cdp neighbors", "Vizinhos por CDP"],
        ["show lldp neighbors", "Vizinhos por LLDP"],
      ),
      section(
        "Saúde e log",
        ["show system uptime", "Tempo ligado"],
        ["show system resources", "CPU e memória"],
        ["show environment", "Fontes, ventoinhas e temperatura"],
        ["show system reset-reason", "Motivo do último reinício"],
        ["show logging last {linhas=50}", "Últimas linhas do log"],
        ["show logging logfile | include {porta=Ethernet1/3}", "Log de uma porta"],
      ),
      saving(["copy running-config startup-config", "Grava a configuração atual"]),
    ],
  },
  {
    id: "cisco-iosxe",
    name: "Cisco IOS-XE",
    match: /cisco|ios ?xe|\basr/,
    sections: [
      section(
        "Sinal óptico",
        [
          "show hw-module subslot {subslot=0/0} transceiver {porta=1} status",
          "Sinal da TenGigabitEthernet, em dBm. Te0/0/1 é subslot 0/0, porta 1",
        ],
        ["show inventory | include PID", "Modelo, módulos e números de série"],
      ),
      section(
        "Interfaces",
        ["show ip interface brief", "IP e estado das interfaces"],
        ["show ip interface brief | include up", "Só as interfaces ativas"],
        ["show interfaces description", "Descrição de cada interface"],
        [
          "show interfaces {interface=TenGigabitEthernet0/0/0} | include rate|errors|line",
          "Estado, tráfego e erros da interface",
        ],
        ["show running-config interface {interface=TenGigabitEthernet0/0/0}", "Configuração da interface"],
        ["show ipv6 interface brief", "IPv6 e estado das interfaces"],
      ),
      section(
        "Rotas",
        ["show ip route {ip=8.8.8.8}", "Rota usada para um IP"],
        ["show ip cef {ip=8.8.8.8}", "Próximo salto e interface de saída de um IP"],
        ["show ip route summary", "Total de rotas por protocolo"],
        ["show ip ospf neighbor", "Vizinhos OSPF"],
        ["show ip ospf interface brief", "Interfaces, área e custo do OSPF"],
        ["show arp | include {ip=8.8.8.8}", "MAC e interface de um IP"],
        ["show track brief", "Estado dos links monitorados (track)"],
        ["show ip sla summary", "Testes de link (IP SLA)"],
      ),
      section(
        "Clientes PPPoE",
        ["show pppoe summary", "Sessões PPPoE por interface"],
        ["show subscriber statistics | include PPPoE sessions", "Total de sessões PPPoE"],
        ["show aaa servers | include RADIUS:|State: current", "RADIUS no ar ou fora"],
        ["show ip nat statistics | include Total", "Total de traduções NAT"],
      ),
      section(
        "Testes",
        ["ping {ip=8.8.8.8} source {origem=Loopback0} repeat 10", "Ping com origem escolhida"],
        // Sem limite, o IOS-XE segura o terminal por minutos quando o caminho não responde.
        ["traceroute {ip=8.8.8.8} numeric timeout 1 probe 1 ttl 1 15", "Caminho até um IP"],
      ),
      section(
        "Saúde e log",
        ["show processes cpu sorted | include CPU util", "Uso de CPU"],
        ["show platform resources", "Memória e recursos da plataforma"],
        ["show environment | include Temp", "Temperaturas"],
        ["show version | include uptime|Software", "Versão e tempo ligado"],
        ["show logging | include {texto=Dec 24}", "Log filtrado por texto ou data"],
        ["show users", "Quem está conectado"],
      ),
      saving(
        [
          "show archive config differences nvram:startup-config system:running-config",
          "O que mudou e ainda não foi gravado",
        ],
        ["write memory", "Grava a configuração atual"],
      ),
    ],
  },
  {
    id: "mikrotik",
    name: "MikroTik RouterOS",
    match: /mikrotik|routeros|\bccr|\bcrs|\brb\d/,
    sections: [
      section(
        "Sinal óptico",
        ['/interface ethernet monitor "{interface=sfp-sfpplus1}" once', "Link, velocidade e sinal do SFP, em dBm"],
      ),
      section(
        "Interfaces",
        ['/interface monitor-traffic "{interface=sfp-sfpplus1}" once', "Tráfego agora"],
        ["/interface print where running", "Só as interfaces ativas"],
        ['/interface ethernet print stats where name="{interface=sfp-sfpplus1}"', "Contadores e erros da porta"],
        ["/ip address print", "IPs e interfaces"],
        ['/ip address print where interface="{interface=sfp-sfpplus1}"', "IPs de uma interface"],
        ["/ip neighbor print", "Vizinhos MikroTik e outros"],
      ),
      section(
        "Clientes PPPoE",
        ["/ppp active print count-only", "Total de sessões PPPoE"],
        ['/ppp active print where name~"{login=cliente}"', "Procurar um cliente conectado"],
        ['/log print where message~"{login=cliente}"', "Log de um cliente"],
      ),
      section(
        "Rotas",
        ["/ip route print where dst-address=0.0.0.0/0", "Rota padrão"],
        ["/ip route print count-only where active", "Total de rotas ativas"],
        ["/routing ospf neighbor print", "Vizinhos OSPF"],
        ["/routing bgp session print", "Sessões BGP (RouterOS 7)"],
        ["/routing bgp peer print status", "Sessões BGP (RouterOS 6)"],
        ['/ip arp print where interface="{interface=sfp-sfpplus1}"', "ARP de uma interface"],
        ['/interface bridge host print where mac-address~"{mac=D8:0A}"', "Em que porta está um MAC"],
      ),
      section(
        "Testes",
        ["/ping {ip=8.8.8.8} count=10", "Ping"],
        ["/tool traceroute {ip=8.8.8.8} count=3", "Caminho até um IP"],
        [":put [:resolve {nome=google.com}]", "Testar o DNS"],
      ),
      section(
        "Saúde e log",
        ["/system resource print", "Versão, CPU, memória e tempo ligado"],
        ["/system health print", "Temperatura, fontes e ventoinhas"],
        ["/system routerboard print", "Modelo, número de série e firmware"],
        ["/tool profile duration=3", "O que está usando a CPU"],
        ["/ip firewall connection print count-only", "Total de conexões"],
        ['/log print where topics~"error"', "Só os erros do log"],
        ["/user active print", "Quem está conectado"],
      ),
    ],
  },
  {
    id: "huawei-vrp",
    name: "Huawei VRP",
    // A OLT da Huawei tem outra linha de comando: não recebe estes.
    match: /vrp|\bne\d|huawei(?!.*(olt|ma5|smartax))/,
    sections: [
      section(
        "Sinal óptico",
        [
          "display optical-module extend information interface {interface=GigabitEthernet0/3/0}",
          "Sinal TX e RX, em dBm, com os limites",
        ],
        ["display optical-module brief", "Módulos instalados, tipo e distância"],
      ),
      section(
        "Interfaces",
        ["display ip interface brief", "IP e estado das interfaces"],
        ["display interface brief | include up", "Interfaces ativas e uso da banda"],
        ["display interface description | include up", "Descrição das interfaces ativas"],
        ["display interface {interface=GigabitEthernet0/3/0}", "Estado, tráfego e erros da interface"],
      ),
      section(
        "Rotas",
        ["display bgp peer", "Sessões BGP e prefixos recebidos"],
        ["display bgp ipv6 peer", "Sessões BGP IPv6"],
        ["display ospf peer brief", "Vizinhos OSPF"],
        ["display ip routing-table {ip=8.8.8.8}", "Rota usada para um IP"],
        ["display ip routing-table statistics", "Total de rotas por protocolo"],
      ),
      section(
        "VLAN e MAC",
        ["display vlan {vlan=100}", "Portas de uma VLAN"],
        ["display mac-address vlan {vlan=100}", "MACs aprendidos na VLAN"],
        ["display arp interface Vlanif{vlan=100}", "IPs e MACs da VLAN"],
        ["display arp all | include {ip=8.8.8.8}", "MAC e interface de um IP"],
      ),
      section("Testes", ["ping -a {origem=10.0.0.1} -c 5 {ip=8.8.8.8}", "Ping com origem escolhida"]),
      section(
        "Saúde e log",
        ["display alarm active", "Alarmes ativos"],
        ["display cpu-usage", "Uso de CPU"],
        ["display memory-usage", "Uso de memória"],
        ["display temperature", "Temperaturas"],
        ["display power", "Fontes de energia"],
        ["display version | include uptime", "Versão e tempo ligado"],
        ["display logbuffer | include {texto=Dec 24}", "Log filtrado por texto ou data"],
        ["display users", "Quem está conectado"],
      ),
      saving(["save", "Grava a configuração atual"]),
    ],
  },
  {
    id: "parks",
    name: "Parks OLT",
    match: /parks/,
    sections: [
      section(
        "Sinal óptico",
        ["show interface gpon{pon=2/1} onu status", "Estado e sinal de cada ONU da PON"],
        ["show interface gpon{pon=2/1} sfp", "Módulo óptico da PON"],
      ),
      section(
        "ONUs",
        ["show gpon onu unconfigured", "ONUs aguardando autorização"],
        ["show interface gpon{pon=2/1} onu mac", "MAC e VLAN aprendidos em cada ONU"],
        ["show gpon onu config-errors", "ONUs com erro de configuração"],
        ["show gpon blacklist", "ONUs bloqueadas"],
        ["show gpon onu {serial=hwtc12345678} status", "Estado e sinal de uma ONU pelo serial"],
      ),
      section(
        "Perfis e VLAN",
        ["show gpon profile flow", "Perfis de serviço e suas VLANs"],
        ["show gpon profile vlan-translation", "Perfis de tradução de VLAN"],
        ["show vlan", "VLANs existentes"],
      ),
      section("Saúde e log", ["show version", "Modelo e versão"], ["show uptime", "Tempo ligado"]),
      saving(["copy running-config startup-config", "Grava a configuração atual"]),
    ],
  },
  {
    id: "digistar",
    name: "Digistar OLT",
    match: /digistar/,
    sections: [
      section(
        "Sinal óptico",
        ["onu status {onu=2/6}", "Sinal na OLT e na ONU, em dBm"],
        ["olt show all", "Módulo óptico de cada PON"],
      ),
      section(
        "ONUs",
        ["onu show discovered", "ONUs aguardando autorização"],
        ["onu showall {pon=2}", "Todas as ONUs da PON"],
        ["onu show {onu=2/6}", "Serial, estado e firmware da ONU"],
        ["onu alarms {onu=2/6}", "Alarmes da ONU"],
      ),
      section("Perfis e VLAN", ["bridge show", "VLAN de cada ONU"]),
      section("Saúde e log", ["show uptime", "Tempo ligado"]),
    ],
  },
  {
    id: "fiberhome",
    name: "FiberHome OLT",
    match: /fiber ?home/,
    sections: [
      section(
        "ONUs",
        ["cd gpononu", "Entrar no menu das ONUs"],
        ["show onu_state slot {slot=14} link {pon=3} onulist {onu=4}", "Estado da ONU (dentro de gpononu)"],
        ["show veip_mgr slot {slot=14} link {pon=3} onu {onu=4}", "VLAN da ONU (dentro de gpononu)"],
        ["cd ..", "Voltar um menu"],
      ),
      section(
        "Perfis e VLAN",
        ["cd vlan", "Entrar no menu de VLAN"],
        ["show service vlan", "VLANs de serviço (dentro de vlan)"],
      ),
      section("Saúde e log", ["show version", "Modelo e versão"], ["list", "Comandos do menu atual"]),
    ],
  },
  {
    id: "datacom",
    name: "Datacom DmSwitch",
    match: /datacom|dmswitch/,
    sections: [
      section("Interfaces", ["show interfaces status", "Estado, VLAN e velocidade de cada porta"]),
      section(
        "VLAN e MAC",
        ["show vlan", "VLANs e suas portas"],
        ["show mac-address-table", "MAC, porta e VLAN"],
      ),
      section("Saúde e log", ["show running-config", "Configuração atual"]),
      saving(["copy running-config startup-config", "Grava a configuração atual"]),
    ],
  },
  {
    id: "proxmox",
    name: "Proxmox VE",
    match: /proxmox|\bpve/,
    sections: [
      section(
        "Máquinas",
        ["qm list", "Máquinas virtuais"],
        ["pct list", "Contêineres"],
        ["qm status {id=110}", "Estado de uma máquina"],
        ["qm config {id=110}", "Configuração de uma máquina"],
        ["pct config {id=110}", "Configuração de um contêiner"],
        ["pct enter {id=110}", "Entrar em um contêiner"],
      ),
      section(
        "Rede",
        ["ip -br addr", "IP e estado das interfaces"],
        ["cat /etc/network/interfaces", "Configuração de rede"],
        ["ip neigh show", "IPs e MACs vizinhos"],
      ),
      section(
        "Saúde e log",
        ["pvesm status", "Uso dos armazenamentos"],
        ["pveversion", "Versão do Proxmox"],
        ["df -h", "Espaço em disco"],
        ["free -h", "Uso de memória"],
        ["journalctl -p err -n {linhas=50} --no-pager", "Só os erros do log"],
      ),
    ],
  },
  {
    id: "linux",
    name: "Linux",
    match: /linux|debian|ubuntu|alpine|centos|rocky|red ?hat|fedora/,
    sections: [
      section(
        "Rede",
        ["ip -br addr", "IP e estado das interfaces"],
        ["ip route", "Rotas"],
        ["ip route get {ip=8.8.8.8}", "Rota usada para um IP"],
        ["ip neigh show", "IPs e MACs vizinhos"],
        ["ss -ltnp", "Portas abertas e o programa de cada uma"],
      ),
      section(
        "Testes",
        ["ping -c 5 {ip=8.8.8.8}", "Ping"],
        ["dig +short {nome=google.com} @{servidor=127.0.0.1}", "Testar o DNS"],
      ),
      section(
        "Serviços",
        ["systemctl --failed", "Serviços com falha"],
        ["systemctl status {serviço=ssh} --no-pager", "Estado de um serviço"],
        ["journalctl -u {serviço=ssh} -n {linhas=50} --no-pager", "Log de um serviço"],
      ),
      section(
        "Saúde e log",
        ["uptime", "Tempo ligado e carga"],
        ["df -h", "Espaço em disco"],
        ["free -h", "Uso de memória"],
        ["journalctl -p err -n {linhas=50} --no-pager", "Só os erros do log"],
      ),
    ],
  },
  {
    id: "ubiquiti",
    name: "Ubiquiti airOS",
    match: /ubiquiti|\bubnt|airos|airmax/,
    sections: [
      section(
        "Sinal do rádio",
        ["mca-status | grep -E '^(wlanConnections|signal|ccq|wlanOpmode|essid)='", "Sinal, CCQ e rede do enlace"],
      ),
      section("Saúde e log", ["cat /etc/version", "Modelo e versão"], ["uptime", "Tempo ligado e carga"]),
    ],
  },
];

/** O livro do equipamento, pelo texto livre de fabricante e modelo. */
export function bookOf(device: Pick<Device, "vendor" | "model"> | undefined): Book | undefined {
  const text = normalize(`${device?.vendor ?? ""} ${device?.model ?? ""}`)
    .replace(/[_\-./()]+/g, " ")
    .trim();
  return text === "" ? undefined : BOOKS.find((book) => book.match.test(text));
}

export function parts(text: string): Part[] {
  return text
    .split(/(\{[^{}=]+=[^{}]+\})/)
    .filter((piece) => piece !== "")
    .map((piece) => {
      const found = /^\{([^{}=]+)=([^{}]+)\}$/.exec(piece);
      return found ? { variable: found[1]!, example: found[2]! } : { text: piece };
    });
}

/** O comando pronto para o equipamento; campo vazio usa o exemplo. */
export function fill(text: string, values: Readonly<Record<string, string>>): string {
  return parts(text)
    .map((part) => ("text" in part ? part.text : values[part.variable]?.trim() || part.example))
    .join("");
}
