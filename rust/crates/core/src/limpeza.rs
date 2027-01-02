//! Limpeza de fundo durante o foco: tudo que come RAM e não é
//! necessário ao perfil sai, sem tocar em serviço, parte interna
//! do Windows, antivírus, licença ou desconhecido.
use crate::catalog::{is_closeable_name, is_nao_oferecer, nao_fecha};
use crate::identidade::identidade_forte;
use crate::types::IdentidadeProcesso;
use crate::data::FUNDO_OPCIONAL;
use crate::valve::chave_desistido;
use crate::types::Processo;
use crate::webview::webview_groups;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct AlvoLimpeza {
    pub lower: String,
    pub pids: Vec<u32>,
    pub identidades: Vec<IdentidadeProcesso>,
    pub memoria_mb: f64,
    pub motivo: &'static str,
}

pub fn fundo_opcional(lower: &str) -> bool {
    FUNDO_OPCIONAL.contains(&lower)
}

/// Decide quem sai na vigilância do foco.
///
/// - Superfície opcional do Windows (Widgets, feed, Game Assist,
///   coautoria, Cross Device, Ferramenta de Captura) fora do perfil:
///   fecha sempre, sem depender da opção de RAM.
/// - Aplicativo conhecido fora do perfil que voltou: fecha quando
///   passa da memória escolhida pelo usuário (0 = não fecha de novo,
///   para não perder trabalho de quem abriu no meio do foco).
/// - WebView2 órfão: fecha sempre. WebView2 com dono fora do
///   perfil: fecha junto. WebView2 do perfil (ex.: WhatsApp) fica,
///   só a árvore dele. WebView2 de dono incerto ou do Windows nem
///   aparece aqui: na dúvida, não fecha.
/// - Quem renasceu demais e a válvula desistiu: fica.
pub fn alvos_limpeza_fundo(
    processos: &[Processo],
    permitidos: &BTreeSet<String>,
    limite_ram_mb: f64,
    desistidos: &BTreeSet<String>,
    marcados_identificados: &BTreeSet<String>,
) -> Vec<AlvoLimpeza> {
    alvos_limpeza_fundo_com_pai(
        processos, permitidos, limite_ram_mb, desistidos, marcados_identificados, 0, None)
}
/// Igual a [`alvos_limpeza_fundo`], protegendo quem abriu o
/// Modo Foco pela identidade capturada: a vigilância não fecha
/// o pai fora do perfil, e pid reusado por estranho não ganha
/// essa proteção. WebView2 cujo dono é o pai também fica.
pub fn alvos_limpeza_fundo_com_pai(
    processos: &[Processo],
    permitidos: &BTreeSet<String>,
    limite_ram_mb: f64,
    desistidos: &BTreeSet<String>,
    marcados_identificados: &BTreeSet<String>,
    pai_pid: u32,
    pai_identidade: Option<&IdentidadeProcesso>,
) -> Vec<AlvoLimpeza> {
    let mut por_nome: BTreeMap<String, AlvoLimpeza> = BTreeMap::new();
    for processo in processos {
        let lower = &processo.lower;
        // Conhecido/aviso forte e identificado marcado para fechar
        // fecham igual (agressivo); protegido/renascente nunca.
        // Identidade forte sempre: serviço/sessão 0/sistema/pasta
        // do Windows não fecha como aplicativo de usuário.
        let autorizado = is_closeable_name(lower)
            || (marcados_identificados.contains(lower)
                && !nao_fecha(lower)
                && !is_nao_oferecer(lower));
        if !autorizado || permitidos.contains(lower) || !identidade_forte(processo) {
            continue;
        }
        if crate::catalog::e_o_pai(processo, pai_pid, pai_identidade) {
            continue;
        }
        if desistidos.contains(&chave_desistido(lower)) {
            continue;
        }
        let alvo = por_nome.entry(lower.clone()).or_insert_with(|| AlvoLimpeza {
            lower: lower.clone(),
            pids: Vec::new(),
            identidades: Vec::new(),
            memoria_mb: 0.0,
            motivo: if fundo_opcional(lower) {
                "fundo opcional fora do perfil"
            } else {
                "voltou fora do perfil acima da memória escolhida"
            },
        });
        alvo.pids.push(processo.pid);
        alvo.identidades.push(processo.identidade());
        alvo.memoria_mb += processo.memory as f64 / (1024.0 * 1024.0);
    }
    let mut alvos: Vec<AlvoLimpeza> = por_nome
        .into_values()
        .filter(|alvo| {
            fundo_opcional(&alvo.lower)
                || (limite_ram_mb > 0.0 && alvo.memoria_mb > limite_ram_mb)
        })
        .collect();
    let donos_que_fecham: BTreeSet<String> = alvos.iter().map(|a| a.lower.clone()).collect();
    for grupo in webview_groups(processos) {
        if permitidos.contains(&grupo.lower) {
            continue;
        }
        // WebView2 do pai (parentesco conferido na foto): fica
        // com ele, mesmo fora do perfil.
        let do_pai = grupo.parents.iter().enumerate().any(|(i, pai)| {
            *pai == pai_pid
                && pai_pid != 0
                && match (pai_identidade, grupo.parents_criados.get(i).copied().flatten()) {
                    (Some(identidade), Some(criado)) => {
                        identidade.criado_em == Some(criado)
                            && identidade.lower == grupo.owner
                    }
                    (None, _) => true,
                    _ => false,
                }
        });
        if do_pai {
            continue;
        }
        // Dono no perfil mantém o WebView2 dele, mesmo órfão:
        // fechar a árvore órfã do aplicativo permitido quebra o
        // que a pessoa mandou ficar.
        if permitidos.contains(&grupo.owner) {
            continue;
        }
        // Dono vivo que não vai fechar: WebView2 dele não fecha
        // sozinho, senão o aplicativo quebra ou recria em ciclo.
        // Só sai órfão ou junto com o dono.
        if !grupo.orphan && !donos_que_fecham.contains(&grupo.owner) {
            continue;
        }
        if desistidos.contains(&chave_desistido(&grupo.lower))
            || desistidos.contains(&chave_desistido(&grupo.owner))
        {
            continue;
        }
        alvos.push(AlvoLimpeza {
            lower: grupo.lower.clone(),
            pids: grupo.pids.clone(),
            identidades: grupo.identidades.clone(),
            memoria_mb: grupo.memory as f64 / (1024.0 * 1024.0),
            motivo: if grupo.orphan {
                "WebView2 sem aplicativo principal"
            } else {
                "WebView2 de aplicativo fora do perfil"
            },
        });
    }
    alvos.sort_by(|a, b| b.memoria_mb.partial_cmp(&a.memoria_mb).unwrap_or(std::cmp::Ordering::Equal));
    alvos
}

