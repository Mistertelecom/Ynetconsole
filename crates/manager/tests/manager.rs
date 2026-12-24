//! Integração: SQLite real em arquivo, com o cofre em memória.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::sync::Arc;

use ynetconsole_core::{
    AuthMethod, CoreError, CredentialInput, DeviceInput, HostKeyPolicy, Protocol, Secret, Settings,
};
use ynetconsole_db::Database;
use ynetconsole_manager::{Manager, ManagerError};
use ynetconsole_vault::{MemoryVault, SecretStore, SharedVault, VaultError};

async fn open(path: &Path, vault: SharedVault) -> Manager {
    Manager::new(Database::open(path).await.unwrap(), vault)
}

async fn setup() -> (tempfile::TempDir, Arc<MemoryVault>, Manager) {
    let dir = tempfile::tempdir().unwrap();
    let vault = Arc::new(MemoryVault::default());
    let manager = open(&dir.path().join("t.db"), vault.clone()).await;
    (dir, vault, manager)
}

fn device(name: &str) -> DeviceInput {
    DeviceInput {
        group_id: None,
        credential_id: None,
        name: name.into(),
        host: "192.0.2.1".into(),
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

fn is_conflict(result: Result<impl std::fmt::Debug, ManagerError>) -> bool {
    matches!(result, Err(ManagerError::Core(CoreError::Conflict(_))))
}

#[tokio::test]
async fn password_goes_to_the_vault_and_never_to_the_database() {
    let (dir, vault, manager) = setup().await;
    let mut input = device("core-01");
    input.password = Some(Secret::new("S3nh4-Mu1to-Un1ca"));
    let created = manager.create_device(input).await.unwrap();

    assert!(created.has_secret);
    let key = format!("device:{}", created.id);
    assert_eq!(
        vault.get(&key).unwrap().unwrap().expose(),
        "S3nh4-Mu1to-Un1ca"
    );

    manager.close().await;
    for entry in std::fs::read_dir(dir.path()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        assert!(!bytes.windows(17).any(|w| w == b"S3nh4-Mu1to-Un1ca"));
    }
}

#[tokio::test]
async fn data_survives_reopening_the_database() {
    let (dir, vault, manager) = setup().await;
    let group = manager.create_group("POP Norte", None).await.unwrap();
    let mut input = device("olt");
    input.group_id = Some(group.id.clone());
    let created = manager.create_device(input).await.unwrap();
    manager.set_favorite(&created.id, true).await.unwrap();
    manager.close().await;

    let manager = open(&dir.path().join("t.db"), vault).await;
    let inventory = manager.inventory().await.unwrap();
    assert_eq!(inventory.groups, vec![group]);
    assert!(inventory.devices[0].favorite);
    assert_eq!(inventory.devices[0].tags, ["borda", "pop-norte"]);
}

#[tokio::test]
async fn update_keeps_replaces_and_removes_the_password() {
    let (_dir, vault, manager) = setup().await;
    let mut input = device("sw");
    input.password = Some(Secret::new("primeira"));
    let id = manager.create_device(input).await.unwrap().id;
    let key = format!("device:{id}");
    let current = || vault.get(&key).unwrap().map(|s| s.expose().to_owned());

    let kept = manager.update_device(&id, device("sw-2")).await.unwrap();
    assert!(kept.has_secret);
    assert_eq!(current().as_deref(), Some("primeira"));

    let mut replace = device("sw-2");
    replace.password = Some(Secret::new("segunda"));
    manager.update_device(&id, replace).await.unwrap();
    assert_eq!(current().as_deref(), Some("segunda"));

    let mut clear = device("sw-2");
    clear.clear_password = true;
    assert!(!manager.update_device(&id, clear).await.unwrap().has_secret);
    assert_eq!(current(), None);
}

#[tokio::test]
async fn changing_authentication_discards_the_old_secret() {
    let (_dir, vault, manager) = setup().await;
    let mut input = device("srv");
    input.password = Some(Secret::new("senha"));
    let id = manager.create_device(input).await.unwrap().id;

    let mut to_key = device("srv");
    to_key.auth_method = AuthMethod::PrivateKey;
    to_key.private_key_path = Some("C:/chaves/id_ed25519".into());
    assert!(!manager.update_device(&id, to_key).await.unwrap().has_secret);
    assert!(vault.keys().is_empty());
}

#[tokio::test]
async fn delete_and_duplicate_keep_the_vault_in_step() {
    let (_dir, vault, manager) = setup().await;
    let mut input = device("rb");
    input.password = Some(Secret::new("abc"));
    let original = manager.create_device(input).await.unwrap();
    manager.set_favorite(&original.id, true).await.unwrap();

    let copy = manager.duplicate_device(&original.id).await.unwrap();
    assert_eq!(copy.name, "rb (cópia)");
    assert!(copy.has_secret && !copy.favorite);
    assert_eq!(vault.keys().len(), 2);

    manager.delete_device(&original.id).await.unwrap();
    assert_eq!(vault.keys(), vec![format!("device:{}", copy.id)]);
    assert!(manager.delete_device(&original.id).await.is_err());
    assert_eq!(manager.inventory().await.unwrap().devices.len(), 1);
}

#[tokio::test]
async fn shared_credential_is_protected_while_in_use() {
    let (_dir, vault, manager) = setup().await;
    let shared = manager
        .create_credential(credential("NOC", "segredo"))
        .await
        .unwrap();
    let mut input = device("a");
    input.password = Some(Secret::new("propria"));
    let id = manager.create_device(input).await.unwrap().id;

    let mut use_shared = device("a");
    use_shared.credential_id = Some(shared.id.clone());
    let updated = manager.update_device(&id, use_shared).await.unwrap();
    assert!(!updated.has_secret && updated.username.is_empty());
    assert_eq!(vault.keys(), vec![format!("credential:{}", shared.id)]);

    assert!(is_conflict(manager.delete_credential(&shared.id).await));
    assert_eq!(
        manager.inventory().await.unwrap().credentials[0].device_count,
        1
    );
    manager.delete_device(&id).await.unwrap();
    manager.delete_credential(&shared.id).await.unwrap();
    assert!(vault.keys().is_empty());
}

#[tokio::test]
async fn telnet_cannot_end_up_with_a_key_credential() {
    let (_dir, _vault, manager) = setup().await;
    let shared = manager
        .create_credential(credential("antigos", "x"))
        .await
        .unwrap();
    let mut input = device("switch-velho");
    input.protocol = Protocol::Telnet;
    input.port = 23;
    input.credential_id = Some(shared.id.clone());
    manager.create_device(input).await.unwrap();

    let mut to_key = credential("antigos", "");
    to_key.auth_method = AuthMethod::PrivateKey;
    to_key.private_key_path = Some("C:/k".into());
    assert!(
        manager
            .update_credential(&shared.id, to_key.clone())
            .await
            .is_err()
    );

    let key_credential = {
        let mut input = to_key;
        input.name = "chave".into();
        manager.create_credential(input).await.unwrap()
    };
    let mut telnet = device("outro");
    telnet.protocol = Protocol::Telnet;
    telnet.credential_id = Some(key_credential.id);
    assert!(manager.create_device(telnet).await.is_err());
}

#[tokio::test]
async fn group_tree_refuses_cycles_duplicates_and_excess_depth() {
    let (_dir, _vault, manager) = setup().await;
    let root = manager.create_group("Clientes", None).await.unwrap();
    let child = manager
        .create_group("Norte", Some(root.id.clone()))
        .await
        .unwrap();
    assert!(is_conflict(
        manager.move_group(&root.id, Some(child.id.clone())).await
    ));
    assert!(is_conflict(
        manager.move_group(&root.id, Some(root.id.clone())).await
    ));
    assert!(is_conflict(manager.create_group("clientes", None).await));

    let mut parent = child.id.clone();
    for level in 3..=8 {
        parent = manager
            .create_group(&format!("n{level}"), Some(parent))
            .await
            .unwrap()
            .id;
    }
    assert!(is_conflict(manager.create_group("n9", Some(parent)).await));
}

#[tokio::test]
async fn deleting_a_group_moves_its_content_up() {
    let (_dir, _vault, manager) = setup().await;
    let outer = manager.create_group("POP", None).await.unwrap();
    let inner = manager
        .create_group("POP", Some(outer.id.clone()))
        .await
        .unwrap();
    let other = manager.create_group("Rack", None).await.unwrap();
    let inner_rack = manager
        .create_group("rack", Some(outer.id.clone()))
        .await
        .unwrap();
    let mut input = device("d");
    input.group_id = Some(outer.id.clone());
    let id = manager.create_device(input).await.unwrap().id;

    manager.delete_group(&outer.id).await.unwrap();

    let inventory = manager.inventory().await.unwrap();
    let name = |wanted: &str| {
        let group = inventory.groups.iter().find(|g| g.id == wanted).unwrap();
        (group.name.clone(), group.parent_id.clone())
    };
    assert_eq!(name(&inner.id), ("POP".into(), None));
    assert_eq!(name(&inner_rack.id), ("rack (2)".into(), None));
    assert_eq!(name(&other.id), ("Rack".into(), None));
    let moved = inventory.devices.iter().find(|d| d.id == id).unwrap();
    assert_eq!(moved.group_id, None);
}

#[tokio::test]
async fn hostile_text_is_stored_verbatim() {
    let (_dir, _vault, manager) = setup().await;
    let hostile = "x'); DROP TABLE devices;-- <img src=x onerror=alert(1)>";
    let mut input = device(hostile);
    input.tags = vec!["' OR 1=1 --".into()];
    manager.create_device(input).await.unwrap();
    let inventory = manager.inventory().await.unwrap();
    assert_eq!(inventory.devices[0].name, hostile);
    assert_eq!(inventory.devices[0].tags, ["' OR 1=1 --"]);
}

#[tokio::test]
async fn references_to_missing_items_are_refused() {
    let (_dir, _vault, manager) = setup().await;
    let mut input = device("d");
    input.group_id = Some("nao-existe".into());
    assert!(manager.create_device(input).await.is_err());
    let mut input = device("d");
    input.credential_id = Some("nao-existe".into());
    assert!(manager.create_device(input).await.is_err());
    assert!(manager.move_device("nao-existe", None).await.is_err());
    assert!(manager.set_favorite("nao-existe", true).await.is_err());
    assert!(manager.inventory().await.unwrap().devices.is_empty());
}

struct BrokenVault;

impl SecretStore for BrokenVault {
    fn set(&self, _: &str, _: &Secret) -> Result<(), VaultError> {
        Err(VaultError("trancado".into()))
    }
    fn get(&self, _: &str) -> Result<Option<Secret>, VaultError> {
        Ok(None)
    }
    fn delete(&self, _: &str) -> Result<(), VaultError> {
        Ok(())
    }
    fn description(&self) -> &'static str {
        "quebrado"
    }
}

#[tokio::test]
async fn a_vault_failure_saves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let manager = open(&dir.path().join("t.db"), Arc::new(BrokenVault)).await;
    let mut input = device("d");
    input.password = Some(Secret::new("x"));
    assert!(matches!(
        manager.create_device(input).await,
        Err(ManagerError::Vault(_))
    ));
    assert!(manager.inventory().await.unwrap().devices.is_empty());
}

