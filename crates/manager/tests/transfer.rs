//! Exportação, importação e backup com SQLite real em arquivo e cofre em memória.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};
use ynetconsole_core::{
    AuthMethod, CoreError, CredentialInput, DeviceInput, HostKeyPolicy, Protocol, Secret, Settings,
};
use ynetconsole_db::Database;
use ynetconsole_db::backup::{
    BackupError, apply_pending_restore, cancel_pending, has_pending, pending_path, stage_restore,
};
use ynetconsole_manager::{Inventory, Manager, ManagerError};
use ynetconsole_vault::{MemoryVault, SharedVault};

async fn open(path: &Path, vault: SharedVault) -> Manager {
    Manager::new(Database::open(path).await.unwrap(), vault)
}

struct Env {
    dir: tempfile::TempDir,
    vault: Arc<MemoryVault>,
    manager: Manager,
}

impl Env {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let vault = Arc::new(MemoryVault::default());
        let manager = open(&dir.path().join("t.db"), vault.clone()).await;
        Self {
            dir,
            vault,
            manager,
        }
    }

    fn db_path(&self) -> PathBuf {
        self.dir.path().join("t.db")
    }
}

fn device(name: &str, host: &str) -> DeviceInput {
    DeviceInput {
        group_id: None,
        credential_id: None,
        name: name.into(),
        host: host.into(),
        port: 22,
        protocol: Protocol::Ssh,
        username: "admin".into(),
        auth_method: AuthMethod::Password,
        private_key_path: None,
        password: None,
        clear_password: false,
        description: String::new(),
        vendor: "MikroTik".into(),
        model: "CCR".into(),
        tags: vec!["borda".into(), "pop-norte".into()],
        color: None,
        connect_timeout_secs: 15,
        keepalive_secs: 30,
        host_key_policy: HostKeyPolicy::Ask,
        terminal_type: "xterm-256color".into(),
        charset: "utf-8".into(),
        legacy_ssh: false,
        jump_device_id: None,
    }
}

fn credential(name: &str, password: &str) -> CredentialInput {
    CredentialInput {
        name: name.into(),
        username: "noc".into(),
        auth_method: AuthMethod::Password,
        private_key_path: None,
        password: Some(Secret::new(password)),
        clear_password: false,
    }
}

/// Mensagem de um erro de validação do campo `file`.
fn file_error<T: std::fmt::Debug>(result: Result<T, ManagerError>) -> String {
    match result {
        Err(ManagerError::Core(CoreError::Validation { field, message })) => {
            assert_eq!(field, "file");
            message
        }
        other => panic!("esperava erro de validação do arquivo, veio {other:?}"),
    }
}

fn group_path(inventory: &Inventory, id: Option<&str>) -> String {
    let mut names = Vec::new();
    let mut current = id;
    while let Some(id) = current {
        let group = inventory.groups.iter().find(|g| g.id == id).unwrap();
        names.push(group.name.clone());
        current = group.parent_id.as_deref();
    }
    names.reverse();
    names.join(" > ")
}

fn credential_of<'a>(
    inventory: &'a Inventory,
    id: Option<&str>,
) -> Option<&'a ynetconsole_core::Credential> {
    id.and_then(|id| inventory.credentials.iter().find(|c| c.id == id))
}

/// Tudo o que a importação deve preservar de cada dispositivo, sem ids.
fn full_view(inventory: &Inventory) -> Vec<String> {
    let mut lines: Vec<String> = inventory
        .devices
        .iter()
        .map(|d| {
            format!(
                "{}|{}|{}|{}|{}|{}|{:?}|{:?}|{:?}|{}|{}|{:?}|{:?}|{}|{}|{:?}|{}|{}|{}|{}|{}",
                d.name,
                d.host,
                d.port,
                d.protocol.as_str(),
                d.username,
                group_path(inventory, d.group_id.as_deref()),
                credential_of(inventory, d.credential_id.as_deref()).map(|c| &c.name),
                credential_of(inventory, d.credential_id.as_deref()).map(|c| c.auth_method),
                d.private_key_path,
                d.description,
                d.vendor,
                d.model,
                d.color,
                d.tags.join(","),
                d.connect_timeout_secs,
                d.host_key_policy,
                d.keepalive_secs,
                d.terminal_type,
                d.charset,
                d.legacy_ssh,
                d.favorite,
            )
        })
        .collect();
    lines.sort();
    lines
}

/// O que o CSV carrega: a credencial salva entra como o usuário dela.
fn csv_view(inventory: &Inventory) -> Vec<String> {
    let mut lines: Vec<String> = inventory
        .devices
        .iter()
        .map(|d| {
            let user = credential_of(inventory, d.credential_id.as_deref())
                .map_or(d.username.as_str(), |c| c.username.as_str());
            format!(
                "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                d.name,
                d.host,
                d.port,
                d.protocol.as_str(),
                user,
                group_path(inventory, d.group_id.as_deref()),
                d.vendor,
                d.model,
                d.tags.join(";"),
                d.description
            )
        })
        .collect();
    lines.sort();
    lines
}

