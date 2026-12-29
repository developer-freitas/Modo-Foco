//! Ponte entre a interface e o resto do produto: dono do estado real.
//!
//! A janela (win_ui.rs) só conhece esta API. Aqui moram perfis,
//! configurações, foco ativo, válvula, registro e atualização, nos
//! mesmos arquivos e formato do Python v1.14 (`%APPDATA%\ModoFoco`):
//! perfis.json, prioridades.json, configuracoes.json, estado.json.
//! As regras puras vêm da crate `modo-foco-core`, o Windows da crate
//! `modo-foco-win` e a vigilância da thread em `trabalhador.rs`.
//!
//! Nada aqui fecha aplicativo conhecido sem passar pela lista fechada
//! e pela conferência da válvula, igual ao Python.

pub(crate) use std::collections::{BTreeMap, BTreeSet, HashSet};
pub(crate) use std::path::{Path, PathBuf};
pub(crate) use std::sync::mpsc::{Receiver, Sender};
pub(crate) use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) use modo_foco_core::catalog::{
    aplicativos_conhecidos_perfil, default_profiles, dependencies_of,
    priority_level, with_dependencies,
};
pub(crate) use modo_foco_core::config::{
    comportamento_janela, estado_para_retomar, json_de_texto, json_objeto_de_texto, migrar_config,
};
pub(crate) use modo_foco_core::profiles::{linked_levels, migrate_priority_data};
pub(crate) use modo_foco_core::data::{GAME_EXES, VERSION};
pub(crate) use modo_foco_core::export_import::{
    aplicar_importacoes, montar_exportacao_foco, montar_exportacao_perfis,
    montar_exportacao_prioridade, nome_arquivo_perfil, nomes_arquivos_exportacao,
    validar_importacoes, LIMITE_ARQUIVO_PERFIL_BYTES,
};
pub(crate) use modo_foco_core::groups::{
    ajudantes_travados, group_apps, grupos_que_vao_junto, linhas_filhos, reclaimable_mb,
};
pub(crate) use modo_foco_core::limiter::{nome_base_cpu, teto_do_config, ItemHistorico};
pub(crate) use modo_foco_core::storage::{
    copias_antigas_para_limpar, executavel_para_desinstalar, pasta_dados_usuario,
    plano_desinstalacao, plano_limpeza_dados, preparar_pasta_dados,
};
pub(crate) use modo_foco_core::types::{Grupo, Processo as ProcessoCore};
pub(crate) use modo_foco_core::valve::{valvula_cpu_percent, valvula_ligada, EventoValvula, ValvulaEscape};
pub(crate) use modo_foco_core::vinculos::{
    aplicativos_para_desativar_ao_fechar, clamp_nucleos_fundo, mascara_nucleos_fundo,
    normalizar_vinculos_processo, opcoes_nucleos_fundo, prioridades_ligadas_ao_perfil,
    vinculos_que_abriram,
};
pub(crate) use modo_foco_core::webview::expand_webview_allowed;
pub(crate) use modo_foco_core::wizard::{etapas_assistente, versao_apresentada_apos};
pub(crate) use modo_foco_win::PrioridadeProcesso;
pub(crate) use serde_json::{json, Map, Value};

pub(crate) use crate::atualizacao::{self};
pub(crate) use crate::trabalhador::{self, ComandoTrabalhador, ConfigTrabalhador};


mod dados;
mod perfis;
mod ajustes;
mod foco;
pub(crate) use foco::PlanoAtivacao;
mod manutencao;

pub(crate) use dados::*;
pub(crate) use perfis::*;
#[cfg_attr(not(windows), allow(unused_imports))]
pub(crate) use ajustes::*;

/// Uma linha da lista de aplicativos da tela.
#[derive(Clone, Debug)]
pub struct LinhaAplicativo {
    pub nome: String,
    pub lower: String,
    pub memoria_mb: f64,
    pub marcado: bool,
    pub travado: bool,
    pub filhos: Vec<String>,
    /// Só para desenhar (regras não mudam): editora do executável, se tem
    /// janela visível, se é WebView2 (e órfã) e quantas partes estão abertas,
    /// igual ao rótulo da lista do Python.
    pub editora: String,
    pub janela: bool,
    pub webview: bool,
    pub orfa: bool,
    pub partes: usize,
}

/// Fotografia da lista da aba Foco numa leitura só dos processos: linhas,
/// memória escondida do Edge do Windows, soma e o que ativar libera.
pub struct FotoLista {
    /// Processos da mesma leitura, para a aba Prioridade nao listar de novo.
    pub processos: Vec<ProcessoCore>,
    pub meu_pid: u32,
    pub pai_pid: u32,
    pub linhas: Vec<LinhaAplicativo>,
    pub oculto_mb: f64,
    pub total_mb: f64,
    pub livre_mb: f64,
}

