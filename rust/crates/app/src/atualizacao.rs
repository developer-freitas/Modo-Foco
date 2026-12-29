//! Atualização com permissão, igual ao Python: confere as releases do
//! GitHub (todas, pela maior versão), pergunta antes, baixa, troca o
//! executável por ajudante depois que o aplicativo fecha e reabre.
//! Perfis e configurações nunca são tocados.
//!
//! Diferença deliberada do binário único Rust: prefere o asset `.exe`
//! direto (não há descompactador embutido); se só houver `.zip`,
//! avisa para baixar pelo site em vez de fingir que atualizou.

use std::path::{Path, PathBuf};

use modo_foco_core::version::version_parts;
use serde_json::Value;

const API_RELEASES: &str =
    "https://api.github.com/repos/developer-freitas/Modo-Foco/releases?per_page=20";
const LIMITE_API_BYTES: usize = 2 * 1024 * 1024;
const LIMITE_EXE_BYTES: usize = 200 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct AtualizacaoDisponivel {
    pub versao: String,
    pub url_exe: Option<String>,
    #[allow(dead_code)] // guardado para aviso honesto quando só há zip
    pub url_zip: Option<String>,
}

/// Confere a maior versão publicada. `None` sem rede, sem release ou
/// resposta fora do padrão (conferir nunca derruba o aplicativo).
pub fn conferir() -> Option<AtualizacaoDisponivel> {
    if let Some(bytes) = modo_foco_win::baixar_https(API_RELEASES, LIMITE_API_BYTES) {
        if let Ok(texto) = String::from_utf8(bytes) {
            if let Ok(dados) = serde_json::from_str::<Value>(&texto) {
                if let Some(melhor) = melhor_release(&dados) {
                    return Some(melhor);
                }
            }
        }
    }
    // Plano B igual ao Python: página da última release (o
    // redirecionamento leva à tag) e download direto pelo nome.
    let bytes = modo_foco_win::baixar_https(
        "https://github.com/developer-freitas/Modo-Foco/releases/latest",
        LIMITE_API_BYTES,
    )?;
    let texto = String::from_utf8_lossy(&bytes);
    let inicio = texto.find("/releases/tag/v")? + "/releases/tag/v".len();
    let versao: String = texto[inicio..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if version_parts(&versao).is_empty() {
        return None;
    }
    Some(AtualizacaoDisponivel {
        url_exe: Some(format!(
            "https://github.com/developer-freitas/Modo-Foco/releases/download/v{versao}/ModoFoco.exe"
        )),
        url_zip: Some(format!(
            "https://github.com/developer-freitas/Modo-Foco/releases/download/v{versao}/ModoFoco.zip"
        )),
        versao,
    })
}

/// Escolhe a release de maior versão (não só a `latest`, igual ao
/// Python) e os assets .exe/.zip dela.
pub(crate) fn melhor_release(dados: &Value) -> Option<AtualizacaoDisponivel> {
    let releases = dados.as_array()?;
    let mut melhor: Option<AtualizacaoDisponivel> = None;
    for release in releases {
        let tag = release.get("tag_name").and_then(|v| v.as_str())?;
        let versao = tag.trim_start_matches('v').to_string();
        if version_parts(&versao).is_empty() {
            continue;
        }
        let mut url_exe = None;
        let mut url_zip = None;
        if let Some(assets) = release.get("assets").and_then(|v| v.as_array()) {
            for asset in assets {
                let nome = asset
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let url = asset
                    .get("browser_download_url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if nome.ends_with(".exe") && url_exe.is_none() {
                    url_exe = url;
                } else if nome.ends_with(".zip") && url_zip.is_none() {
                    url_zip = url;
                }
            }
        }
        let candidata = AtualizacaoDisponivel {
            versao,
            url_exe,
            url_zip,
        };
        let troca = match &melhor {
            None => true,
            Some(atual) => {
                version_parts(&candidata.versao) > version_parts(&atual.versao)
            }
        };
        if troca {
            melhor = Some(candidata);
        }
    }
    melhor
}

/// Baixa o executável novo e agenda a troca: ajudante .bat espera este
/// processo fechar, copia por cima, remove `_internal` antigo se
/// existir e reabre. Quem chama fecha o aplicativo em seguida.
pub fn baixar_e_trocar(disponivel: &AtualizacaoDisponivel) -> Result<(), String> {
    let Some(url) = &disponivel.url_exe else {
        return Err(
            "Esta versão só tem arquivo .zip. Baixe pelo site do Modo Foco, \
             na aba Novidades tem o link."
                .to_string(),
        );
    };
    let bytes = modo_foco_win::baixar_https(url, LIMITE_EXE_BYTES)
        .ok_or_else(|| "Não consegui baixar a atualização. Confira a internet.".to_string())?;
    if bytes.len() < 1024 * 1024 || &bytes[..2] != b"MZ" {
        return Err("O arquivo baixado não parece o Modo Foco; nada foi trocado.".to_string());
    }
    let exe_atual = std::env::current_exe()
        .map_err(|_| "Não achei o executável atual.".to_string())?;
    let pasta = exe_atual
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let temporario = std::env::temp_dir().join(format!(
        "ModoFoco-novo-{}.exe",
        disponivel.versao.replace('.', "-")
    ));
    std::fs::write(&temporario, &bytes)
        .map_err(|_| "Não consegui guardar o arquivo baixado.".to_string())?;
    let ajudante = std::env::temp_dir().join("modo-foco-atualizar.bat");
    let script = format!(
        "@echo off\r\n\
         :espera\r\n\
         tasklist /FI \"PID eq {pid}\" 2>nul | find \"{pid}\" >nul\r\n\
         if not errorlevel 1 (timeout /t 1 /nobreak >nul & goto espera)\r\n\
         copy /Y \"{novo}\" \"{atual}\" >nul\r\n\
         if exist \"{pasta}\\_internal\" rmdir /S /Q \"{pasta}\\_internal\"\r\n\
         del \"{novo}\" >nul 2>nul\r\n\
         start \"\" \"{atual}\"\r\n\
         del \"%~f0\" >nul 2>nul\r\n",
        pid = std::process::id(),
        novo = temporario.display(),
        atual = exe_atual.display(),
        pasta = pasta.display(),
    );
    std::fs::write(&ajudante, script)
        .map_err(|_| "Não consegui preparar a troca do executável.".to_string())?;
    lancar_ajudante(&ajudante)
}

/// Agenda a remoção do executável conhecido depois de fechar
/// (desinstalar): ajudante espera, manda para a Lixeira via PowerShell
/// e se apaga. Só executável conhecido chega aqui.
pub fn agendar_remocao_executavel(alvo: &Path) -> bool {
    let ajudante = std::env::temp_dir().join("modo-foco-desinstalar.bat");
    let script = format!(
        "@echo off\r\n\
         :espera\r\n\
         tasklist /FI \"PID eq {pid}\" 2>nul | find \"{pid}\" >nul\r\n\
         if not errorlevel 1 (timeout /t 1 /nobreak >nul & goto espera)\r\n\
         powershell -NoProfile -NonInteractive -Command \"$env:MF_ALVO='{alvo}'; \
         Add-Type -AssemblyName Microsoft.VisualBasic; \
         [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($env:MF_ALVO, \
         'OnlyErrorDialogs', 'SendToRecycleBin')\" >nul 2>nul\r\n\
         del \"%~f0\" >nul 2>nul\r\n",
        pid = std::process::id(),
        alvo = alvo.display(),
    );
    if std::fs::write(&ajudante, script).is_err() {
        return false;
    }
    lancar_ajudante(&ajudante).is_ok()
}

fn lancar_ajudante(ajudante: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", &ajudante.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|_| "Não consegui iniciar a troca do executável.".to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = ajudante;
        Err("Atualização só no Windows.".to_string())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn escolhe_maior_versao_e_prefere_exe() {
        let dados = json!([
            {"tag_name": "v1.14.0.43", "assets": [
                {"name": "ModoFoco.zip", "browser_download_url": "https://x/z.zip"},
                {"name": "ModoFoco.exe", "browser_download_url": "https://x/a.exe"}
            ]},
            {"tag_name": "v2.0.0.1", "assets": [
                {"name": "ModoFoco.exe", "browser_download_url": "https://x/b.exe"}
            ]}
        ]);
        let melhor = melhor_release(&dados).unwrap();
        assert_eq!(melhor.versao, "2.0.0.1");
        assert_eq!(melhor.url_exe.as_deref(), Some("https://x/b.exe"));
    }
}
