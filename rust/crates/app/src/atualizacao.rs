//! Atualização com permissão: só release oficial publicada (sem
//! rascunho, sem pré-release), asset pelo nome exato
//! `ModoFoco.exe`, SHA-256 publicado conferido antes de trocar,
//! host fixo do repositório do projeto. Download com timeout,
//! fora da thread da janela (quem chama), temporário único e
//! scripts sem caminho interpolado (variável de ambiente), com
//! erro propagado: cópia que falha não finge sucesso.

use std::path::{Path, PathBuf};

use modo_foco_core::atualizacao_catalogo::sha256_hex;
use modo_foco_core::version::version_parts;
use serde_json::Value;

const API_RELEASES: &str =
    "https://api.github.com/repos/developer-freitas/Modo-Foco/releases?per_page=20";
const PREFIXO_DOWNLOAD: &str =
    "https://github.com/developer-freitas/Modo-Foco/releases/download/";
const LIMITE_API_BYTES: usize = 2 * 1024 * 1024;
const LIMITE_EXE_BYTES: usize = 200 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct AtualizacaoDisponivel {
    pub versao: String,
    pub url_exe: Option<String>,
    pub url_sha256: Option<String>,
    #[allow(dead_code)]
    pub url_zip: Option<String>,
}

fn url_confiavel(url: &str) -> bool {
    url.starts_with(PREFIXO_DOWNLOAD)
        && !url.contains(char::is_whitespace)
        && !url.contains('"')
        && !url.contains('\'')
}

pub fn conferir() -> Option<AtualizacaoDisponivel> {
    if let Some(bytes) = modo_foco_win::baixar_https_com_timeout(API_RELEASES, LIMITE_API_BYTES, 30) {
        if let Ok(texto) = String::from_utf8(bytes) {
            if let Ok(dados) = serde_json::from_str::<Value>(&texto) {
                if let Some(melhor) = melhor_release(&dados) {
                    return Some(melhor);
                }
            }
        }
    }
    // Plano B: última release publicada e nomes exatos. O SHA
    // continua obrigatório na hora de baixar; sem ele, erro.
    let bytes = modo_foco_win::baixar_https_com_timeout(
        "https://github.com/developer-freitas/Modo-Foco/releases/latest",
        LIMITE_API_BYTES,
        30,
    )?;
    let texto = String::from_utf8_lossy(&bytes);
    // Tag inteira ou nada: v2.1.0.0-beta não vira 2.1.0.0
    // (pré-release não é oferecida pelo plano B).
    let versao = versao_tag_plano_b(&texto)?;
    Some(AtualizacaoDisponivel {
        url_exe: Some(format!("{PREFIXO_DOWNLOAD}v{versao}/ModoFoco.exe")),
        url_sha256: Some(format!("{PREFIXO_DOWNLOAD}v{versao}/ModoFoco.exe.sha256")),
        url_zip: Some(format!("{PREFIXO_DOWNLOAD}v{versao}/ModoFoco.zip")),
        versao,
    })
}

