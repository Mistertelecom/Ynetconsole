//! Importação, exportação e backup.
//!
//! Nada que sai daqui leva senha ou frase de chave: os arquivos são montados
//! com tipos próprios (e não com `Device`/`Credential`), então um campo novo
//! nesses tipos não vai parar num arquivo de exportação por engano.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ynetconsole_core::{
    AuthMethod, CoreError, CredentialInput, DeviceInput, Group, HostKeyPolicy, MAX_GROUP_DEPTH,
    Protocol, pick, tr, validate_group_name,
};
use ynetconsole_db::backup::{self, BackupError};
use ynetconsole_db::{SqliteConnection, credentials, devices, groups};

use crate::device_service::check_jump;
use crate::{Manager, ManagerError, Result, new_id, now_ms, read_settings};

const FORMAT: &str = "ynetconsole";
const VERSION: u64 = 1;
const MAX_TEXT_BYTES: usize = 5 * 1024 * 1024;
const MAX_DEVICES: usize = 5000;
const MAX_GROUPS: usize = 1000;
const MAX_ERRORS: usize = 50;
const CSV_HEADER: [&str; 10] = [
    "name",
    "host",
    "port",
    "protocol",
    "username",
    "group",
    "vendor",
    "model",
    "tags",
    "description",
];
const DEFAULT_TERMINAL: &str = "xterm-256color";
const DEFAULT_CHARSET: &str = "utf-8";

/// Resultado de uma importação: o que entrou e o que ficou de fora.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    /// Grupos novos criados.
    pub groups: u32,
    /// Credenciais novas criadas (as que já existiam pelo nome são reaproveitadas).
    pub credentials: u32,
    /// Dispositivos novos criados.
    pub devices: u32,
    /// Dispositivos que já existiam (ou repetidos no arquivo) e foram pulados.
    pub skipped: u32,
    /// Motivos dos itens recusados, no máximo 50 mensagens.
    pub errors: Vec<String>,
}

fn file_error(message: impl Into<String>) -> ManagerError {
    CoreError::validation("file", message).into()
}

fn backup_error(error: BackupError) -> ManagerError {
    match error {
        BackupError::Invalid(message) => file_error(message),
        BackupError::Io(e) => ManagerError::Internal(tr!(
            "falha ao acessar o arquivo: {e}",
            "failed to access the file: {e}"
        )),
        BackupError::Db(e) => e.into(),
    }
}

fn check_size(text: &str) -> Result<()> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(file_error(pick(
            "O arquivo é grande demais: o limite é de 5 MiB",
            "The file is too large: the limit is 5 MiB",
        )));
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Kind {
    Devices,
    Groups,
}

fn too_many(kind: Kind, limit: usize) -> ManagerError {
    let what = match kind {
        Kind::Devices => pick("dispositivos", "devices"),
        Kind::Groups => pick("grupos", "groups"),
    };
    file_error(tr!(
        "O arquivo tem {what} demais: o limite é de {limit}",
        "The file has too many {what}: the limit is {limit}"
    ))
}

// ---------------------------------------------------------------------------
// Exportação
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportFile<'a> {
    format: &'static str,
    version: u64,
    groups: Vec<ExportGroup<'a>>,
    credentials: Vec<ExportCredential<'a>>,
    devices: Vec<ExportDevice<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportGroup<'a> {
    id: &'a str,
    parent_id: Option<&'a str>,
    name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportCredential<'a> {
    id: &'a str,
    name: &'a str,
    username: &'a str,
    auth_method: AuthMethod,
    private_key_path: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportDevice<'a> {
    id: &'a str,
    group_id: Option<&'a str>,
    credential_id: Option<&'a str>,
    name: &'a str,
    host: &'a str,
    port: u16,
    protocol: Protocol,
    username: &'a str,
    auth_method: AuthMethod,
    private_key_path: Option<&'a str>,
    description: &'a str,
    vendor: &'a str,
    model: &'a str,
    tags: &'a [String],
    color: Option<&'a str>,
    connect_timeout_secs: u32,
    keepalive_secs: u32,
    host_key_policy: HostKeyPolicy,
    terminal_type: &'a str,
    charset: &'a str,
    legacy_ssh: bool,
    jump_device_id: Option<&'a str>,
    favorite: bool,
}

/// `a/b` vira `a\/b` e `\` vira `\\`, para o separador de caminho ser inequívoco.
fn escape_segment(name: &str) -> String {
    name.replace('\\', "\\\\").replace('/', "\\/")
}

/// Caminho "Pai/Filho" de cada grupo, pelo id.
fn group_path_texts(all: &[Group]) -> HashMap<&str, String> {
    let by_id: HashMap<&str, &Group> = all.iter().map(|g| (g.id.as_str(), g)).collect();
    all.iter()
        .map(|group| {
            let mut names = vec![escape_segment(&group.name)];
            let mut parent = group.parent_id.as_deref();
            while let Some(parent_group) = parent.and_then(|id| by_id.get(id)) {
                names.push(escape_segment(&parent_group.name));
                parent = parent_group.parent_id.as_deref();
                if names.len() > all.len() {
                    break;
                }
            }
            names.reverse();
            (group.id.as_str(), names.join("/"))
        })
        .collect()
}

