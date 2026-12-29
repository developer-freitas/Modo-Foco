//! WebView2 por dono: nunca item solto, nunca fechar com dono
//! vivo e desmarcado, na duvida o grupo nem aparece.
use crate::catalog::{is_closeable_name, is_protected};
use crate::data::*;
use crate::types::{Grupo, Processo};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const WEBVIEW_EXE: &str = "msedgewebview2.exe";
pub fn webview_key(owner: Option<&str>) -> String {
    format!("webview2:{}", owner.filter(|o| !o.is_empty()).unwrap_or("orfa"))
}
fn normalizar_dono(nome: &str) -> String {
    let base = nome.replace('/', "\\").rsplit('\\').next().unwrap_or("").to_lowercase();
    WEBVIEW_OWNER_ALIASES.iter().find(|(k, _)| *k == base).map(|(_, v)| v.to_string()).unwrap_or(base)
}
pub fn dono_declarado(command_line: &str) -> String {
    let lower = command_line.to_lowercase();
    let Some(pos) = lower.find("--webview-exe-name") else { return String::new() };
    let resto = &command_line[pos + "--webview-exe-name".len()..];
    let resto = resto.trim_start_matches(['=', ' ', '"']);
    let nome: String = resto.chars().take_while(|c| *c != '"' && !c.is_whitespace()).collect();
    normalizar_dono(&nome)
}
pub fn data_dir(command_line: &str) -> String {
    let lower = command_line.to_lowercase();
    let Some(pos) = lower.find("--user-data-dir=") else { return String::new() };
    let resto = &command_line[pos + "--user-data-dir=".len()..];
    if let Some(sem_aspas) = resto.strip_prefix('"') {
        return sem_aspas.split('"').next().unwrap_or("").trim().to_lowercase();
    }
    // sem aspas, pasta pode ter espaco: ate o proximo --argumento
    let mut fim = resto.len();
    let bytes = resto.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i] == b' ' && bytes[i + 1] == b'-' && bytes[i + 2] == b'-' && bytes[i + 3].is_ascii_alphanumeric() {
            fim = i; break;
        }
        i += 1;
    }
    resto[..fim].trim().to_lowercase()
}
fn dono_da_pasta(data_dir: &str, candidatos: &BTreeSet<String>) -> String {
    if data_dir.is_empty() { return String::new(); }
    let componentes: Vec<String> = data_dir.split(['\\', '/']).filter(|c| !c.is_empty())
        .map(|c| c.chars().filter(|ch| ch.is_ascii_alphanumeric()).collect()).collect();
    let mut casados: BTreeSet<String> = BTreeSet::new();
    for lower in candidatos {
        if let Some((_, tokens)) = WEBVIEW_DATA_DIR_TOKENS.iter().find(|(k, _)| k == lower) {
            if componentes.iter().any(|comp| tokens.iter().any(|t| comp.contains(t))) {
                casados.insert(lower.clone());
            }
        }
    }
    if casados.len() > 1 {
        let nomes: BTreeSet<&str> = casados.iter().map(|c| nome_dono(c)).collect();
        if nomes.len() == 1 {
            let rodando: Vec<&String> = casados.iter().filter(|c| candidatos.contains(*c)).collect();
            return rodando.first().map(|s| s.to_string()).unwrap_or_else(|| casados.iter().next().unwrap().clone());
        }
        return String::new();
    }
    casados.into_iter().next().unwrap_or_default()
}
fn nome_dono(owner: &str) -> &str {
    WEBVIEW_OWNER_NAMES.iter().find(|(k, _)| *k == owner).map(|(_, v)| *v).unwrap_or(owner)
}

#[derive(Debug, Clone)]
pub struct AnaliseWebview {
    pub root_pid: u32,
    pub members: Vec<Processo>,
    pub owner: String,
    pub orphan: bool,
    pub visible: bool,
    pub motivo: String,
    pub memory: u64,
    pub pids: Vec<u32>,
}