/// Maior versão oficial publicada: rascunho e pré-release fora,
/// asset só pelo nome exato e só do host fixo.
pub(crate) fn melhor_release(dados: &Value) -> Option<AtualizacaoDisponivel> {
    let releases = dados.as_array()?;
    let mut melhor: Option<AtualizacaoDisponivel> = None;
    for release in releases {
        if release.get("draft").and_then(|v| v.as_bool()).unwrap_or(false)
            || release.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false)
        {
            continue;
        }
        let Some(tag) = release.get("tag_name").and_then(|v| v.as_str()) else {
            continue;
        };
        let versao = tag.trim_start_matches('v').to_string();
        if !versao_tag_valida(&versao) {
            continue;
        }
        let (mut url_exe, mut url_sha256, mut url_zip) = (None, None, None);
        if let Some(assets) = release.get("assets").and_then(|v| v.as_array()) {
            for asset in assets {
                let nome = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let url = asset
                    .get("browser_download_url")
                    .and_then(|v| v.as_str())
                    .filter(|u| url_confiavel(u))
                    .map(|s| s.to_string());
                match nome {
                    "ModoFoco.exe" => url_exe = url,
                    "ModoFoco.exe.sha256" => url_sha256 = url,
                    "ModoFoco.zip" => url_zip = url,
                    _ => {}
                }
            }
        }
        // Release sem exe/SHA confiável não bloqueia para sempre:
        // vale a maior completa; incompleta sozinha não oferece
        // atualização que nunca baixa.
        if url_exe.is_none() || url_sha256.is_none() {
            continue;
        }
        let candidata = AtualizacaoDisponivel { versao, url_exe, url_sha256, url_zip };
        let troca = match &melhor {
            None => true,
            Some(atual) => version_parts(&candidata.versao) > version_parts(&atual.versao),
        };
        if troca {
            melhor = Some(candidata);
        }
    }
    melhor
}

/// Versão de tag oficial: só dígitos e pontos, sem sufixo.
/// `2.1.0.0-beta` não é versão oficial e nunca é truncada.
pub(crate) fn versao_tag_valida(versao: &str) -> bool {
    !versao.is_empty()
        && versao
            .split('.')
            .all(|parte| !parte.is_empty() && parte.bytes().all(|b| b.is_ascii_digit()))
        && !version_parts(versao).is_empty()
}

/// Versão da tag no HTML do plano B, inteira: lê a tag até o
/// delimitador e valida sem truncar sufixo de pré-release.
pub(crate) fn versao_tag_plano_b(texto: &str) -> Option<String> {
    let inicio = texto.find("/releases/tag/v")? + "/releases/tag/v".len();
    let tag: String = texto[inicio..]
        .chars()
        .take_while(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+')
        })
        .collect();
    versao_tag_valida(&tag).then_some(tag)
}

/// Nome real do executável atual (renomeado inclusive), para o
/// ajudante conferir pid + nome e não esperar o processo errado
/// nem trocar por cima de quem ainda roda.
pub(crate) fn nome_exe(caminho: &Path) -> String {
    let texto = caminho.to_string_lossy();
    let nome = texto.rsplit(['\\', '/']).next().unwrap_or("");
    if nome.is_empty() {
        "ModoFoco.exe".to_string()
    } else {
        nome.to_string()
    }
}

fn sha_esperado(texto: &str) -> Option<String> {
    let primeiro = texto.split_whitespace().next()?;
    let sha = primeiro.trim().to_lowercase();
    (sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some(sha)
}

fn temporario_unico(prefixo: &str, extensao: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let numero = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "{prefixo}-{}-{nanos}-{numero}.{extensao}",
        std::process::id()
    ))
}