/// Oferta de ativar um perfil porque um aplicativo vinculado abriu
/// (ou um jogo conhecido, quando a opção está ligada).
#[derive(Clone, Debug)]
pub struct Oferta {
    pub aplicativo: String,
    pub perfil: String,
    pub prioridade: Option<String>,
    pub jogo: bool,
}

/// Estado de um aplicativo no ciclo do limitador (aba Limitador).
#[derive(Clone, Debug)]
pub struct StatusCpu {
    pub nome: String,
    pub uso: f64,
    pub teto: f64,
    pub processos: usize,
    pub motivo: String,
}

/// Eventos que a thread trabalhadora manda para a interface.
pub enum EventoTrabalhador {
    Registro(String),
    Valvula(EventoValvula),
    Limitados {
        status: Vec<StatusCpu>,
        historico: Vec<ItemHistorico>,
        desistidos: Vec<String>,
        erro: String,
    },
    DesativarFoco,
    Oferta(Oferta),
}

/// Perfis de foco preservando a ordem do arquivo (o Python usa dict).
pub type PerfisFoco = Vec<(String, Vec<String>)>;

/// Dono do estado real do aplicativo. A interface chama métodos e
/// relê o que precisa desenhar; nada de regra de produto na janela.
pub struct EstadoPonte {
    pub pasta_dados: PathBuf,
    pub pasta_app: PathBuf,
    pasta_usuario: Option<PathBuf>,
    pub aviso_pasta: Option<String>,
    pub perfis: PerfisFoco,
    pub dados_prioridade: Value,
    pub config: Value,
    pub vinculos: BTreeMap<String, String>,
    pub perfil_atual: String,
    /// Marcações atuais da lista (minúsculas, incluindo webview2:).
    pub marcados: BTreeSet<String>,
    pub foco_ativo: bool,
    pub permitidos_sessao: BTreeSet<String>,
    pub perfil_em_uso: String,
    pub aplicativo_sessao: Option<String>,
    pub prioridade_sessao: Option<Option<String>>,
    pub registro: Vec<String>,
    pub valvula: ValvulaEscape,
    pub pendentes: Vec<String>,
    pub limitados_status: Vec<StatusCpu>,
    pub limitados_historico: Vec<ItemHistorico>,
    pub desistidos: Vec<String>,
    pub erro_limitador: String,
    pub atualizando: bool,
    instalacao_pura: bool,
    trabalhador: Option<Sender<ComandoTrabalhador>>,
    eventos: Option<Receiver<EventoTrabalhador>>,
    ofertas: Vec<Oferta>,
    pub saiu: bool,
}

impl EstadoPonte {
    /// Carrega tudo dos mesmos arquivos do Python, migrando a pasta e
    /// os formatos antigos. Não abre janela nem fecha nada.
    pub fn carregar() -> EstadoPonte {
        let pasta_app = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let appdata = std::env::var("APPDATA").ok();
        let pasta_usuario = pasta_dados_usuario(appdata.as_deref());
        let (pasta_dados, aviso_pasta, _migrados) =
            preparar_pasta_dados(&pasta_app, pasta_usuario.as_deref());
        // Instalação pura: nenhum dado na pasta escolhida ainda.
        let instalacao_pura = !pasta_dados.join("configuracoes.json").exists()
            && !pasta_dados.join("perfis.json").exists();
        let mut estado = EstadoPonte {
            pasta_dados,
            pasta_app,
            pasta_usuario,
            aviso_pasta,
            perfis: Vec::new(),
            dados_prioridade: json!({}),
            config: json!({}),
            vinculos: BTreeMap::new(),
            perfil_atual: String::new(),
            marcados: BTreeSet::new(),
            foco_ativo: false,
            permitidos_sessao: BTreeSet::new(),
            perfil_em_uso: String::new(),
            aplicativo_sessao: None,
            prioridade_sessao: None,
            registro: Vec::new(),
            valvula: ValvulaEscape::new(true, 10.0),
            pendentes: Vec::new(),
            limitados_status: Vec::new(),
            limitados_historico: Vec::new(),
            desistidos: Vec::new(),
            erro_limitador: String::new(),
            atualizando: false,
            instalacao_pura,
            trabalhador: None,
            eventos: None,
            ofertas: Vec::new(),
            saiu: false,
        };
        estado.recarregar_dados();
        // Foco que ficou ativo (fechou o aplicativo com foco ligado):
        // retoma do estado.json, igual ao Python.
        if let Some(salvo) = ler_json_objeto(&estado.pasta_dados.join("estado.json")) {
            estado.foco_ativo = true;
            match estado_para_retomar(&salvo) {
                Some(permitidos) => estado.permitidos_sessao = permitidos,
                None => estado.registrar(
                    "Foco estava ativo, mas a lista de permitidos não pôde ser lida. \
                     Desative e ative de novo para proteger tudo.",
                ),
            }
            estado.perfil_em_uso = estado.perfil_atual.clone();
            estado.registrar("Foco retomado de onde estava.");
        }
        if let Some(aviso) = estado.aviso_pasta.clone() {
            estado.registrar(&aviso);
        }
        estado.iniciar_trabalhador();
        estado
    }

