# Segurança

## Reportar uma vulnerabilidade

Não abra issue pública. Use **Report a vulnerability** (GitHub Security
Advisories) no repositório. Inclua a versão, o sistema operacional e os passos
para reproduzir. Não envie endereços, usuários ou senhas reais.

## Modelo de ameaça

- **Segredos** (senhas e frases de chave) ficam no cofre do sistema, no serviço
  `ynetconsole`. Sem cofre disponível o app mostra o erro; não grava em texto puro.
- **O banco SQLite não é criptografado.** Nomes, endereços, usuários, caminhos de
  chave e descrições são legíveis por quem acessa o seu perfil.
- **O cofre protege por usuário do sistema.** Um programa rodando como você pode
  ler os itens guardados.
- **Telnet não tem criptografia.** O app avisa; prefira SSH.
- **Interface:** CSP restrita, sem origem externa, e cada comando do backend
  liberado um a um. Toda entrada é validada de novo no Rust.
- **Chave do servidor SSH:** conferida em toda conexão. Na primeira vez o app
  pergunta; se mudar, bloqueia até a chave antiga ser apagada em Ajustes.
- **Algoritmos antigos** (SHA-1, CBC, ssh-rsa) só com a opção ligada no
  dispositivo. Eles são fracos: use apenas com equipamento que não aceita outro.
- **Login automático no Telnet:** com senha salva, o app a envia quando o
  equipamento pede, sem criptografia.
- **Exportações** (JSON e CSV) não levam senhas. Elas e os backups do banco
  contêm endereços e usuários: guarde como dado sensível.
- **Importação:** um arquivo nunca liga seus dispositivos a uma credencial que
  já tem senha salva, e caminhos de chave na rede (`\\servidor\...`) são recusados.
- **Saída do terminal** fica só na memória; o app não a grava em disco nem no log.
- **Instalador e pacotes sem assinatura de código:** confira o `.sha256` publicado.
