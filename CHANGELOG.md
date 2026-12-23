# Changelog

Cada versão traz os mesmos pontos em português e inglês.
Every version carries the same points in Portuguese and English.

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
