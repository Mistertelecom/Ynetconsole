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
- **Conexões ainda não existem** (versão 0.1.0). A verificação da chave do
  servidor SSH está planejada junto com elas.
