# YNETCONSOLE — Análise técnica e arquitetura

Data: 23/12/2026. Este documento é o resultado da Fase 1. Na versão 0.2.0 o projeto descrito aqui está implementado, salvo o que a tabela "Situação das fases" lista como aberto.

## 1. Arquitetura geral

```
┌──────────────────────────── WebView (Svelte + TS) ───────────────────────────┐
│ componentes ── stores ── lib/api (único ponto que chama o backend)           │
└───────────────┬───────────────────────────────────────▲──────────────────────┘
        invoke (comandos)                 Channel por sessão (bytes) + eventos de estado
┌───────────────▼───────────────────────────────────────┴──────────────────────┐
│ src-tauri (app)      comandos finos: validam a chamada e delegam              │
├───────────────────────────────────────────────────────────────────────────────┤
│ ynetconsole-manager   casos de uso: dispositivos, grupos, credenciais  │
│ ynetconsole-session   ciclo de vida das sessões                               │
│ ynetconsole-ssh / -telnet   transportes                                       │
├───────────────────────────────────────────────────────────────────────────────┤
│ ynetconsole-db (SQLite) │ ynetconsole-vault (cofre do SO)       │
│ ynetconsole-core: tipos, validação e erros, sem I/O                    │
└───────────────────────────────────────────────────────────────────────────────┘
```

Regras de dependência:

- `core` não depende de nenhuma outra camada.
- Só `db` escreve SQL. Só `vault` fala com o cofre do sistema.
- O frontend nunca abre socket, nunca recebe senha de volta e não acessa o banco.
- Os crates de protocolo implementam um mesmo trait `Transport`; trocar a biblioteca SSH não toca no gerenciador de sessões.
- `ynetconsole-transport` guarda o contrato; `ynetconsole-testserver` é o servidor SSH de laboratório dos testes.

## 2. Estrutura de diretórios

```
.
├── Cargo.toml                 workspace
├── crates/
│   ├── core/src/              device, group, credential, settings, validate, error
│   ├── db/                    migrations/ e repositórios por tabela
│   ├── vault/src/             trait SecretStore + cofre do SO
│   └── manager/               casos de uso (banco + cofre) e testes de integração
├── src-tauri/                 aplicativo Tauri: estado, log, comandos, permissões
├── src/                       frontend Svelte
│   ├── lib/api/               tipos e chamadas ao backend
│   ├── lib/stores/            estado (Svelte stores)
│   ├── lib/domain/            funções puras (árvore, busca), com testes
│   └── lib/components/        layout, devices, credentials, settings, ui
├── docs/
└── README.md                  como compilar, usar e testar
```

## 3. Bibliotecas e justificativas

| Área | Escolha | Motivo |
|---|---|---|
| Desktop | Tauri 2.13 (estável; 3.0 ainda é alfa) | WebView do sistema, sem Chromium próprio, IPC com permissões por comando |
| Assíncrono | Tokio | Uma tarefa por sessão, sem thread por dispositivo |
| SSH | `russh` 0.67 (Fase 4) | Rust puro sobre Tokio, mantida, cliente e servidor (o servidor serve aos testes); traz leitura de chaves OpenSSH/PEM/PPK |
| Telnet | Máquina de estados própria (Fase 4) | As opções do crates.io são abandonadas (`libtelnet-rs`, 2021) ou voltadas a MUD; o protocolo é pequeno e fica 100% testável |
| Charset | `encoding_rs` (Fase 4) | Equipamentos antigos em Latin-1 |
| Banco | SQLx 0.9 + SQLite embutido | Assíncrono, migrações versionadas no binário; a API aceita só SQL estático, o que impede concatenar entrada |
| Cofre | `keyring-core` + store nativo por SO | Credential Manager (Windows) e Secret Service (Linux); sem arquivo de senhas próprio |
| Segredos em memória | `zeroize` | Zera o buffer da senha ao descartar |
| Log | `tracing` + `tracing-appender` | Arquivo diário, 7 dias de retenção |
| Frontend | Svelte 5, TypeScript 6, Vite 8, Tailwind 4 | TypeScript 7 ficou de fora por ser recente demais para o ferramental Svelte |
| Ícones e fontes | `@lucide/svelte`, Inter e JetBrains Mono locais | Sem CDN; a CSP bloqueia origem externa |
| Terminal | `@xterm/xterm` 6 + addons `@xterm/addon-*` (Fase 5) | Os antigos pacotes `xterm-addon-*` foram renomeados para `@xterm/addon-*` e os antigos estão descontinuados |

