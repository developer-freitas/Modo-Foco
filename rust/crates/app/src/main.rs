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
        // Vigia do teto de CPU: espera o Modo Foco dono morrer e
        // desliga o teto do job órfão, sem matar aplicativo nenhum.
        let args: Vec<String> = std::env::args().collect();
        if args.get(1).map(String::as_str) == Some("--vigia-teto") {
            if let (Some(pid), Some(nome)) = (
                args.get(2).and_then(|v| v.parse::<u32>().ok()),
                args.get(3),
            ) {
                // Só o Modo Foco dono pode pedir: pid tem que ser
                // o processo pai e o nome do job tem que casar com
                // esse pid. Aplicativo limitado chamando o vigia
                // com pid 0 ou nome arbitrário não desliga o
                // próprio teto.
                let pai_pid = modo_foco_win::listar_processos()
                    .iter()
                    .find(|p| p.pid == std::process::id())
                    .map(|p| p.ppid)
                    .unwrap_or(0);
                // Hora de criação do dono passada no spawn: pid
                // reusado antes de o vigia abrir conta como dono
                // morto, sem esperar o estranho nem limpar teto
                // alheio. Argumento torto não limpa nada.
                if let Some(criado_em) = criado_vigia(args.get(4).map(String::as_str)) {
                    if vigia_teto_valido(pid, nome, pai_pid)
                        && modo_foco_win::esperar_processo_criado(pid, criado_em)
                    {
                        modo_foco_win::limpar_teto_orfao(nome);
                    }
                }
            }
            return;
        }
        // Instância única igual ao Python: segunda abertura acorda a
        // primeira (arquivo mostrar-janela.txt) e sai em silêncio.
        let Some(_instancia) = modo_foco_win::instancia_unica() else {
            // A primeira instância pode estar com os dados na
            // pasta do usuário ou na pasta do aplicativo
            // (fallback): escreve o sinal nas duas candidatas,
            // para não acordar ninguém na pasta errada.
            let pasta_app = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|p| p.to_path_buf()));
            for pasta in pastas_mostrar_janela(pasta_dados_provavel(), pasta_app) {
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


/// Vigia do teto válido: pid do processo pai (o Modo Foco que
/// criou o job), nunca 0, e nome do job casando com esse pid
/// (`Local\ModoFocoLimiteCpu-{pid}-{sequência}`).
fn vigia_teto_valido(pid: u32, nome: &str, pai_pid: u32) -> bool {
    if pid == 0 || pai_pid == 0 || pid != pai_pid {
        return false;
    }
    let prefixo = format!("Local\\ModoFocoLimiteCpu-{pid}-");
    match nome.strip_prefix(&prefixo) {
        Some(sequencia) => {
            !sequencia.is_empty() && sequencia.bytes().all(|b| b.is_ascii_digit())
        }
        None => false,
    }
}

/// Hora de criação do dono vinda do spawn do vigia: ausente
/// (chamada antiga) ou 0 (ilegível na origem) vira `None` e a
/// espera é só pelo pid; texto torto recusa (`None` externo),
/// para não limpar teto com argumento adulterado.
fn criado_vigia(argumento: Option<&str>) -> Option<Option<u64>> {
    match argumento {
        None => Some(None),
        Some(texto) => match texto.parse::<u64>() {
            Ok(0) => Some(None),
            Ok(criado) => Some(Some(criado)),
            Err(_) => None,
        },
    }
}

/// Pastas candidatas do sinal mostrar-janela: dados do usuário
/// e pasta do aplicativo, sem repetir.
fn pastas_mostrar_janela(
    pasta_dados: Option<std::path::PathBuf>,
    pasta_app: Option<std::path::PathBuf>,
) -> Vec<std::path::PathBuf> {
    let mut pastas: Vec<std::path::PathBuf> = Vec::new();
    for pasta in [pasta_dados, pasta_app].into_iter().flatten() {
        if !pastas.contains(&pasta) {
            pastas.push(pasta);
        }
    }
    pastas
}

#[cfg(test)]
mod testes_main {
    use super::*;

    #[test]
    fn vigia_teto_so_do_pai_com_nome_casando() {
        assert!(vigia_teto_valido(
            1234,
            "Local\\ModoFocoLimiteCpu-1234-2",
            1234
        ));
        assert!(!vigia_teto_valido(0, "Local\\ModoFocoLimiteCpu-0-2", 0));
        assert!(
            !vigia_teto_valido(1234, "Local\\ModoFocoLimiteCpu-1234-2", 999),
            "quem chamou não é o dono do job"
        );
        assert!(
            !vigia_teto_valido(999, "Local\\ModoFocoLimiteCpu-1234-2", 999),
            "nome arbitrário de outro pid não desliga teto alheio"
        );
        assert!(!vigia_teto_valido(1234, "qualquer-nome", 1234));
        assert!(!vigia_teto_valido(
            1234,
            "Local\\ModoFocoLimiteCpu-1234-x",
            1234
        ));
    }

    #[test]
    fn vigia_criado_do_spawn_parseia_sem_adulterar() {
        assert_eq!(criado_vigia(None), Some(None));
        assert_eq!(criado_vigia(Some("0")), Some(None));
        assert_eq!(criado_vigia(Some("133500000000000000")), Some(Some(133500000000000000)));
        assert_eq!(criado_vigia(Some("abc")), None);
        assert_eq!(criado_vigia(Some("-1")), None);
    }

    #[test]
    fn mostrar_janela_nas_duas_pastas_candidatas() {
        let dados = std::path::PathBuf::from("C:\\Users\\x\\AppData\\Roaming\\ModoFoco");
        let app = std::path::PathBuf::from("C:\\Apps\\ModoFoco");
        assert_eq!(
            pastas_mostrar_janela(Some(dados.clone()), Some(app.clone())),
            vec![dados.clone(), app.clone()]
        );
        assert_eq!(
            pastas_mostrar_janela(Some(dados.clone()), Some(dados.clone())),
            vec![dados]
        );
        assert_eq!(pastas_mostrar_janela(None, Some(app.clone())), vec![app]);
        assert!(pastas_mostrar_janela(None, None).is_empty());
    }
}
