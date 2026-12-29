//! Embute o ícone do Modo Foco no executável (janela, barra de tarefas,
//! atalho). Gera o `.ico` a partir do `modo_foco.ico.b64` da raiz quando
//! o arquivo ainda não existe (ele não fica versionado).
//!
//! Compilador de recursos: `windres` (toolchain gnu) ou `rc.exe` do
//! Windows SDK (toolchain msvc). Sem nenhum dos dois, avisa e segue: o
//! aplicativo carrega o mesmo ícone do arquivo em tempo de execução.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ico = raiz.join("resources").join("modo_foco.ico");
    if !ico.exists() {
        if let Ok(texto) = std::fs::read_to_string(raiz.join("../../../modo_foco.ico.b64")) {
            let limpo: String = texto.chars().filter(|c| !c.is_whitespace()).collect();
            if let Ok(bytes) = base64_decodificar(&limpo) {
                let _ = std::fs::create_dir_all(ico.parent().unwrap_or(&raiz));
                let _ = std::fs::write(&ico, bytes);
            }
        }
    }
    let rc = raiz.join("resources").join("modo_foco.rc");
    println!("cargo:rerun-if-changed={}", rc.display());
    println!("cargo:rerun-if-changed={}", ico.display());
    // O windres/rc.exe e achado pelo PATH: se o PATH mudar, tenta de novo.
    for var in ["PATH", "Path"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    if !ico.exists() || !rc.exists() {
        println!("cargo:warning=icone ausente: o executavel sai sem icone embutido");
        return;
    }
    let alvo = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default()).join("modo_foco.res");
    let gnu = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default() == "gnu";
    let (programa, argumentos) = if gnu {
        let nome = if std::env::var("TARGET").unwrap_or_default().contains("aarch64") {
            "aarch64-w64-mingw32-windres"
        } else if std::env::var("TARGET").unwrap_or_default().contains("i686") {
            "i686-w64-mingw32-windres"
        } else {
            "x86_64-w64-mingw32-windres"
        };
        (nome.to_string(), vec!["-i".to_string(), rc.display().to_string(), "-o".to_string(), alvo.display().to_string(), "-O".to_string(), "coff".to_string()])
    } else {
        match rc_exe() {
            Some(caminho) => (
                caminho.display().to_string(),
                vec!["/fo".to_string(), alvo.display().to_string(), rc.display().to_string()],
            ),
            None => {
                println!("cargo:warning=rc.exe do Windows SDK nao encontrado: icone nao embutido (o aplicativo carrega do arquivo)");
                return;
            }
        }
    };
    let ok = Command::new(&programa).args(&argumentos).status().map(|s| s.success()).unwrap_or(false);
    if ok {
        println!("cargo:rustc-link-arg-bins={}", alvo.display());
    } else {
        println!("cargo:warning=falhou ao compilar o recurso do icone ({programa}); seguindo sem icone embutido");
    }
}

/// rc.exe do Windows SDK mais novo (x64 ou arm64), pelo registro ou pelas
/// pastas padrão.
fn rc_exe() -> Option<PathBuf> {
    let mut raizes: Vec<PathBuf> = Vec::new();
    if let Ok(saida) = Command::new("reg")
        .args(["query", r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows Kits\Installed Roots", "/v", "KitsRoot10"])
        .output()
    {
        let texto = String::from_utf8_lossy(&saida.stdout);
        if let Some(linha) = texto.lines().find(|l| l.contains("KitsRoot10")) {
            if let Some(caminho) = linha.split_whitespace().last() {
                raizes.push(PathBuf::from(caminho));
            }
        }
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(p) = std::env::var(var) {
            raizes.push(Path::new(&p).join("Windows Kits").join("10"));
        }
    }
    for raiz in raizes {
        let bin = raiz.join("bin");
        let Ok(entradas) = std::fs::read_dir(&bin) else { continue };
        let mut versoes: Vec<PathBuf> = entradas.filter_map(|e| e.ok().map(|e| e.path())).collect();
        versoes.sort();
        for versao in versoes.iter().rev() {
            for arquitetura in ["x64", "arm64"] {
                let candidato = versao.join(arquitetura).join("rc.exe");
                if candidato.exists() {
                    return Some(candidato);
                }
            }
        }
    }
    None
}

/// Base64 puro (sem dependência): o arquivo do repositório é texto simples.
fn base64_decodificar(texto: &str) -> Result<Vec<u8>, String> {
    const ALFABETO: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut saida = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for c in texto.bytes() {
        if c == b'=' {
            break;
        }
        let valor = ALFABETO.iter().position(|a| *a == c).ok_or("caractere fora do base64")? as u32;
        buffer = (buffer << 6) | valor;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            saida.push((buffer >> bits) as u8);
        }
    }
    Ok(saida)
}