Nenhuma biblioteca de componentes: os poucos componentes são próprios, sobre elementos nativos (`dialog`, `button`, `input`).

## 4. Modelo de dados

```
device_groups (id, parent_id → device_groups, name, created_at, updated_at)
credentials   (id, name, username, auth_method, private_key_path, has_secret, …)
devices       (id, group_id → device_groups, credential_id → credentials,
               name, host, port, protocol, username, auth_method, private_key_path,
               has_secret, description, vendor, model, color, connect_timeout_secs,
               keepalive_secs, host_key_policy, terminal_type, charset, …)
device_tags        (device_id → devices, tag)
favorites          (device_id → devices, created_at)
connection_history (id, device_id → devices, device_name, host, port, protocol, started_at, …)
command_history    (id, device_id → devices, command, executed_at)
application_settings (key, value, updated_at)
```

- A tabela de grupos chama-se `device_groups`: `GROUPS` é palavra reservada no SQLite.
- Segredo nunca entra no banco. `has_secret` só indica que há item no cofre, sob a chave `device:<id>` ou `credential:<id>`.
- Um dispositivo tem acesso próprio (usuário e senha só dele) **ou** aponta para uma credencial salva, compartilhada entre vários. Credencial em uso não pode ser excluída (`ON DELETE RESTRICT`).
- Excluir um grupo não apaga equipamentos: o conteúdo sobe um nível.
- `connection_history` guarda nome e host copiados, para o histórico sobreviver à exclusão do dispositivo.
- A Fase 4 acrescenta a migração `known_hosts` (host, porta, algoritmo, chave, primeira vista).
- `devices.jump_device_id` aponta o salto SSH. `ON DELETE RESTRICT`: sem o salto, a conexão iria direto sem avisar. O gerenciador recusa ciclo, salto em Telnet e mais de 4 em sequência. O túnel é um `direct-tcpip`, e o SSH do destino corre inteiro por dentro dele: o salto não vê a senha.

## 5. Gerenciamento de sessões (Fase 4)

Cada sessão é um ator: uma tarefa Tokio dona do transporte, com id, dispositivo, protocolo, data de abertura, estado e `CancellationToken`.

```
Desconectado → Conectando → Conectado → Encerrando → Desconectado
                    │            │
                    ▼            ▼
                   Erro ◄── Reconectando ──► Conectado
```

- Entrada: `mpsc` limitado (`Input`, `Resize`, `Close`). Fila cheia segura o remetente.
- Saída: leitura do transporte → agrupamento (até 8–16 ms ou 32 KiB) → `Channel` do Tauri da própria sessão.
- **Backpressure por crédito:** o frontend confirma os bytes que o xterm já processou. Acima do limite pendente (512 KiB por padrão), o ator para de ler o socket; a janela TCP/SSH segura o equipamento. Nada é descartado em silêncio nem cresce sem limite.
- Cada reconexão incrementa uma "geração"; evento de geração antiga é descartado.
- Reconexão com espera exponencial (1, 2, 4… 30 s) só depois de uma queda. **Falha de autenticação nunca é repetida automaticamente**: RouterOS e OLTs bloqueiam o usuário ou o IP.
- Limite global de sessões (padrão 100) e de handshakes simultâneos (8), configuráveis.
- SSH: `shell` com PTY, `window-change`, keepalive por dispositivo, host key conferida sempre (pergunta na primeira vez, bloqueia se mudar). Algoritmos antigos (ssh-rsa/SHA-1, CBC, DH group1) só por opção explícita no dispositivo.
- Telnet: login automático quando há senha salva; IAC, WILL/WONT/DO/DONT sem laço de negociação, subnegociação, ECHO, SGA, TTYPE, NAWS e BINARY; `IAC IAC` para o byte 255; o parser aceita sequências partidas entre pacotes.

## 6. Comunicação Rust ↔ Svelte