#[tokio::test]
async fn settings_have_defaults_and_are_validated() {
    let (_dir, _vault, manager) = setup().await;
    assert_eq!(manager.settings().await.unwrap(), Settings::default());
    let changed = Settings {
        default_username: "suporte".into(),
        default_connect_timeout_secs: 20,
        default_keepalive_secs: 0,
        ..Settings::default()
    };
    manager.save_settings(changed.clone()).await.unwrap();
    assert_eq!(manager.settings().await.unwrap(), changed);
    let invalid = Settings {
        default_connect_timeout_secs: 0,
        ..changed
    };
    assert!(manager.save_settings(invalid).await.is_err());
}

#[tokio::test]
async fn five_hundred_devices_load_quickly() {
    let (_dir, _vault, manager) = setup().await;
    for i in 0..500 {
        manager
            .create_device(device(&format!("d{i:03}")))
            .await
            .unwrap();
    }
    let started = std::time::Instant::now();
    let inventory = manager.inventory().await.unwrap();
    println!("inventário com 500 dispositivos: {:?}", started.elapsed());
    assert_eq!(inventory.devices.len(), 500);
}

fn behind(name: &str, jump: &str) -> DeviceInput {
    DeviceInput {
        jump_device_id: Some(jump.into()),
        ..device(name)
    }
}

