//! Dados em %APPDATA%\ModoFoco, migracao e planos de remocao.
use std::path::{Path, PathBuf};
pub const ARQUIVOS_DADOS: &[&str] = &["perfis.json", "prioridades.json", "configuracoes.json",
    "estado.json", "ultima-ativacao.json", "catalogo-jogos.txt", "icone-oculto.log"];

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
    // Pendente: arquivo que só existe no antigo, ou antigo mais
    // novo e diferente do novo (migração parcial de versão velha
    // promoveu dado velho e a pessoa continuou usando a pasta
    // antiga: o dado novo dela não pode perder para o promovido).
    let pendentes: Vec<(&str, PathBuf, PathBuf, bool)> = ARQUIVOS_DADOS
        .iter()
        .map(|n| (*n, pasta_app.join(n), usuario.join(n)))
        .filter_map(|(nome, antigo, novo)| {
            if !antigo.is_file() {
                return None;
            }
            if !novo.exists() {
                return Some((nome, antigo, novo, false));
            }
            if novo.is_file()
                && !conteudo_igual(&antigo, &novo)
                && modificado(&antigo) > modificado(&novo)
            {
                return Some((nome, antigo, novo, true));
            }
            None
        })
        .collect();
    let mut temporarios = Vec::new();
    for (nome, antigo, novo, sobrescreve) in &pendentes {
        let temporario = novo.with_extension("json.migrando");
        let temporario = if nome.ends_with(".log") { novo.with_extension("log.migrando") } else { temporario };
        if std::fs::copy(antigo, &temporario).is_err()
            || !conteudo_igual(antigo, &temporario)
        {
            for (_, t, _, _) in &temporarios { let _ = std::fs::remove_file(t); }
            let _ = std::fs::remove_file(&temporario);
            return (pasta_app.to_path_buf(), Some("Não consegui copiar perfis e configurações para a pasta de dados do usuário do Windows, então eles continuam na pasta do aplicativo, sem perder nada.".into()), vec![]);
        }
        temporarios.push((*nome, temporario, novo.clone(), *sobrescreve));
    }
    // Promover tudo ou nada: se qualquer um falhar, desfaz os já
    // promovidos (apaga o novo criado, restaura o sobrescrito da
    // cópia de segurança) e a pasta escolhida continua a antiga.
    // Promovido pela metade ficando para trás fazia a próxima
    // abertura escolher dado velho por cima de mudança nova.
    let mut migrados = Vec::new();
    let mut promovidos: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    for (nome, temporario, novo, sobrescreve) in &temporarios {
        let antigo = pasta_app.join(nome);
        if novo.exists() && !sobrescreve {
            // Alguém criou o arquivo novo no meio do caminho: ele
            // manda (novo manda), o temporário sai.
            let _ = std::fs::remove_file(temporario);
            continue;
        }
        // Cópia de segurança do que vai ser sobrescrito, para o
        // rollback restaurar exatamente o que estava lá.
        let seguranca = if *sobrescreve && novo.is_file() {
            let copia = novo.with_extension("migrando-bak");
            if std::fs::copy(novo, &copia).is_err() {
                desfazer_promovidos(&promovidos);
                for (_, t, _, _) in &temporarios { let _ = std::fs::remove_file(t); }
                return (pasta_app.to_path_buf(), Some("Não consegui terminar de copiar perfis e configurações para a pasta de dados do usuário do Windows, então eles continuam na pasta do aplicativo, sem perder nada.".into()), vec![]);
            }
            Some(copia)
        } else {
            None
        };
        if promover_temporario(&antigo, temporario, novo) {
            promovidos.push((novo.clone(), seguranca));
            migrados.push(nome.to_string());
        } else {
            if let Some(copia) = &seguranca {
                let _ = std::fs::copy(copia, novo);
                let _ = std::fs::remove_file(copia);
            }
            desfazer_promovidos(&promovidos);
            for (_, t, _, _) in &temporarios { let _ = std::fs::remove_file(t); }
            return (pasta_app.to_path_buf(), Some("Não consegui terminar de copiar perfis e configurações para a pasta de dados do usuário do Windows, então eles continuam na pasta do aplicativo, sem perder nada.".into()), vec![]);
        }
    }
    for (_, seguranca) in &promovidos {
        if let Some(copia) = seguranca {
            let _ = std::fs::remove_file(copia);
        }
    }
    (usuario.to_path_buf(), None, migrados)
}
fn modificado(caminho: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(caminho).and_then(|m| m.modified()).ok()
}
fn desfazer_promovidos(promovidos: &[(PathBuf, Option<PathBuf>)]) {
    for (novo, seguranca) in promovidos.iter().rev() {
        match seguranca {
            Some(copia) => {
                let _ = std::fs::copy(copia, novo);
                let _ = std::fs::remove_file(copia);
            }
            None => {
                let _ = std::fs::remove_file(novo);
            }
        }
    }
}
fn conteudo_igual(a: &Path, b: &Path) -> bool {
    match (std::fs::read(a), std::fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}
/// Rename do temporário para o destino; se o rename falhar, copia
/// direto e confere o conteúdo. Só devolve true com o destino
/// existindo e igual ao original.
fn promover_temporario(antigo: &Path, temporario: &Path, novo: &Path) -> bool {
    if std::fs::rename(temporario, novo).is_ok() {
        return conteudo_igual(antigo, novo);
    }
    if std::fs::copy(temporario, novo).is_ok() && conteudo_igual(antigo, novo) {
        let _ = std::fs::remove_file(temporario);
        return true;
    }
    // Cópia parcial não fica fingindo ser o dado migrado.
    if novo.is_file() && !conteudo_igual(antigo, novo) {
        let _ = std::fs::remove_file(novo);
    }
    false
}
/// Teto do log de diagnóstico: guarda só o fim, em linhas
/// inteiras, para o arquivo não crescer sem limite.
pub const LOG_DIAGNOSTICO_MAX_BYTES: usize = 256 * 1024;
pub fn truncar_log_diagnostico(texto: &str, max_bytes: usize) -> String {
    if texto.len() <= max_bytes { return texto.to_string(); }
    if max_bytes == 0 { return String::new(); }
    // Corte em fronteira de caractere: byte arbitrário no meio
    // de um acento quebrava o fatiamento.
    let mut corte = texto.len() - max_bytes;
    while corte < texto.len() && !texto.is_char_boundary(corte) {
        corte += 1;
    }
    let resto = &texto[corte..];
    match resto.find('\n') {
        Some(pos) => resto[pos + 1..].to_string(),
        // Sem quebra de linha, guarda o fim mesmo assim: apagar
        // o log inteiro escondia o diagnóstico.
        None => resto.to_string(),
    }
}
fn dado_novo_conferido(nome: &str, caminho_antigo: &Path, caminho_novo: &Path, foco_ativo: bool) -> bool {
    if nome == "estado.json" && !foco_ativo && !caminho_novo.exists() { return true; }
    if !caminho_novo.is_file() { return false; }
    let antigo = std::fs::read_to_string(caminho_antigo).unwrap_or_default();
    let antigo_tem_dado = {
        let t = antigo.trim().trim_start_matches('\u{feff}').trim();
        !t.is_empty() && t != "{}" && t != "[]"
    };
    match std::fs::read_to_string(caminho_novo) {
        Ok(texto) if nome.ends_with(".json") => {
            // `{}` vazio ou texto qualquer não prova que o dado
            // migrou: apagar a cópia antiga perderia o perfil.
            match crate::config::json_objeto_de_texto(&texto) {
                Some(objeto) => {
                    !antigo_tem_dado
                        || objeto.as_object().map(|o| !o.is_empty()).unwrap_or(false)
                }
                None => false,
            }
        }
        Ok(texto) if nome == "catalogo-jogos.txt" => {
            texto.lines().next().map(|l| {
                l.starts_with("# modo-foco-catalogo-jogos") && l.contains("formato=1")
            }).unwrap_or(false)
        }
        Ok(texto) => !antigo_tem_dado || !texto.trim().is_empty(),
        Err(_) => false,
    }
}
pub fn copias_antigas_para_limpar(pasta_app: &Path, pasta_usuario: Option<&Path>, pasta_escolhida: Option<&Path>, foco_ativo: bool) -> Vec<String> {
    let Some(usuario) = pasta_usuario else { return vec![] };
    if usuario == pasta_app { return vec![]; }
    if let Some(escolhida) = pasta_escolhida { if escolhida != usuario { return vec![]; } }
    ARQUIVOS_DADOS.iter()
        .filter(|nome| pasta_app.join(nome).is_file() && dado_novo_conferido(nome, &pasta_app.join(nome), &usuario.join(nome), foco_ativo))
        .map(|n| n.to_string()).collect()
}
pub fn plano_limpeza_dados(pasta_dados: &Path, pasta_app: Option<&Path>) -> Vec<PathBuf> {
    let mut pastas = vec![pasta_dados.to_path_buf()];
    if let Some(app) = pasta_app { if app != pasta_dados { pastas.push(app.to_path_buf()); } }
    let mut plano = Vec::new();
    for pasta in pastas {
        for nome in ARQUIVOS_DADOS {
            let caminho = pasta.join(nome);
            // Só arquivo: diretório com nome de arquivo de dados
            // não entra no plano de remoção.
            if caminho.is_file() && !plano.contains(&caminho) { plano.push(caminho); }
        }
    }
    plano
}
pub fn plano_desinstalacao(pasta_dados: &Path, atalhos: &[PathBuf], pasta_app: Option<&Path>) -> Vec<PathBuf> {
    let mut plano = vec![pasta_dados.join("_internal")];
    plano.retain(|p| p.exists());
    for atalho in atalhos {
        // Atalho só nas pastas de atalho de verdade (área de
        // trabalho/menu iniciar), não arquivo com esse nome em
        // qualquer pasta da pessoa.
        let pasta_atalho = atalho
            .parent()
            .map(|p| p.to_string_lossy().to_lowercase().replace('/', "\\"))
            .map(|p| {
                p.split('\\').any(|c| {
                    matches!(
                        c,
                        "desktop" | "área de trabalho" | "area de trabalho"
                            | "start menu" | "menu iniciar" | "programs"
                            | "programas" | "startup" | "inicializar"
                    )
                })
            })
            .unwrap_or(false);
        if pasta_atalho
            && atalho.file_name().map(|n| n.to_string_lossy().to_lowercase() == "modo foco.lnk").unwrap_or(false)
            && atalho.is_file() && !plano.contains(atalho) {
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
    #[test] fn plano_limpeza_cobre_todos_os_dados() {
        let base = std::env::temp_dir().join(format!("modo-foco-limpeza-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        for nome in ARQUIVOS_DADOS { std::fs::write(base.join(nome), "{}").unwrap(); }
        let plano = plano_limpeza_dados(&base, None);
        assert_eq!(plano.len(), ARQUIVOS_DADOS.len(), "{plano:?}");
        assert!(plano.iter().any(|p| p.ends_with("ultima-ativacao.json")));
        assert!(plano.iter().any(|p| p.ends_with("catalogo-jogos.txt")));
        let _ = std::fs::remove_dir_all(&base);
    }
    #[test] fn migracao_que_falha_mantem_pasta_antiga() {
        // G6: temporário bloqueado (pasta no lugar do arquivo)
        // não pode fazer a pasta nova vazia ser escolhida.
        let base = std::env::temp_dir().join(format!("modo-foco-migra-{}", std::process::id()));
        let app = base.join("app");
        let usuario = base.join("usuario");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(&usuario).unwrap();
        std::fs::write(app.join("perfis.json"), "{\"Estudo\":[]}").unwrap();
        std::fs::create_dir_all(usuario.join("perfis.json.migrando")).unwrap();
        let (escolhida, aviso, migrados) = preparar_pasta_dados(&app, Some(&usuario));
        assert_eq!(escolhida, app, "falhou, continua na antiga");
        assert!(aviso.is_some(), "erro visível ao chamador");
        assert!(migrados.is_empty());
        assert!(app.join("perfis.json").is_file(), "original intacto");
        // Sem o bloqueio, migra e escolhe a nova.
        std::fs::remove_dir_all(usuario.join("perfis.json.migrando")).unwrap();
        let (escolhida, aviso, migrados) = preparar_pasta_dados(&app, Some(&usuario));
        assert_eq!(escolhida, usuario);
        assert!(aviso.is_none());
        assert_eq!(migrados, ["perfis.json"]);
        assert_eq!(std::fs::read_to_string(usuario.join("perfis.json")).unwrap(), "{\"Estudo\":[]}");
        let _ = std::fs::remove_dir_all(&base);
    }
    #[test] fn promover_com_destino_bloqueado_falha_sem_parcial() {
        let base = std::env::temp_dir().join(format!("modo-foco-promove-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let antigo = base.join("perfis.json");
        let temporario = base.join("perfis.json.migrando");
        let novo = base.join("novo");
        std::fs::write(&antigo, "{}").unwrap();
        std::fs::write(&temporario, "{}").unwrap();
        std::fs::create_dir_all(&novo).unwrap();
        assert!(!promover_temporario(&antigo, &temporario, &novo));
        assert!(antigo.is_file());
        let _ = std::fs::remove_dir_all(&base);
    }
    #[test] fn log_diagnostico_tem_teto() {
        let texto: String = (0..1000).map(|i| format!("linha {i}\n")).collect();
        let cortado = truncar_log_diagnostico(&texto, 100);
        assert!(cortado.len() <= 100);
        assert!(cortado.starts_with("linha "), "corta em linha inteira: {cortado:?}");
        assert!(cortado.ends_with("linha 999\n"));
        assert_eq!(truncar_log_diagnostico("curto\n", 100), "curto\n");
    }
    #[test] fn pasta_usuario() {
        assert_eq!(pasta_dados_usuario(Some("C:\\Users\\x\\AppData\\Roaming")).unwrap().file_name().unwrap(), "ModoFoco");
        assert!(pasta_dados_usuario(Some("  ")).is_none());
    }
}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    fn base(nome: &str) -> PathBuf {
        let base = std::env::temp_dir()
            .join(format!("modo-foco-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }
    #[test]
    fn truncar_log_multibyte_e_sem_quebra() {
        let texto = "ç".repeat(100);
        let cortado = truncar_log_diagnostico(&texto, 51);
        assert!(cortado.len() <= 51);
        assert!(!cortado.is_empty(), "sem \\n não apaga o log");
        let texto = format!("{}\n{}", "á".repeat(60), "fim");
        let cortado = truncar_log_diagnostico(&texto, 20);
        assert_eq!(cortado, "fim");
    }
    #[test]
    fn migracao_recopia_antigo_mais_novo_e_rollback() {
        // Dado promovido velho na pasta nova; pessoa continuou na
        // antiga e mudou o perfil: o antigo mais novo vence.
        let base = base("recopia");
        let app = base.join("app");
        let usuario = base.join("usuario");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(&usuario).unwrap();
        std::fs::write(usuario.join("perfis.json"), "{\"Velho\":[]}").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(app.join("perfis.json"), "{\"Novo\":[]}").unwrap();
        let (escolhida, aviso, migrados) = preparar_pasta_dados(&app, Some(&usuario));
        assert_eq!(escolhida, usuario);
        assert!(aviso.is_none());
        assert_eq!(migrados, ["perfis.json"]);
        assert_eq!(
            std::fs::read_to_string(usuario.join("perfis.json")).unwrap(),
            "{\"Novo\":[]}"
        );
        // Rollback: promovido novo apaga, sobrescrito restaura.
        let novo = base.join("novo.json");
        let bak = base.join("novo.migrando-bak");
        std::fs::write(&novo, "promovido").unwrap();
        std::fs::write(&bak, "original").unwrap();
        let criado = base.join("criado.json");
        std::fs::write(&criado, "promovido").unwrap();
        desfazer_promovidos(&[(novo.clone(), Some(bak)), (criado.clone(), None)]);
        assert_eq!(std::fs::read_to_string(&novo).unwrap(), "original");
        assert!(!criado.exists());
        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn dado_novo_vazio_nao_autoriza_limpar_antigo() {
        let base = base("limpar");
        let app = base.join("app");
        let usuario = base.join("usuario");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(&usuario).unwrap();
        std::fs::write(app.join("perfis.json"), "{\"Estudo\":[]}").unwrap();
        std::fs::write(usuario.join("perfis.json"), "{}").unwrap();
        std::fs::write(app.join("catalogo-jogos.txt"), "# modo-foco-catalogo-jogos formato=1\n").unwrap();
        std::fs::write(usuario.join("catalogo-jogos.txt"), "texto qualquer").unwrap();
        let limpar = copias_antigas_para_limpar(&app, Some(&usuario), Some(&usuario), false);
        assert!(limpar.is_empty(), "{limpar:?}");
        std::fs::write(usuario.join("perfis.json"), "{\"Estudo\":[]}").unwrap();
        let limpar = copias_antigas_para_limpar(&app, Some(&usuario), Some(&usuario), false);
        assert_eq!(limpar, ["perfis.json"]);
        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn plano_so_arquivo_e_atalho_na_pasta_certa() {
        let base = base("plano");
        std::fs::create_dir_all(base.join("perfis.json")).unwrap();
        std::fs::write(base.join("configuracoes.json"), "{}").unwrap();
        let plano = plano_limpeza_dados(&base, None);
        assert_eq!(plano.len(), 1);
        let desktop = base.join("Desktop");
        let outra = base.join("Documentos");
        std::fs::create_dir_all(&desktop).unwrap();
        std::fs::create_dir_all(&outra).unwrap();
        std::fs::write(desktop.join("Modo Foco.lnk"), "x").unwrap();
        std::fs::write(outra.join("Modo Foco.lnk"), "x").unwrap();
        let plano = plano_desinstalacao(
            &base,
            &[desktop.join("Modo Foco.lnk"), outra.join("Modo Foco.lnk")],
            None,
        );
        assert!(plano.contains(&desktop.join("Modo Foco.lnk")));
        assert!(!plano.contains(&outra.join("Modo Foco.lnk")));
        let _ = std::fs::remove_dir_all(&base);
    }
}
