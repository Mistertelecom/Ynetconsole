# Contribuir

## Antes do push

```bash
npm ci
npm run check
npm test
npm run build          # o crate do Tauri embute o dist/
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Estilo

- Textos para o usuário em pt-BR; commits em inglês, no formato convencional
  (`feat(escopo): …`, `fix(escopo): …`).
- SQL só com parâmetros vinculados. Só `crates/db` escreve SQL.
- Segredo nunca vai para o banco, para o log nem de volta ao frontend.
- Cada comando Tauri novo precisa de permissão em `src-tauri/capabilities/main.json`.
- Dependência nova só com motivo.

## Testes

- Nada de rede nem do cofre real em teste comum. O teste do cofre real é `ignored`.
- Para abrir o app com outros dados, use `YNETCONSOLE_DATA_DIR`.

## Docs

Só descreva o que existe. O que é plano vai marcado como planejado.

## Licença

Contribuições entram sob GPL-3.0-only. Depois de mudar dependências, rode
`python scripts/dependency-licenses.py`.