fn field(result: Result<impl std::fmt::Debug, ManagerError>) -> &'static str {
    match result {
        Err(ManagerError::Core(CoreError::Validation { field, .. })) => field,
        other => panic!("esperava erro de validação, veio {other:?}"),
    }
}

#[tokio::test]
async fn jump_refuses_loops_telnet_and_deletion_in_use() {
    let (_dir, _vault, manager) = setup().await;
    let a = manager.create_device(device("a")).await.unwrap();
    let b = manager.create_device(behind("b", &a.id)).await.unwrap();
    let c = manager.create_device(behind("c", &b.id)).await.unwrap();

    // Na ordem em que se conecta: a, b, e só então c.
    let spec = manager.connection_spec(&c.id).await.unwrap();
    let names: Vec<_> = spec.jumps.iter().map(|j| j.device.name.as_str()).collect();
    assert_eq!(names, ["a", "b"]);

    for jump in [&a.id, &b.id, &c.id] {
        let result = manager.update_device(&a.id, behind("a", jump)).await;
        assert_eq!(field(result), "jumpDeviceId");
    }
    let result = manager.create_device(behind("d", "nao-existe")).await;
    assert_eq!(field(result), "jumpDeviceId");

    let telnet = DeviceInput {
        protocol: Protocol::Telnet,
        ..device("t")
    };
    let result = manager.update_device(&a.id, telnet.clone()).await;
    assert_eq!(field(result), "protocol");
    let t = manager.create_device(telnet).await.unwrap();
    let result = manager.create_device(behind("d", &t.id)).await;
    assert_eq!(field(result), "jumpDeviceId");

    assert!(is_conflict(manager.delete_device(&a.id).await));
    manager.delete_device(&c.id).await.unwrap();
    manager.delete_device(&b.id).await.unwrap();
    manager.delete_device(&a.id).await.unwrap();
}

#[tokio::test]
async fn jump_chain_has_a_limit() {
    let (_dir, _vault, manager) = setup().await;
    let mut last = manager.create_device(device("d0")).await.unwrap().id;
    for n in 1..=4 {
        last = manager
            .create_device(behind(&format!("d{n}"), &last))
            .await
            .unwrap()
            .id;
    }
    let result = manager.create_device(behind("d5", &last)).await;
    assert_eq!(field(result), "jumpDeviceId");
}