/// Cadastro com de tudo: grupos aninhados, duas credenciais, senhas, favorito.
async fn populate(manager: &Manager) {
    let norte = manager.create_group("Norte", None).await.unwrap();
    let pop = manager
        .create_group("Pop A", Some(norte.id.clone()))
        .await
        .unwrap();
    let barra = manager.create_group("Sul/Leste", None).await.unwrap();
    manager
        .create_group("Vazio", Some(barra.id.clone()))
        .await
        .unwrap();
    let noc = manager
        .create_credential(credential("noc", "Segredo-Da-Credencial-1"))
        .await
        .unwrap();
    let chave = manager
        .create_credential(CredentialInput {
            name: "chave".into(),
            username: "root".into(),
            auth_method: AuthMethod::PrivateKey,
            private_key_path: Some("C:/chaves/id_ed25519".into()),
            password: Some(Secret::new("Frase-Secreta-2")),
            clear_password: false,
        })
        .await
        .unwrap();

    let mut d1 = device("core-01", "192.0.2.1");
    d1.group_id = Some(pop.id.clone());
    d1.credential_id = Some(noc.id.clone());
    d1.description = "Roteador de borda".into();
    let d1 = manager.create_device(d1).await.unwrap();
    manager.set_favorite(&d1.id, true).await.unwrap();

    let mut d2 = device("sw-legado", "192.0.2.2");
    d2.protocol = Protocol::Telnet;
    d2.port = 2323;
    d2.tags = vec![];
    manager.create_device(d2).await.unwrap();

    let mut d3 = device("olt-sul", "olt.exemplo.com.br");
    d3.group_id = Some(barra.id.clone());
    d3.auth_method = AuthMethod::PrivateKey;
    d3.private_key_path = Some("C:/chaves/olt".into());
    d3.password = Some(Secret::new("Frase-Do-Dispositivo-3"));
    d3.legacy_ssh = true;
    d3.color = Some("#aabbcc".into());
    d3.terminal_type = "vt100".into();
    d3.charset = "iso-8859-1".into();
    d3.host_key_policy = HostKeyPolicy::Strict;
    d3.connect_timeout_secs = 40;
    d3.keepalive_secs = 0;
    manager.create_device(d3).await.unwrap();

    let mut d4 = device("srv-chave", "192.0.2.4");
    d4.credential_id = Some(chave.id.clone());
    manager.create_device(d4).await.unwrap();
}

const SECRETS: [&str; 3] = [
    "Segredo-Da-Credencial-1",
    "Frase-Secreta-2",
    "Frase-Do-Dispositivo-3",
];

#[tokio::test]
async fn json_round_trip_keeps_everything_but_secrets() {
    let source = Env::new().await;
    populate(&source.manager).await;
    assert!(!source.vault.keys().is_empty());

    let json = source.manager.export_json().await.unwrap();
    for secret in SECRETS {
        assert!(!json.contains(secret), "a exportação vazou {secret}");
    }
    for forbidden in ["hasSecret", "\"password\":", "\"secret", "createdAt"] {
        assert!(!json.contains(forbidden), "campo {forbidden} na exportação");
    }
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["format"], "ynetconsole");
    assert_eq!(parsed["version"], 1);
    assert_eq!(parsed["groups"].as_array().unwrap().len(), 4);
    assert_eq!(parsed["credentials"].as_array().unwrap().len(), 2);
    let first = &parsed["devices"][0];
    for key in [
        "id",
        "groupId",
        "credentialId",
        "name",
        "host",
        "port",
        "protocol",
        "username",
        "authMethod",
        "privateKeyPath",
        "description",
        "vendor",
        "model",
        "tags",
        "color",
        "connectTimeoutSecs",
        "keepaliveSecs",
        "hostKeyPolicy",
        "terminalType",
        "charset",
        "legacySsh",
        "favorite",
    ] {
        assert!(first.get(key).is_some(), "falta o campo {key}");
    }

    let target = Env::new().await;
    let summary = target.manager.import_json(&json).await.unwrap();
    assert_eq!(summary.groups, 4);
    assert_eq!(summary.credentials, 2);
    assert_eq!(summary.devices, 4);
    assert_eq!(summary.skipped, 0);
    assert!(summary.errors.is_empty(), "{:?}", summary.errors);

    let before = source.manager.inventory().await.unwrap();
    let after = target.manager.inventory().await.unwrap();
    assert_eq!(full_view(&before), full_view(&after));
    // Ids novos, e nenhum segredo no destino.
    assert!(
        before
            .devices
            .iter()
            .all(|d| { after.devices.iter().all(|a| a.id != d.id) })
    );
    assert!(target.vault.keys().is_empty());
    assert!(after.devices.iter().all(|d| !d.has_secret));
    assert!(after.credentials.iter().all(|c| !c.has_secret));

    // Importar de novo é só pular tudo.
    let again = target.manager.import_json(&json).await.unwrap();
    assert_eq!((again.groups, again.credentials, again.devices), (0, 0, 0));
    assert_eq!(again.skipped, 4);
}