| Fluxo | Mecanismo |
|---|---|
| Pedido e resposta (CRUD) | `invoke`; erros tipados `{ code, message, field }` |
| Saída do terminal | `ipc::Channel` por sessão, com bytes crus (sem JSON nem base64) |
| Teclado | `invoke` com corpo binário e id da sessão no cabeçalho |
| Estado da sessão | evento de baixa frequência |

Segurança da fronteira: CSP restrita, `withGlobalTauri` desligado, cada comando declarado no manifesto e liberado um a um para a janela `main`, e toda entrada validada de novo no Rust.

## 7. Memória e desempenho

- Inventário carregado em uma chamada; busca e árvore são funções puras no frontend.
- Componentes assinam só o store de que precisam. A saída do terminal **não passa por store**: vai do `Channel` direto para a instância do xterm.
- A divisão da tela é uma árvore (`src/lib/domain/layout.ts`): cada folha é uma aba, cada nó reparte o espaço. Os terminais ficam sempre no mesmo lugar do DOM e só mudam de posição e tamanho, então dividir ou mover não derruba a conexão.
- Uma instância do xterm por aba aberta, com `scrollback` configurável (padrão 5 000 linhas). Aba oculta não renderiza; renderizador WebGL só na aba visível.
- No Rust, `bytes::Bytes` para fatiar sem copiar; buffers limitados em toda fila.
- O WebView2 do Windows é Chromium compartilhado pelo sistema. Não é Electron, mas tem custo de memória próprio; os números medidos ficam no README, nunca estimados.

## 8. Plano de testes

| Nível | O que cobre |
|---|---|
| Unidade | validação, árvore e busca; parser Telnet com entrada partida byte a byte (Fase 4) |
| Integração  | gerenciador sobre SQLite real em arquivo, migrações, integridade, segredos fora do banco, entradas maliciosas |
| Cofre | gravação, leitura e remoção reais no cofre do SO (teste `ignored`, rodado à mão) |
| Protocolo (Fase 4) | cliente contra servidor `russh` e servidor Telnet locais: protocolo real, sem simulação |
| Carga (Fase 7) | 10, 30, 50 e 100 sessões: memória total e por sessão, CPU, tempo de conexão, latência de eco, comportamento após queda |
| Prolongado (Fase 7) | 8 h e 24 h com queda e reconexão periódicas; procura de crescimento contínuo |

## 9. Riscos técnicos

| Risco | Impacto | Mitigação |
|---|---|---|
| Equipamento antigo exige algoritmo SSH que o `russh` não oferece ou desativa | OLT/switch não conecta | Opção de compatibilidade por dispositivo; testar com os equipamentos reais logo no início da Fase 4; DSA e 3DES são features à parte |
| Variação de Telnet entre fabricantes (login, paginação) | Sessão estranha | Parser tolerante, log de negociação opcional, autologin só com senha salva |
| Vazão do IPC no WebView2 com saída volumosa | Interface trava | Lotes, crédito e teste de carga antes de fechar a Fase 5 |
| Cofre do Windows limita o segredo a 2 560 bytes | Senha longa recusada | Limite de 1 024 caracteres validado; a chave privada fica em arquivo, só o caminho vai ao banco |
| Linux sem Secret Service | Sem onde guardar senha | Erro claro; nunca cair para texto puro |
| Banco e cofre não têm transação em comum | Segredo órfão ou ausente | Escritas serializadas, com compensação se o banco falhar |
| Instalador sem assinatura | Aviso do SmartScreen | Assinar na Fase 8 (exige certificado) |
| Linux só conferido no CI (testes e abertura do `.deb`) | Defeito visível só no uso | Teste manual numa distribuição real; macOS fora do escopo por enquanto |

## Situação das fases

| Fase | Situação |
|---|---|
| 1 Planejamento · 2 Fundação · 3 Dispositivos | feitas |
| 4 Conectividade · 5 Terminal | feitas, testadas contra servidores de laboratório |
| 6 Segurança | cofre, chave do servidor e permissões mínimas feitos |
| 7 Testes e otimização | 50 sessões e controle de fluxo testados; faltam 100 sessões e testes de horas |
| 8 Distribuição | instalador NSIS (Windows) e `.deb`/AppImage (Linux), sem assinatura |

Falta validar com equipamentos físicos.