/// Baixa, confere SHA-256 e agenda a troca. Chamar fora da
/// thread da janela: download tem timeout, mas pode demorar.
pub fn baixar_e_trocar(disponivel: &AtualizacaoDisponivel) -> Result<(), String> {
    let (Some(url), Some(url_sha)) = (&disponivel.url_exe, &disponivel.url_sha256) else {
        return Err(
            "Esta versão não passou na conferência de segurança; nada foi trocado. Baixe pelo site do Modo Foco — na aba Novidades tem o link."
                .to_string(),
        );
    };
    if !url_confiavel(url) || !url_confiavel(url_sha) {
        return Err("O endereço da atualização não é o do projeto; nada foi baixado nem trocado.".into());
    }
    let sha_bytes = modo_foco_win::baixar_https_com_timeout(url_sha, 4096, 30)
        .ok_or_else(|| "Não consegui baixar a conferência de segurança da atualização. Confira a internet e tente de novo; nada foi trocado.".to_string())?;
    let esperado = sha_esperado(&String::from_utf8_lossy(&sha_bytes))
        .ok_or_else(|| "A atualização não passou na conferência de segurança; nada foi trocado.".to_string())?;
    let bytes = modo_foco_win::baixar_https_com_timeout(url, LIMITE_EXE_BYTES, 180)
        .ok_or_else(|| "Não consegui baixar a atualização. Confira a internet e tente de novo; nada foi trocado.".to_string())?;
    if bytes.len() < 1024 * 1024 || &bytes[..2] != b"MZ" {
        return Err("O arquivo baixado não parece o Modo Foco; nada foi trocado.".to_string());
    }
    if sha256_hex(&bytes) != esperado {
        return Err(
            "A atualização não passou na conferência de segurança; nada foi trocado."
                .to_string(),
        );
    }
    let exe_atual = std::env::current_exe()
        .map_err(|_| "Não achei o ModoFoco.exe atual; nada foi trocado.".to_string())?;
    let pasta = exe_atual
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let temporario = temporario_unico("ModoFoco-novo", "exe");
    std::fs::write(&temporario, &bytes)
        .map_err(|_| "Não consegui guardar o arquivo baixado; nada foi trocado. Tente de novo.".to_string())?;
    // Script sem caminho interpolado: tudo por variável de
    // ambiente, então %, aspas e apóstrofo no caminho não quebram.
    // Cópia que falha reabre a versão atual e não apaga o novo
    // fingindo sucesso: deixa registro em arquivo ao lado.
    let ajudante = temporario_unico("modo-foco-atualizar", "bat");
    let script = script_atualizacao();
    if let Err(e) = std::fs::write(&ajudante, script) {
        let _ = std::fs::remove_file(&temporario);
        let _ = e;
        return Err("Não consegui preparar a troca; nada foi trocado. Tente de novo.".to_string());
    }
    let resultado = lancar_ajudante(&ajudante, &[
        ("MF_PID", std::process::id().to_string()),
        ("MF_NOME", nome_exe(&exe_atual)),
        ("MF_NOVO", temporario.to_string_lossy().into_owned()),
        ("MF_ATUAL", exe_atual.to_string_lossy().into_owned()),
        ("MF_PASTA", pasta.to_string_lossy().into_owned()),
    ]);
    if resultado.is_err() {
        let _ = std::fs::remove_file(&temporario);
        let _ = std::fs::remove_file(&ajudante);
    }
    resultado
}

/// Agenda a remoção do executável conhecido depois de fechar.
/// Caminho só por variável de ambiente (apóstrofo não quebra).
pub fn agendar_remocao_executavel(alvo: &Path) -> bool {
    let ajudante = temporario_unico("modo-foco-desinstalar", "bat");
    let script = script_remocao();
    if std::fs::write(&ajudante, script).is_err() {
        return false;
    }
    lancar_ajudante(&ajudante, &[
        ("MF_PID", std::process::id().to_string()),
        ("MF_NOME", nome_exe(alvo)),
        ("MF_ALVO", alvo.to_string_lossy().into_owned()),
    ])
    .is_ok()
}

/// Espera o Modo Foco fechar com teto: pid reusado por outro
/// processo (ou o app que não fecha) não prende o ajudante para
/// sempre; estourou, aborta sem trocar nada.
pub(crate) fn script_atualizacao() -> &'static str {
    "@echo off\r\n\
        set /a MF_TENTATIVAS=0\r\n\
        :espera\r\n\
        tasklist /FI \"PID eq %MF_PID%\" /FI \"IMAGENAME eq %MF_NOME%\" 2>nul | find \"%MF_PID%\" >nul\r\n\
        if errorlevel 1 goto troca\r\n\
        set /a MF_TENTATIVAS+=1\r\n\
        if %MF_TENTATIVAS% GEQ 120 goto falhou\r\n\
        timeout /t 1 /nobreak >nul\r\n\
        goto espera\r\n\
        :troca\r\n\
        copy /Y \"%MF_NOVO%\" \"%MF_ATUAL%\" >nul\r\n\
        if errorlevel 1 goto falhou\r\n\
        if exist \"%MF_PASTA%\\_internal\" rmdir /S /Q \"%MF_PASTA%\\_internal\"\r\n\
        del \"%MF_NOVO%\" >nul 2>nul\r\n\
        start \"\" \"%MF_ATUAL%\"\r\n\
        del \"%~f0\" >nul 2>nul\r\n\
        exit /b 0\r\n\
        :falhou\r\n\
        echo A atualizacao nao deu certo; a versao anterior continua no lugar. > \"%MF_PASTA%\\atualizacao-falhou.txt\"\r\n\
        start \"\" \"%MF_ATUAL%\"\r\n\
        del \"%~f0\" >nul 2>nul\r\n\
        exit /b 1\r\n"
}