#[tokio::test]
async fn csv_round_trip_with_awkward_values() {
    let source = Env::new().await;
    let slash = source.manager.create_group("A/B", None).await.unwrap();
    let inner = source
        .manager
        .create_group("C", Some(slash.id))
        .await
        .unwrap();
    let noc = source
        .manager
        .create_credential(credential("noc", "Segredo-Da-Credencial-1"))
        .await
        .unwrap();

    let mut d1 = device(r#"Core, "principal""#, "192.0.2.1");
    d1.group_id = Some(inner.id.clone());
    d1.description = "linha 1\nlinha 2\r\nlinha 3; com ponto e vírgula".into();
    d1.model = "ação ünïcode".into();
    source.manager.create_device(d1).await.unwrap();
    let mut d2 = device("sw-telnet", "192.0.2.2");
    d2.protocol = Protocol::Telnet;
    d2.port = 2323;
    d2.credential_id = Some(noc.id);
    d2.tags = vec![];
    source.manager.create_device(d2).await.unwrap();
    source
        .manager
        .create_device(device("raiz", "192.0.2.3"))
        .await
        .unwrap();

    let csv = source.manager.export_csv().await.unwrap();
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.starts_with(
        "\u{feff}name,host,port,protocol,username,group,vendor,model,tags,description\r\n"
    ));
    assert!(csv.contains(r"A\/B/C"), "{csv}");
    assert!(!csv.contains("Segredo-Da-Credencial-1"));

    let target = Env::new().await;
    let summary = target.manager.import_csv(&csv).await.unwrap();
    assert_eq!(summary.devices, 3);
    assert_eq!(summary.groups, 2);
    assert_eq!(summary.credentials, 0);
    assert!(summary.errors.is_empty(), "{:?}", summary.errors);

    let before = source.manager.inventory().await.unwrap();
    let after = target.manager.inventory().await.unwrap();
    assert_eq!(csv_view(&before), csv_view(&after));
    assert!(target.vault.keys().is_empty());
}

#[tokio::test]
async fn exports_never_contain_a_password() {
    let env = Env::new().await;
    populate(&env.manager).await;
    let json = env.manager.export_json().await.unwrap();
    let csv = env.manager.export_csv().await.unwrap();
    for secret in SECRETS {
        assert!(!json.contains(secret) && !csv.contains(secret), "{secret}");
    }
}

#[tokio::test]
async fn formula_cells_are_neutralised_and_restored() {
    let source = Env::new().await;
    let mut input = device("=HYPERLINK(\"http://x\")", "192.0.2.1");
    input.vendor = "+cmd".into();
    input.model = "@SUM(A1)".into();
    input.description = "-2+3".into();
    input.username = "'=x".into();
    source.manager.create_device(input).await.unwrap();

    let csv = source.manager.export_csv().await.unwrap();
    let rows: Vec<Vec<String>> = csv::ReaderBuilder::new()
        .from_reader(csv.trim_start_matches('\u{feff}').as_bytes())
        .records()
        .map(|r| r.unwrap().iter().map(str::to_owned).collect())
        .collect();
    let row = &rows[0];
    assert_eq!(row[0], "'=HYPERLINK(\"http://x\")");
    assert_eq!(row[4], "''=x");
    assert_eq!(row[6], "'+cmd");
    assert_eq!(row[7], "'@SUM(A1)");
    assert_eq!(row[9], "'-2+3");
    for cell in row {
        assert!(!cell.starts_with(['=', '+', '-', '@']), "{cell}");
    }

    let target = Env::new().await;
    let summary = target.manager.import_csv(&csv).await.unwrap();
    assert_eq!(summary.devices, 1, "{:?}", summary.errors);
    assert_eq!(
        csv_view(&source.manager.inventory().await.unwrap()),
        csv_view(&target.manager.inventory().await.unwrap())
    );
}

#[tokio::test]
async fn semicolon_separated_csv_with_bom_uses_defaults_from_settings() {
    let env = Env::new().await;
    env.manager
        .save_settings(Settings {
            default_username: "padrao".into(),
            default_connect_timeout_secs: 33,
            default_keepalive_secs: 7,
            ..Settings::default()
        })
        .await
        .unwrap();
    let text = "\u{feff}Name;Host;Port;Protocol;Username;Group;Vendor;Model;Tags;Description\n\
        core-01;10.0.0.1;;;;Norte/Pop;MikroTik;CCR;\"a;b\";\"desc; com ponto e vírgula\"\n\
        \n\
        sw-02;10.0.0.2;;TELNET;ops;;;;;\n\
        sw-03;10.0.0.3;2200;ssh;;;;;;\n";
    let summary = env.manager.import_csv(text).await.unwrap();
    assert_eq!(summary.devices, 3, "{:?}", summary.errors);
    assert_eq!(summary.groups, 2);

    let inv = env.manager.inventory().await.unwrap();
    let by_name: HashMap<&str, _> = inv.devices.iter().map(|d| (d.name.as_str(), d)).collect();
    let core = by_name["core-01"];
    assert_eq!((core.port, core.protocol), (22, Protocol::Ssh));
    assert_eq!(core.username, "padrao");
    assert_eq!(core.connect_timeout_secs, 33);
    assert_eq!(core.keepalive_secs, 7);
    assert_eq!(core.tags, ["a", "b"]);
    assert_eq!(core.description, "desc; com ponto e vírgula");
    assert_eq!(core.auth_method, AuthMethod::Password);
    assert!(!core.has_secret);
    assert_eq!(group_path(&inv, core.group_id.as_deref()), "Norte > Pop");
    let telnet = by_name["sw-02"];
    assert_eq!((telnet.port, telnet.protocol), (23, Protocol::Telnet));
    assert_eq!(telnet.username, "ops");
    assert_eq!(by_name["sw-03"].port, 2200);
}

