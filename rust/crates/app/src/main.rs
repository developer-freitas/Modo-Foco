//! Modo Foco v2 — migração Python -> Rust. A tela é o front end Win32
//! nativo puro (`win_ui/`, GDI com duplo buffer, zero WebView2/React/tao/wry),
//! remontagem fiel da interface do Python v1.14.0.43 e ligado à ponte
//! real. Mesmos arquivos de dados do Python, em `%APPDATA%\ModoFoco`.
//!
//! Fora do Windows não há o que mostrar: o binário imprime um aviso e
//! sai. Núcleo, ponte e trabalhadora compilam (e testam) em qualquer
//! alvo; o comportamento de verdade é do Windows.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
mod atualizacao;
#[cfg_attr(not(windows), allow(dead_code))]
mod exibicao;
#[cfg_attr(not(windows), allow(dead_code))]
mod ponte;
#[cfg_attr(not(windows), allow(dead_code))]
mod textos;
#[cfg_attr(not(windows), allow(dead_code))]
mod trabalhador;
#[cfg_attr(not(windows), allow(dead_code))]
mod validacao;

#[cfg(windows)]
mod win_ui;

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
        win_ui::diagnostico("inicio", &format!("versao {}", textos::VERSAO));
        win_ui::instalar_registro_de_panico();
        if let Err(erro) = win_ui::executar() {
            win_ui::diagnostico("erro fatal", &erro);
            // Sem console (windows_subsystem): o erro vai para uma
            // caixinha simples, em português de usuário.
            win_ui::avisar_erro(&erro);
        }
    }
    #[cfg(not(windows))]
    {
        println!(
            "Modo Foco v{}: a interface Win32 só roda no Windows. Neste \
             sistema o binário é só um aviso; núcleo, ponte e trabalhadora \
             estão na crate para compilar e testar.",
            textos::VERSAO
        );
    }
}

#[cfg(windows)]
fn pasta_dados_provavel() -> Option<std::path::PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    modo_foco_core::storage::pasta_dados_usuario(Some(&appdata))
}