    fn recarregar_dados(&mut self) {
        // Perfis: arquivo válido e não vazio manda; senão os padrões.
        let perfis_arquivo = ler_json_objeto(&self.pasta_dados.join("perfis.json"))
            .map(|v| perfis_de_valor(&v))
            .unwrap_or_default();
        self.perfis = if perfis_arquivo.is_empty() {
            default_profiles().into_iter().collect()
        } else {
            perfis_arquivo
        };
        self.dados_prioridade = migrate_priority_data(
            &ler_json_objeto(&self.pasta_dados.join("prioridades.json"))
                .unwrap_or_else(|| json!({})),
        );
        self.config = migrar_config(
            &ler_json_objeto(&self.pasta_dados.join("configuracoes.json"))
                .unwrap_or_else(|| json!({})),
        );
        let nomes: BTreeSet<String> = self.perfis.iter().map(|(n, _)| n.clone()).collect();
        self.vinculos = normalizar_vinculos_processo(
            self.config.get("vinculos_processo").unwrap_or(&Value::Null),
            &nomes,
        );
        let selecionado = self
            .config
            .get("perfil_foco_selecionado")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        self.perfil_atual = if nomes.contains(&selecionado) {
            selecionado
        } else {
            self.perfis
                .first()
                .map(|(n, _)| n.clone())
                .unwrap_or_default()
        };
        self.marcados = self
            .aplicativos_do_perfil(&self.perfil_atual)
            .into_iter()
            .map(|a| a.to_lowercase())
            .collect();
        self.valvula = ValvulaEscape::new(
            valvula_ligada(&self.config),
            valvula_cpu_percent(&self.config),
        );
        self.pendentes = self
            .config
            .get("valvula_pendentes")
            .and_then(|v| v.as_array())
            .map(|itens| {
                itens
                    .iter()
                    .filter_map(|i| i.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
    }

    fn iniciar_trabalhador(&mut self) {
        let (tx_comandos, rx_comandos) = std::sync::mpsc::channel();
        let (tx_eventos, rx_eventos) = std::sync::mpsc::channel();
        if !trabalhador::iniciar(rx_comandos, tx_eventos) {
            self.registrar("Não consegui ligar a vigilância em segundo plano; o foco manual continua funcionando.");
        }
        self.trabalhador = Some(tx_comandos);
        self.eventos = Some(rx_eventos);
        self.enviar_config_trabalhador();
    }

    /// Instantâneo de configuração para a thread trabalhadora.
    pub(crate) fn config_trabalhador(&self) -> ConfigTrabalhador {
        ConfigTrabalhador {
            config: self.config.clone(),
            dados_prioridade: self.dados_prioridade.clone(),
            vinculos: self.vinculos.clone(),
            // Retomada sem permitidos validos: a janela mostra o foco
            // ativo para poder restaurar, mas a vigilancia nao liga
            // tratando todo fechavel como fora do perfil (Python idem).
            foco_ativo: self.foco_ativo && !self.permitidos_sessao.is_empty(),
            permitidos: self.permitidos_sessao.clone(),
            perfil_em_uso: self.perfil_em_uso.clone(),
            aplicativo_sessao: self.aplicativo_sessao.clone(),
            prioridade_sessao: self.prioridade_sessao.clone(),
        }
    }

    fn enviar_config_trabalhador(&self) {
        if let Some(tx) = &self.trabalhador {
            let _ = tx.send(ComandoTrabalhador::Config(Box::new(
                self.config_trabalhador(),
            )));
        }
    }

    /// Processa eventos da trabalhadora. A interface chama isto no
    /// timer; devolve `true` se algo mudou na tela.
    pub fn processar_eventos(&mut self) -> bool {
        let mut mudou = false;
        let eventos: Vec<EventoTrabalhador> = match &self.eventos {
            Some(rx) => rx.try_iter().collect(),
            None => Vec::new(),
        };
        for evento in eventos {
            mudou = true;
            match evento {
                EventoTrabalhador::Registro(texto) => self.registrar(&texto),
                EventoTrabalhador::Valvula(evento) => self.aplicar_evento_valvula(evento),
                EventoTrabalhador::Limitados {
                    status,
                    historico,
                    desistidos,
                    erro,
                } => {
                    self.limitados_status = status;
                    self.limitados_historico = historico;
                    self.desistidos = desistidos;
                    self.erro_limitador = erro;
                }
                EventoTrabalhador::DesativarFoco => {
                    if self.foco_ativo {
                        self.desativar_foco();
                        self.registrar(
                            "Aplicativo vinculado fechou: foco desativado sozinho.",
                        );
                    }
                }
                EventoTrabalhador::Oferta(oferta) => {
                    if !self.foco_ativo
                        && !self
                            .ofertas
                            .iter()
                            .any(|o| o.aplicativo == oferta.aplicativo)
                    {
                        self.ofertas.push(oferta);
                    }
                }
            }
        }
        mudou
    }

    /// Próxima oferta esperando pergunta (fila, uma de cada vez).
    pub fn proxima_oferta(&mut self) -> Option<Oferta> {
        if self.ofertas.is_empty() {
            None
        } else {
            Some(self.ofertas.remove(0))
        }
    }

    pub fn registrar(&mut self, texto: &str) {
        self.registro
            .push(format!("[{}] {}", hora_local(agora_epoch()), texto));
        if self.registro.len() > 300 {
            let excesso = self.registro.len() - 300;
            self.registro.drain(..excesso);
        }
    }

    /// Lista da aba Foco num snapshot único (o rótulo do rodapé e a
    /// lista saem da mesma foto, sem duas leituras de processo).
    pub fn fotografar_lista(&self) -> FotoLista {
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = group_apps(&processos, &janelas, meu_pid, pai_pid);
        let permitidos = self.permitidos_da_ativacao(&grupos);
        let oculto_mb: f64 = modo_foco_core::webview::webview_analise(&processos)
            .iter()
            .filter(|d| !d.visible)
            .map(|d| d.memory as f64)
            .sum::<f64>()
            / (1024.0 * 1024.0);
        FotoLista {
            processos,
            meu_pid,
            pai_pid,
            linhas: self.linhas_de_grupos(&grupos),
            oculto_mb,
            total_mb: grupos.iter().map(|g| g.memory as f64).sum::<f64>() / (1024.0 * 1024.0),
            livre_mb: reclaimable_mb(&grupos, &permitidos),
        }
    }

    // ---- arquivos -------------------------------------------------

    pub fn salvar_perfis(&self) {
        gravar_json(
            &self.pasta_dados.join("perfis.json"),
            &perfis_para_valor(&self.perfis),
        );
    }

    pub fn salvar_prioridades(&self) {
        gravar_json(
            &self.pasta_dados.join("prioridades.json"),
            &self.dados_prioridade,
        );
    }

    pub fn salvar_config(&self) {
        gravar_json(&self.pasta_dados.join("configuracoes.json"), &self.config);
    }

    fn definir_config(&mut self, chave: &str, valor: Value) {
        if let Some(objeto) = self.config.as_object_mut() {
            objeto.insert(chave.to_string(), valor);
        }
        self.salvar_config();
        self.enviar_config_trabalhador();
    }

    pub fn config_bool(&self, chave: &str, padrao: bool) -> bool {
        self.config
            .get(chave)
            .and_then(|v| v.as_bool())
            .unwrap_or(padrao)
    }

    pub fn definir_config_bool(&mut self, chave: &str, valor: bool) {
        self.definir_config(chave, json!(valor));
    }

    pub fn definir_intervalo_atualizacao(&mut self, minutos: u64) {
        self.definir_config("intervalo_atualizacao_minutos", json!(minutos));
    }

    pub fn definir_ram_voltar(&mut self, mb: f64) {
        self.definir_config("limitador_ram_mb", json!(mb));
    }

    pub fn comportamento_janela(&self) -> (bool, bool) {
        comportamento_janela(&self.config)
    }

    // ---- perfis de foco ------------------------------------------
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn linhas_limitador_nunca_mentem() {
        let linhas = linhas_status_cpu(&[], &[], false, true, "", &[]);
        assert!(linhas[0].contains("Foco desativado"));
        let linhas = linhas_status_cpu(&[], &[], true, false, "", &[]);
        assert!(linhas[0].contains("Limitador desligado"));
        let linhas = linhas_status_cpu(&[], &[], true, true, "", &[]);
        assert!(linhas[0].contains("Nada limitado"));
        let status = vec![StatusCpu {
            nome: "chrome.exe".to_string(),
            uso: 30.0,
            teto: 12.5,
            processos: 4,
            motivo: String::new(),
        }];
        let linhas = linhas_status_cpu(&status, &[], true, true, "", &[]);
        assert!(linhas[0].contains("limitado"));
        assert!(linhas[0].contains("12.5%"));
    }

    #[test]
    fn hora_e_data_formatam() {
        assert_eq!(hora_local(0.0).len(), 8);
        assert!(data_hora_local(0.0).contains('/'));
    }
}