#[tokio::test]
async fn duplicates_are_skipped_and_existing_items_are_untouched() {
    let env = Env::new().await;
    let norte = env.manager.create_group("Norte", None).await.unwrap();
    let mut existing = device("core-01", "10.0.0.1");
    existing.group_id = Some(norte.id.clone());
    existing.description = "original".into();
    let existing = env.manager.create_device(existing).await.unwrap();

    let text = "name,host,port,protocol,group,description\n\
        CORE-01,10.0.0.1,22,ssh,norte,mudou\n\
        core-01,10.0.0.1,22,ssh,Sul,outro grupo\n\
        novo,10.0.0.9,,,,\n\
        novo,10.0.0.9,,,,\n";
    let summary = env.manager.import_csv(text).await.unwrap();
    assert_eq!(summary.devices, 2, "{:?}", summary.errors);
    assert_eq!(summary.skipped, 2);
    assert_eq!(summary.groups, 1, "só o Sul é novo; norte casa sem caixa");

    let inv = env.manager.inventory().await.unwrap();
    assert_eq!(inv.groups.len(), 2);
    let kept = inv.devices.iter().find(|d| d.id == existing.id).unwrap();
    assert_eq!(kept.description, "original");
    assert_eq!(kept.updated_at, existing.updated_at);
}

#[tokio::test]
async fn an_imported_file_never_reaches_a_saved_password() {
    let env = Env::new().await;
    let existing = env
        .manager
        .create_credential(credential("noc", "Segredo-Existente"))
        .await
        .unwrap();
    // Mesmo nome e mesmo usuário: ainda assim o host é escolhido pelo arquivo.
    let json = r#"{"format":"ynetconsole","version":1,"groups":[],
        "credentials":[
          {"id":"c1","name":"NOC","username":"noc","authMethod":"password"},
          {"id":"c2","name":"nova","username":"ops","authMethod":"password"}],
        "devices":[
          {"name":"a","host":"203.0.113.9","credentialId":"c1"},
          {"name":"b","host":"10.0.0.2","credentialId":"c2"}]}"#;
    let summary = env.manager.import_json(json).await.unwrap();
    assert_eq!(summary.credentials, 2);
    assert_eq!(summary.devices, 2);
    assert!(summary.errors.iter().any(|e| e.contains("NOC (importada)")));

    let inv = env.manager.inventory().await.unwrap();
    let a = inv.devices.iter().find(|d| d.name == "a").unwrap();
    assert_ne!(a.credential_id.as_deref(), Some(existing.id.as_str()));
    let used = credential_of(&inv, a.credential_id.as_deref()).unwrap();
    assert_eq!(used.name, "NOC (importada)");
    assert!(!used.has_secret);

    // Importar de novo não multiplica credenciais nem cria dispositivos.
    let again = env.manager.import_json(json).await.unwrap();
    assert_eq!((again.credentials, again.devices), (0, 0));
    assert_eq!(env.manager.inventory().await.unwrap().credentials.len(), 3);
}

#[tokio::test]
async fn a_credential_without_password_is_reused_by_name() {
    let env = Env::new().await;
    let mut input = credential("noc", "x");
    input.password = None;
    let existing = env.manager.create_credential(input).await.unwrap();
    let json = r#"{"format":"ynetconsole","version":1,"groups":[],
        "credentials":[{"id":"c1","name":"NOC","username":"noc","authMethod":"password"}],
        "devices":[{"name":"a","host":"10.0.0.1","credentialId":"c1"}]}"#;
    let summary = env.manager.import_json(json).await.unwrap();
    assert_eq!(summary.credentials, 0);
    let inv = env.manager.inventory().await.unwrap();
    assert_eq!(
        inv.devices[0].credential_id.as_deref(),
        Some(existing.id.as_str())
    );
}

#[tokio::test]
async fn network_key_paths_and_repeated_group_ids_are_rejected() {
    let env = Env::new().await;
    let json = r#"{"format":"ynetconsole","version":1,
        "groups":[
          {"id":"g","name":"um","parentId":null},
          {"id":"g","name":"outro","parentId":"g"}],
        "credentials":[{"id":"c1","name":"chave","username":"ops",
          "authMethod":"private_key","privateKeyPath":"\\\\servidor\\x\\id"}],
        "devices":[
          {"name":"a","host":"10.0.0.1","username":"ops","authMethod":"private_key",
           "privateKeyPath":"//servidor/x/id"},
          {"name":"b","host":"10.0.0.2","groupId":"g"}]}"#;
    let summary = env.manager.import_json(json).await.unwrap();
    assert_eq!((summary.credentials, summary.devices), (0, 1));
    assert_eq!(
        summary.errors.iter().filter(|e| e.contains("rede")).count(),
        2
    );
    assert!(summary.errors.iter().any(|e| e.contains("id repetido")));
    let inv = env.manager.inventory().await.unwrap();
    assert_eq!(group_path(&inv, inv.devices[0].group_id.as_deref()), "um");
}

#[tokio::test]
async fn invalid_items_are_reported_and_valid_ones_still_saved() {
    let env = Env::new().await;
    let text = "name,host,port,protocol,group\n\
        bom,10.0.0.1,22,ssh,\n\
        porta-ruim,10.0.0.2,99999,ssh,\n\
        porta-texto,10.0.0.3,abc,ssh,\n\
        proto,10.0.0.4,22,ftp,\n\
        ,10.0.0.5,22,ssh,\n\
        sem-host,,22,ssh,\n\
        host-ruim,not a host!,22,ssh,\n\
        fundo,10.0.0.6,22,ssh,1/2/3/4/5/6/7/8/9\n\
        outro-bom,10.0.0.7,,telnet,Lab\n";
    let summary = env.manager.import_csv(text).await.unwrap();
    assert_eq!(summary.devices, 2);
    assert_eq!(summary.groups, 1, "só Lab: o grupo fundo não pode nascer");
    assert_eq!(summary.errors.len(), 7, "{:#?}", summary.errors);
    for (i, line) in [3, 4, 5, 6, 7, 8, 9].into_iter().enumerate() {
        assert!(
            summary.errors[i].starts_with(&format!("linha {line}: ")),
            "{:?}",
            summary.errors[i]
        );
    }
    let inv = env.manager.inventory().await.unwrap();
    assert_eq!(inv.devices.len(), 2);
    assert_eq!(inv.groups.len(), 1);
}