fn is_formula_start(c: char) -> bool {
    matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')
}

/// Verdadeiro quando o valor, descontadas as aspas simples do começo, abre
/// como fórmula numa planilha.
fn has_formula_tail(value: &str) -> bool {
    value
        .trim_start_matches('\'')
        .chars()
        .next()
        .is_some_and(is_formula_start)
}

/// Neutraliza injeção de fórmula: a planilha mostra o texto em vez de executá-lo.
fn guard_cell(value: &str) -> String {
    if has_formula_tail(value) {
        format!("'{value}")
    } else {
        value.to_owned()
    }
}

/// Desfaz `guard_cell`.
fn unguard_cell(value: &str) -> String {
    match value.strip_prefix('\'') {
        Some(rest) if has_formula_tail(value) => rest.to_owned(),
        _ => value.to_owned(),
    }
}

impl Manager {
    /// Grupos, credenciais (sem segredo) e dispositivos, para backup ou migração.
    pub async fn export_json(&self) -> Result<String> {
        let inventory = self.inventory().await?;
        let file = ExportFile {
            format: FORMAT,
            version: VERSION,
            groups: inventory
                .groups
                .iter()
                .map(|g| ExportGroup {
                    id: &g.id,
                    parent_id: g.parent_id.as_deref(),
                    name: &g.name,
                })
                .collect(),
            credentials: inventory
                .credentials
                .iter()
                .map(|c| ExportCredential {
                    id: &c.id,
                    name: &c.name,
                    username: &c.username,
                    auth_method: c.auth_method,
                    private_key_path: c.private_key_path.as_deref(),
                })
                .collect(),
            devices: inventory
                .devices
                .iter()
                .map(|d| ExportDevice {
                    id: &d.id,
                    group_id: d.group_id.as_deref(),
                    credential_id: d.credential_id.as_deref(),
                    name: &d.name,
                    host: &d.host,
                    port: d.port,
                    protocol: d.protocol,
                    username: &d.username,
                    auth_method: d.auth_method,
                    private_key_path: d.private_key_path.as_deref(),
                    description: &d.description,
                    vendor: &d.vendor,
                    model: &d.model,
                    tags: &d.tags,
                    color: d.color.as_deref(),
                    connect_timeout_secs: d.connect_timeout_secs,
                    keepalive_secs: d.keepalive_secs,
                    host_key_policy: d.host_key_policy,
                    terminal_type: &d.terminal_type,
                    charset: &d.charset,
                    legacy_ssh: d.legacy_ssh,
                    jump_device_id: d.jump_device_id.as_deref(),
                    favorite: d.favorite,
                })
                .collect(),
        };
        serde_json::to_string_pretty(&file).map_err(|e| ManagerError::Internal(e.to_string()))
    }

    /// Só os dispositivos, em CSV (UTF-8 com BOM, para o Excel). Quem usa uma
    /// credencial salva sai com o usuário dela.
    pub async fn export_csv(&self) -> Result<String> {
        let inventory = self.inventory().await?;
        let paths = group_path_texts(&inventory.groups);
        let credential_users: HashMap<&str, &str> = inventory
            .credentials
            .iter()
            .map(|c| (c.id.as_str(), c.username.as_str()))
            .collect();

        let mut writer = csv::WriterBuilder::new()
            .terminator(csv::Terminator::CRLF)
            .from_writer(Vec::new());
        let internal = |e: &dyn std::fmt::Display| ManagerError::Internal(e.to_string());
        writer.write_record(CSV_HEADER).map_err(|e| internal(&e))?;
        for device in &inventory.devices {
            let username = device
                .credential_id
                .as_deref()
                .and_then(|id| credential_users.get(id).copied())
                .unwrap_or(&device.username);
            let group = device
                .group_id
                .as_deref()
                .and_then(|id| paths.get(id))
                .map_or("", String::as_str);
            writer
                .write_record([
                    guard_cell(&device.name),
                    guard_cell(&device.host),
                    device.port.to_string(),
                    device.protocol.as_str().to_owned(),
                    guard_cell(username),
                    guard_cell(group),
                    guard_cell(&device.vendor),
                    guard_cell(&device.model),
                    guard_cell(&device.tags.join(";")),
                    guard_cell(&device.description),
                ])
                .map_err(|e| internal(&e))?;
        }
        let bytes = writer.into_inner().map_err(|e| internal(&e))?;
        let body = String::from_utf8(bytes).map_err(|e| internal(&e))?;
        Ok(format!("\u{feff}{body}"))
    }

    /// Cópia consistente de todo o banco (inclusive histórico) no arquivo
    /// `destination`; um arquivo que já exista é substituído.
    pub async fn backup_to(&self, destination: &Path) -> Result<()> {
        backup::backup_to(&self.db, destination)
            .await
            .map_err(backup_error)
    }

    pub async fn import_json(&self, text: &str) -> Result<ImportSummary> {
        let parsed = parse_json(text)?;
        self.apply_import(parsed).await
    }

    pub async fn import_csv(&self, text: &str) -> Result<ImportSummary> {
        let parsed = parse_csv(text)?;
        self.apply_import(parsed).await
    }
}

// ---------------------------------------------------------------------------
// Leitura dos arquivos: tudo vira `Parsed`, sem tocar no banco
// ---------------------------------------------------------------------------