pub fn webview_analise(processes: &[Processo]) -> Vec<AnaliseWebview> {
    let by_pid: HashMap<u32, &Processo> = processes.iter().map(|p| (p.pid, p)).collect();
    let running: BTreeSet<String> = processes.iter().map(|p| p.lower.clone()).collect();
    let root_of = |proc: &Processo| -> u32 {
        let mut seen = BTreeSet::new();
        let mut atual = proc;
        loop {
            match by_pid.get(&atual.parent) {
                Some(pai) if pai.lower == WEBVIEW_EXE && !seen.contains(&pai.pid) => {
                    seen.insert(atual.pid);
                    atual = pai;
                }
                _ => return atual.pid,
            }
        }
    };
    let mut trees: BTreeMap<u32, Vec<Processo>> = BTreeMap::new();
    for proc in processes.iter().filter(|p| p.lower == WEBVIEW_EXE) {
        trees.entry(root_of(proc)).or_default().push(proc.clone());
    }
    let mut analises = Vec::new();
    for (root_pid, members) in trees {
        let root = by_pid[&root_pid];
        let parent = by_pid.get(&root.parent).copied();
        let mut declared = String::new();
        let mut dir = String::new();
        for m in &members {
            if declared.is_empty() { declared = dono_declarado(&m.command_line); }
            if dir.is_empty() { dir = data_dir(&m.command_line); }
        }
        let mut ancestor_owner = String::new();
        let mut ancestor_blocked = String::new();
        let mut atual = parent;
        let mut seen = BTreeSet::new();
        while let Some(proc) = atual {
            if !seen.insert(proc.pid) { break; }
            if proc.lower == "chrome.exe" { ancestor_blocked = "chrome".into(); break; }
            if is_closeable_name(&proc.lower) { ancestor_owner = proc.lower.clone(); break; }
            if is_protected(&proc.lower) || proc.lower == "services.exe" || proc.lower == "svchost.exe" {
                ancestor_blocked = proc.lower.clone(); break;
            }
            atual = by_pid.get(&proc.parent).copied();
        }
        let candidatos_pasta: BTreeSet<String> = running.iter()
            .filter(|r| WEBVIEW_DATA_DIR_TOKENS.iter().any(|(k, _)| k == r)).cloned().collect();
        let data_owner = dono_da_pasta(&dir, &candidatos_pasta);
        let mut candidatos: BTreeSet<String> = [ancestor_owner.clone(), data_owner.clone()]
            .into_iter().filter(|c| !c.is_empty() && running.contains(c)).collect();
        if is_closeable_name(&declared) && running.contains(&declared) { candidatos.insert(declared.clone()); }
        if candidatos.len() > 1 {
            let nomes: BTreeSet<&str> = candidatos.iter().map(|c| nome_dono(c)).collect();
            if nomes.len() == 1 {
                let escolhido = if !ancestor_owner.is_empty() { ancestor_owner.clone() }
                    else if !declared.is_empty() { declared.clone() } else { data_owner.clone() };
                candidatos = [escolhido].into_iter().collect();
            }
        }
        let conflito = candidatos.len() > 1 || (!ancestor_owner.is_empty()
            && is_closeable_name(&declared) && declared != ancestor_owner
            && nome_dono(&declared) != nome_dono(&ancestor_owner));
        let (owner, mut orphan, mut visible, motivo);
        if conflito {
            owner = String::new(); orphan = false; visible = false;
            motivo = "conflito entre pai e dono declarado".to_string();
        } else if candidatos.len() == 1 {
            owner = candidatos.into_iter().next().unwrap();
            orphan = false; visible = true;
            motivo = "dono conhecido rodando".to_string();
        } else if parent.is_none() || (is_closeable_name(&declared) && !running.contains(&declared)
            && parent.map(|p| p.lower == "explorer.exe").unwrap_or(false)) {
            orphan = true; visible = true;
            owner = if is_closeable_name(&declared) { declared.clone() }
                else { dono_da_pasta(&dir, &WEBVIEW_DATA_DIR_TOKENS.iter().map(|(k, _)| k.to_string()).collect()) };
            if running.contains(&owner) {
                orphan = false; visible = false;
                motivo = "pai morto mas dono possivel vivo, sem certeza".to_string();
            } else {
                motivo = "orfao, sem dono vivo".to_string();
            }
        } else if ancestor_blocked == "chrome" {
            owner = String::new(); orphan = false; visible = false;
            motivo = "Chrome nao usa WebView2".to_string();
        } else if !ancestor_blocked.is_empty() {
            owner = String::new(); orphan = false; visible = false;
            motivo = format!("dono e do Windows ({ancestor_blocked})");
        } else {
            owner = String::new(); orphan = false; visible = false;
            motivo = "dono desconhecido ou incerto".to_string();
        }
        let memory = members.iter().map(|m| m.memory).sum();
        let pids = members.iter().map(|m| m.pid).collect();
        analises.push(AnaliseWebview { root_pid, members, owner, orphan, visible, motivo, memory, pids });
    }
    analises
}