#[tokio::test]
async fn error_list_is_capped_at_fifty_messages() {
    let env = Env::new().await;
    let mut text = String::from("name,host,port\n");
    for n in 0..120 {
        text.push_str(&format!("d{n},10.0.0.1,abc\n"));
    }
    let summary = env.manager.import_csv(&text).await.unwrap();
    assert_eq!(summary.devices, 0);
    assert_eq!(summary.errors.len(), 50);
    assert!(
        summary.errors[49].starts_with("… e mais 71"),
        "{:?}",
        summary.errors[49]
    );
}

#[tokio::test]
async fn json_items_with_problems_are_reported_by_name() {
    let env = Env::new().await;
    let json = r#"{"format":"ynetconsole","version":1,
        "groups":[
          {"id":"g1","parentId":null,"name":"Norte"},
          {"id":"g2","parentId":"g1","name":"Pop"},
          {"id":"c1","parentId":"c2","name":"Ciclo A"},
          {"id":"c2","parentId":"c1","name":"Ciclo B"},
          {"id":"o1","parentId":"nao-existe","name":"Orfao"},
          {"id":"v1","parentId":null,"name":"   "}],
        "credentials":[
          {"id":"k1","name":"chave","username":"root","authMethod":"private_key","privateKeyPath":"C:/k"},
          {"id":"k2","name":"sem-chave","username":"root","authMethod":"private_key"}],
        "devices":[
          {"name":"ok","host":"10.0.0.1","groupId":"g2","favorite":true},
          {"name":"telnet-chave","host":"10.0.0.2","protocol":"telnet","credentialId":"k1"},
          {"name":"cred-ruim","host":"10.0.0.3","credentialId":"k2"},
          {"name":"cred-fantasma","host":"10.0.0.4","credentialId":"zzz"},
          {"name":"grupo-fantasma","host":"10.0.0.5","groupId":"zzz"},
          {"name":"grupo-ciclo","host":"10.0.0.6","groupId":"c1"},
          {"name":"tipo-errado","host":"10.0.0.7","port":"vinte"},
          {"name":"cor","host":"10.0.0.8","color":"vermelho"},
          {"host":"10.0.0.9","port":0}]}"#;
    let summary = env.manager.import_json(json).await.unwrap();
    assert_eq!(summary.devices, 1, "{:#?}", summary.errors);
    assert_eq!(summary.groups, 2);
    assert_eq!(summary.credentials, 1);
    let text = summary.errors.join("\n");
    for expected in [
        "grupo Ciclo A: o grupo está dentro dele mesmo",
        "grupo Orfao: o grupo pai não existe no arquivo",
        "credencial sem-chave",
        "dispositivo telnet-chave: Telnet não usa chave privada",
        "dispositivo cred-ruim: a credencial «k2» não existe",
        "dispositivo cred-fantasma",
        "dispositivo grupo-fantasma: o grupo do dispositivo não existe no arquivo",
        "dispositivo grupo-ciclo: o grupo do dispositivo é inválido",
        "dispositivo tipo-errado: dados inválidos",
        "dispositivo cor: Cor inválida",
        "dispositivo #9",
    ] {
        assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
    }
    let inv = env.manager.inventory().await.unwrap();
    assert!(inv.devices[0].favorite);
    assert_eq!(inv.devices[0].name, "ok");
    assert_eq!(
        group_path(&inv, inv.devices[0].group_id.as_deref()),
        "Norte > Pop"
    );
}

#[tokio::test]
async fn group_depth_limit_is_respected() {
    let env = Env::new().await;
    let names: Vec<String> = (1..=9).map(|n| format!("n{n}")).collect();
    let mut groups = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let parent = if i == 0 {
            "null".to_owned()
        } else {
            format!("\"g{i}\"")
        };
        groups.push(format!(
            r#"{{"id":"g{}","parentId":{parent},"name":"{name}"}}"#,
            i + 1
        ));
    }
    let json = format!(
        r#"{{"format":"ynetconsole","version":1,"groups":[{}],"devices":[]}}"#,
        groups.join(",")
    );
    let summary = env.manager.import_json(&json).await.unwrap();
    assert_eq!(summary.groups, 8);
    assert_eq!(summary.errors.len(), 1);
    assert!(
        summary.errors[0].contains("grupo n9"),
        "{:?}",
        summary.errors
    );
}