#[derive(Default)]
struct ErrorLog {
    items: Vec<String>,
    total: usize,
}

impl ErrorLog {
    fn push(&mut self, message: String) {
        self.total += 1;
        if self.items.len() < MAX_ERRORS {
            self.items.push(message);
        }
    }

    fn finish(mut self) -> Vec<String> {
        if self.total > MAX_ERRORS {
            self.items.truncate(MAX_ERRORS - 1);
            self.items.push(tr!(
                "… e mais {n} erro(s)",
                "… and {n} more error(s)",
                n = self.total - (MAX_ERRORS - 1)
            ));
        }
        self.items
    }
}

struct RawDevice {
    /// Como as mensagens de erro citam o item: "linha 7" ou "dispositivo core-01".
    label: String,
    /// Id do dispositivo dentro do arquivo.
    file_id: Option<String>,
    /// Id, dentro do arquivo, do dispositivo de salto SSH.
    jump: Option<String>,
    /// Caminho do grupo, do topo para baixo; vazio = sem grupo.
    path: Vec<String>,
    /// Id da credencial dentro do arquivo.
    credential: Option<String>,
    name: String,
    host: String,
    port: Option<u32>,
    protocol: Protocol,
    username: String,
    auth_method: AuthMethod,
    private_key_path: Option<String>,
    description: String,
    vendor: String,
    model: String,
    tags: Vec<String>,
    color: Option<String>,
    connect_timeout_secs: Option<u32>,
    keepalive_secs: Option<u32>,
    host_key_policy: HostKeyPolicy,
    terminal_type: Option<String>,
    charset: Option<String>,
    legacy_ssh: bool,
    favorite: bool,
}

/// Item de dispositivo do arquivo. O erro de leitura fica no lugar do item, para
/// as mensagens saírem na ordem do arquivo.
enum Row {
    Bad(String),
    Ok(Box<RawDevice>),
}

struct Parsed {
    /// Grupos do arquivo (válidos), mesmo os sem dispositivo. Só o JSON os traz.
    groups: Vec<Vec<String>>,
    /// Id no arquivo e dados já validados.
    credentials: Vec<(String, CredentialInput)>,
    devices: Vec<Row>,
    errors: ErrorLog,
}

