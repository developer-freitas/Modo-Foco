//! Dados em %APPDATA%\ModoFoco, migracao e planos de remocao.
use std::path::{Path, PathBuf};
pub const ARQUIVOS_DADOS: &[&str] = &["perfis.json", "prioridades.json", "configuracoes.json", "estado.json", "icone-oculto.log"];

pub fn pasta_dados_usuario(appdata: Option<&str>) -> Option<PathBuf> {
    let base = appdata?.trim();
    if base.is_empty() { return None; }
    Some(Path::new(base).join("ModoFoco"))
}
/// (pasta_escolhida, aviso, migrados). Novo manda, antigo fica.
pub fn preparar_pasta_dados(pasta_app: &Path, pasta_usuario: Option<&Path>) -> (PathBuf, Option<String>, Vec<String>) {
    let Some(usuario) = pasta_usuario else {
        return (pasta_app.to_path_buf(), Some("Não achei a pasta de dados do usuário do Windows, então perfis e configurações continuam na pasta do aplicativo.".into()), vec![]);
    };
    if usuario == pasta_app { return (pasta_app.to_path_buf(), None, vec![]); }
    let prova_ok = std::fs::create_dir_all(usuario).is_ok() && {
        let prova = usuario.join(".teste-de-escrita");
        std::fs::write(&prova, "ok").map(|_| { let _ = std::fs::remove_file(&prova); }).is_ok()
    };
    if !prova_ok {
        return (pasta_app.to_path_buf(), Some("Não consegui usar a pasta de dados do usuário do Windows (sem permissão ou indisponível), então perfis e configurações continuam na pasta do aplicativo, sem perder nada.".into()), vec![]);
    }
    let pendentes: Vec<(&str, PathBuf, PathBuf)> = ARQUIVOS_DADOS.iter()
        .map(|n| (*n, pasta_app.join(n), usuario.join(n)))
        .filter(|(_, antigo, novo)| antigo.is_file() && !novo.exists())
        .collect();
    let mut temporarios = Vec::new();
    for (nome, antigo, novo) in &pendentes {
        let temporario = novo.with_extension("json.migrando");
        let temporario = if nome.ends_with(".log") { novo.with_extension("log.migrando") } else { temporario };
        if std::fs::copy(antigo, &temporario).is_err() {
            for (_, t, _) in &temporarios { let _ = std::fs::remove_file(t); }
            return (pasta_app.to_path_buf(), Some("Não consegui copiar perfis e configurações para a pasta de dados do usuário do Windows, então eles continuam na pasta do aplicativo, sem perder nada.".into()), vec![]);
        }
        temporarios.push((*nome, temporario, novo.clone()));
    }
    let mut migrados = Vec::new();
    for (nome, temporario, novo) in temporarios {
        if novo.exists() { let _ = std::fs::remove_file(&temporario); }
        else if std::fs::rename(&temporario, &novo).is_ok() { migrados.push(nome.to_string()); }
    }
    (usuario.to_path_buf(), None, migrados)
}
fn dado_novo_conferido(nome: &str, caminho_novo: &Path, foco_ativo: bool) -> bool {
    if nome == "estado.json" && !foco_ativo && !caminho_novo.exists() { return true; }
    if !caminho_novo.is_file() { return false; }
    match std::fs::read_to_string(caminho_novo) {
        Ok(texto) if nome.ends_with(".json") => serde_json::from_str::<serde_json::Value>(&texto).map(|v| v.is_object()).unwrap_or(false),
        Ok(_) => true,
        Err(_) => false,
    }
}
pub fn copias_antigas_para_limpar(pasta_app: &Path, pasta_usuario: Option<&Path>, pasta_escolhida: Option<&Path>, foco_ativo: bool) -> Vec<String> {
    let Some(usuario) = pasta_usuario else { return vec![] };
    if usuario == pasta_app { return vec![]; }
    if let Some(escolhida) = pasta_escolhida { if escolhida != usuario { return vec![]; } }
    ARQUIVOS_DADOS.iter()
        .filter(|nome| pasta_app.join(nome).is_file() && dado_novo_conferido(nome, &usuario.join(nome), foco_ativo))
        .map(|n| n.to_string()).collect()
}
pub fn plano_limpeza_dados(pasta_dados: &Path, pasta_app: Option<&Path>) -> Vec<PathBuf> {
    let mut pastas = vec![pasta_dados.to_path_buf()];
    if let Some(app) = pasta_app { if app != pasta_dados { pastas.push(app.to_path_buf()); } }
    let mut plano = Vec::new();
    for pasta in pastas {
        for nome in ARQUIVOS_DADOS {
            let caminho = pasta.join(nome);
            if caminho.exists() && !plano.contains(&caminho) { plano.push(caminho); }
        }
    }
    plano
}
pub fn plano_desinstalacao(pasta_dados: &Path, atalhos: &[PathBuf], pasta_app: Option<&Path>) -> Vec<PathBuf> {
    let mut plano = vec![pasta_dados.join("_internal")];
    plano.retain(|p| p.exists());
    for atalho in atalhos {
        if atalho.file_name().map(|n| n.to_string_lossy().to_lowercase() == "modo foco.lnk").unwrap_or(false)
            && atalho.exists() && !plano.contains(atalho) {
            plano.push(atalho.clone());
        }
    }
    for caminho in plano_limpeza_dados(pasta_dados, pasta_app) {
        if !plano.contains(&caminho) { plano.push(caminho); }
    }
    plano
}
pub fn executavel_para_desinstalar(caminho: &Path) -> Option<PathBuf> {
    if caminho.file_name()?.to_string_lossy().to_lowercase() != "modofoco.exe" { return None; }
    if caminho.exists() { Some(caminho.to_path_buf()) } else { None }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pasta_usuario() {
        assert_eq!(pasta_dados_usuario(Some("C:\\Users\\x\\AppData\\Roaming")).unwrap().file_name().unwrap(), "ModoFoco");
        assert!(pasta_dados_usuario(Some("  ")).is_none());
    }
}