#[cfg(test)]
mod tests {
    use super::*;
    fn proc(pid: u32, parent: u32, name: &str, mb: u64) -> Processo {
        let mut p = Processo::de_usuario(pid, parent, name);
        p.memory = mb * 1024 * 1024;
        p
    }
    #[test]
    fn opcional_e_orfao_fecham_sem_opcao_de_ram() {
        let mut orfao = proc(30, 999, "msedgewebview2.exe", 300);
        orfao.path = "C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application\\1\\msedgewebview2.exe".into();
        orfao.command_line = "--webview-exe-name=discord.exe --user-data-dir=C:\\x\\discord".into();
        let processos = vec![
            proc(10, 0, "widgetboard.exe", 80),
            proc(11, 0, "edgegameassist.exe", 60),
            proc(12, 0, "chrome.exe", 900),
            proc(13, 0, "explorer.exe", 300),
            proc(14, 0, "desconhecido.exe", 900),
            orfao,
        ];
        let alvos = alvos_limpeza_fundo(&processos, &BTreeSet::new(), 0.0, &BTreeSet::new(), &BTreeSet::new());
        let nomes: Vec<&str> = alvos.iter().map(|a| a.lower.as_str()).collect();
        assert!(nomes.contains(&"widgetboard.exe"));
        assert!(nomes.contains(&"edgegameassist.exe"));
        assert!(nomes.contains(&"webview2-orfa:discord.exe"));
        assert!(!nomes.contains(&"chrome.exe"));
        assert!(!nomes.contains(&"explorer.exe"));
        assert!(!nomes.contains(&"desconhecido.exe"));
    }
    #[test]
    fn webview_do_perfil_fica_e_fora_do_perfil_sai() {
        let mut whats = proc(20, 10, "msedgewebview2.exe", 200);
        whats.command_line = "--webview-exe-name=whatsapp.root.exe".into();
        let mut teams = proc(21, 11, "msedgewebview2.exe", 200);
        teams.command_line = "--webview-exe-name=ms-teams.exe".into();
        let processos = vec![
            proc(10, 0, "whatsapp.root.exe", 50),
            proc(11, 0, "ms-teams.exe", 50),
            whats,
            teams,
        ];
        let permitidos: BTreeSet<String> = ["whatsapp.root.exe".to_string()].into_iter().collect();
        let alvos = alvos_limpeza_fundo(&processos, &permitidos, 0.0, &BTreeSet::new(), &BTreeSet::new());
        let nomes: Vec<&str> = alvos.iter().map(|a| a.lower.as_str()).collect();
        assert!(!nomes.contains(&"webview2:whatsapp.root.exe"));
        // Teams vivo fora do perfil, mas sem fechar de novo nesta
        // configuração: o WebView2 dele não fecha sozinho.
        assert!(!nomes.contains(&"webview2:ms-teams.exe"));
        // Com memória escolhida abaixo do dono, dono e WebView2
        // fecham juntos.
        let alvos = alvos_limpeza_fundo(&processos, &permitidos, 10.0, &BTreeSet::new(), &BTreeSet::new());
        let nomes: Vec<&str> = alvos.iter().map(|a| a.lower.as_str()).collect();
        assert!(nomes.contains(&"ms-teams.exe"));
        assert!(nomes.contains(&"webview2:ms-teams.exe"));
        assert!(!nomes.contains(&"webview2:whatsapp.root.exe"));
    }
    #[test]
    fn aviso_forte_e_identificado_marcado_fecham_servico_nao() {
        // Decisão do dono: fechar continua agressivo, inclusive
        // aviso forte que abrir durante o foco e identificado
        // marcado. Serviço/sessão 0 com o mesmo nome, não.
        let mut postgres_servico = proc(20, 0, "postgres.exe", 100);
        postgres_servico.servico = Some(true);
        postgres_servico.session = Some(0);
        let processos = vec![
            proc(10, 0, "postgres.exe", 100),
            proc(11, 0, "acs.exe", 100),
            proc(12, 0, "outro-jogo.exe", 100),
            postgres_servico,
        ];
        let marcados: BTreeSet<String> = ["acs.exe".to_string()].into_iter().collect();
        let alvos = alvos_limpeza_fundo(&processos, &BTreeSet::new(), 1.0, &BTreeSet::new(), &marcados);
        let nomes: Vec<&str> = alvos.iter().map(|a| a.lower.as_str()).collect();
        assert!(nomes.contains(&"postgres.exe"), "{nomes:?}");
        assert!(nomes.contains(&"acs.exe"), "{nomes:?}");
        assert!(!nomes.contains(&"outro-jogo.exe"), "não marcado não fecha");
        let postgres = alvos.iter().find(|a| a.lower == "postgres.exe").unwrap();
        assert_eq!(postgres.pids, [10], "só a cópia do usuário, não o serviço");
    }
    #[test]
    fn conhecido_que_voltou_respeita_memoria_escolhida() {
        let processos = vec![proc(10, 0, "chrome.exe", 900)];
        assert!(alvos_limpeza_fundo(&processos, &BTreeSet::new(), 0.0, &BTreeSet::new(), &BTreeSet::new()).is_empty());
        assert_eq!(alvos_limpeza_fundo(&processos, &BTreeSet::new(), 500.0, &BTreeSet::new(), &BTreeSet::new()).len(), 1);
    }
    #[test]
    fn vigilancia_nao_fecha_servico_de_launcher() {
        // Mesmo marcado como identificado e acima da memória,
        // serviço de launcher não sai na vigilância; a janela do
        // mesmo launcher fora do perfil sai.
        let processos = vec![
            proc(10, 0, "eabackgroundservice.exe", 900),
            proc(11, 0, "steamservice.exe", 900),
            proc(12, 0, "eadesktop.exe", 900),
        ];
        let marcados: BTreeSet<String> = ["eabackgroundservice.exe".to_string(),
            "steamservice.exe".to_string()].into_iter().collect();
        let alvos = alvos_limpeza_fundo(&processos, &BTreeSet::new(), 1.0,
            &BTreeSet::new(), &marcados);
        let nomes: Vec<&str> = alvos.iter().map(|a| a.lower.as_str()).collect();
        assert!(!nomes.contains(&"eabackgroundservice.exe"));
        assert!(!nomes.contains(&"steamservice.exe"));
        assert!(nomes.contains(&"eadesktop.exe"));
    }
}