#[derive(Deserialize)]
struct Envelope {
    format: Option<String>,
    version: Option<Value>,
    #[serde(default)]
    groups: Vec<Value>,
    #[serde(default)]
    credentials: Vec<Value>,
    #[serde(default)]
    devices: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileGroup {
    id: String,
    parent_id: Option<String>,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileCredential {
    id: String,
    name: String,
    #[serde(default)]
    username: String,
    auth_method: Option<AuthMethod>,
    private_key_path: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct FileDevice {
    id: Option<String>,
    group_id: Option<String>,
    credential_id: Option<String>,
    name: String,
    host: String,
    port: Option<u32>,
    protocol: Option<Protocol>,
    username: String,
    auth_method: Option<AuthMethod>,
    private_key_path: Option<String>,
    description: String,
    vendor: String,
    model: String,
    tags: Vec<String>,
    color: Option<String>,
    connect_timeout_secs: Option<u32>,
    keepalive_secs: Option<u32>,
    host_key_policy: Option<HostKeyPolicy>,
    terminal_type: Option<String>,
    charset: Option<String>,
    legacy_ssh: bool,
    jump_device_id: Option<String>,
    favorite: bool,
}

fn not_ours() -> ManagerError {
    file_error(pick(
        "O arquivo não é uma exportação do Ynetconsole (JSON)",
        "The file is not a Ynetconsole export (JSON)",
    ))
}

fn parse_json(text: &str) -> Result<Parsed> {
    check_size(text)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let root: Value = serde_json::from_str(text).map_err(|_| {
        file_error(pick(
            "O arquivo não é um JSON válido",
            "The file is not valid JSON",
        ))
    })?;
    let envelope = Envelope::deserialize(root).map_err(|_| not_ours())?;
    if envelope.format.as_deref() != Some(FORMAT) {
        return Err(not_ours());
    }
    match envelope.version.as_ref().and_then(Value::as_u64) {
        Some(VERSION) => {}
        Some(newer) if newer > VERSION => {
            return Err(file_error(tr!(
                "O arquivo usa a versão {newer} do formato, mais nova que a suportada ({VERSION}): atualize o aplicativo",
                "The file uses format version {newer}, newer than the supported one ({VERSION}): update the app"
            )));
        }
        _ => return Err(not_ours()),
    }
    if envelope.devices.len() > MAX_DEVICES {
        return Err(too_many(Kind::Devices, MAX_DEVICES));
    }
    if envelope.groups.len() > MAX_GROUPS {
        return Err(too_many(Kind::Groups, MAX_GROUPS));
    }

    let mut errors = ErrorLog::default();
    let (groups, group_paths) = file_group_paths(envelope.groups, &mut errors);

    let mut credentials = Vec::new();
    for (index, value) in envelope.credentials.into_iter().enumerate() {
        let label = item_label(ItemKind::Credential, &value, index);
        let file: FileCredential = match serde_json::from_value(value) {
            Ok(file) => file,
            Err(e) => {
                errors.push(tr!(
                    "{label}: dados inválidos ({e})",
                    "{label}: invalid data ({e})"
                ));
                continue;
            }
        };
        if network_path(file.private_key_path.as_deref()) {
            errors.push(format!("{label}: {}", network_key()));
            continue;
        }
        let input = CredentialInput {
            name: file.name,
            username: file.username,
            auth_method: file.auth_method.unwrap_or(AuthMethod::Password),
            private_key_path: file.private_key_path,
            password: None,
            clear_password: false,
        };
        match input.validated() {
            Ok(input) => credentials.push((file.id, input)),
            Err(e) => errors.push(format!("{label}: {e}")),
        }
    }

    let mut devices = Vec::new();
    for (index, value) in envelope.devices.into_iter().enumerate() {
        let label = item_label(ItemKind::Device, &value, index);
        let file: FileDevice = match serde_json::from_value(value) {
            Ok(file) => file,
            Err(e) => {
                devices.push(Row::Bad(tr!(
                    "{label}: dados inválidos ({e})",
                    "{label}: invalid data ({e})"
                )));
                continue;
            }
        };
        let path = match file.group_id.as_deref().filter(|id| !id.is_empty()) {
            None => Vec::new(),
            Some(id) => match group_paths.get(id) {
                Some(Some(path)) => path.clone(),
                Some(None) => {
                    devices.push(Row::Bad(tr!(
                        "{label}: o grupo do dispositivo é inválido",
                        "{label}: the device's group is invalid"
                    )));
                    continue;
                }
                None => {
                    devices.push(Row::Bad(tr!(
                        "{label}: o grupo do dispositivo não existe no arquivo",
                        "{label}: the device's group does not exist in the file"
                    )));
                    continue;
                }
            },
        };
        if network_path(file.private_key_path.as_deref()) {
            devices.push(Row::Bad(format!("{label}: {}", network_key())));
            continue;
        }
        devices.push(Row::Ok(Box::new(RawDevice {
            label,
            file_id: file.id.filter(|id| !id.is_empty()),
            jump: file.jump_device_id.filter(|id| !id.is_empty()),
            path,
            credential: file.credential_id.filter(|id| !id.is_empty()),
            name: file.name,
            host: file.host,
            port: file.port,
            protocol: file.protocol.unwrap_or(Protocol::Ssh),
            username: file.username,
            auth_method: file.auth_method.unwrap_or(AuthMethod::Password),
            private_key_path: file.private_key_path,
            description: file.description,
            vendor: file.vendor,
            model: file.model,
            tags: file.tags,
            color: file.color,
            connect_timeout_secs: file.connect_timeout_secs,
            keepalive_secs: file.keepalive_secs,
            host_key_policy: file.host_key_policy.unwrap_or(HostKeyPolicy::Ask),
            terminal_type: file.terminal_type,
            charset: file.charset,
            legacy_ssh: file.legacy_ssh,
            favorite: file.favorite,
        })));
    }
    Ok(Parsed {
        groups,
        credentials,
        devices,
        errors,
    })
}

/// Abrir um caminho `\\servidor\...` faz o Windows enviar o hash do usuário ao
/// servidor: vindo de um arquivo de terceiros, não se aceita.
fn network_path(path: Option<&str>) -> bool {
    path.is_some_and(|p| {
        let mut start = p.trim_start().chars();
        matches!(start.next(), Some('\\' | '/')) && matches!(start.next(), Some('\\' | '/'))
    })
}

fn network_key() -> &'static str {
    pick(
        "o caminho da chave privada aponta para a rede e não é importado",
        "the private key path points to the network and is not imported",
    )
}

#[derive(Clone, Copy)]
enum ItemKind {
    Credential,
    Device,
    Group,
    Line,
}

impl ItemKind {
    fn word(self) -> &'static str {
        match self {
            Self::Credential => pick("credencial", "credential"),
            Self::Device => pick("dispositivo", "device"),
            Self::Group => pick("grupo", "group"),
            Self::Line => pick("linha", "line"),
        }
    }
}

fn item_label(kind: ItemKind, value: &Value, index: usize) -> String {
    let kind = kind.word();
    match value.get("name").and_then(Value::as_str) {
        Some(name) if !name.trim().is_empty() => format!("{kind} {}", name.trim()),
        _ => format!("{kind} #{}", index + 1),
    }
}

/// Caminho de cada grupo do arquivo pelo id (`None` = inválido, já nos erros).
type GroupPaths = HashMap<String, Option<Vec<String>>>;

fn file_group_paths(items: Vec<Value>, errors: &mut ErrorLog) -> (Vec<Vec<String>>, GroupPaths) {
    let mut entries: Vec<FileGroup> = Vec::new();
    for (index, value) in items.into_iter().enumerate() {
        let label = item_label(ItemKind::Group, &value, index);
        match serde_json::from_value(value) {
            Ok(group) => entries.push(group),
            Err(_) => errors.push(tr!(
                "{label}: dados inválidos (faltam id ou name)",
                "{label}: invalid data (id or name missing)"
            )),
        }
    }
    let mut ids = HashSet::new();
    entries.retain(|group| {
        let new = ids.insert(group.id.clone());
        if !new {
            errors.push(tr!(
                "grupo {name}: id repetido no arquivo, ignorado",
                "group {name}: duplicate id in the file, ignored",
                name = group.name.trim()
            ));
        }
        new
    });
    let by_id: HashMap<&str, &FileGroup> = entries.iter().map(|g| (g.id.as_str(), g)).collect();
    let mut paths = Vec::new();
    let mut resolved: GroupPaths = HashMap::new();
    for group in &entries {
        match chain_of(group, &by_id) {
            Ok(path) => {
                resolved.insert(group.id.clone(), Some(path.clone()));
                paths.push(path);
            }
            Err(message) => {
                errors.push(tr!(
                    "grupo {name}: {message}",
                    "group {name}: {message}",
                    name = group.name.trim()
                ));
                resolved.insert(group.id.clone(), None);
            }
        }
    }
    (paths, resolved)
}

fn chain_of(
    group: &FileGroup,
    by_id: &HashMap<&str, &FileGroup>,
) -> std::result::Result<Vec<String>, String> {
    let mut names = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut current = Some(group);
    while let Some(g) = current {
        if !seen.insert(g.id.as_str()) {
            return Err(pick(
                "o grupo está dentro dele mesmo",
                "the group is inside itself",
            )
            .into());
        }
        let own = names.is_empty();
        let name = validate_group_name(&g.name).map_err(|e| {
            if own {
                e.to_string()
            } else {
                tr!(
                    "um grupo acima é inválido: {e}",
                    "a group above is invalid: {e}"
                )
            }
        })?;
        names.push(name);
        if names.len() > MAX_GROUP_DEPTH {
            return Err(tr!(
                "a árvore aceita no máximo {MAX_GROUP_DEPTH} níveis de grupos",
                "the tree accepts at most {MAX_GROUP_DEPTH} levels of groups"
            ));
        }
        current = match g.parent_id.as_deref().filter(|p| !p.is_empty()) {
            None => None,
            Some(parent) => Some(by_id.get(parent).copied().ok_or(pick(
                "o grupo pai não existe no arquivo",
                "the parent group does not exist in the file",
            ))?),
        };
    }
    names.reverse();
    Ok(names)
}

/// Divide "Pai/Filho" respeitando `\/` e `\\`; segmentos vazios são ignorados.
fn parse_group_path(text: &str) -> std::result::Result<Vec<String>, String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.peek() {
                Some('/' | '\\') => current.extend(chars.next()),
                _ => current.push('\\'),
            },
            '/' => segments.push(std::mem::take(&mut current)),
            other => current.push(other),
        }
    }
    segments.push(current);

    let mut path = Vec::new();
    for segment in segments {
        if segment.trim().is_empty() {
            continue;
        }
        path.push(validate_group_name(&segment).map_err(|e| e.to_string())?);
    }
    if path.len() > MAX_GROUP_DEPTH {
        return Err(tr!(
            "a árvore aceita no máximo {MAX_GROUP_DEPTH} níveis de grupos",
            "the tree accepts at most {MAX_GROUP_DEPTH} levels of groups"
        ));
    }
    Ok(path)
}

