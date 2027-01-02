//! Três prateleiras da lista do Foco (desenho aprovado em
//! 2026-12-31): essenciais nem aparecem para fechar; conhecidos da
//! lista fechada; identificados ao vivo nascem desmarcados e só
//! fecham com marcação manual. Risco em camadas, em português claro.
//!
//! Reconhecer não autoriza fechar sozinho: a prateleira de
//! identificados nunca entra no fechamento automático do foco.

use crate::catalog::{aviso_forte, is_closeable_name, is_nao_oferecer, is_protected, is_servico_launcher, nao_fecha, servico_launcher_conferido};
use crate::catalogo_jogos::{CatalogoJogos, FonteIdentificacao, Identificacao};
use crate::identidade::{caminho_dentro_windows, identidade_forte};
use crate::types::{IdentidadeProcesso, Processo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Prateleira {
    /// Lista fechada de sempre: marcação é "pode rodar no perfil".
    Conhecidos = 0,
    /// Identificado ao vivo/catálogo: marcação é "fechar no foco".
    Identificados = 1,
}

impl Prateleira {
    pub fn titulo(&self) -> &'static str {
        match self {
            Prateleira::Conhecidos => "Conhecidos — marque o que pode rodar",
            Prateleira::Identificados => "Desconhecidos — marque o que quer fechar",
        }
    }
    /// Linha de apoio sob o título, quando a tela mostra.
    pub fn apoio(&self) -> &'static str {
        match self {
            Prateleira::Conhecidos => "",
            Prateleira::Identificados => {
                "Não sei o que são nem se são seguros. Marque só o que você conhece."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Risco {
    Seguro,
    Atencao,
    NaoFecha,
    PorSuaConta,
}

impl Risco {
    pub fn rotulo(&self) -> &'static str {
        match self {
            Risco::Seguro => "seguro fechar",
            Risco::Atencao => "atenção",
            Risco::NaoFecha => "não fecha",
            Risco::PorSuaConta => "por sua conta e risco",
        }
    }
}

/// Sinais concretos de um processo para classificar risco, em
/// português claro. Quem coleta é a camada Windows/app.
#[derive(Debug, Clone, Default)]
pub struct Sinais {
    pub sessao_zero: bool,
    pub sistema: bool,
    pub pasta_windows: bool,
    pub servico: bool,
    pub driver: bool,
    pub anticheat: bool,
    pub licenca: bool,
    pub tem_janela: bool,
    pub pai_conhecido: bool,
    pub editora: String,
    /// Algum sinal não deu para confirmar (sessão/conta/serviço/
    /// caminho): desconhecido não vira seguro, nem aparece.
    pub identidade_incerta: bool,
}

impl Sinais {
    /// Sinais derivados do próprio processo, para nenhum chamador
    /// preencher anticheat/licença/driver com `false` fixo: o selo
    /// de risco tem que enxergar o que o nome e o caminho dizem.
    pub fn de_processo(processo: &Processo, tem_janela: bool) -> Sinais {
        let caminho = processo.path.to_lowercase().replace('/', "\\");
        Sinais {
            sessao_zero: processo.session == Some(0),
            sistema: processo.is_system == Some(true),
            pasta_windows: caminho_dentro_windows(&processo.path),
            servico: processo.servico == Some(true),
            driver: caminho.contains("\\drivers\\"),
            anticheat: parece_anticheat(&processo.lower),
            licenca: parece_licenca(&processo.lower),
            tem_janela,
            pai_conhecido: false,
            editora: String::new(),
            identidade_incerta: !identidade_forte(processo),
        }
    }
}


fn tokens_do_nome(lower: &str) -> Vec<&str> {
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Anticheat pelo nome, por palavra inteira ou prefixo conhecido:
/// substring solta fazia `research.exe` virar anticheat (contém
/// "esea") e sumir da lista.
pub fn parece_anticheat(lower: &str) -> bool {
    // Nome conhecido inteiro ou com sufixo de serviço, não
    // prefixo largo: `ace-combat.exe` e `faceit-fan.exe` são
    // aplicativos da pessoa, não anticheat.
    const CONHECIDOS: &[&str] = &[
        "easyanticheat", "eaanticheat", "battleye", "beservice", "faceit",
        "punkbuster", "xigncode", "gameguard", "mhyprot", "anticheatexpert",
        "vgc", "vgk", "esea",
    ];
    let tokens = tokens_do_nome(lower);
    tokens.iter().any(|token| {
        token.contains("anticheat")
            || CONHECIDOS.iter().any(|p| {
                token == p
                    || token
                        .strip_prefix(p)
                        .map(|resto| {
                            matches!(
                                resto,
                                "service" | "svc" | "client" | "launcher" | "driver"
                                    | "eos" | "gameservice"
                            )
                        })
                        .unwrap_or(false)
            })
    }) || (tokens.first() == Some(&"ace")
        && tokens.get(1).map(|t| matches!(*t, "service" | "svc" | "driver" | "anticheat"))
            .unwrap_or(false))
        || lower == "ace.exe"
}
pub fn parece_licenca(lower: &str) -> bool {
    // Só os nomes de licença conhecidos, inteiros ou com sufixo
    // de serviço: `sentinelone` (antivírus tem lista própria),
    // `license-manager` da pessoa e `haspel` não somem da lista.
    const CONHECIDOS: &[&str] = &[
        "activationui", "licensingservice", "licenseservice", "licenseui",
        "denuvo", "securom", "safenet", "sentinellms", "sentinelhasp",
        "sentinelrms", "hasplms", "haspservice", "codemeter", "wibu",
        "adsklicensingservice",
    ];
    tokens_do_nome(lower).iter().any(|token| {
        CONHECIDOS.contains(token) || *token == "drm"
    }) || lower.starts_with("sentinel") && lower.contains("license")
}

/// Essencial da máquina: nem aparece para fechar.
pub fn e_essencial(lower: &str, sinais: &Sinais) -> bool {
    nao_fecha(lower)
        || is_nao_oferecer(lower)
        || sinais.sessao_zero
        || sinais.sistema
        || sinais.servico
        || sinais.driver
        || sinais.anticheat
        || sinais.licenca
        || sinais.identidade_incerta
        || parece_anticheat(lower)
        || parece_licenca(lower)
        || sinais.pasta_windows
}

/// Risco de fechar, com o motivo concreto em português.
pub fn risco_de(lower: &str, sinais: &Sinais, identificado: bool) -> (Risco, String) {
    if e_essencial(lower, sinais) {
        let motivo = if sinais.anticheat || parece_anticheat(lower) {
            "anticheat: fechar pode derrubar o jogo e dar punição"
        } else if sinais.licenca || parece_licenca(lower) {
            "licença/ativação: fechar pode travar o programa dono"
        } else if sinais.servico {
            "serviço do Windows"
        } else if sinais.driver {
            "parte de driver"
        } else if sinais.sessao_zero || sinais.sistema {
            "roda como sistema, fora da sua sessão"
        } else {
            "essencial do Windows"
        };
        return (Risco::NaoFecha, motivo.to_string());
    }
    if let Some(risco) = aviso_forte(lower) {
        return (Risco::Atencao, risco.to_string());
    }
    if is_closeable_name(lower) {
        return (Risco::Seguro, "conhecido: fora do perfil, fecha com a sua confirmação".to_string());
    }
    if identificado {
        if sinais.tem_janela {
            return (
                Risco::Atencao,
                "tem janela aberta: fechar pode perder o que não foi salvo".to_string(),
            );
        }
        return (
            Risco::Atencao,
            "desconhecido sem janela aberta: pode ter trabalho em segundo plano".to_string(),
        );
    }
    (
        Risco::PorSuaConta,
        "não sei o que é nem se é seguro".to_string(),
    )
}

/// Um grupo identificado ao vivo, pronto para a prateleira.
#[derive(Debug, Clone, PartialEq)]
pub struct GrupoIdentificado {
    pub lower: String,
    pub nome_exibicao: String,
    pub pids: Vec<u32>,
    pub identidades: Vec<IdentidadeProcesso>,
    pub parents: Vec<u32>,
    pub memoria: u64,
    pub caminho: String,
    pub tem_janela: bool,
    pub identificacao: Option<Identificacao>,
    pub risco: Risco,
    pub motivo_risco: String,
    /// Família: outros executáveis do mesmo dono/pasta que vão junto
    /// quando a pessoa marca este para fechar.
    pub familia: Vec<String>,
}

/// Identificação ao vivo generalizada: catálogo de jogos, jogo EA
/// instalado, janela com título + pasta de instalação, pai conhecido
/// (quem lançou). Sem sinal nenhum, continua desconhecido — mas
/// aparece na prateleira com "por sua conta e risco", nunca fecha
/// sozinho.
pub fn identificar_ao_vivo(
    processo: &Processo,
    titulo_janela: &str,
    catalogo: Option<&CatalogoJogos>,
    steam_rodando: Option<&str>,
    ea_instalados: &[(String, String)],
    nome_pai: &str,
) -> Option<Identificacao> {
    // Nome do pai sozinho não prova parentesco (pid reusado):
    // quem tem o processo do pai usa identificar_ao_vivo_com_pai.
    let _ = nome_pai;
    identificar_ao_vivo_com_pai(
        processo, titulo_janela, catalogo, steam_rodando, ea_instalados, None,
    )
}
/// Igual, com o processo do pai da foto: ajudante só ganha o
/// nome de quem lançou se o pai nasceu antes dele.
pub fn identificar_ao_vivo_com_pai(
    processo: &Processo,
    titulo_janela: &str,
    catalogo: Option<&CatalogoJogos>,
    steam_rodando: Option<&str>,
    ea_instalados: &[(String, String)],
    pai: Option<&Processo>,
) -> Option<Identificacao> {
    // Identidade forte primeiro: serviço/sessão 0/sistema/pasta do
    // Windows/outro usuário não ganha nome nem pelo catálogo.
    if !identidade_forte(processo) {
        return None;
    }
    if let Some(catalogo) = catalogo {
        if let Some(id) =
            catalogo.identificar(&processo.lower, &processo.path, titulo_janela, steam_rodando)
        {
            return Some(id);
        }
    }
    for (titulo, exe) in ea_instalados {
        // EA só pelo nome do exe em qualquer pasta não basta:
        // pasta de instalação ou título têm que conferir.
        if *exe == processo.lower
            && (crate::catalogo_jogos::combina(
                &crate::catalogo_jogos::pasta_de_instalacao(&processo.path),
                titulo,
            ) || crate::catalogo_jogos::combina(titulo_janela, titulo))
        {
            return Some(Identificacao {
                nome: titulo.clone(),
                appid: 0,
                fonte: FonteIdentificacao::InstaladoEa,
                generico: false,
            });
        }
    }
    // Janela com título de verdade + pasta fora do Windows:
    // nomeia pelo título, mas nasce genérico — título sozinho,
    // sem outro sinal, não crava o que é.
    let titulo = titulo_janela.trim();
    if titulo.chars().count() >= 3
        && !processo.path.is_empty()
        && !caminho_dentro_windows(&processo.path)
    {
        return Some(Identificacao {
            nome: titulo.to_string(),
            appid: 0,
            fonte: FonteIdentificacao::Janela,
            generico: true,
        });
    }
    // Quem lançou é conhecido e nasceu antes: ajudante dele.
    if let Some(pai) = pai {
        if Processo::pai_valido(pai, processo) && is_closeable_name(&pai.lower) {
            return Some(Identificacao {
                nome: format!("Ajudante de {}", pai.name),
                appid: 0,
                fonte: FonteIdentificacao::AoVivo,
                generico: false,
            });
        }
    }
    None
}

/// Pids que recebem cada nível de prioridade salvo/marcado.
///
/// A aba Prioridade lista os mesmos aplicativos da aba Foco (regra
/// de Josué, etapa 15), então a chave pode ser o executável comum
/// (`acs.exe`, jogo identificado ao vivo inclusive) ou o grupo
/// WebView2 por dono (`webview2:discord.exe`), que não é nome de
/// processo nenhum: resolve para os pids daquele dono, e só dele.
/// Reconhecer não autoriza nada sozinho: quem chama só passa nível
/// que a pessoa marcou ou salvou no perfil.
pub fn pids_prioridade(
    processos: &[Processo],
    niveis: &std::collections::BTreeMap<String, String>,
) -> Vec<(IdentidadeProcesso, String)> {
    let mut resultado: Vec<(IdentidadeProcesso, String)> = Vec::new();
    let mut vistos: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
    for processo in processos {
        // Essencial por sinais, não só por nome: protegido,
        // renascente, anticheat/licença pelo nome, serviço,
        // sessão 0, sistema, pasta do Windows e identidade
        // incerta nunca recebem prioridade reaplicada, mesmo com
        // o nome salvo num perfil importado. Exceção da etapa 18:
        // serviço de launcher não fecha, mas recebe nível como
        // aplicativo comum, mesmo rodando como serviço/sistema.
        // Nome de serviço de launcher sem sinais reais não ganha
        // nível pelo nome, mesmo rodando como aplicativo comum.
        if is_servico_launcher(&processo.lower)
            && !servico_launcher_conferido(processo)
        {
            continue;
        }
        if !servico_launcher_conferido(processo)
            && (is_protected(&processo.lower)
                || is_nao_oferecer(&processo.lower)
                || parece_anticheat(&processo.lower)
                || parece_licenca(&processo.lower)
                || !identidade_forte(processo))
        {
            continue;
        }
        if let Some(nivel) = niveis.get(&processo.lower) {
            // Nível salvo tem que existir: texto livre de perfil
            // torto não vira prioridade.
            if crate::data::PRIORITY_LEVELS.iter().any(|(n, _)| n == nivel)
                && vistos.insert(processo.pid)
            {
                resultado.push((processo.identidade(), nivel.clone()));
            }
        }
    }
    if niveis.keys().any(|k| k.starts_with("webview2")) {
        for analise in crate::webview::webview_analise(processos) {
            if !analise.visible {
                continue;
            }
            let chave = if analise.orphan {
                crate::webview::webview_orfa_key(&analise.owner)
            } else {
                crate::webview::webview_key(if analise.owner.is_empty() {
                    None
                } else {
                    Some(&analise.owner)
                })
            };
            if let Some(nivel) = niveis.get(&chave).filter(|nivel| {
                crate::data::PRIORITY_LEVELS.iter().any(|(n, _)| n == *nivel)
            }) {
                for membro in &analise.members {
                    if vistos.insert(membro.pid) {
                        resultado.push((membro.identidade(), nivel.clone()));
                    }
                }
            }
        }
    }
    resultado
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn essencial_nunca_fecha() {
        let sinais = Sinais::default();
        assert_eq!(risco_de("explorer.exe", &sinais, false).0, Risco::NaoFecha);
        assert_eq!(risco_de("easyanticheat.exe", &sinais, true).0, Risco::NaoFecha);
        let servico = Sinais { servico: true, ..Default::default() };
        assert_eq!(risco_de("qualquer.exe", &servico, true).0, Risco::NaoFecha);
    }

    #[test]
    fn essenciais_e_antivirus_nunca_aparecem() {
        // Mesmo sem sinal nenhum (caminho/sessão inacessíveis, como
        // nos processos protegidos da Jolyne), o nome basta.
        let sinais = Sinais::default();
        for nome in [
            "lsaiso.exe", "memory compression", "secure system",
            "wlanext.exe", "unsecapp.exe", "dashost.exe",
            "aggregatorhost.exe", "mmsserve.exe", "avgui.exe",
            "aswengsrv.exe", "avastui.exe", "avgsvc.exe",
            "onedrive.sync.service.exe", "wudfhost.exe", "tiworker.exe",
            "dllhost.exe", "smartscreen.exe", "logonui.exe", "pnkbstra.exe",
            "faceitservice.exe", "narrator.exe", "nvda.exe", "hasplms.exe",
            "textinputhost.exe", "shellhost.exe", "lockapp.exe",
            "searchhost.exe", "securityhealthsystray.exe", "modofoco.exe",
        ] {
            assert!(e_essencial(nome, &sinais), "{nome} devia ser essencial");
            assert_eq!(risco_de(nome, &sinais, false).0, Risco::NaoFecha, "{nome}");
        }
    }

    #[test]
    fn camadas_de_risco() {
        let sinais = Sinais::default();
        assert_eq!(risco_de("chrome.exe", &sinais, false).0, Risco::Seguro);
        assert_eq!(risco_de("misterio.exe", &sinais, false).0, Risco::PorSuaConta);
        let janela = Sinais { tem_janela: true, ..Default::default() };
        assert_eq!(risco_de("jogo.exe", &janela, true).0, Risco::Atencao);
        assert_eq!(risco_de("activationui.exe", &sinais, true).0, Risco::NaoFecha, "licença é essencial");
        // Aviso forte: atenção com a linha de risco, continua fechável.
        let (risco, motivo) = risco_de("postgres.exe", &sinais, false);
        assert_eq!(risco, Risco::Atencao);
        assert!(motivo.contains("banco de dados"), "{motivo}");
        assert!(risco_de("codesyscontrol.exe", &sinais, false).1.contains("controle"));
    }

    #[test]
    fn prioridade_exclui_essencial_por_sinais() {
        // Nome salvo em perfil importado não reaplica em serviço,
        // sessão 0, sistema, pasta do Windows nem identidade fraca.
        let mut servico = Processo::de_usuario(30, 0, "acs.exe");
        servico.servico = Some(true);
        let mut sessao_zero = Processo::de_usuario(31, 0, "acs.exe");
        sessao_zero.session = Some(0);
        let mut sistema = Processo::de_usuario(32, 0, "acs.exe");
        sistema.is_system = Some(true);
        let mut windows = Processo::de_usuario(33, 0, "acs.exe");
        windows.path = "C:\\Windows\\System32\\acs.exe".into();
        let fraco = Processo::novo(34, 0, "acs.exe");
        let bom = Processo::de_usuario(35, 0, "acs.exe");
        let niveis: std::collections::BTreeMap<String, String> =
            [("acs.exe".to_string(), "Alta".to_string())].into_iter().collect();
        let pids = pids_prioridade(&[servico, sessao_zero, sistema, windows, fraco, bom], &niveis);
        assert_eq!(pids.len(), 1, "{pids:?}");
        assert_eq!(pids[0].0.pid, 35);
        // Sinal desconhecido na prateleira também é essencial.
        let incerto = Sinais { identidade_incerta: true, ..Default::default() };
        assert!(e_essencial("jogo.exe", &incerto));
        assert_eq!(risco_de("jogo.exe", &incerto, true).0, Risco::NaoFecha);
    }
    #[test]
    fn prioridade_alcanca_identificado_e_webview_do_dono() {
        // Etapa 15: jogo identificado ao vivo (acs.exe) recebe o
        // nível marcado; protegido/renascente nunca, mesmo se um
        // perfil antigo tiver o nome salvo.
        let mut discord = Processo::de_usuario(10, 0, "discord.exe");
        discord.path = "C:\\Users\\x\\Discord\\discord.exe".to_string();
        let mut webview = Processo::de_usuario(11, 10, "msedgewebview2.exe");
        webview.command_line =
            "--webview-exe-name=discord.exe --user-data-dir=C:\\Users\\x\\Discord".to_string();
        let processos = vec![
            Processo::de_usuario(20, 0, "acs.exe"),
            Processo::de_usuario(21, 0, "steam.exe"),
            Processo::de_usuario(22, 0, "explorer.exe"),
            Processo::de_usuario(23, 0, "searchhost.exe"),
            discord,
            webview,
        ];
        let niveis: std::collections::BTreeMap<String, String> = [
            ("acs.exe".to_string(), "Alta".to_string()),
            ("explorer.exe".to_string(), "Alta".to_string()),
            ("searchhost.exe".to_string(), "Alta".to_string()),
            ("webview2:discord.exe".to_string(), "Abaixo do normal".to_string()),
        ]
        .into_iter()
        .collect();
        let pids = pids_prioridade(&processos, &niveis);
        assert!(pids.iter().any(|(id, n)| id.pid == 20 && n == "Alta"), "{pids:?}");
        assert!(pids.iter().any(|(id, n)| id.pid == 11 && n == "Abaixo do normal"), "{pids:?}");
        assert!(!pids.iter().any(|(id, _)| [21, 22, 23, 10].contains(&id.pid)), "{pids:?}");
    }
    #[test]
    fn servico_de_launcher_fora_do_foco_mas_na_prioridade() {
        // Etapa 18: essencial para fechar (fora do Foco), mas o
        // nível salvo reaplica como aplicativo comum, mesmo com
        // sinais reais de serviço/sessão 0/sistema.
        let sinais = Sinais::default();
        for nome in ["eabackgroundservice.exe", "steamservice.exe",
                     "epiconlineserviceshost.exe", "uplayservice.exe",
                     "galaxyclientservice.exe", "gamingservices.exe"] {
            assert!(e_essencial(nome, &sinais), "{nome}");
            assert_eq!(risco_de(nome, &sinais, true).0, Risco::NaoFecha, "{nome}");
        }
        let mut servico = Processo::de_usuario(40, 4, "eabackgroundservice.exe");
        servico.path = "C:\\Program Files\\Electronic Arts\\EA Desktop\\EABackgroundService.exe".into();
        servico.servico = Some(true);
        servico.session = Some(0);
        servico.is_system = Some(true);
        let processos = vec![servico, Processo::de_usuario(41, 0, "eadesktop.exe")];
        let niveis: std::collections::BTreeMap<String, String> = [
            ("eabackgroundservice.exe".to_string(), "Baixa".to_string()),
            ("eadesktop.exe".to_string(), "Baixa".to_string()),
        ].into_iter().collect();
        let pids = pids_prioridade(&processos, &niveis);
        assert!(pids.iter().any(|(id, n)| id.pid == 40 && n == "Baixa"), "{pids:?}");
        assert!(pids.iter().any(|(id, _)| id.pid == 41), "{pids:?}");
    }
    #[test]
    fn research_nao_e_anticheat_e_licenca_e_essencial() {
        assert!(!parece_anticheat("research.exe"), "substring esea não é anticheat");
        assert!(parece_anticheat("easyanticheat.exe"));
        assert!(parece_anticheat("eaanticheat.gameservice.exe"));
        assert!(parece_anticheat("vgc.exe"));
        let sinais = Sinais::default();
        assert!(e_essencial("activationui.exe", &sinais));
        assert!(e_essencial("adsklicensingservice.exe", &sinais));
        assert!(!e_essencial("research.exe", &sinais));
    }

    #[test]
    fn desconhecido_sem_janela_nao_e_seguro() {
        let sinais = Sinais::default();
        let (risco, motivo) = risco_de("jogo.exe", &sinais, true);
        assert_eq!(risco, Risco::Atencao);
        assert!(!motivo.contains("seguro"), "{motivo}");
        assert_ne!(risco.rotulo(), "seguro fechar");
    }

    #[test]
    fn catalogo_nao_identifica_sem_identidade_forte() {
        let catalogo = CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1 jogos=1\n570\tDota 2\tdota2.exe\n",
        )
        .unwrap();
        let bom = Processo::de_usuario(10, 0, "dota2.exe");
        assert!(identificar_ao_vivo(&bom, "", Some(&catalogo), None, &[], "").is_some());
        let mut servico = bom.clone();
        servico.servico = Some(true);
        assert!(identificar_ao_vivo(&servico, "", Some(&catalogo), None, &[], "").is_none());
        let mut outro = bom.clone();
        outro.session = Some(2);
        assert!(identificar_ao_vivo(&outro, "", Some(&catalogo), None, &[], "").is_none());
    }

    #[test]
    fn servico_de_launcher_falso_nao_recebe_prioridade() {
        let mut falso = Processo::de_usuario(50, 4, "eabackgroundservice.exe");
        falso.path = "C:\\Users\\x\\Downloads\\EABackgroundService.exe".into();
        falso.servico = Some(true);
        falso.session = Some(0);
        falso.is_system = Some(true);
        let niveis: std::collections::BTreeMap<String, String> =
            [("eabackgroundservice.exe".to_string(), "Tempo real".to_string())]
                .into_iter()
                .collect();
        assert!(pids_prioridade(&[falso], &niveis).is_empty(),
            "nome sozinho não ganha Tempo real");
    }

    #[test]
    fn sinais_de_processo_enxergam_risco() {
        let mut p = Processo::de_usuario(60, 0, "activationui.exe");
        p.path = "C:\\Program Files\\App\\drivers\\activationui.exe".into();
        let sinais = Sinais::de_processo(&p, false);
        assert!(sinais.licenca && sinais.driver);
        assert!(e_essencial(&p.lower, &sinais));
        let q = Processo::de_usuario(61, 0, "research.exe");
        let sinais = Sinais::de_processo(&q, true);
        assert!(!sinais.anticheat && sinais.tem_janela && !sinais.identidade_incerta);
    }

}
#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn prefixos_largos_nao_escondem_legitimo() {
        for nome in [
            "sentinelone.exe",
            "license-manager.exe",
            "haspel.exe",
            "ace-combat.exe",
            "research.exe",
        ] {
            assert!(!parece_licenca(nome), "{nome}");
            assert!(!parece_anticheat(nome), "{nome}");
        }
        assert!(parece_licenca("hasplms.exe"));
        assert!(parece_licenca("sentinellms.exe"));
        assert!(parece_anticheat("easyanticheat.exe"));
        assert!(parece_anticheat("ace-service.exe"));
    }
    #[test]
    fn titulo_sozinho_nasce_generico_e_pai_conferido() {
        let p = Processo::de_usuario(10, 5, "misterio.exe");
        let id = identificar_ao_vivo(&p, "Meu Jogo", None, None, &[], "steam.exe").unwrap();
        assert!(id.generico, "título sozinho é genérico");
        // Pai reusado (nasceu depois) não nomeia ajudante.
        let mut pai = Processo::de_usuario(5, 0, "steam.exe");
        pai.criado_em = Some(9_999_999);
        let mut filho = Processo::de_usuario(10, 5, "ajudante.exe");
        filho.criado_em = Some(100);
        assert!(identificar_ao_vivo_com_pai(&filho, "", None, None, &[], Some(&pai)).is_none());
        pai.criado_em = Some(50);
        let id = identificar_ao_vivo_com_pai(&filho, "", None, None, &[], Some(&pai)).unwrap();
        assert!(id.nome.contains("steam"), "{}", id.nome);
    }
    #[test]
    fn prioridade_nivel_invalido_e_servico_fraco_fora() {
        let bom = Processo::de_usuario(10, 0, "acs.exe");
        let niveis: std::collections::BTreeMap<String, String> =
            [("acs.exe".to_string(), "Turbo".to_string())].into_iter().collect();
        assert!(pids_prioridade(&[bom], &niveis).is_empty());
        // Serviço de launcher sem sinais reais não ganha nível.
        let mut falso = Processo::de_usuario(11, 4, "steamservice.exe");
        falso.path = "C:\\Program Files\\Steam\\SteamService.exe".into();
        let niveis: std::collections::BTreeMap<String, String> =
            [("steamservice.exe".to_string(), "Tempo real".to_string())]
                .into_iter()
                .collect();
        assert!(pids_prioridade(&[falso], &niveis).is_empty());
    }
}
