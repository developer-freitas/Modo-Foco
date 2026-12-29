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

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use modo_foco_core::catalog::{
    aplicativos_conhecidos_perfil, default_profiles, dependencies_of,
    priority_level, with_dependencies,
};
use modo_foco_core::config::{
    comportamento_janela, estado_para_retomar, json_de_texto, json_objeto_de_texto, migrar_config,
};
use modo_foco_core::profiles::{linked_levels, migrate_priority_data};
use modo_foco_core::data::{GAME_EXES, VERSION};
use modo_foco_core::export_import::{
    aplicar_importacoes, montar_exportacao_foco, montar_exportacao_perfis,
    montar_exportacao_prioridade, nome_arquivo_perfil, nomes_arquivos_exportacao,
    validar_importacoes, LIMITE_ARQUIVO_PERFIL_BYTES,
};
use modo_foco_core::groups::{ajudantes_travados, group_apps, grupos_que_vao_junto, linhas_filhos};
use modo_foco_core::limiter::{nome_base_cpu, teto_do_config, ItemHistorico};
use modo_foco_core::storage::{
    copias_antigas_para_limpar, executavel_para_desinstalar, pasta_dados_usuario,
    plano_desinstalacao, plano_limpeza_dados, preparar_pasta_dados,
};
use modo_foco_core::types::{Grupo, Processo as ProcessoCore};
use modo_foco_core::valve::{valvula_cpu_percent, valvula_ligada, EventoValvula, ValvulaEscape};
use modo_foco_core::vinculos::{
    aplicativos_para_desativar_ao_fechar, clamp_nucleos_fundo, mascara_nucleos_fundo,
    normalizar_vinculos_processo, opcoes_nucleos_fundo, prioridades_ligadas_ao_perfil,
    vinculos_que_abriram,
};
use modo_foco_core::webview::expand_webview_allowed;
use modo_foco_core::wizard::{etapas_assistente, versao_apresentada_apos};
use modo_foco_win::PrioridadeProcesso;
use serde_json::{json, Map, Value};

use crate::atualizacao::{self};
use crate::trabalhador::{self, ComandoTrabalhador, ConfigTrabalhador};

/// Segundos desde a época (relógio de parede, para registro e válvula).
pub(crate) fn agora_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Hora local "HH:MM:SS" para o registro, sem crate de data: usa o
/// fuso do sistema via conversão simples de época + deslocamento local
/// aproximado pelo relógio do Windows quando disponível. Fora do
/// Windows (testes), UTC.
pub(crate) fn hora_local(epoch: f64) -> String {
    let total = epoch.max(0.0) as i64 + deslocamento_local_segundos();
    let dia = total.rem_euclid(86_400);
    format!(
        "{:02}:{:02}:{:02}",
        dia / 3600,
        (dia % 3600) / 60,
        dia % 60
    )
}

#[cfg(windows)]
fn deslocamento_local_segundos() -> i64 {
    use windows::Win32::System::Time::{
        GetDynamicTimeZoneInformation, GetTimeZoneInformation, DYNAMIC_TIME_ZONE_INFORMATION,
        TIME_ZONE_INFORMATION,
    };
    // SAFETY: estruturas locais zeradas; o Windows preenche e devolve o
    // viés em minutos (UTC = local + viés). Sem ponteiro externo.
    unsafe {
        let mut dinamica = DYNAMIC_TIME_ZONE_INFORMATION::default();
        if GetDynamicTimeZoneInformation(&mut dinamica) != u32::MAX {
            return -(dinamica.Bias as i64) * 60;
        }
        let mut info = TIME_ZONE_INFORMATION::default();
        if GetTimeZoneInformation(&mut info) != u32::MAX {
            return -(info.Bias as i64) * 60;
        }
    }
    0
}

#[cfg(not(windows))]
fn deslocamento_local_segundos() -> i64 {
    0
}

/// Data e hora local "DD/MM/AAAA HH:MM" para o registro da válvula.
pub(crate) fn data_hora_local(epoch: f64) -> String {
    let total = epoch.max(0.0) as i64 + deslocamento_local_segundos();
    let dias = total.div_euclid(86_400);
    let resto = total.rem_euclid(86_400);
    // Civil a partir de dias (algoritmo de Howard Hinnant).
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let ano = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = if mes <= 2 { ano + 1 } else { ano };
    format!(
        "{:02}/{:02}/{:04} {:02}:{:02}",
        dia,
        mes,
        ano,
        resto / 3600,
        (resto % 3600) / 60
    )
}

/// Lê um JSON objeto; ausente/corrompido/não-objeto vira `None`
/// (quem chama usa o padrão, igual ao Python).
pub(crate) fn ler_json_objeto(caminho: &Path) -> Option<Value> {
    let texto = std::fs::read_to_string(caminho).ok()?;
    // BOM tolerado: arquivo gravado por PowerShell/Bloco de Notas
    // nao pode fazer perfil e configuracao cairem no padrao.
    json_objeto_de_texto(&texto)
}

/// Grava JSON legível de forma atômica (temporário + troca), para uma
/// queda no meio não deixar perfil pela metade.
pub(crate) fn gravar_json(caminho: &Path, valor: &Value) -> bool {
    let Some(pasta) = caminho.parent() else {
        return false;
    };
    if std::fs::create_dir_all(pasta).is_err() {
        return false;
    }
    let Ok(texto) = serde_json::to_string_pretty(valor) else {
        return false;
    };
    let temporario = caminho.with_extension("json.tmp");
    if std::fs::write(&temporario, texto).is_err() {
        return false;
    }
    std::fs::rename(&temporario, caminho).is_ok()
}

/// Converte o processo da crate win para o tipo do núcleo.
pub(crate) fn processo_core(p: &modo_foco_win::Processo) -> ProcessoCore {
    ProcessoCore {
        pid: p.pid,
        parent: p.ppid,
        name: p.nome.clone(),
        lower: p.nome_minusculo(),
        path: p.caminho.clone(),
        session: p.sessao,
        is_system: p.sistema,
        command_line: p.linha_comando.clone(),
        memory: (p.memoria_mb.max(0.0) * 1024.0 * 1024.0) as u64,
    }
}

/// Foto atual dos processos no formato do núcleo + janelas visíveis.
pub(crate) fn foto_processos() -> (Vec<ProcessoCore>, HashSet<u32>, u32, u32) {
    let brutos = modo_foco_win::listar_processos();
    let meu_pid = std::process::id();
    let pai_pid = brutos
        .iter()
        .find(|p| p.pid == meu_pid)
        .map(|p| p.ppid)
        .unwrap_or(0);
    let processos: Vec<ProcessoCore> = brutos.iter().map(processo_core).collect();
    let janelas: HashSet<u32> = modo_foco_win::janelas_visiveis()
        .into_iter()
        .map(|j| j.pid)
        .collect();
    (processos, janelas, meu_pid, pai_pid)
}