fn parse_csv(text: &str) -> Result<Parsed> {
    check_size(text)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let wrong = || {
        file_error(pick(
            "O arquivo não parece um CSV de dispositivos do Ynetconsole: o cabeçalho precisa ter ao menos as colunas name e host",
            "The file does not look like a Ynetconsole devices CSV: the header needs at least the name and host columns",
        ))
    };
    // O Excel em pt-BR grava com ponto e vírgula.
    let first_line = text.lines().next().unwrap_or("");
    let delimiter = if first_line.matches(';').count() > first_line.matches(',').count() {
        b';'
    } else {
        b','
    };
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers = reader.headers().map_err(|_| wrong())?.clone();
    let mut columns: HashMap<String, usize> = HashMap::new();
    for (index, header) in headers.iter().enumerate() {
        columns.entry(header.trim().to_lowercase()).or_insert(index);
    }
    if !columns.contains_key("name") || !columns.contains_key("host") {
        return Err(wrong());
    }

    let mut devices = Vec::new();
    let mut group_keys: HashSet<String> = HashSet::new();
    let mut rows = 0_usize;
    for record in reader.records() {
        let record = match record {
            Ok(record) => record,
            Err(e) => {
                let line = e.position().map_or(0, csv::Position::line);
                devices.push(Row::Bad(tr!(
                    "linha {line}: o CSV está malformado",
                    "line {line}: the CSV is malformed"
                )));
                break;
            }
        };
        if record.iter().all(|field| field.trim().is_empty()) {
            continue;
        }
        rows += 1;
        if rows > MAX_DEVICES {
            return Err(too_many(Kind::Devices, MAX_DEVICES));
        }
        let label = format!(
            "{} {}",
            ItemKind::Line.word(),
            record.position().map_or(0, csv::Position::line)
        );
        let get = |column: &str| -> String {
            columns
                .get(column)
                .and_then(|&i| record.get(i))
                .map(unguard_cell)
                .unwrap_or_default()
        };

        let protocol = match get("protocol").trim().to_lowercase().as_str() {
            "" | "ssh" => Protocol::Ssh,
            "telnet" => Protocol::Telnet,
            other => {
                devices.push(Row::Bad(tr!(
                    "{label}: protocolo «{other}» inválido (use ssh ou telnet)",
                    "{label}: invalid protocol «{other}» (use ssh or telnet)"
                )));
                continue;
            }
        };
        let port_text = get("port");
        let port = match port_text.trim() {
            "" => None,
            value => match value.parse::<u32>() {
                Ok(port) => Some(port),
                Err(_) => {
                    devices.push(Row::Bad(tr!(
                        "{label}: porta «{value}» inválida",
                        "{label}: invalid port «{value}»"
                    )));
                    continue;
                }
            },
        };
        let path = match parse_group_path(&get("group")) {
            Ok(path) => path,
            Err(message) => {
                devices.push(Row::Bad(tr!(
                    "{label}: grupo inválido: {message}",
                    "{label}: invalid group: {message}"
                )));
                continue;
            }
        };
        for depth in 1..=path.len() {
            group_keys.insert(path_key(&path[..depth]));
        }
        if group_keys.len() > MAX_GROUPS {
            return Err(too_many(Kind::Groups, MAX_GROUPS));
        }

        devices.push(Row::Ok(Box::new(RawDevice {
            label,
            file_id: None,
            jump: None,
            path,
            credential: None,
            name: get("name"),
            host: get("host"),
            port,
            protocol,
            username: get("username"),
            auth_method: AuthMethod::Password,
            private_key_path: None,
            description: get("description"),
            vendor: get("vendor"),
            model: get("model"),
            tags: get("tags")
                .split(';')
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
                .collect(),
            color: None,
            connect_timeout_secs: None,
            keepalive_secs: None,
            host_key_policy: HostKeyPolicy::Ask,
            terminal_type: None,
            charset: None,
            legacy_ssh: false,
            favorite: false,
        })));
    }
    if devices.is_empty() {
        return Err(file_error(pick(
            "O arquivo CSV não tem nenhum dispositivo",
            "The CSV file has no devices",
        )));
    }
    // No CSV, os grupos só nascem junto com um dispositivo válido que os usa.
    Ok(Parsed {
        groups: Vec::new(),
        credentials: Vec::new(),
        devices,
        errors: ErrorLog::default(),
    })
}

