# Changelog

Cada versão traz os mesmos pontos em português e inglês.
Every version carries the same points in Portuguese and English.

## 0.5.3

### Português

**Melhorado**
- Os comandos abrem do lado direito, ao lado dos terminais. O ícone continua no canto superior esquerdo.

### English

**Improved**
- The commands open on the right, beside the terminals. The icon stays at the top left.

## 0.5.2

### Português

**Melhorado**
- O livro de comandos fica sempre no canto superior esquerdo, em qualquer tela. Antes só aparecia com uma
  sessão aberta.
- Funciona sem conexão: selecione um dispositivo na lista ou escolha o sistema.

### English

**Improved**
- The command book is always at the top left, on every screen. It used to appear only with a session open.
- It works without a connection: select a device in the list or choose a system.

## 0.5.1

### Português

**Corrigido**
- Livro de comandos: na Parks, a busca de uma ONU pelo serial usava um comando recusado pela OLT.
- No Cisco IOS-XE, o traceroute tem limite de saltos e não prende mais o terminal.
- No MikroTik, entrou o comando de sessões BGP do RouterOS 6.

### English

**Fixed**
- Command book: on Parks, looking up an ONU by serial used a command the OLT rejects.
- On Cisco IOS-XE, traceroute has a hop limit and no longer holds the terminal.
- On MikroTik, added the BGP sessions command for RouterOS 6.

## 0.5.0

### Português

**Novo**
- Livro de comandos: o botão ao lado das abas abre uma aba lateral com os comandos usuais do equipamento
  da janela ativa, como sinal óptico, interfaces, rotas e log. Clique para copiar, ou escreva no terminal
  sem enviar. A parte que muda (interface, IP, VLAN) é editável e vale para todos os comandos do
  equipamento. Clique no livro de novo para fechar.
- São 11 sistemas: Cisco IOS-XE e NX-OS, MikroTik, Huawei VRP, Parks, Digistar, FiberHome, Datacom,
  Proxmox, Linux e Ubiquiti airOS. Dá para trocar o sistema à mão.

### English

**New**
- Command book: the button beside the tabs opens a side panel with the usual commands of the device in the
  active pane, such as optical signal, interfaces, routes and log. Click to copy, or type it in the terminal
  without sending. The part that changes (interface, IP, VLAN) is editable and applies to every command of
  the device. Click the book again to close it.
- 11 systems: Cisco IOS-XE and NX-OS, MikroTik, Huawei VRP, Parks, Digistar, FiberHome, Datacom, Proxmox,
  Linux and Ubiquiti airOS. The system can also be chosen by hand.

## 0.4.0

### Português

**Novo**
- Vários terminais na mesma tela: arraste um dispositivo da lista, ou uma aba, para um dos lados de um
  terminal aberto e solte. Dá para dividir em quantas janelas couberem, redimensionar pela linha entre
  elas e deixar uma sozinha de novo. As conexões continuam as mesmas.
- Salto SSH: um dispositivo pode ser alcançado por dentro de outro (até 4 em sequência), em SSH ou
  Telnet. A chave de cada servidor do caminho é conferida, e um erro diz em qual salto foi.
- Símbolo e cor de cada fabricante na árvore, na tabela, nas abas e no histórico, com um ponto nos
  equipamentos com sessão aberta. A tabela filtra por fabricante. São 48 fabricantes e sistemas.
- Os detalhes do dispositivo mostram o caminho da conexão.

**Mudou**
- Fundo preto.
- Um dispositivo pode ser arrastado também nas visões por fabricante e por tag, para abrir a sessão.

**Corrigido**
- O destaque do terminal pintava "up", "down" e "disabled" no rodapé do paginador e na legenda do RouterOS.
- O contador de Sessões ficava verde mesmo sem nenhuma sessão conectada.

### English

**New**
- Several terminals on one screen: drag a device from the list, or a tab, to one side of an open terminal
  and drop it. Split into as many panes as fit, resize them by the line between them, and show one on its
  own again. The connections stay the same.
- SSH jump: a device can be reached through another one (up to 4 in a row), over SSH or Telnet. The key
  of every server on the way is checked, and an error names the jump that failed.
- Vendor symbol and color in the tree, table, tabs and history, with a dot on devices that have an open
  session. The table filters by vendor. It knows 48 vendors and systems.
- Device details show the connection path.

**Changed**
- Black background.
- Devices can also be dragged in the vendor and tag views, to open a session.

**Fixed**
- Terminal highlighting colored "up", "down" and "disabled" in the RouterOS pager footer and legend.
- The Sessions counter was green even with no connected session.

## 0.3.0

### Português

**Novo**
- Interface e mensagens em português e inglês. Por padrão segue o idioma do sistema; dá para escolher
  em Ajustes. O instalador do Windows também tem os dois idiomas.

### English

**New**
- Interface and messages in English and Portuguese. It follows the system language by default and can
  be chosen in Settings. The Windows installer comes in both languages too.

## 0.2.0

### Português

**Novo**
- Conexões SSH (senha, keyboard-interactive e chave privada) e Telnet, em abas.
- Conferência da chave do servidor: confirmação na primeira vez e bloqueio se mudar.
- Algoritmos antigos (SHA-1, CBC, ssh-rsa) como opção por dispositivo.
- Terminal com cores, Unicode, busca, links, confirmação de colagem e reconexão após queda.
- Destaque automático de IPs, MACs, interfaces, estados e medidas (desliga em Ajustes), cabeçalho
  com usuário, endereço e tempo de conexão, e abas na cor do dispositivo.
- Histórico de conexões.
- Exportação e importação em JSON e CSV (sem senhas), backup e restauração do banco.
- Instalador para Windows e pacotes `.deb` e AppImage para Linux (sem assinatura de código).

**Ainda não tem**
- Validação com equipamentos físicos, teste manual no Linux, suporte a macOS, gravação da sessão em arquivo e painéis divididos.

### English

**New**
- SSH (password, keyboard-interactive and private key) and Telnet sessions in tabs.
- Host key checking: confirmation the first time, blocked if it changes.
- Legacy algorithms (SHA-1, CBC, ssh-rsa) as a per-device option.
- Terminal with colors, Unicode, search, links, paste confirmation and reconnection after a drop.
- Automatic highlighting of IPs, MACs, interfaces, states and measures (can be turned off), a session
  header with user, address and connected time, and tabs in the device color.
- Connection history.
- JSON and CSV export and import (no passwords), database backup and restore.
- Windows installer and Linux `.deb` and AppImage packages (not code-signed).

**Not yet**
- Validation with physical equipment, manual testing on Linux, macOS support, saving session output and split panes.

## 0.1.0

### Português

**Novo**
- Cadastro de dispositivos SSH e Telnet, com duplicação, exclusão e favoritos.
- Grupos e subgrupos com arrastar e soltar, visão por fabricante ou tag e pesquisa.
- Credenciais salvas, compartilhadas entre vários equipamentos.
- Senhas e frases de chave guardadas no cofre do sistema.
- Ajustes padrão para um dispositivo novo.

**Ainda não tem**
- Conexões SSH e Telnet e terminal.

### English

**New**
- SSH and Telnet device registry, with duplicate, delete and favorites.
- Groups and subgroups with drag and drop, vendor and tag views, and search.
- Saved credentials shared by several devices.
- Passwords and key passphrases kept in the OS vault.
- Default settings for a new device.

**Not yet**
- SSH and Telnet connections and the terminal.