/// Uma linha da lista de aplicativos da tela.
#[derive(Clone, Debug)]
pub struct LinhaAplicativo {
    pub nome: String,
    pub lower: String,
    pub memoria_mb: f64,
    pub marcado: bool,
    pub travado: bool,
    pub filhos: Vec<String>,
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

/// Texto da lista do limitador, igual ao `linhas_status_cpu` do Python:
/// nunca mente (foco desligado, limitador desligado e erro aparecem),
/// histórico da ativação continua visível, corte em 50 linhas.
pub fn linhas_status_cpu(
    status: &[StatusCpu],
    desistidos: &[String],
    foco_ativo: bool,
    limitador_ligado: bool,
    erro: &str,
    historico: &[ItemHistorico],
) -> Vec<String> {
    if !foco_ativo {
        return vec!["Foco desativado: o limitador só vigia durante o foco.".to_string()];
    }
    let nomes_historico: BTreeSet<String> =
        historico.iter().map(|i| i.name.to_lowercase()).collect();
    let bases_historico: BTreeSet<String> = nomes_historico
        .iter()
        .map(|n| nome_base_cpu(n).to_lowercase())
        .collect();
    let nomes_desistidos: BTreeSet<String> = desistidos
        .iter()
        .map(|n| nome_base_cpu(n).to_lowercase())
        .collect();
    let mut linhas: Vec<String> = Vec::new();
    if !erro.is_empty() {
        linhas.push(format!("O limitador encontrou um erro: {erro}"));
    }
    if !limitador_ligado {
        linhas.push("Limitador desligado na opção acima.".to_string());
        for info in historico {
            let desistido =
                nomes_desistidos.contains(&nome_base_cpu(&info.name).to_lowercase());
            linhas.push(linha_historico_cpu(info, desistido));
        }
        return linhas;
    }
    let mut ordenado: Vec<&StatusCpu> = status.iter().collect();
    ordenado.sort_by(|a, b| b.uso.partial_cmp(&a.uso).unwrap_or(std::cmp::Ordering::Equal));
    let mut nomes_status: BTreeSet<String> = BTreeSet::new();
    for info in ordenado {
        nomes_status.insert(info.nome.to_lowercase());
        let mut linha = format!(
            "{}  -  usando {:.1}%  -  limite {:.1}%  ({} parte(s) do aplicativo)",
            info.nome, info.uso, info.teto, info.processos
        );
        if info.motivo.is_empty() {
            linha.push_str("  -  limitado");
        } else {
            linha.push_str(&format!("  -  {}", info.motivo));
        }
        linhas.push(linha);
    }
    let bases_status: BTreeSet<String> = nomes_status
        .iter()
        .map(|n| nome_base_cpu(n).to_lowercase())
        .collect();
    for nome in desistidos {
        let base = nome_base_cpu(nome).to_lowercase();
        if !bases_status.contains(&base) && !bases_historico.contains(&base) {
            linhas.push(format!(
                "{nome}  -  abre de novo toda hora; o limitador desistiu desta vez"
            ));
        }
    }
    for info in historico {
        if nomes_status.contains(&info.name.to_lowercase()) {
            continue;
        }
        let desistido = nomes_desistidos.contains(&nome_base_cpu(&info.name).to_lowercase());
        linhas.push(linha_historico_cpu(info, desistido));
    }
    if linhas.is_empty() {
        linhas.push(
            "Nada limitado nesta ativação, e ninguém acima do limite.".to_string(),
        );
    }
    if linhas.len() > 50 {
        let resto = linhas.len() - 50;
        linhas.truncate(50);
        linhas.push(format!("... e mais {resto} nesta ativação (lista cortada)"));
    }
    linhas
}

fn linha_historico_cpu(info: &ItemHistorico, desistido: bool) -> String {
    let desde = hora_local(info.desde);
    let mut linha = if info.limitado_agora {
        format!(
            "{}  -  limitado agora  -  usando {:.1}%  -  limite {:.1}%  ({} parte(s) do aplicativo)",
            info.name,
            info.uso.unwrap_or(0.0),
            info.teto,
            info.processos
        )
    } else if info.rodando == Some(true) {
        format!(
            "{}  -  já limitado nesta ativação  -  usando {:.1}% agora",
            info.name,
            info.uso.unwrap_or(0.0)
        )
    } else if info.rodando == Some(false) {
        format!("{}  -  já limitado nesta ativação; fechado", info.name)
    } else {
        format!("{}  -  já limitado nesta ativação", info.name)
    };
    linha.push_str(&format!("  -  pico {:.1}%  -  desde {desde}", info.pico));
    if desistido {
        linha.push_str("  -  abre de novo toda hora; o limitador desistiu desta vez");
    }
    linha
}

/// Perfis de foco preservando a ordem do arquivo (o Python usa dict).
pub type PerfisFoco = Vec<(String, Vec<String>)>;

fn perfis_de_valor(valor: &Value) -> PerfisFoco {
    let mut perfis: PerfisFoco = Vec::new();
    if let Some(objeto) = valor.as_object() {
        for (nome, aplicativos) in objeto {
            let lista: Vec<String> = aplicativos
                .as_array()
                .map(|itens| {
                    itens
                        .iter()
                        .filter_map(|i| i.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            perfis.push((nome.clone(), lista));
        }
    }
    perfis
}

fn perfis_para_valor(perfis: &PerfisFoco) -> Value {
    let mut objeto = Map::new();
    for (nome, aplicativos) in perfis {
        objeto.insert(nome.clone(), json!(aplicativos));
    }
    Value::Object(objeto)
}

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
        trabalhador::iniciar(rx_comandos, tx_eventos);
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
            foco_ativo: self.foco_ativo,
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

    pub fn nomes_perfis(&self) -> Vec<String> {
        self.perfis.iter().map(|(n, _)| n.clone()).collect()
    }

    pub fn aplicativos_do_perfil(&self, nome: &str) -> Vec<String> {
        self.perfis
            .iter()
            .find(|(n, _)| n == nome)
            .map(|(_, apps)| apps.clone())
            .unwrap_or_default()
    }

    /// Troca o perfil selecionado e recarrega as marcações dele.
    pub fn selecionar_perfil(&mut self, nome: &str) {
        if !self.perfis.iter().any(|(n, _)| n == nome) {
            return;
        }
        self.perfil_atual = nome.to_string();
        self.marcados = self
            .aplicativos_do_perfil(nome)
            .into_iter()
            .map(|a| a.to_lowercase())
            .collect();
        self.definir_config("perfil_foco_selecionado", json!(nome));
    }

    /// Salva as marcações atuais no perfil (só aplicativo conhecido,
    /// sem WebView2: ela vai junto do dono, nunca para o arquivo).
    pub fn salvar_perfil_atual(&mut self) {
        let conhecidos = aplicativos_conhecidos_perfil();
        let mut aplicativos: Vec<String> = self
            .marcados
            .iter()
            .filter(|m| conhecidos.contains(*m))
            .cloned()
            .collect();
        aplicativos.sort();
        if let Some((_, lista)) = self
            .perfis
            .iter_mut()
            .find(|(n, _)| *n == self.perfil_atual)
        {
            *lista = aplicativos;
        }
        self.salvar_perfis();
        self.registrar(&format!("Perfil \"{}\" salvo.", self.perfil_atual));
    }

    pub fn novo_perfil(&mut self, nome: &str) -> Result<(), String> {
        let nome = nome.trim();
        if nome.is_empty() {
            return Err("Dê um nome ao perfil.".to_string());
        }
        if self.perfis.iter().any(|(n, _)| n == nome) {
            return Err("Já existe um perfil com esse nome.".to_string());
        }
        let copia = self.aplicativos_do_perfil(&self.perfil_atual.clone());
        self.perfis.push((nome.to_string(), copia));
        self.salvar_perfis();
        self.selecionar_perfil(nome);
        Ok(())
    }

    pub fn excluir_perfil_atual(&mut self) -> Result<(), String> {
        if self.perfis.len() <= 1 {
            return Err("Precisa sobrar pelo menos um perfil.".to_string());
        }
        let nome = self.perfil_atual.clone();
        self.perfis.retain(|(n, _)| *n != nome);
        self.vinculos.retain(|_, perfil| *perfil != nome);
        if let Some(links) = self
            .dados_prioridade
            .get_mut("links")
            .and_then(|v| v.as_object_mut())
        {
            links.remove(&nome);
        }
        self.salvar_prioridades();
        self.salvar_vinculos();
        self.salvar_perfis();
        let primeiro = self.perfis[0].0.clone();
        self.selecionar_perfil(&primeiro);
        self.registrar(&format!("Perfil \"{nome}\" excluído."));
        Ok(())
    }

    // ---- lista de aplicativos ------------------------------------

    /// Grupos conhecidos rodando agora, com marcação e travamento.
    pub fn listar_aplicativos(&self) -> Vec<LinhaAplicativo> {
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = group_apps(&processos, &janelas, meu_pid, pai_pid);
        self.linhas_de_grupos(&grupos)
    }

    pub(crate) fn linhas_de_grupos(&self, grupos: &[Grupo]) -> Vec<LinhaAplicativo> {
        let travados = ajudantes_travados(grupos, &self.marcados);
        grupos
            .iter()
            .map(|g| LinhaAplicativo {
                nome: g.name.clone(),
                lower: g.lower.clone(),
                memoria_mb: g.memory as f64 / (1024.0 * 1024.0),
                marcado: self.marcados.contains(&g.lower),
                travado: travados.contains(&g.lower) && !self.marcados.contains(&g.lower),
                filhos: linhas_filhos(g, grupos),
            })
            .collect()
    }

    /// Marca/desmarca um aplicativo e quem vai junto com ele
    /// (dependências, ajudantes e WebView2 do dono, sem cadeia).
    pub fn alternar_marcacao(&mut self, lower: &str, marcar: bool) {
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = group_apps(&processos, &janelas, meu_pid, pai_pid);
        let mut conjunto: BTreeSet<String> = BTreeSet::new();
        conjunto.insert(lower.to_string());
        for outro in grupos_que_vao_junto(lower, &grupos) {
            conjunto.insert(outro.lower);
        }
        for dep in with_dependencies([lower]) {
            conjunto.insert(dep);
        }
        if marcar {
            self.marcados.extend(conjunto);
        } else {
            for item in conjunto {
                self.marcados.remove(&item);
            }
        }
    }

    pub fn ram_status(&self) -> Option<modo_foco_win::RamStatus> {
        modo_foco_win::ram_status()
    }

    pub fn nucleos_fisicos(&self) -> u32 {
        modo_foco_win::nucleos_fisicos()
            .or_else(modo_foco_win::nucleos_logicos)
            .unwrap_or(1)
            .max(1)
    }


    // ---- vínculos de processo ------------------------------------

    fn salvar_vinculos(&mut self) {
        let objeto: Map<String, Value> = self
            .vinculos
            .iter()
            .map(|(exe, perfil)| (exe.clone(), json!(perfil)))
            .collect();
        self.definir_config("vinculos_processo", Value::Object(objeto));
    }

    /// Vincula um aplicativo (nome com ou sem .exe, caminho é reduzido
    /// ao nome) ao perfil escolhido.
    pub fn vincular(&mut self, texto: &str, perfil: &str) -> Result<String, String> {
        let base = texto
            .trim()
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        if base.is_empty() {
            return Err("Escreva o nome do aplicativo, tipo jogo.exe.".to_string());
        }
        let exe = if base.ends_with(".exe") {
            base
        } else {
            format!("{base}.exe")
        };
        if !self.perfis.iter().any(|(n, _)| n == perfil) {
            return Err("Escolha um perfil que existe.".to_string());
        }
        self.vinculos.insert(exe.clone(), perfil.to_string());
        self.salvar_vinculos();
        self.registrar(&format!("{exe} vinculado ao perfil \"{perfil}\"."));
        Ok(exe)
    }

    pub fn remover_vinculo(&mut self, exe: &str) {
        if self.vinculos.remove(exe).is_some() {
            self.salvar_vinculos();
            self.registrar(&format!("Vínculo de {exe} removido."));
        }
    }

    // ---- prioridade ----------------------------------------------

    pub fn nomes_prioridade(&self) -> Vec<String> {
        self.dados_prioridade
            .get("profiles")
            .and_then(|v| v.as_object())
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub fn prioridade_selecionada(&self) -> String {
        self.dados_prioridade
            .get("selected")
            .and_then(|v| v.as_str())
            .unwrap_or("Padrao")
            .to_string()
    }

    pub fn selecionar_prioridade(&mut self, nome: &str) {
        if let Some(objeto) = self.dados_prioridade.as_object_mut() {
            objeto.insert("selected".to_string(), json!(nome));
        }
        self.salvar_prioridades();
        self.enviar_config_trabalhador();
    }

    /// Níveis salvos do perfil de prioridade selecionado.
    pub fn niveis_prioridade(&self) -> BTreeMap<String, String> {
        let selecionada = self.prioridade_selecionada();
        self.dados_prioridade
            .get("profiles")
            .and_then(|p| p.get(&selecionada))
            .and_then(|v| v.as_object())
            .map(|o| {
                o.iter()
                    .filter_map(|(exe, nivel)| {
                        nivel.as_str().map(|n| (exe.clone(), n.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Salva os níveis marcados, preservando aplicativo fechado que
    /// não aparece na lista (desmarcar só tira quem está visível).
    pub fn salvar_prioridade(&mut self, marcados: &BTreeMap<String, String>, visiveis: &BTreeSet<String>) {
        let selecionada = self.prioridade_selecionada();
        let mut niveis = self.niveis_prioridade();
        for exe in visiveis {
            niveis.remove(exe);
        }
        for (exe, nivel) in marcados {
            if priority_level(nivel).is_some() {
                niveis.insert(exe.clone(), nivel.clone());
            }
        }
        if let Some(perfis) = self
            .dados_prioridade
            .get_mut("profiles")
            .and_then(|v| v.as_object_mut())
        {
            let objeto: Map<String, Value> = niveis
                .into_iter()
                .map(|(exe, nivel)| (exe, json!(nivel)))
                .collect();
            perfis.insert(selecionada, Value::Object(objeto));
        }
        self.salvar_prioridades();
        self.enviar_config_trabalhador();
        self.registrar("Perfil de prioridade salvo.");
    }

    pub fn novo_perfil_prioridade(&mut self, nome: &str) -> Result<(), String> {
        let nome = nome.trim();
        if nome.is_empty() {
            return Err("Dê um nome ao perfil.".to_string());
        }
        if self.nomes_prioridade().iter().any(|n| n == nome) {
            return Err("Já existe um perfil com esse nome.".to_string());
        }
        if let Some(perfis) = self
            .dados_prioridade
            .get_mut("profiles")
            .and_then(|v| v.as_object_mut())
        {
            perfis.insert(nome.to_string(), json!({}));
        }
        self.selecionar_prioridade(nome);
        Ok(())
    }

    pub fn excluir_prioridade_selecionada(&mut self) -> Result<(), String> {
        let nomes = self.nomes_prioridade();
        if nomes.len() <= 1 {
            return Err("Precisa sobrar pelo menos um perfil.".to_string());
        }
        let selecionada = self.prioridade_selecionada();
        if let Some(perfis) = self
            .dados_prioridade
            .get_mut("profiles")
            .and_then(|v| v.as_object_mut())
        {
            perfis.remove(&selecionada);
        }
        if let Some(links) = self
            .dados_prioridade
            .get_mut("links")
            .and_then(|v| v.as_object_mut())
        {
            for lista in links.values_mut() {
                if let Some(itens) = lista.as_array_mut() {
                    itens.retain(|i| i.as_str() != Some(selecionada.as_str()));
                }
            }
        }
        let primeira = self.nomes_prioridade().into_iter().next().unwrap_or_default();
        self.selecionar_prioridade(&primeira);
        self.registrar(&format!("Perfil de prioridade \"{selecionada}\" excluído."));
        Ok(())
    }

    /// Perfis de foco ligados ao perfil de prioridade selecionado.
    pub fn ligacoes_prioridade(&self) -> Vec<String> {
        let selecionada = self.prioridade_selecionada();
        let mut ligados: Vec<String> = Vec::new();
        if let Some(links) = self
            .dados_prioridade
            .get("links")
            .and_then(|v| v.as_object())
        {
            for (foco, lista) in links {
                let tem = lista
                    .as_array()
                    .map(|itens| itens.iter().any(|i| i.as_str() == Some(selecionada.as_str())))
                    .unwrap_or(false);
                if tem {
                    ligados.push(foco.clone());
                }
            }
        }
        ligados
    }

    pub fn alternar_ligacao_prioridade(&mut self, perfil_foco: &str, ligar: bool) {
        let selecionada = self.prioridade_selecionada();
        if let Some(links) = self
            .dados_prioridade
            .get_mut("links")
            .and_then(|v| v.as_object_mut())
        {
            let lista = links
                .entry(perfil_foco.to_string())
                .or_insert_with(|| json!([]));
            if let Some(itens) = lista.as_array_mut() {
                itens.retain(|i| i.as_str() != Some(selecionada.as_str()));
                if ligar {
                    itens.push(json!(selecionada));
                }
            }
        }
        self.salvar_prioridades();
        self.enviar_config_trabalhador();
    }

    /// Aplica agora os níveis marcados nos aplicativos rodando
    /// (botão manual; sem foco também funciona).
    pub fn aplicar_prioridade_agora(&mut self, marcados: &BTreeMap<String, String>) {
        let (processos, _, _, _) = foto_processos();
        let mut aplicados = 0usize;
        for processo in &processos {
            if let Some(nivel) = marcados.get(&processo.lower) {
                if let Some(classe) = priority_level(nivel) {
                    if let Some(prioridade) = PrioridadeProcesso::de_valor(classe) {
                        if modo_foco_win::definir_prioridade_processo(processo.pid, prioridade) {
                            aplicados += 1;
                        }
                    }
                }
            }
        }
        self.registrar(&format!(
            "Prioridade aplicada em {aplicados} processo(s)."
        ));
    }

    // ---- limitador, fundo e válvula (configurações) --------------

    pub fn limitador_ligado(&self) -> bool {
        self.config_bool("limitador_cpu_ligado", false)
    }

    pub fn teto_limitador(&self) -> (String, f64, f64) {
        teto_do_config(&self.config, self.nucleos_fisicos())
    }

    pub fn definir_limitador(&mut self, ligado: bool, opcao: &str, personalizado: f64, espera_seg: i64) {
        let base = self.nucleos_fisicos().max(1) as f64;
        if let Some(objeto) = self.config.as_object_mut() {
            objeto.insert("limitador_cpu_ligado".to_string(), json!(ligado));
            objeto.insert("limitador_cpu_opcao".to_string(), json!(opcao));
            objeto.insert(
                "limitador_cpu_personalizado_percent".to_string(),
                json!(personalizado),
            );
            objeto.insert(
                "limitador_cpu_gatilho_seg".to_string(),
                json!(espera_seg.clamp(0, 30)),
            );
            // Compatibilidade com o Python, que grava o teto e o
            // equivalente em núcleos junto da opção.
            let teto = match opcao {
                "Meio núcleo" => 50.0 / base,
                "Dois núcleos" => 200.0 / base,
                "Personalizado" => personalizado,
                _ => 100.0 / base,
            };
            objeto.insert("limitador_cpu_percent".to_string(), json!(teto));
            objeto.insert(
                "limitador_cpu_nucleos".to_string(),
                json!(teto * base / 100.0),
            );
            objeto.insert(
                "limitador_cpu_personalizado".to_string(),
                json!(personalizado * base / 100.0),
            );
        }
        self.salvar_config();
        self.enviar_config_trabalhador();
    }

    pub fn espera_limitador(&self) -> i64 {
        self.config
            .get("limitador_cpu_gatilho_seg")
            .and_then(|v| v.as_i64())
            .unwrap_or(3)
            .clamp(0, 30)
    }

    pub fn afinidade_ligada(&self) -> bool {
        self.config_bool("afinidade_ligada", false)
    }

    pub fn nucleos_fundo(&self) -> i64 {
        let valor = self
            .config
            .get("afinidade_nucleos_fundo")
            .and_then(|v| v.as_i64())
            .unwrap_or(2);
        clamp_nucleos_fundo(valor, self.nucleos_fisicos() as i64)
    }

    pub fn opcoes_nucleos_fundo(&self) -> Vec<i64> {
        opcoes_nucleos_fundo(self.nucleos_fisicos() as i64)
    }

    pub fn disco_ligado(&self) -> bool {
        self.config_bool("prioridade_disco_ligada", false)
    }

    pub fn definir_fundo(&mut self, afinidade: bool, nucleos: i64, disco: bool) {
        if let Some(objeto) = self.config.as_object_mut() {
            objeto.insert("afinidade_ligada".to_string(), json!(afinidade));
            objeto.insert("afinidade_nucleos_fundo".to_string(), json!(nucleos));
            objeto.insert("prioridade_disco_ligada".to_string(), json!(disco));
        }
        self.salvar_config();
        self.enviar_config_trabalhador();
    }

    pub fn valvula_ligada(&self) -> bool {
        valvula_ligada(&self.config)
    }

    pub fn valvula_limite_cpu(&self) -> f64 {
        valvula_cpu_percent(&self.config)
    }

    pub fn definir_valvula(&mut self, ligada: bool, limite_cpu: f64) {
        if let Some(objeto) = self.config.as_object_mut() {
            objeto.insert("valvula_escape_ligada".to_string(), json!(ligada));
            objeto.insert(
                "valvula_cpu_propria_percent".to_string(),
                json!(limite_cpu.clamp(1.0, 50.0)),
            );
        }
        self.salvar_config();
        self.valvula = ValvulaEscape::new(ligada, limite_cpu);
        self.enviar_config_trabalhador();
    }

    /// Registro da válvula gravado nas configurações (últimas 50).
    pub fn registro_valvula(&self) -> Vec<String> {
        self.config
            .get("valvula_registro")
            .and_then(|v| v.as_array())
            .map(|itens| {
                itens
                    .iter()
                    .filter_map(|item| {
                        let quando = item.get("quando").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let motivo = item.get("motivo").and_then(|v| v.as_str()).unwrap_or("");
                        Some(format!("[{}] {}", data_hora_local(quando), motivo))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Aplica um evento da válvula: grava registro e pendente, escreve
    /// no registro da aba Foco e executa a ação final quando ela vem.
    pub(crate) fn aplicar_evento_valvula(&mut self, evento: EventoValvula) {
        let agora = agora_epoch();
        let entrada = json!({
            "quando": agora,
            "tipo": evento.tipo,
            "motivo": evento.motivo,
            "grave": evento.grave,
            "ignorado": evento.ignorado,
            "vezes": evento.vezes,
        });
        if let Some(objeto) = self.config.as_object_mut() {
            let registro = objeto
                .entry("valvula_registro".to_string())
                .or_insert_with(|| json!([]));
            if let Some(itens) = registro.as_array_mut() {
                itens.push(entrada);
                if itens.len() > 50 {
                    let excesso = itens.len() - 50;
                    itens.drain(..excesso);
                }
            }
            let pendentes = objeto
                .entry("valvula_pendentes".to_string())
                .or_insert_with(|| json!([]));
            if let Some(itens) = pendentes.as_array_mut() {
                itens.push(json!(evento.motivo));
                if itens.len() > 10 {
                    let excesso = itens.len() - 10;
                    itens.drain(..excesso);
                }
            }
        }
        self.pendentes.push(evento.motivo.clone());
        if self.pendentes.len() > 10 {
            let excesso = self.pendentes.len() - 10;
            self.pendentes.drain(..excesso);
        }
        self.salvar_config();
        self.registrar(&format!("Válvula de escape: {}", evento.motivo));
        match evento.acao.as_str() {
            "limitador" => {
                self.definir_config_bool("limitador_cpu_ligado", false);
                self.registrar("Válvula de escape desligou o limitador de CPU.");
            }
            "fundo" => {
                if let Some(objeto) = self.config.as_object_mut() {
                    objeto.insert("afinidade_ligada".to_string(), json!(false));
                    objeto.insert("prioridade_disco_ligada".to_string(), json!(false));
                }
                self.salvar_config();
                self.enviar_config_trabalhador();
                self.registrar(
                    "Válvula de escape desligou núcleos e disco do fundo.",
                );
            }
            "foco" | "tudo" => {
                if self.foco_ativo {
                    self.desativar_foco();
                    self.registrar("Válvula de escape desativou o foco.");
                }
            }
            _ => {}
        }
    }

    /// Avisos pendentes da válvula, mostrados ao desativar/reabrir.
    pub fn tomar_pendentes(&mut self) -> Vec<String> {
        let pendentes = std::mem::take(&mut self.pendentes);
        if !pendentes.is_empty() {
            if let Some(objeto) = self.config.as_object_mut() {
                objeto.insert("valvula_pendentes".to_string(), json!([]));
            }
            self.salvar_config();
        }
        pendentes
    }

    // ---- ativar e desativar --------------------------------------

    /// Permitidos da ativação: marcações atuais + dependências +
    /// WebView2 dos donos permitidos. Permitido fechado continua
    /// permitido (quando abrir, não fecha).
    pub(crate) fn permitidos_da_ativacao(&self, grupos: &[Grupo]) -> BTreeSet<String> {
        let base: BTreeSet<String> = self
            .marcados
            .iter()
            .filter(|m| !m.starts_with("webview2:"))
            .cloned()
            .collect();
        let com_dependencias = with_dependencies(base.iter().map(|s| s.as_str()));
        expand_webview_allowed(&com_dependencias, grupos)
    }

    /// O que vai fechar se ativar agora (nomes para a confirmação).
    /// Vazio também ativa: foco sem nada para fechar é foco válido.
    pub fn o_que_vai_fechar(&self) -> Result<Vec<String>, String> {
        if self.atualizando {
            return Err(
                "Atualização em andamento: espere terminar para ativar o foco."
                    .to_string(),
            );
        }
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = group_apps(&processos, &janelas, meu_pid, pai_pid);
        let permitidos = self.permitidos_da_ativacao(&grupos);
        Ok(grupos
            .iter()
            .filter(|g| !permitidos.contains(&g.lower))
            .map(|g| g.name.clone())
            .collect())
    }

    /// Ativa de verdade: confere cada fechamento na válvula, fecha com
    /// educação (dono antes, WebView2 por último), prioridade alta nos
    /// permitidos, energia máxima, barra quieta e estado.json.
    pub fn ativar_foco(&mut self) -> Result<(), String> {
        if self.foco_ativo {
            return Ok(());
        }
        if self.atualizando {
            return Err(
                "Atualização em andamento: espere terminar para ativar o foco."
                    .to_string(),
            );
        }
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = group_apps(&processos, &janelas, meu_pid, pai_pid);
        let permitidos = self.permitidos_da_ativacao(&grupos);
        // Conferência da válvula antes de fechar qualquer coisa.
        let mut para_fechar: Vec<Grupo> = Vec::new();
        for grupo in grupos.iter().filter(|g| !permitidos.contains(&g.lower)) {
            if let Some(evento) = self.valvula.conferir_fechamento(&grupo.lower) {
                let acao = evento.acao.clone();
                self.aplicar_evento_valvula(evento);
                if acao == "tudo" {
                    return Err(
                        "Válvula de escape: fechamento fora da lista se repetiu; \
                         nada foi fechado."
                            .to_string(),
                    );
                }
                continue; // ignora este e continua o resto
            }
            para_fechar.push(grupo.clone());
        }
        let reabrir = self.config_bool("reabrir_fechadas", true);
        let fechados = fechar_grupos(&para_fechar, &processos);
        let caminhos: Vec<String> = if reabrir {
            let mut unicos: Vec<String> = fechados;
            unicos.sort();
            unicos.dedup();
            unicos
        } else {
            Vec::new()
        };
        // Prioridade alta no que ficou rodando do perfil.
        for processo in &processos {
            if permitidos.contains(&processo.lower) {
                modo_foco_win::definir_prioridade_processo(
                    processo.pid,
                    PrioridadeProcesso::Alta,
                );
            }
        }
        let plano_anterior = modo_foco_win::plano_energia_atual();
        modo_foco_win::definir_plano_energia(modo_foco_win::PLANO_ALTO_DESEMPENHO);
        let barra_anterior = modo_foco_win::barra_tarefas_quieta();
        let estado = json!({
            "closed_paths": caminhos,
            "previous_scheme": plano_anterior,
            "taskbar_before": {
                "SearchboxTaskbarMode": barra_anterior.as_ref().and_then(|b| b.pesquisa),
                "TaskbarDa": barra_anterior.as_ref().and_then(|b| b.widgets),
            },
            "allowed": permitidos.iter().collect::<Vec<_>>(),
        });
        gravar_json(&self.pasta_dados.join("estado.json"), &estado);
        self.foco_ativo = true;
        self.permitidos_sessao = permitidos;
        self.perfil_em_uso = self.perfil_atual.clone();
        self.limitados_status.clear();
        self.limitados_historico.clear();
        self.desistidos.clear();
        self.erro_limitador.clear();
        self.enviar_config_trabalhador();
        self.registrar(&format!(
            "Foco ativado com o perfil \"{}\".",
            self.perfil_em_uso
        ));
        Ok(())
    }

    /// Aceita uma oferta: seleciona perfil (e prioridade, se veio),
    /// marca o aplicativo como permitido e ativa.
    pub fn aceitar_oferta(&mut self, oferta: &Oferta) -> Result<(), String> {
        self.selecionar_perfil(&oferta.perfil);
        self.marcados.insert(oferta.aplicativo.clone());
        for dep in dependencies_of(&oferta.aplicativo) {
            self.marcados.insert(dep.to_string());
        }
        self.aplicativo_sessao = Some(oferta.aplicativo.clone());
        self.prioridade_sessao = Some(oferta.prioridade.clone());
        if let Some(prioridade) = &oferta.prioridade {
            self.selecionar_prioridade(prioridade);
        }
        self.ativar_foco()
    }

    /// Desativa restaurando tudo: energia, barra, prioridade normal,
    /// reabre o que fechou (aplicativo, não a sessão) e limpa o estado.
    pub fn desativar_foco(&mut self) {
        if !self.foco_ativo {
            return;
        }
        self.foco_ativo = false;
        // Trabalhadora para de vigiar/limitar e restaura fundo antes.
        self.enviar_config_trabalhador();
        let estado = ler_json_objeto(&self.pasta_dados.join("estado.json"))
            .unwrap_or_else(|| json!({}));
        if let Some(plano) = estado.get("previous_scheme").and_then(|v| v.as_str()) {
            modo_foco_win::definir_plano_energia(plano);
        }
        let barra = modo_foco_win::ValoresBarraTarefas {
            pesquisa: estado
                .get("taskbar_before")
                .and_then(|b| b.get("SearchboxTaskbarMode"))
                .and_then(|v| v.as_u64())
                .map(|v| v as u32),
            widgets: estado
                .get("taskbar_before")
                .and_then(|b| b.get("TaskbarDa"))
                .and_then(|v| v.as_u64())
                .map(|v| v as u32),
        };
        // Igual ao Python: valor antigo ausente não é restaurado nem
        // apagado; só volta o que existia.
        if barra.pesquisa.is_some() || barra.widgets.is_some() {
            modo_foco_win::restaurar_barra_tarefas(&barra);
        }
        let (processos, _, _, _) = foto_processos();
        for processo in &processos {
            if self.permitidos_sessao.contains(&processo.lower) {
                modo_foco_win::definir_prioridade_processo(
                    processo.pid,
                    PrioridadeProcesso::Normal,
                );
            }
        }
        if let Some(caminhos) = estado.get("closed_paths").and_then(|v| v.as_array()) {
            for caminho in caminhos.iter().filter_map(|c| c.as_str()) {
                let nome = caminho
                    .rsplit(['\\', '/'])
                    .next()
                    .unwrap_or("")
                    .to_lowercase();
                // Ajudante interno não reabre sozinho: o dono traz ele.
                if [
                    "helper",
                    "webhelper",
                    "crashpad",
                    "update",
                    "webview",
                    "widget",
                    "textinput",
                    "backgroundtask",
                    "feedprovider",
                    "crossdevice",
                    "gamebar",
                    "gamingservices",
                ]
                .iter()
                .any(|palavra| nome.contains(palavra))
                {
                    continue;
                }
                let pasta = Path::new(caminho).parent();
                modo_foco_win::abrir_caminho(caminho, pasta);
            }
        }
        let _ = std::fs::remove_file(self.pasta_dados.join("estado.json"));
        self.permitidos_sessao.clear();
        self.aplicativo_sessao = None;
        self.prioridade_sessao = None;
        self.limitados_status.clear();
        self.limitados_historico.clear();
        self.desistidos.clear();
        self.erro_limitador.clear();
        self.enviar_config_trabalhador();
        self.registrar("Foco desativado: tudo voltou ao normal.");
    }

    // ---- assistente, atalho e cópias antigas ---------------------

    /// Itens do assistente para esta abertura (tudo na instalação pura,
    /// só o novo na atualização). Vazio = nada a apresentar.
    pub fn itens_assistente(&self) -> Vec<&'static modo_foco_core::data::EtapaAssistente> {
        let apresentada = self
            .config
            .get("assistente_versao_apresentada")
            .and_then(|v| v.as_str());
        if self.instalacao_pura {
            return etapas_assistente(None, true);
        }
        match apresentada {
            Some(versao) if !versao.is_empty() => etapas_assistente(Some(versao), false),
            // Usava antes do assistente existir: apresenta desde a 1.13.
            _ => etapas_assistente(Some("1.13.0.0"), false),
        }
    }

    pub fn concluir_assistente(&mut self, itens: &[&modo_foco_core::data::EtapaAssistente]) {
        let versao = versao_apresentada_apos(itens, VERSION);
        self.definir_config("assistente_versao_apresentada", json!(versao));
    }

    pub fn rever_assistente(&self) -> Vec<&'static modo_foco_core::data::EtapaAssistente> {
        etapas_assistente(None, true)
    }

    /// Atalho na Área de Trabalho ou fixado já existe? (pergunta do
    /// cartão só aparece sem nenhum dos dois, igual ao Python.)
    pub fn atalho_existe(&self) -> bool {
        let mut candidatos: Vec<PathBuf> = Vec::new();
        if let Some(area) = modo_foco_win::pasta_area_trabalho() {
            candidatos.push(area.join("Modo Foco.lnk"));
        }
        if let Some(fixados) = modo_foco_win::pasta_atalhos_fixados() {
            candidatos.push(fixados.join("Modo Foco.lnk"));
        }
        candidatos.iter().any(|c| c.exists())
    }

    pub fn nao_perguntar_atalho(&self) -> bool {
        self.config_bool("nao_perguntar_atalho", false)
    }

    pub fn definir_nao_perguntar_atalho(&mut self) {
        self.definir_config_bool("nao_perguntar_atalho", true);
    }

    /// Cria o atalho na Área de Trabalho (WScript.Shell via PowerShell,
    /// igual ao Python; caminho por variável de ambiente, sem injeção).
    pub fn criar_atalho(&mut self) -> bool {
        let Some(area) = modo_foco_win::pasta_area_trabalho() else {
            return false;
        };
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let destino = area.join("Modo Foco.lnk");
        let ok = criar_atalho_lnk(&destino, &exe, &self.pasta_app);
        if ok {
            self.registrar("Atalho criado na Área de Trabalho.");
        }
        ok
    }

    /// Cópias antigas na pasta do aplicativo que ainda pedem pergunta
    /// (assinatura mantida não pergunta de novo).
    pub fn copias_antigas_pendentes(&self) -> Vec<String> {
        if self.foco_ativo {
            return Vec::new();
        }
        let copias = copias_antigas_para_limpar(
            &self.pasta_app,
            self.pasta_usuario.as_deref(),
            Some(&self.pasta_dados),
            self.foco_ativo,
        );
        if copias.is_empty() {
            return Vec::new();
        }
        let assinaturas = assinaturas_copias(&self.pasta_app, &copias);
        let mantidas: Vec<Value> = self
            .config
            .get("copias_antigas_mantidas")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if !assinaturas.is_empty()
            && assinaturas.iter().all(|a| mantidas.contains(a))
        {
            return Vec::new();
        }
        copias
    }

    pub fn excluir_copias_antigas(&mut self) -> bool {
        let copias = copias_antigas_para_limpar(
            &self.pasta_app,
            self.pasta_usuario.as_deref(),
            Some(&self.pasta_dados),
            self.foco_ativo,
        );
        if copias.is_empty() || self.foco_ativo {
            return false;
        }
        let caminhos: Vec<PathBuf> = copias.iter().map(|n| self.pasta_app.join(n)).collect();
        let ok = modo_foco_win::enviar_para_lixeira(&caminhos);
        if ok {
            self.registrar("Cópias antigas mandadas para a Lixeira.");
        }
        ok
    }

    pub fn manter_copias_antigas(&mut self) {
        let copias = copias_antigas_para_limpar(
            &self.pasta_app,
            self.pasta_usuario.as_deref(),
            Some(&self.pasta_dados),
            self.foco_ativo,
        );
        let assinaturas = assinaturas_copias(&self.pasta_app, &copias);
        self.definir_config("copias_antigas_mantidas", json!(assinaturas));
    }

    // ---- exportar e importar -------------------------------------

    /// Exportações prontas de todos os perfis (foco e prioridade),
    /// do jeito salvo; marcação mexida sem salvar não vai.
    pub fn exportacoes_disponiveis(&self) -> Vec<(String, String, Value)> {
        // (tipo, nome, exportação)
        let mut saida: Vec<(String, String, Value)> = Vec::new();
        for (nome, aplicativos) in &self.perfis {
            let prioridades = prioridades_ligadas_ao_perfil(&self.dados_prioridade, nome);
            let vinculados: Vec<String> = self
                .vinculos
                .iter()
                .filter(|(_, perfil)| *perfil == nome)
                .map(|(exe, _)| exe.clone())
                .collect();
            saida.push((
                "foco".to_string(),
                nome.clone(),
                montar_exportacao_foco(nome, aplicativos, &prioridades, &vinculados),
            ));
        }
        if let Some(perfis) = self
            .dados_prioridade
            .get("profiles")
            .and_then(|v| v.as_object())
        {
            for (nome, niveis_valor) in perfis {
                let niveis: BTreeMap<String, String> = niveis_valor
                    .as_object()
                    .map(|o| {
                        o.iter()
                            .filter_map(|(exe, nivel)| {
                                nivel.as_str().map(|n| (exe.clone(), n.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let focos: Vec<String> = self
                    .dados_prioridade
                    .get("links")
                    .and_then(|v| v.as_object())
                    .map(|links| {
                        links
                            .iter()
                            .filter(|(_, lista)| {
                                lista
                                    .as_array()
                                    .map(|itens| {
                                        itens.iter().any(|i| i.as_str() == Some(nome.as_str()))
                                    })
                                    .unwrap_or(false)
                            })
                            .map(|(foco, _)| foco.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                saida.push((
                    "prioridade".to_string(),
                    nome.clone(),
                    montar_exportacao_prioridade(nome, &niveis, &focos),
                ));
            }
        }
        saida
    }

    /// Grava as exportações marcadas: juntas num arquivo só ou um por
    /// perfil, na pasta escolhida. Devolve os arquivos criados.
    pub fn exportar(
        &mut self,
        marcados: &[(String, String)],
        juntar: bool,
        pasta_destino: &Path,
        substituir_existentes: bool,
    ) -> Result<Vec<PathBuf>, String> {
        let disponiveis = self.exportacoes_disponiveis();
        let escolhidas: Vec<Value> = disponiveis
            .iter()
            .filter(|(tipo, nome, _)| {
                marcados.iter().any(|(t, n)| t == tipo && n == nome)
            })
            .map(|(_, _, exportacao)| exportacao.clone())
            .collect();
        if escolhidas.is_empty() {
            return Err("Marque pelo menos um perfil para exportar.".to_string());
        }
        let mut criados: Vec<PathBuf> = Vec::new();
        if juntar {
            let nome = "modo-foco-perfis.json";
            let destino = pasta_destino.join(nome);
            if !gravar_json(&destino, &montar_exportacao_perfis(escolhidas)) {
                return Err("Não consegui gravar o arquivo de perfis.".to_string());
            }
            criados.push(destino);
        } else {
            let existentes: Vec<String> = std::fs::read_dir(pasta_destino)
                .map(|itens| {
                    itens
                        .filter_map(|i| i.ok())
                        .map(|i| i.file_name().to_string_lossy().to_string())
                        .collect()
                })
                .unwrap_or_default();
            let nomes = nomes_arquivos_exportacao(&escolhidas, &existentes, substituir_existentes);
            for (exportacao, nome) in escolhidas.iter().zip(nomes.iter()) {
                let destino = pasta_destino.join(nome);
                if !gravar_json(&destino, exportacao) {
                    return Err(format!("Não consegui gravar {nome}."));
                }
                criados.push(destino);
            }
        }
        self.registrar(&format!(
            "Exportado: {} arquivo(s) de perfil.",
            criados.len()
        ));
        Ok(criados)
    }

    /// Valida um arquivo de importação sem tocar em nada. Devolve as
    /// exportações normalizadas e quais nomes já existem (para a
    /// pergunta substituir/guardar os dois, perfil por perfil).
    pub fn validar_importacao_arquivo(
        &self,
        caminho: &Path,
    ) -> Result<Vec<Value>, String> {
        if self.foco_ativo {
            return Err(
                "Desative o foco para importar perfil.".to_string(),
            );
        }
        let tamanho = std::fs::metadata(caminho)
            .map(|m| m.len() as usize)
            .unwrap_or(usize::MAX);
        if tamanho > LIMITE_ARQUIVO_PERFIL_BYTES {
            return Err("Arquivo grande demais para ser perfil do Modo Foco.".to_string());
        }
        let texto = std::fs::read_to_string(caminho)
            .map_err(|_| "Não consegui ler esse arquivo.".to_string())?;
        let dados: Value = json_de_texto(&texto)
            .ok_or_else(|| "Esse arquivo não é um perfil do Modo Foco.".to_string())?;
        let foco_existentes: BTreeSet<String> =
            self.perfis.iter().map(|(n, _)| n.clone()).collect();
        let prio_existentes: BTreeSet<String> =
            self.nomes_prioridade().into_iter().collect();
        validar_importacoes(&dados, &foco_existentes, &prio_existentes)
    }

    /// Aplica a importação já validada e decidida (substituir ou
    /// guardar os dois, na mesma ordem das exportações).
    pub fn aplicar_importacao(&mut self, exportacoes: &[Value], substituicoes: &[bool]) {
        let perfis_valor = perfis_para_valor(&self.perfis);
        let (finais, novos_perfis, nova_prioridade, novos_vinculos) = aplicar_importacoes(
            exportacoes,
            &perfis_valor,
            &self.dados_prioridade,
            substituicoes,
            &self.vinculos,
        );
        self.perfis = perfis_de_valor(&novos_perfis);
        self.dados_prioridade = migrate_priority_data(&nova_prioridade);
        self.vinculos = novos_vinculos;
        self.salvar_perfis();
        self.salvar_prioridades();
        self.salvar_vinculos();
        let nomes: Vec<String> = finais.iter().map(|(_, nome)| nome.clone()).collect();
        if let Some((_, nome)) = finais.iter().rev().find(|(tipo, _)| tipo == "foco") {
            let nome = nome.clone();
            self.selecionar_perfil(&nome);
        }
        if let Some((_, nome)) = finais.iter().rev().find(|(tipo, _)| tipo == "prioridade") {
            let nome = nome.clone();
            self.selecionar_prioridade(&nome);
        }
        self.registrar(&format!("Importado: {}.", nomes.join(", ")));
        self.enviar_config_trabalhador();
    }

    // ---- limpar e desinstalar ------------------------------------

    /// Limpar perfis e configurações: só arquivos de dados conhecidos
    /// vão para a Lixeira; o aplicativo continua instalado e fecha
    /// para abrir limpo. Com foco ativo, não apaga nada.
    pub fn limpar_dados(&mut self) -> Result<(), String> {
        if self.foco_ativo {
            return Err("Desative o foco para limpar.".to_string());
        }
        let plano = plano_limpeza_dados(&self.pasta_dados, Some(&self.pasta_app));
        if plano.is_empty() {
            return Ok(());
        }
        if modo_foco_win::enviar_para_lixeira(&plano) {
            self.saiu = true;
            Ok(())
        } else {
            Err("O Windows recusou mandar para a Lixeira; nada foi apagado.".to_string())
        }
    }

    /// Desinstalar: dados e atalhos conhecidos para a Lixeira agora,
    /// conferidos; executável conhecido sai depois de fechar, por
    /// ajudante. Com foco ativo, não apaga nada.
    pub fn desinstalar(&mut self) -> Result<(), String> {
        if self.foco_ativo {
            return Err("Desative o foco para desinstalar.".to_string());
        }
        let mut atalhos: Vec<PathBuf> = Vec::new();
        if let Some(area) = modo_foco_win::pasta_area_trabalho() {
            atalhos.push(area.join("Modo Foco.lnk"));
        }
        if let Some(fixados) = modo_foco_win::pasta_atalhos_fixados() {
            atalhos.push(fixados.join("Modo Foco.lnk"));
        }
        let plano = plano_desinstalacao(&self.pasta_dados, &atalhos, Some(&self.pasta_app));
        if !plano.is_empty() && !modo_foco_win::enviar_para_lixeira(&plano) {
            return Err("O Windows recusou mandar para a Lixeira; nada foi apagado.".to_string());
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(alvo) = executavel_para_desinstalar(&exe) {
                atualizacao::agendar_remocao_executavel(&alvo);
            }
        }
        self.saiu = true;
        Ok(())
    }

    // ---- atualização ---------------------------------------------

    /// Conferência ao abrir: pergunta Sim/Não, sem silenciar.

    /// Conferência periódica com o aplicativo aberto: respeita opção,
    /// intervalo, silêncio da versão e foco desligado.

    pub fn silenciar_atualizacao(&mut self, versao: &str) {
        self.definir_config("atualizacao_silenciada_ate", json!(versao));
    }

    /// Baixa e troca o executável com permissão já dada; fecha o
    /// aplicativo e reabre na versão nova. Perfis intocados.

    /// Encerra a trabalhadora (sair de verdade pelo menu do ícone).
    pub fn encerrar(&mut self) {
        if let Some(tx) = &self.trabalhador {
            let _ = tx.send(ComandoTrabalhador::Parar);
        }
        self.saiu = true;
    }
}

/// Fecha os grupos com educação: dono antes, WebView2 por último;
/// espera 3 segundos e encerra o que sobrou. Devolve os caminhos dos
/// aplicativos fechados (para reabrir ao desativar).
fn fechar_grupos(grupos: &[Grupo], processos: &[ProcessoCore]) -> Vec<String> {
    let mut caminhos: Vec<String> = Vec::new();
    let (webviews, donos): (Vec<&Grupo>, Vec<&Grupo>) =
        grupos.iter().partition(|g| g.is_webview);
    let mut donos_sobreviventes: BTreeSet<String> = BTreeSet::new();
    for grupo in &donos {
        for pid in &grupo.pids {
            modo_foco_win::fechar_educado(*pid);
        }
    }
    if !donos.is_empty() {
        std::thread::sleep(Duration::from_secs(3));
    }
    let vivos: BTreeSet<u32> = modo_foco_win::listar_processos()
        .into_iter()
        .map(|p| p.pid)
        .collect();
    for grupo in &donos {
        let mut sobrou = false;
        for pid in &grupo.pids {
            if vivos.contains(pid) {
                if !modo_foco_win::encerrar(*pid) {
                    sobrou = true;
                }
            }
        }
        if sobrou {
            donos_sobreviventes.insert(grupo.lower.clone());
        } else if !grupo.path.is_empty() {
            caminhos.push(grupo.path.clone());
        }
    }
    // WebView2: órfão fecha sozinho; com dono, só se o dono fechou.
    for grupo in &webviews {
        if !grupo.orphan && donos_sobreviventes.contains(&grupo.owner) {
            continue;
        }
        for pid in &grupo.pids {
            modo_foco_win::fechar_educado(*pid);
        }
    }
    if !webviews.is_empty() {
        std::thread::sleep(Duration::from_millis(500));
        let vivos: BTreeSet<u32> = modo_foco_win::listar_processos()
            .into_iter()
            .map(|p| p.pid)
            .collect();
        for grupo in &webviews {
            if !grupo.orphan && donos_sobreviventes.contains(&grupo.owner) {
                continue;
            }
            for pid in &grupo.pids {
                if vivos.contains(pid) {
                    modo_foco_win::encerrar(*pid);
                }
            }
        }
    }
    let _ = processos;
    caminhos
}

/// Assinaturas (nome:tamanho:data) das cópias antigas, para não
/// perguntar de novo das mesmas cópias mantidas.
fn assinaturas_copias(pasta_app: &Path, copias: &[String]) -> Vec<Value> {
    copias
        .iter()
        .filter_map(|nome| {
            let caminho = pasta_app.join(nome);
            let meta = std::fs::metadata(&caminho).ok()?;
            let modificado_ns = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            Some(json!([nome, meta.len(), modificado_ns]))
        })
        .collect()
}

/// Cria .lnk via WScript.Shell (PowerShell), caminhos por variável de
/// ambiente para nome com aspas não virar comando.
fn criar_atalho_lnk(destino: &Path, alvo: &Path, pasta_trabalho: &Path) -> bool {
    #[cfg(windows)]
    {
        let script = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:MF_LNK);\
                      $s.TargetPath=$env:MF_ALVO;$s.WorkingDirectory=$env:MF_PASTA;\
                      $s.Description='Modo Foco';$s.Save()";
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("MF_LNK", destino)
            .env("MF_ALVO", alvo)
            .env("MF_PASTA", pasta_trabalho)
            .status()
            .map(|s| s.success() && destino.exists())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (destino, alvo, pasta_trabalho);
        false
    }
}

/// Jogo conhecido rodando (para a oferta separada, sem duplicar a de
/// vínculo). Usado pela trabalhadora.
pub(crate) fn jogos_rodando(processos: &[ProcessoCore]) -> BTreeSet<String> {
    let jogos: BTreeSet<&str> = GAME_EXES.iter().copied().collect();
    processos
        .iter()
        .filter(|p| jogos.contains(p.lower.as_str()))
        .map(|p| p.lower.clone())
        .collect()
}


/// Prioridades ligadas a um perfil de foco (oferta vem marcada).
pub fn prioridades_do_perfil(dados: &Value, perfil: &str) -> Vec<String> {
    prioridades_ligadas_ao_perfil(dados, perfil)
}

/// Níveis que valem na sessão: ligados ao perfil em uso, com a escolha
/// da oferta mandando (inclusive "Nenhum" = nenhum nível).
pub(crate) fn niveis_da_sessao(
    dados: &Value,
    perfil_em_uso: &str,
    prioridade_sessao: &Option<Option<String>>,
) -> BTreeMap<String, String> {
    match prioridade_sessao {
        Some(None) => BTreeMap::new(),
        Some(Some(nome)) => dados
            .get("profiles")
            .and_then(|p| p.get(nome))
            .and_then(|v| v.as_object())
            .map(|o| {
                o.iter()
                    .filter_map(|(exe, nivel)| {
                        nivel.as_str().map(|n| (exe.clone(), n.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        None => linked_levels(dados, perfil_em_uso),
    }
}

/// Aplicativos cuja saída desativa o foco (vinculados ao perfil em
/// uso + aplicativo da oferta aceita).
pub(crate) fn aplicativos_que_desativam(
    vinculos: &BTreeMap<String, String>,
    perfil_em_uso: &str,
    aplicativo_sessao: Option<&str>,
) -> BTreeSet<String> {
    aplicativos_para_desativar_ao_fechar(vinculos, perfil_em_uso, aplicativo_sessao)
}

/// Vínculos que abriram desde a foto anterior (primeira foto não
/// gera oferta para quem já estava aberto).
pub(crate) fn vinculos_abertos(
    anteriores: Option<&BTreeSet<String>>,
    atuais: &BTreeSet<String>,
    vinculos: &BTreeMap<String, String>,
) -> Vec<(String, String)> {
    vinculos_que_abriram(anteriores, atuais, vinculos)
}

/// Máscara de afinidade do fundo para a máquina atual.
pub(crate) fn mascara_fundo(nucleos_fundo: i64, fisicos: u32, logicos: u32) -> usize {
    mascara_nucleos_fundo(nucleos_fundo, fisicos as i64, logicos as i64) as usize
}




/// Nome de arquivo sugerido ao exportar um perfil separado.
pub fn nome_arquivo_exportacao(tipo: &str, nome: &str) -> String {
    nome_arquivo_perfil(tipo, nome)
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