pub fn webview_groups(processes: &[Processo]) -> Vec<Grupo> {
    let mut groups: BTreeMap<String, Grupo> = BTreeMap::new();
    for analise in webview_analise(processes) {
        if !analise.visible { continue; }
        let owner = analise.owner.clone();
        let key = webview_key(if owner.is_empty() { None } else { Some(&owner) });
        let rotulo_dono = if owner.is_empty() { String::new() }
            else { nome_dono(&owner).to_string() };
        let label = if analise.orphan {
            if owner.is_empty() { "WebView2 sem aplicativo principal".to_string() }
            else { format!("WebView2 do {rotulo_dono} (aplicativo fechado)") }
        } else {
            format!("WebView2 do {rotulo_dono}")
        };
        let group = groups.entry(key.clone()).or_insert_with(|| Grupo {
            name: label, lower: key, is_webview: true, owner: owner.clone(), orphan: analise.orphan, ..Default::default()
        });
        for member in &analise.members {
            group.pids.push(member.pid);
            group.parents.push(member.parent);
            group.memory += member.memory;
        }
    }
    groups.into_values().collect()
}

/// Dono permitido puxa o WebView2; WebView2 permitido puxa o dono.
/// Sem cadeia transitiva.
pub fn expand_webview_allowed(allowed: &BTreeSet<String>, groups: &[Grupo]) -> BTreeSet<String> {
    let mut result = allowed.clone();
    for group in groups {
        if !group.is_webview || group.orphan { continue; }
        if result.contains(&group.owner) || result.contains(&group.lower) {
            result.insert(group.lower.clone());
            if !group.owner.is_empty() { result.insert(group.owner.clone()); }
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    fn proc(pid: u32, parent: u32, name: &str) -> Processo { Processo::novo(pid, parent, name) }
    #[test] fn dono_vivo_aparece_orfao_fecha_sozinho() {
        let mut wv = proc(2, 1, "msedgewebview2.exe");
        wv.command_line = "--webview-exe-name=ms-teams.exe --user-data-dir=\"C:\\\\x\\\\EBWebView\"".into();
        let groups = webview_groups(&[proc(1, 0, "ms-teams.exe"), wv]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].owner, "ms-teams.exe");
        assert!(!groups[0].orphan);
        // pai morto: orfao
        let mut wv2 = proc(5, 999, "msedgewebview2.exe");
        wv2.command_line = "--webview-exe-name=discord.exe".into();
        let groups = webview_groups(&[wv2]);
        assert_eq!(groups.len(), 1);
        assert!(groups[0].orphan);
    }
    #[test] fn chrome_nao_usa_webview() {
        let wv = proc(2, 1, "msedgewebview2.exe");
        assert!(webview_groups(&[proc(1, 0, "chrome.exe"), wv]).is_empty());
    }
}