// ---------------------------------------------------------------------------
// Gravação
// ---------------------------------------------------------------------------

/// Chave de comparação de um caminho de grupo, sem diferenciar maiúsculas.
fn path_key(path: &[String]) -> String {
    path.iter()
        .map(|name| name.to_lowercase())
        .collect::<Vec<_>>()
        .join("\u{1f}")
}

/// Grupos existentes (e os criados nesta importação) por pai e nome.
struct GroupIndex {
    by_key: HashMap<(Option<String>, String), String>,
    /// Caminho dos grupos que já existiam, por id.
    paths: HashMap<String, Vec<String>>,
    created: u32,
}

impl GroupIndex {
    async fn load(conn: &mut SqliteConnection) -> Result<Self> {
        let all = groups::list(conn).await?;
        let by_id: HashMap<&str, &Group> = all.iter().map(|g| (g.id.as_str(), g)).collect();
        let mut paths = HashMap::new();
        for group in &all {
            let mut names = vec![group.name.clone()];
            let mut parent = group.parent_id.as_deref();
            while let Some(p) = parent.and_then(|id| by_id.get(id)) {
                names.push(p.name.clone());
                parent = p.parent_id.as_deref();
                if names.len() > all.len() {
                    break;
                }
            }
            names.reverse();
            paths.insert(group.id.clone(), names);
        }
        let by_key = all
            .iter()
            .map(|g| ((g.parent_id.clone(), g.name.to_lowercase()), g.id.clone()))
            .collect();
        Ok(Self {
            by_key,
            paths,
            created: 0,
        })
    }

    /// Id do grupo do caminho, criando o que faltar. `None` para o caminho vazio.
    async fn ensure(
        &mut self,
        conn: &mut SqliteConnection,
        path: &[String],
        now: i64,
    ) -> Result<Option<String>> {
        let mut parent: Option<String> = None;
        for name in path {
            let key = (parent.clone(), name.to_lowercase());
            let id = if let Some(id) = self.by_key.get(&key).cloned() {
                id
            } else {
                let group = Group {
                    id: new_id(),
                    parent_id: parent.clone(),
                    name: name.clone(),
                };
                groups::insert(conn, &group, now).await?;
                self.by_key.insert(key, group.id.clone());
                self.created += 1;
                group.id
            };
            parent = Some(id);
        }
        Ok(parent)
    }
}

#[derive(Clone)]
struct CredentialRef {
    id: String,
    auth_method: AuthMethod,
}

/// Credencial já salva, para comparar com a do arquivo.
struct Saved {
    reference: CredentialRef,
    username: String,
    has_secret: bool,
}

impl Saved {
    /// Só se reaproveita o que não entrega senha a um host vindo do arquivo.
    fn reusable_by(&self, input: &CredentialInput) -> bool {
        !self.has_secret
            && self.username == input.username
            && self.reference.auth_method == input.auth_method
    }
}

/// Como ligar os dispositivos a uma credencial do arquivo. `Pending` só é
/// criada se algum dispositivo novo usar.
enum Link {
    Ready(CredentialRef),
    Pending(Box<CredentialInput>),
}

