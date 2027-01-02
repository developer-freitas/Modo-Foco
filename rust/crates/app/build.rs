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
    let b64 = raiz.join("../../../modo_foco.ico.b64");
    // O .b64 é a fonte do ícone: mudou ele, o build roda de novo
    // e o .ico é regenerado (antes, .ico existente congelava o
    // ícone velho para sempre).
    println!("cargo:rerun-if-changed={}", b64.display());
    if let Ok(texto) = std::fs::read_to_string(&b64) {
        let limpo: String = texto.chars().filter(|c| !c.is_whitespace()).collect();
        match base64_decodificar(&limpo) {
            Ok(bytes) => {
                let atual = std::fs::read(&ico).unwrap_or_default();
                if atual != bytes {
                    let _ = std::fs::create_dir_all(ico.parent().unwrap_or(&raiz));
                    // Temporário + rename: queda no meio não deixa
                    // .ico pela metade.
                    let temporario = ico.with_extension("ico.tmp");
                    if std::fs::write(&temporario, &bytes).is_ok()
                        && std::fs::rename(&temporario, &ico).is_err()
                    {
                        let _ = std::fs::remove_file(&temporario);
                    }
                }
            }
            Err(_) => {
                println!("cargo:warning=modo_foco.ico.b64 ilegivel; mantendo o icone atual");
            }
        }
    }
    let rc_base = raiz.join("resources").join("modo_foco.rc");
    println!("cargo:rerun-if-changed={}", rc_base.display());
    println!("cargo:rerun-if-env-changed=MODO_FOCO_VERSAO");
    // VERSIONINFO gerado com a versão real desta compilação
    // (MODO_FOCO_VERSAO do teste ou versão do pacote + .0).
    let versao = std::env::var("MODO_FOCO_VERSAO").unwrap_or_else(|_| {
        format!("{}.0", std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into()))
    });
    let mut partes = [0u32; 4];
    for (i, trecho) in versao.split('.').take(4).enumerate() {
        partes[i] = trecho.parse().unwrap_or(0);
    }
    let rc = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default()).join("modo_foco_gen.rc");
    let ico_rc = ico.display().to_string().replace('\\', "\\\\");
    let conteudo = format!(
        "1 ICON \"{ico_rc}\"\n1 VERSIONINFO\nFILEVERSION {a},{b},{c},{d}\nPRODUCTVERSION {a},{b},{c},{d}\nFILEOS 0x40004\nFILETYPE 0x1\n{{\n BLOCK \"StringFileInfo\"\n {{\n  BLOCK \"041604B0\"\n  {{\n   VALUE \"CompanyName\", \"Josué Gabriel Freitas da Silva\"\n   VALUE \"FileDescription\", \"Modo Foco\"\n   VALUE \"FileVersion\", \"{versao}\"\n   VALUE \"InternalName\", \"ModoFoco\"\n   VALUE \"OriginalFilename\", \"ModoFoco.exe\"\n   VALUE \"ProductName\", \"Modo Foco\"\n   VALUE \"ProductVersion\", \"{versao}\"\n  }}\n }}\n BLOCK \"VarFileInfo\"\n {{\n  VALUE \"Translation\", 0x0416, 1200\n }}\n}}\n",
        a = partes[0], b = partes[1], c = partes[2], d = partes[3]
    );
    let _ = std::fs::create_dir_all(rc.parent().unwrap_or(&raiz));
    if std::fs::write(&rc, conteudo).is_err() {
        println!("cargo:warning=nao consegui gerar o recurso com VERSIONINFO; seguindo sem icone embutido");
        return;
    }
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
        (nome.to_string(), vec!["--codepage=65001".to_string(), "-i".to_string(), rc.display().to_string(), "-o".to_string(), alvo.display().to_string(), "-O".to_string(), "coff".to_string()])
    } else {
        match rc_exe() {
            Some(caminho) => (
                caminho.display().to_string(),
                vec!["/c".to_string(), "65001".to_string(), "/fo".to_string(), alvo.display().to_string(), rc.display().to_string()],
            ),
            None => {
                // Fora do Windows (cargo-xwin): llvm-rc compila o
                // mesmo .rc. Sem ele, avisa e segue sem icone.
                match llvm_rc() {
                    Some(caminho) => (
                        caminho,
                        vec![
                            "/c".to_string(),
                            "65001".to_string(),
                            "/fo".to_string(),
                            alvo.display().to_string(),
                            rc.display().to_string(),
                        ],
                    ),
                    None => {
                        println!("cargo:warning=rc.exe/llvm-rc nao encontrado: icone nao embutido (o aplicativo carrega do arquivo)");
                        return;
                    }
                }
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

/// llvm-rc no PATH ou junto do cargo (~/.cargo/bin), para o
/// build cruzado com cargo-xwin embutir o icone igual ao Windows.
fn llvm_rc() -> Option<String> {
    let mut candidatos = vec![PathBuf::from("llvm-rc")];
    if let Some(home) = std::env::var_os("HOME") {
        candidatos.push(PathBuf::from(home).join(".cargo").join("bin").join("llvm-rc"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        candidatos.push(
            PathBuf::from(home).join(".cargo").join("bin").join("llvm-rc.exe"),
        );
    }
    candidatos.into_iter().find_map(|c| {
        Command::new(&c)
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success() || !o.stdout.is_empty() || !o.stderr.is_empty())
            .map(|_| c.display().to_string())
    })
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