#[tokio::test]
async fn size_and_count_limits_are_validation_errors() {
    let env = Env::new().await;

    let huge = "x".repeat(5 * 1024 * 1024 + 1);
    assert!(file_error(env.manager.import_csv(&huge).await).contains("5 MiB"));
    assert!(file_error(env.manager.import_json(&huge).await).contains("5 MiB"));

    let mut many = String::from("name,host\n");
    for n in 0..5001 {
        many.push_str(&format!("d{n},10.{}.{}.1\n", n / 250, n % 250));
    }
    assert!(file_error(env.manager.import_csv(&many).await).contains("5000"));

    let devices: Vec<String> = (0..5001)
        .map(|n| format!(r#"{{"name":"d{n}","host":"10.0.0.1"}}"#))
        .collect();
    let json = format!(
        r#"{{"format":"ynetconsole","version":1,"devices":[{}]}}"#,
        devices.join(",")
    );
    assert!(file_error(env.manager.import_json(&json).await).contains("5000"));

    let groups: Vec<String> = (0..1001)
        .map(|n| format!(r#"{{"id":"g{n}","name":"g{n}"}}"#))
        .collect();
    let json = format!(
        r#"{{"format":"ynetconsole","version":1,"groups":[{}]}}"#,
        groups.join(",")
    );
    assert!(file_error(env.manager.import_json(&json).await).contains("1000"));

    let mut csv_groups = String::from("name,host,group\n");
    for n in 0..1001 {
        csv_groups.push_str(&format!("d{n},10.0.0.1,g{n}\n"));
    }
    assert!(file_error(env.manager.import_csv(&csv_groups).await).contains("1000"));

    assert!(env.manager.inventory().await.unwrap().devices.is_empty());
}

#[tokio::test]
async fn exactly_five_thousand_devices_are_accepted() {
    let env = Env::new().await;
    let mut text = String::from("name,host\n");
    for n in 0..5000 {
        text.push_str(&format!("d{n},10.{}.{}.1\n", n / 250, n % 250));
    }
    let summary = env.manager.import_csv(&text).await.unwrap();
    assert_eq!(summary.devices, 5000, "{:?}", summary.errors);
    assert_eq!(env.manager.inventory().await.unwrap().devices.len(), 5000);
}

#[tokio::test]
async fn wrong_files_get_a_clear_message() {
    let env = Env::new().await;
    let csv = "name,host\na,10.0.0.1\n";
    let json = r#"{"format":"ynetconsole","version":1}"#;

    assert!(file_error(env.manager.import_json("isto não é json").await).contains("JSON válido"));
    assert!(file_error(env.manager.import_json(csv).await).contains("JSON válido"));
    for other in [
        r#"{"a":1}"#,
        r#"[1,2,3]"#,
        r#""texto""#,
        r#"{"format":"outro","version":1}"#,
        r#"{"format":"ynetconsole"}"#,
        r#"{"format":"ynetconsole","version":0}"#,
        r#"{"format":"ynetconsole","version":1,"devices":"x"}"#,
    ] {
        assert!(
            file_error(env.manager.import_json(other).await).contains("não é uma exportação"),
            "{other}"
        );
    }
    assert!(
        file_error(
            env.manager
                .import_json(r#"{"format":"ynetconsole","version":2}"#)
                .await
        )
        .contains("versão 2")
    );

    for other in [
        json,
        "{\"a\":1}",
        "",
        "só texto",
        "nome,endereco\na,b\n",
        "name\na\n",
    ] {
        assert!(
            file_error(env.manager.import_csv(other).await).contains("name e host"),
            "{other:?}"
        );
    }
    assert!(file_error(env.manager.import_csv("name,host\n").await).contains("nenhum dispositivo"));
    assert!(env.manager.import_json(json).await.is_ok());
    assert!(env.manager.inventory().await.unwrap().devices.is_empty());
}

// ---------------------------------------------------------------------------
// Backup e restauração
// ---------------------------------------------------------------------------

fn leftovers(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tmp-"))
        .collect()
}

fn invalid_message<T: std::fmt::Debug>(result: Result<T, BackupError>) -> String {
    match result {
        Err(BackupError::Invalid(message)) => message,
        other => panic!("esperava BackupError::Invalid, veio {other:?}"),
    }
}

async fn names_in(path: &Path) -> Vec<String> {
    let manager = open(path, Arc::new(MemoryVault::default())).await;
    let mut names: Vec<String> = manager
        .inventory()
        .await
        .unwrap()
        .devices
        .into_iter()
        .map(|d| d.name)
        .collect();
    manager.close().await;
    names.sort();
    names
}

#[tokio::test]
async fn backup_and_restore_with_real_files() {
    let env = Env::new().await;
    let db = env.db_path();
    env.manager
        .create_device(device("antes", "10.0.0.1"))
        .await
        .unwrap();

    // Um destino que já existe (aqui, lixo) é substituído de forma segura.
    let backup = env.dir.path().join("copia.db");
    std::fs::write(&backup, b"lixo antigo").unwrap();
    env.manager.backup_to(&backup).await.unwrap();
    assert!(leftovers(env.dir.path()).is_empty());
    let inspect = env.dir.path().join("inspecao.db");
    std::fs::copy(&backup, &inspect).unwrap();
    assert_eq!(names_in(&inspect).await, ["antes"]);

    env.manager
        .create_device(device("depois", "10.0.0.2"))
        .await
        .unwrap();
    let bytes_before = std::fs::read(&backup).unwrap();

    // Etapa 1: valida e deixa pendente, sem mexer no banco em uso nem no backup.
    stage_restore(&backup, &db).await.unwrap();
    let pending = pending_path(&db);
    assert_eq!(pending.file_name().unwrap(), "t.db.restore");
    assert!(pending.is_file());
    assert_eq!(std::fs::read(&backup).unwrap(), bytes_before);
    assert_eq!(env.manager.inventory().await.unwrap().devices.len(), 2);
    assert!(leftovers(env.dir.path()).is_empty());

    // Etapa 2: na próxima abertura.
    env.manager.close().await;
    assert!(apply_pending_restore(&db).await.unwrap());
    assert!(!pending.exists());
    let saved = saved_copies(env.dir.path())
        .pop()
        .expect("cópia do banco anterior");
    assert!(saved.is_file());
    assert!(!env.dir.path().join("t.db-wal").exists());
    assert_eq!(names_in(&db).await, ["antes"]);
    let saved_copy = env.dir.path().join("antes-copia.db");
    std::fs::copy(&saved, &saved_copy).unwrap();
    assert_eq!(names_in(&saved_copy).await, ["antes", "depois"]);

    // Sem pendência, não faz nada.
    assert!(!apply_pending_restore(&db).await.unwrap());
}

fn saved_copies(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name.contains(".db.antes-da-restauracao-")
                && !name.ends_with("-wal")
                && !name.ends_with("-shm")
        })
        .collect()
}

#[tokio::test]
async fn restore_works_when_there_is_no_database_yet() {
    let env = Env::new().await;
    env.manager
        .create_device(device("so-no-backup", "10.0.0.1"))
        .await
        .unwrap();
    let backup = env.dir.path().join("copia.db");
    env.manager.backup_to(&backup).await.unwrap();
    env.manager.close().await;

    let fresh = env.dir.path().join("novo").join("app.db");
    std::fs::create_dir_all(fresh.parent().unwrap()).unwrap();
    stage_restore(&backup, &fresh).await.unwrap();
    assert!(apply_pending_restore(&fresh).await.unwrap());
    assert!(saved_copies(fresh.parent().unwrap()).is_empty());
    assert_eq!(names_in(&fresh).await, ["so-no-backup"]);
}

#[tokio::test]
async fn backup_refuses_the_database_in_use_and_missing_folders() {
    let env = Env::new().await;
    env.manager
        .create_device(device("a", "10.0.0.1"))
        .await
        .unwrap();
    let db = env.db_path();

    assert!(file_error(env.manager.backup_to(&db).await).contains("próprio banco"));
    let sidecar = env.dir.path().join("t.db-wal");
    assert!(file_error(env.manager.backup_to(&sidecar).await).contains("próprio banco"));
    // Caminho diferente para o mesmo arquivo.
    let roundabout = env.dir.path().join(".").join("t.db");
    assert!(file_error(env.manager.backup_to(&roundabout).await).contains("próprio banco"));
    assert!(
        file_error(
            env.manager
                .backup_to(&env.dir.path().join("naoexiste").join("b.db"))
                .await
        )
        .contains("pasta de destino")
    );
    assert!(file_error(env.manager.backup_to(env.dir.path()).await).contains("pasta"));
    assert_eq!(env.manager.inventory().await.unwrap().devices.len(), 1);
    assert!(leftovers(env.dir.path()).is_empty());
}

async fn plain_sqlite(path: &Path, sql: &'static str) {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true);
    let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
    sqlx::query(sql).execute(&mut conn).await.unwrap();
    conn.close().await.unwrap();
}

#[tokio::test]
async fn restore_refuses_files_that_are_not_valid_backups() {
    let env = Env::new().await;
    let db = env.db_path();
    let pending = pending_path(&db);
    env.manager
        .create_device(device("intacto", "10.0.0.1"))
        .await
        .unwrap();
    let good = env.dir.path().join("bom.db");
    env.manager.backup_to(&good).await.unwrap();
    let good_bytes = std::fs::read(&good).unwrap();

    let junk = env.dir.path().join("lixo.db");
    std::fs::write(&junk, b"isto nao e um banco de dados, so texto qualquer").unwrap();
    let short = env.dir.path().join("curto.db");
    std::fs::write(&short, b"abc").unwrap();
    let empty = env.dir.path().join("vazio.db");
    std::fs::write(&empty, b"").unwrap();
    let noise = env.dir.path().join("ruido.db");
    std::fs::write(
        &noise,
        (0..9000_u32)
            .map(|n| (n * 31 % 251) as u8)
            .collect::<Vec<u8>>(),
    )
    .unwrap();
    let truncated = env.dir.path().join("truncado.db");
    std::fs::write(&truncated, &good_bytes[..8192]).unwrap();
    let mut flipped_bytes = good_bytes.clone();
    for byte in &mut flipped_bytes[4096..8192] {
        *byte = 0xFF;
    }
    let flipped = env.dir.path().join("corrompido.db");
    std::fs::write(&flipped, flipped_bytes).unwrap();

    for file in [&junk, &short, &empty, &noise, &truncated, &flipped] {
        let message = invalid_message(stage_restore(file, &db).await);
        assert!(!message.is_empty());
        assert!(!pending.exists(), "{file:?} deixou pendência");
    }
    assert!(
        invalid_message(stage_restore(&env.dir.path().join("nada.db"), &db).await)
            .contains("não existe")
    );
    assert!(invalid_message(stage_restore(env.dir.path(), &db).await).contains("pasta"));
    assert!(invalid_message(stage_restore(&db, &db).await).contains("banco em uso"));

    // SQLite válido, mas de outro programa.
    let foreign = env.dir.path().join("outro.db");
    plain_sqlite(&foreign, "CREATE TABLE contatos (nome TEXT)").await;
    assert!(
        invalid_message(stage_restore(&foreign, &db).await)
            .contains("não é um backup do Ynetconsole")
    );

    // Backup de uma versão futura do aplicativo.
    let future = env.dir.path().join("futuro.db");
    std::fs::copy(&good, &future).unwrap();
    plain_sqlite(
        &future,
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
         VALUES (999, 'futuro', 1, x'00', 0)",
    )
    .await;
    assert!(invalid_message(stage_restore(&future, &db).await).contains("mais nova"));

    // Migração que ficou pela metade.
    let dirty = env.dir.path().join("sujo.db");
    std::fs::copy(&good, &dirty).unwrap();
    plain_sqlite(&dirty, "UPDATE _sqlx_migrations SET success = 0").await;
    assert!(invalid_message(stage_restore(&dirty, &db).await).contains("atualização"));

    // Migração alterada: o aplicativo não abriria depois da troca.
    let altered = env.dir.path().join("alterado.db");
    std::fs::copy(&good, &altered).unwrap();
    plain_sqlite(&altered, "UPDATE _sqlx_migrations SET checksum = x'00'").await;
    assert!(invalid_message(stage_restore(&altered, &db).await).contains("incompatível"));

    let extra = env.dir.path().join("gatilho.db");
    std::fs::copy(&good, &extra).unwrap();
    plain_sqlite(&extra, "CREATE VIEW v AS SELECT 1").await;
    assert!(invalid_message(stage_restore(&extra, &db).await).contains("não cria"));

    // Desistir apaga o pendente e não toca no banco.
    stage_restore(&good, &db).await.unwrap();
    assert!(has_pending(&db));
    cancel_pending(&db).unwrap();
    assert!(!has_pending(&db));

    assert!(!pending.exists());
    assert_eq!(std::fs::read(&good).unwrap(), good_bytes);
    assert_eq!(env.manager.inventory().await.unwrap().devices.len(), 1);
    assert!(leftovers(env.dir.path()).is_empty());
}

#[tokio::test]
async fn invalid_pending_restore_is_discarded_and_the_database_survives() {
    let env = Env::new().await;
    let db = env.db_path();
    env.manager
        .create_device(device("sobrevive", "10.0.0.1"))
        .await
        .unwrap();
    env.manager.close().await;

    let pending = pending_path(&db);
    std::fs::write(&pending, b"pendencia corrompida").unwrap();
    let message = invalid_message(apply_pending_restore(&db).await);
    assert!(message.contains("não é um backup"));
    assert!(
        !pending.exists(),
        "pendência inválida travaria toda abertura"
    );
    assert!(saved_copies(env.dir.path()).is_empty());
    assert_eq!(names_in(&db).await, ["sobrevive"]);
    assert!(!apply_pending_restore(&db).await.unwrap());
}

#[tokio::test]
async fn backup_includes_everything_so_it_can_be_a_full_restore() {
    let env = Env::new().await;
    populate(&env.manager).await;
    let before = full_view(&env.manager.inventory().await.unwrap());
    let backup = env.dir.path().join("completo.db");
    env.manager.backup_to(&backup).await.unwrap();
    let copy = env.dir.path().join("completo-copia.db");
    std::fs::copy(&backup, &copy).unwrap();
    let restored = open(&copy, env.vault.clone()).await;
    assert_eq!(full_view(&restored.inventory().await.unwrap()), before);
    restored.close().await;
}

#[tokio::test]
async fn history_left_open_is_closed_on_the_next_start() {
    let env = Env::new().await;
    let id = env
        .manager
        .create_device(device("caiu", "10.0.0.1"))
        .await
        .unwrap()
        .id;
    let inventory = env.manager.inventory().await.unwrap();
    let saved = inventory.devices.iter().find(|d| d.id == id).unwrap();
    env.manager.history_start(saved).await.unwrap();
    env.manager.close().await;

    let reopened = open(&env.db_path(), env.vault.clone()).await;
    let history = reopened.history().await.unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].outcome.as_deref(), Some("closed"));
    assert!(history[0].ended_at.is_some());
}

#[tokio::test]
async fn jump_survives_export_and_import() {
    let source = Env::new().await;
    // "a" sai antes de "z" no arquivo: o salto aparece depois de quem o usa.
    let jump = source
        .manager
        .create_device(device("z", "192.0.2.1"))
        .await
        .unwrap();
    let input = DeviceInput {
        jump_device_id: Some(jump.id),
        ..device("a", "192.0.2.2")
    };
    source.manager.create_device(input).await.unwrap();
    let json = source.manager.export_json().await.unwrap();

    let target = Env::new().await;
    let summary = target.manager.import_json(&json).await.unwrap();
    assert!(summary.errors.is_empty(), "{:?}", summary.errors);
    let devices = target.manager.inventory().await.unwrap().devices;
    let id = |name: &str| devices.iter().find(|d| d.name == name).unwrap().id.clone();
    let a = devices.iter().find(|d| d.name == "a").unwrap();
    assert_eq!(a.jump_device_id, Some(id("z")));
    assert_eq!(target.manager.import_json(&json).await.unwrap().devices, 0);

    // Sem o salto no arquivo, importa e avisa em vez de conectar direto calado.
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["devices"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["name"] == "a");
    let other = Env::new().await;
    let summary = other.manager.import_json(&value.to_string()).await.unwrap();
    assert_eq!((summary.devices, summary.errors.len()), (1, 1));
}