pub(crate) fn script_remocao() -> &'static str {
    "@echo off\r\n\
        set /a MF_TENTATIVAS=0\r\n\
        :espera\r\n\
        tasklist /FI \"PID eq %MF_PID%\" /FI \"IMAGENAME eq %MF_NOME%\" 2>nul | find \"%MF_PID%\" >nul\r\n\
        if errorlevel 1 goto apaga\r\n\
        set /a MF_TENTATIVAS+=1\r\n\
        if %MF_TENTATIVAS% GEQ 120 goto fim\r\n\
        timeout /t 1 /nobreak >nul\r\n\
        goto espera\r\n\
        :apaga\r\n\
        powershell -NoProfile -NonInteractive -Command \"Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($env:MF_ALVO, 'OnlyErrorDialogs', 'SendToRecycleBin')\" >nul 2>nul\r\n\
        :fim\r\n\
        del \"%~f0\" >nul 2>nul\r\n"
}

fn lancar_ajudante(ajudante: &Path, variaveis: &[(&str, String)]) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut comando = std::process::Command::new("cmd");
        comando
            .args(["/C", &ajudante.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW);
        for (nome, valor) in variaveis {
            comando.env(nome, valor);
        }
        comando
            .spawn()
            .map(|_| ())
            .map_err(|_| "Não consegui iniciar a troca; nada foi trocado. Tente de novo.".to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = (ajudante, variaveis);
        Err("Atualização só no Windows.".to_string())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn escolhe_maior_versao_oficial_asset_exato_host_fixo() {
        let dados = json!([
            {"tag_name": "v9.9.9.9", "draft": true, "assets": [
                {"name": "ModoFoco.exe", "browser_download_url": "https://github.com/developer-freitas/Modo-Foco/releases/download/v9.9.9.9/ModoFoco.exe"}
            ]},
            {"tag_name": "v9.9.9.8", "prerelease": true, "assets": [
                {"name": "ModoFoco.exe", "browser_download_url": "https://github.com/developer-freitas/Modo-Foco/releases/download/v9.9.9.8/ModoFoco.exe"}
            ]},
            {"tag_name": "v2.1.0.0", "draft": false, "prerelease": false, "assets": [
                {"name": "outro.exe", "browser_download_url": "https://github.com/developer-freitas/Modo-Foco/releases/download/v2.1.0.0/outro.exe"},
                {"name": "ModoFoco.exe", "browser_download_url": "https://exemplo.com/ModoFoco.exe"},
                {"name": "ModoFoco.exe.sha256", "browser_download_url": "https://github.com/developer-freitas/Modo-Foco/releases/download/v2.1.0.0/ModoFoco.exe.sha256"}
            ]},
            {"tag_name": "v2.0.0.3", "assets": [
                {"name": "ModoFoco.exe", "browser_download_url": "https://github.com/developer-freitas/Modo-Foco/releases/download/v2.0.0.3/ModoFoco.exe"}
            ]}
        ]);
        // 2.1.0.0 sem exe confiável e 2.0.0.3 sem SHA: nenhuma
        // completa, nenhuma oferecida (não bloqueia para sempre).
        assert!(melhor_release(&dados).is_none());
    }

    #[test]
    fn sha_esperado_parseia_e_recusa_lixo() {
        let sha = "a".repeat(64);
        assert_eq!(sha_esperado(&format!("{sha}  ModoFoco.exe\n")).as_deref(), Some(sha.as_str()));
        assert!(sha_esperado("curto").is_none());
        assert!(sha_esperado(&"g".repeat(64)).is_none());
        assert!(url_confiavel("https://github.com/developer-freitas/Modo-Foco/releases/download/v2.1.0.0/ModoFoco.exe"));
        assert!(!url_confiavel("https://github.com/outro/Modo-Foco/releases/download/v1/ModoFoco.exe"));
    }
    #[test]
    fn release_incompleta_nao_esconde_completa_mais_velha() {
        let dados = json!([
            {"tag_name": "v2.2.0.0", "assets": [
                {"name": "ModoFoco.exe", "browser_download_url": "https://github.com/developer-freitas/Modo-Foco/releases/download/v2.2.0.0/ModoFoco.exe"}
            ]},
            {"tag_name": "v2.1.0.0", "assets": [
                {"name": "ModoFoco.exe", "browser_download_url": "https://github.com/developer-freitas/Modo-Foco/releases/download/v2.1.0.0/ModoFoco.exe"},
                {"name": "ModoFoco.exe.sha256", "browser_download_url": "https://github.com/developer-freitas/Modo-Foco/releases/download/v2.1.0.0/ModoFoco.exe.sha256"}
            ]}
        ]);
        let melhor = melhor_release(&dados).unwrap();
        assert_eq!(melhor.versao, "2.1.0.0");
        assert!(melhor.url_exe.is_some() && melhor.url_sha256.is_some());
    }

    #[test]
    fn ajudante_espera_com_teto_e_nome_do_processo() {
        for script in [script_atualizacao(), script_remocao()] {
            // Nome real do executável (renomeado inclusive) +
            // pid: pid reusado por outro processo não prende nem
            // libera a troca, e o teto de 120 tentativas aborta.
            assert!(script.contains("IMAGENAME eq %MF_NOME%"), "{script}");
            assert!(script.contains("MF_TENTATIVAS"), "{script}");
            assert!(script.contains("GEQ 120"), "{script}");
        }
        assert_eq!(nome_exe(Path::new("C:\\Apps\\ModoFoco.exe")), "ModoFoco.exe");
        assert_eq!(nome_exe(Path::new("C:\\Apps\\renomeado.exe")), "renomeado.exe");
    }

    #[test]
    fn plano_b_nao_trunca_tag_de_pre_release() {
        let html = |tag: &str| {
            format!("<a href=\"/developer-freitas/Modo-Foco/releases/tag/v{tag}\">x</a>")
        };
        assert_eq!(versao_tag_plano_b(&html("2.1.0.0")).as_deref(), Some("2.1.0.0"));
        assert!(
            versao_tag_plano_b(&html("2.1.0.0-beta")).is_none(),
            "pré-release não vira oficial truncada"
        );
        assert!(versao_tag_plano_b(&html("2.1.0.0-rc1")).is_none());
        assert!(versao_tag_valida("2.1.0.0"));
        assert!(!versao_tag_valida("2.1.0.0-beta"));
        assert!(!versao_tag_valida("2..1"));
        assert!(!versao_tag_valida(""));
        // Na API também: tag com sufixo não entra mesmo sem
        // marcar prerelease.
        let dados = json!([
            {"tag_name": "v2.2.0.0-beta", "draft": false, "prerelease": false, "assets": [
                {"name": "ModoFoco.exe", "browser_download_url": "https://github.com/developer-freitas/Modo-Foco/releases/download/v2.2.0.0-beta/ModoFoco.exe"},
                {"name": "ModoFoco.exe.sha256", "browser_download_url": "https://github.com/developer-freitas/Modo-Foco/releases/download/v2.2.0.0-beta/ModoFoco.exe.sha256"}
            ]}
        ]);
        assert!(melhor_release(&dados).is_none());
    }

}
