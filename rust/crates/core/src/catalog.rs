use crate::data::*;
use std::collections::{BTreeMap, BTreeSet};

pub fn is_protected(lower: &str) -> bool { PROTECTED.contains(&lower) }
pub fn is_closeable_name(lower: &str) -> bool {
    CLOSEABLE.contains(&lower) && !is_protected(lower)
}
/// Regra de ouro: so fecha o que esta na lista conhecida.
pub fn is_closeable(lower: &str, pid: u32, meu_pid: u32, pai_pid: u32) -> bool {
    is_closeable_name(lower) && pid != meu_pid && pid != pai_pid
}
pub fn dependencies_of(lower: &str) -> &'static [&'static str] {
    DEPENDENCIES.iter().find(|(k, _)| *k == lower).map(|(_, v)| *v).unwrap_or(&[])
}
/// Nomes mais tudo que eles precisam para rodar, em cadeia.
pub fn with_dependencies<'a>(names: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let mut result: BTreeSet<String> = names.into_iter().map(|n| n.to_lowercase()).collect();
    let mut fila: Vec<String> = result.iter().cloned().collect();
    while let Some(atual) = fila.pop() {
        for dep in dependencies_of(&atual) {
            if result.insert(dep.to_string()) { fila.push(dep.to_string()); }
        }
    }
    result
}
pub fn default_profiles() -> BTreeMap<String, Vec<String>> {
    DEFAULT_PROFILES.iter().map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect())).collect()
}
pub fn priority_level(nome: &str) -> Option<u32> {
    PRIORITY_LEVELS.iter().find(|(k, _)| *k == nome).map(|(_, v)| *v)
}
/// Aplicativo que pode entrar num perfil: lista fechada + dependencias.
pub fn aplicativos_conhecidos_perfil() -> BTreeSet<String> {
    let mut s: BTreeSet<String> = CLOSEABLE.iter().map(|x| x.to_string()).collect();
    for (k, deps) in DEPENDENCIES {
        s.insert(k.to_string());
        for d in *deps { s.insert(d.to_string()); }
    }
    s
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn contagens() {
        assert_eq!(CLOSEABLE.len(), 116);
        assert_eq!(PROTECTED.len(), 47);
        assert!(CLOSEABLE.iter().all(|c| !PROTECTED.contains(c)));
    }
    #[test] fn desconhecido_nunca_fecha() {
        assert!(!is_closeable("qualquercoisa.exe", 10, 1, 2));
        assert!(!is_closeable("explorer.exe", 10, 1, 2));
        assert!(is_closeable("chrome.exe", 10, 1, 2));
        assert!(!is_closeable("chrome.exe", 1, 1, 2));
    }
    #[test] fn dependencias_em_cadeia() {
        let r = with_dependencies(["bf4.exe"]);
        assert!(r.contains("steamwebhelper.exe") && r.contains("ea app.exe"));
    }
    #[test] fn padrao_tem_steam_e_whatsapp() {
        let p = default_profiles();
        assert!(p["Battlefield solo"].contains(&"steamwebhelper.exe".to_string()));
        assert!(p["Battlefield + WhatsApp"].contains(&"whatsapp.root.exe".to_string()));
    }
}