type DeviceKey = (String, String, u32, &'static str, String);

fn device_key(name: &str, host: &str, port: u32, protocol: Protocol, path: &[String]) -> DeviceKey {
    (
        name.to_lowercase(),
        host.to_lowercase(),
        port,
        protocol.as_str(),
        path_key(path),
    )
}

impl Manager {
    /// Mescla `parsed` ao banco numa única transação: nada existente muda.
    async fn apply_import(&self, parsed: Parsed) -> Result<ImportSummary> {
        let Parsed {
            groups: file_groups,
            credentials: file_credentials,
            devices: raw_devices,
            mut errors,
        } = parsed;
        let mut summary = ImportSummary::default();

        let _guard = self.write_lock.lock().await;
        let mut tx = self.db.write().await?;
        let settings = read_settings(&mut tx).await?;
        let now = now_ms();

        let mut index = GroupIndex::load(&mut tx).await?;
        for path in &file_groups {
            index.ensure(&mut tx, path, now).await?;
        }

        let mut by_name: HashMap<String, Saved> = credentials::list(&mut tx)
            .await?
            .into_iter()
            .map(|c| {
                let saved = Saved {
                    reference: CredentialRef {
                        id: c.id,
                        auth_method: c.auth_method,
                    },
                    username: c.username,
                    has_secret: c.has_secret,
                };
                (c.name.to_lowercase(), saved)
            })
            .collect();
        let mut links: HashMap<String, Link> = HashMap::new();
        for (file_id, mut input) in file_credentials {
            if links.contains_key(&file_id) {
                continue;
            }
            let key = input.name.to_lowercase();
            let link = match by_name.get(&key) {
                Some(saved) if saved.reusable_by(&input) => Link::Ready(saved.reference.clone()),
                Some(_) => {
                    let original = input.name.clone();
                    input.name = tr!("{original} (importada)", "{original} (imported)");
                    match by_name.get(&input.name.to_lowercase()) {
                        Some(saved) if saved.reusable_by(&input) => {
                            Link::Ready(saved.reference.clone())
                        }
                        Some(_) => {
                            errors.push(tr!(
                                "credencial {original}: já existem «{original}» e «{renamed}»; renomeie uma delas e importe de novo",
                                "credential {original}: «{original}» and «{renamed}» already exist; rename one of them and import again",
                                renamed = input.name
                            ));
                            continue;
                        }
                        None => Link::Pending(Box::new(input)),
                    }
                }
                None => {
                    let id = new_id();
                    credentials::insert(&mut tx, &id, &input, false, now).await?;
                    summary.credentials += 1;
                    let reference = CredentialRef {
                        id,
                        auth_method: input.auth_method,
                    };
                    let saved = Saved {
                        reference: reference.clone(),
                        username: input.username.clone(),
                        has_secret: false,
                    };
                    by_name.insert(key, saved);
                    Link::Ready(reference)
                }
            };
            links.insert(file_id, link);
        }

        let mut seen: HashMap<DeviceKey, String> = devices::list(&mut tx)
            .await?
            .iter()
            .map(|d| {
                let path = d
                    .group_id
                    .as_ref()
                    .and_then(|id| index.paths.get(id))
                    .map_or(&[][..], Vec::as_slice);
                (
                    device_key(&d.name, &d.host, d.port.into(), d.protocol, path),
                    d.id.clone(),
                )
            })
            .collect();
        // O salto pode vir depois no arquivo: liga tudo no fim.
        let mut ids: HashMap<String, String> = HashMap::new();
        let mut jumps: Vec<(String, String, String)> = Vec::new();

        for row in raw_devices {
            let raw = match row {
                Row::Bad(message) => {
                    errors.push(message);
                    continue;
                }
                Row::Ok(raw) => *raw,
            };
            // Método da credencial do arquivo; o id vem depois de saber se o
            // dispositivo é novo.
            let method = match raw.credential.as_deref() {
                None => None,
                Some(file_id) => {
                    let Some(found) = links.get(file_id).map(|link| match link {
                        Link::Ready(reference) => reference.auth_method,
                        Link::Pending(input) => input.auth_method,
                    }) else {
                        errors.push(tr!(
                            "{label}: a credencial «{file_id}» não existe no arquivo ou é inválida",
                            "{label}: the credential «{file_id}» does not exist in the file or is invalid",
                            label = raw.label
                        ));
                        continue;
                    };
                    if raw.protocol == Protocol::Telnet && found == AuthMethod::PrivateKey {
                        errors.push(tr!(
                            "{label}: Telnet não usa chave privada, e a credencial é de chave",
                            "{label}: Telnet does not use a private key, and the credential is a key one",
                            label = raw.label
                        ));
                        continue;
                    }
                    Some(found)
                }
            };
            let username = if method.is_none() && raw.username.trim().is_empty() {
                settings.default_username.clone()
            } else {
                raw.username
            };
            let input = DeviceInput {
                group_id: None,
                // Marcador: só diz à validação que o acesso vem de credencial.
                credential_id: method.and(raw.credential.clone()),
                name: raw.name,
                host: raw.host,
                port: raw.port.unwrap_or(match raw.protocol {
                    Protocol::Ssh => 22,
                    Protocol::Telnet => 23,
                }),
                protocol: raw.protocol,
                username,
                auth_method: method.unwrap_or(raw.auth_method),
                private_key_path: raw.private_key_path,
                password: None,
                clear_password: false,
                description: raw.description,
                vendor: raw.vendor,
                model: raw.model,
                tags: raw.tags,
                color: raw.color,
                connect_timeout_secs: raw
                    .connect_timeout_secs
                    .unwrap_or(settings.default_connect_timeout_secs),
                keepalive_secs: raw
                    .keepalive_secs
                    .unwrap_or(settings.default_keepalive_secs),
                host_key_policy: raw.host_key_policy,
                terminal_type: raw
                    .terminal_type
                    .unwrap_or_else(|| DEFAULT_TERMINAL.to_owned()),
                charset: raw.charset.unwrap_or_else(|| DEFAULT_CHARSET.to_owned()),
                legacy_ssh: raw.legacy_ssh,
                jump_device_id: None,
            };
            let mut input = match input.validated() {
                Ok(input) => input,
                Err(e) => {
                    errors.push(format!("{}: {e}", raw.label));
                    continue;
                }
            };
            let key = device_key(
                &input.name,
                &input.host,
                input.port,
                input.protocol,
                &raw.path,
            );
            if let Some(existing) = seen.get(&key) {
                if let Some(file_id) = raw.file_id {
                    ids.entry(file_id).or_insert_with(|| existing.clone());
                }
                summary.skipped += 1;
                continue;
            }
            if let Some(link) = raw.credential.as_deref().and_then(|f| links.get_mut(f)) {
                if let Link::Pending(pending) = link {
                    let id = new_id();
                    credentials::insert(&mut tx, &id, pending, false, now).await?;
                    summary.credentials += 1;
                    errors.push(tr!(
                        "aviso: já havia uma credencial com o mesmo nome; foi criada «{name}», sem senha, para o arquivo não usar a sua. Se o arquivo é seu, troque a credencial nos dispositivos",
                        "warning: a credential with the same name already existed; «{name}» was created, without a password, so the file does not use yours. If the file is yours, change the credential on the devices",
                        name = pending.name
                    ));
                    let auth_method = pending.auth_method;
                    *link = Link::Ready(CredentialRef { id, auth_method });
                }
                if let Link::Ready(reference) = link {
                    input.credential_id = Some(reference.id.clone());
                }
            }
            input.group_id = index.ensure(&mut tx, &raw.path, now).await?;
            let id = new_id();
            devices::insert(&mut tx, &id, &input, false, now).await?;
            seen.insert(key, id.clone());
            if let Some(file_id) = raw.file_id {
                ids.entry(file_id).or_insert_with(|| id.clone());
            }
            if let Some(jump) = raw.jump {
                jumps.push((raw.label, id.clone(), jump));
            }
            if raw.favorite {
                devices::set_favorite(&mut tx, &id, true, now).await?;
            }
            summary.devices += 1;
        }
        for (label, id, jump) in jumps {
            let problem = match ids.get(&jump) {
                None => pick(
                    "o dispositivo de salto não está no arquivo",
                    "the jump device is not in the file",
                )
                .to_owned(),
                Some(jump) => match check_jump(&mut tx, Some(&id), jump).await {
                    Ok(()) => {
                        devices::set_jump(&mut tx, &id, Some(jump), now).await?;
                        continue;
                    }
                    Err(ManagerError::Core(e)) => e.to_string(),
                    Err(e) => return Err(e),
                },
            };
            errors.push(tr!(
                "{label}: importado sem o salto SSH ({problem})",
                "{label}: imported without the SSH jump ({problem})"
            ));
        }

        tx.commit().await?;
        summary.groups = index.created;
        summary.errors = errors.finish();
        Ok(summary)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn formula_guard_round_trips() {
        for value in [
            "=cmd", "+1", "-x", "@a", "\tx", "'=x", "''-x", "normal", "'abc", "", "'",
        ] {
            let guarded = guard_cell(value);
            assert_eq!(unguard_cell(&guarded), value, "{value:?}");
        }
        assert_eq!(guard_cell("=1+1"), "'=1+1");
        assert_eq!(guard_cell("abc=1"), "abc=1");
        assert_eq!(unguard_cell("'=1+1"), "=1+1");
        assert_eq!(unguard_cell("'texto"), "'texto");
    }

    #[test]
    fn group_paths_split_and_escape() {
        assert_eq!(parse_group_path("Norte/Pop A").unwrap(), ["Norte", "Pop A"]);
        assert_eq!(parse_group_path(r"A\/B/C").unwrap(), ["A/B", "C"]);
        assert_eq!(parse_group_path(r"A\\/C").unwrap(), [r"A\", "C"]);
        assert_eq!(parse_group_path("/ /X/").unwrap(), ["X"]);
        assert!(parse_group_path("").unwrap().is_empty());
        assert!(parse_group_path("1/2/3/4/5/6/7/8/9").is_err());
        assert_eq!(escape_segment(r"a/b\c"), r"a\/b\\c");
    }

    #[test]
    fn error_log_is_capped() {
        let mut log = ErrorLog::default();
        for n in 0..120 {
            log.push(format!("erro {n}"));
        }
        let items = log.finish();
        assert_eq!(items.len(), MAX_ERRORS);
        assert!(items[MAX_ERRORS - 1].contains("71"));
    }
}
