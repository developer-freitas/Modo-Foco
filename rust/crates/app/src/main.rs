//! Modo Foco v2 — migração Python -> Rust. A tela é o front end React
//! embutido, servido pelo host WebView2 (`web_host.rs`, tao + wry) e
//! ligado à ponte real; a janela Win32 antiga (`win_ui`) continua no
//! código, sem ser a que abre. Mesmos arquivos de dados do Python
//! v1.14, em `%APPDATA%\ModoFoco`.
//!
//! Fora do Windows não há o que mostrar: o binário imprime um aviso e
//! sai. Núcleo, ponte e trabalhadora compilam (e testam) em qualquer
//! alvo; o comportamento de verdade é do Windows.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
mod atualizacao;
#[cfg_attr(not(windows), allow(dead_code))]
mod ponte;
#[cfg_attr(not(windows), allow(dead_code))]
mod textos;
#[cfg_attr(not(windows), allow(dead_code))]
mod trabalhador;
#[cfg_attr(not(windows), allow(dead_code))]
mod validacao;

// Janela antiga: fica no código (diálogos e confirmações dela são
// reusados pelo host), mas quem abre é o web_host.
#[cfg(windows)]
#[allow(dead_code)]
mod win_ui;

#[cfg(windows)]
mod web_host;

fn main() {
    #[cfg(windows)]
    {
        // Instância única igual ao Python: segunda abertura acorda a
        // primeira (arquivo mostrar-janela.txt) e sai em silêncio.
        let Some(_instancia) = modo_foco_win::instancia_unica() else {
            if let Some(pasta) = pasta_dados_provavel() {
                let _ = std::fs::create_dir_all(&pasta);
                let _ = std::fs::write(pasta.join("mostrar-janela.txt"), "mostrar");
            }
            return;
        };
        if let Err(erro) = web_host::executar() {
            // Sem console (windows_subsystem): o erro vai para uma
            // caixinha simples, em português de usuário.
            win_ui::avisar_erro(&erro);
        }
    }
    #[cfg(not(windows))]
    {
        println!(
            "Modo Foco v{}: a interface é WebView2 e só roda no \
             Windows. Neste sistema o binário é só um aviso; núcleo, \
             ponte e trabalhadora estão na crate para compilar e testar.",
            textos::VERSAO
        );
    }
}

#[cfg(windows)]
fn pasta_dados_provavel() -> Option<std::path::PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    modo_foco_core::storage::pasta_dados_usuario(Some(&appdata))
}
