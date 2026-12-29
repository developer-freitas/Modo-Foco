use crate::catalog::{is_closeable, is_protected, with_dependencies};
use crate::data::GENERIC_FOLDERS;
use crate::types::{Filho, Grupo, Processo};
use crate::webview::{webview_groups, WEBVIEW_EXE};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub fn group_apps(processes: &[Processo], windows: &HashSet<u32>, meu_pid: u32, pai_pid: u32) -> Vec<Grupo> {
    let mut groups: BTreeMap<String, Grupo> = BTreeMap::new();
    for proc in processes {
        if !is_closeable(&proc.lower, proc.pid, meu_pid, pai_pid) { continue; }
        let group = groups.entry(proc.lower.clone()).or_insert_with(|| Grupo {
            name: proc.name.clone(), lower: proc.lower.clone(), path: proc.path.clone(), ..Default::default()
        });
        group.pids.push(proc.pid);
        group.parents.push(proc.parent);
        group.memory += proc.memory;
        if windows.contains(&proc.pid) { group.has_window = true; }
        if group.path.is_empty() && !proc.path.is_empty() { group.path = proc.path.clone(); }
    }
    for group in groups.values_mut() {
        let mut filhos: BTreeMap<String, Filho> = BTreeMap::new();
        for pid in &group.pids {
            for proc in processes {
                if proc.parent != *pid { continue; }
                if proc.lower == group.lower || proc.lower == WEBVIEW_EXE { continue; }
                if is_protected(&proc.lower) { continue; }
                let filho = filhos.entry(proc.lower.clone()).or_insert_with(|| Filho {
                    name: proc.name.clone(), lower: proc.lower.clone(), ..Default::default()
                });
                filho.pids.push(proc.pid);
                filho.memory += proc.memory;
            }
        }
        let mut lista: Vec<Filho> = filhos.into_values().collect();
        lista.sort_by(|a, b| b.memory.cmp(&a.memory));
        group.filhos = lista;
    }
    let mut result: Vec<Grupo> = groups.into_values().collect();
    result.extend(webview_groups(processes));
    result.sort_by(|a, b| b.memory.cmp(&a.memory));
    result
}

fn folder(path: &str) -> String {
    let p = path.replace('/', "\\").to_lowercase();
    match p.rfind('\\') { Some(i) => p[..i].to_string(), None => String::new() }
}
pub fn related_apps(lower: &str, groups: &[Grupo]) -> BTreeSet<String> {
    let by_lower: HashMap<&str, &Grupo> = groups.iter().map(|g| (g.lower.as_str(), g)).collect();
    let Some(me) = by_lower.get(lower) else { return BTreeSet::new() };
    let my_pids: HashSet<u32> = me.pids.iter().copied().collect();
    let my_parents: HashSet<u32> = me.parents.iter().copied().collect();
    let my_folder = folder(&me.path);
    let folder_ok = !my_folder.is_empty()
        && !GENERIC_FOLDERS.contains(&my_folder.rsplit('\\').next().unwrap_or(""));
    let stem = lower.strip_suffix(".exe").unwrap_or(lower);
    let mut result = BTreeSet::new();
    for group in groups {
        let other = &group.lower;
        if other == lower { continue; }
        if group.parents.iter().any(|p| my_pids.contains(p))
            || group.pids.iter().any(|p| my_parents.contains(p))
            || (folder_ok && folder(&group.path) == my_folder)
            || (stem.len() >= 4 && other.starts_with(stem)) {
            result.insert(other.clone());
        }
    }
    result
}
pub fn grupos_que_vao_junto(lower: &str, groups: &[Grupo]) -> Vec<Grupo> {
    let by_lower: HashMap<&str, &Grupo> = groups.iter().map(|g| (g.lower.as_str(), g)).collect();
    if !by_lower.contains_key(lower) { return vec![]; }
    let mut vistos: BTreeSet<String> = [lower.to_string()].into_iter().collect();
    let mut fila = vec![lower.to_string()];
    while let Some(atual) = fila.pop() {
        let mut proximos = with_dependencies([atual.as_str()]);
        proximos.extend(related_apps(&atual, groups));
        if let Some(grupo) = by_lower.get(atual.as_str()) {
            if grupo.is_webview && !grupo.owner.is_empty() { proximos.insert(grupo.owner.clone()); }
        }
        for outro in groups {
            if outro.is_webview && !outro.orphan && outro.owner == atual {
                proximos.insert(outro.lower.clone());
            }
        }
        for proximo in proximos {
            if by_lower.contains_key(proximo.as_str()) && vistos.insert(proximo.clone()) {
                fila.push(proximo);
            }
        }
    }
    groups.iter().filter(|g| vistos.contains(&g.lower) && g.lower != lower).cloned().collect()
}
/// Ajudante de pai marcado: caixinha travada, relacao dirigida.
pub fn ajudantes_travados(groups: &[Grupo], marcados: &BTreeSet<String>) -> BTreeSet<String> {
    let mut travados = BTreeSet::new();
    for pai in marcados {
        for dep in with_dependencies([pai.as_str()]) {
            if dep != *pai { travados.insert(dep); }
        }
    }
    for group in groups {
        if group.is_webview && !group.orphan && marcados.contains(&group.owner) {
            travados.insert(group.lower.clone());
        }
    }
    let presentes: BTreeSet<String> = groups.iter().map(|g| g.lower.clone()).collect();
    travados.intersection(&presentes).cloned().collect()
}
pub fn linhas_filhos(group: &Grupo, groups: &[Grupo]) -> Vec<String> {
    let mut linhas = Vec::new();
    let mut mostrados = BTreeSet::new();
    for outro in grupos_que_vao_junto(&group.lower, groups) {
        mostrados.insert(outro.lower.clone());
        linhas.push(format!("\u{21b3} {}  -  {:.0} MB  -  vai junto ({} parte(s) aberta(s))",
            outro.name, outro.memory as f64 / (1024.0 * 1024.0), outro.pids.len()));
    }
    for filho in &group.filhos {
        if mostrados.contains(&filho.lower) { continue; }
        linhas.push(format!("\u{21b3} {}  -  {:.0} MB  -  ajudante dele aberto agora ({} parte(s) aberta(s))",
            filho.name, filho.memory as f64 / (1024.0 * 1024.0), filho.pids.len()));
    }
    linhas
}
pub fn reclaimable_mb(groups: &[Grupo], allowed: &BTreeSet<String>) -> f64 {
    groups.iter().filter(|g| !allowed.contains(&g.lower)).map(|g| g.memory).sum::<u64>() as f64 / (1024.0 * 1024.0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn desconhecido_nao_aparece() {
        let procs = vec![Processo::novo(10, 0, "chrome.exe"), Processo::novo(11, 0, "servico-estranho.exe")];
        let groups = group_apps(&procs, &HashSet::new(), 1, 2);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].lower, "chrome.exe");
    }
}