#[cfg(test)]
mod tests_auditoria {
    #[test]
    fn vigilancia_nao_fecha_pai_mas_fecha_pid_reusado() {
        let mut pai = Processo::de_usuario(7, 0, "chrome.exe");
        pai.memory = 900 * 1024 * 1024;
        let identidade = pai.identidade();
        let alvos = alvos_limpeza_fundo_com_pai(
            &[pai.clone()], &BTreeSet::new(), 1.0, &BTreeSet::new(), &BTreeSet::new(),
            7, Some(&identidade));
        assert!(alvos.is_empty(), "quem abriu não fecha na vigilância");
        let mut estranho = pai;
        estranho.criado_em = Some(9_999_999);
        let alvos = alvos_limpeza_fundo_com_pai(
            &[estranho], &BTreeSet::new(), 1.0, &BTreeSet::new(), &BTreeSet::new(),
            7, Some(&identidade));
        assert_eq!(alvos.len(), 1, "pid reusado fecha como qualquer conhecido");
    }
    use super::*;
    #[test]
    fn orfao_de_dono_no_perfil_fica() {
        let mut orfao = Processo::de_usuario(30, 999, "msedgewebview2.exe");
        orfao.path = "C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application\\1\\msedgewebview2.exe".into();
        orfao.command_line =
            "--webview-exe-name=discord.exe --user-data-dir=C:\\x\\discord".into();
        orfao.memory = 300 * 1024 * 1024;
        let permitidos: BTreeSet<String> = ["discord.exe".to_string()].into_iter().collect();
        let alvos = alvos_limpeza_fundo(
            &[orfao.clone()],
            &permitidos,
            0.0,
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert!(alvos.is_empty(), "órfão do dono permitido fica: {alvos:?}");
        // Desistido pela chave do grupo também fica.
        let desistidos: BTreeSet<String> =
            ["webview2-orfa:discord.exe".to_string()].into_iter().collect();
        let alvos = alvos_limpeza_fundo(
            &[orfao],
            &BTreeSet::new(),
            0.0,
            &desistidos,
            &BTreeSet::new(),
        );
        assert!(alvos.is_empty());
    }
}
