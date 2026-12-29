//! Thread trabalhadora: vigilância, limitador de CPU, afinidade e
//! disco do fundo, válvula (CPU própria, renascimento, recusas),
//! ofertas de vínculo/jogo e desativar ao fechar o vinculado.
//!
//! A interface manda instantâneos de configuração e recebe eventos;
//! nada aqui desenha tela nem pergunta nada. Erro interno de um ciclo
//! é capturado por parte (vigilância/limitador/fundo), registrado e
//! vai para a válvula: ignorar e avisar, desligar só na décima vez.

pub(crate) use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
pub(crate) use std::panic::{catch_unwind, AssertUnwindSafe};
pub(crate) use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
pub(crate) use std::time::{Duration, Instant};

pub(crate) use modo_foco_core::catalog::{is_closeable_name, is_protected, priority_level};
pub(crate) use modo_foco_core::config::over_ram_limit;
pub(crate) use modo_foco_core::limiter::{
    cpu_family, intervalo_ciclo_cpu, motivo_nao_limitar, nome_base_cpu, nome_exibicao_cpu,
    pode_limitar, teto_do_config, teto_efetivo_percent, GatilhoCpu, HistoricoLimitadosCpu,
};
pub(crate) use modo_foco_core::types::Processo as ProcessoCore;
pub(crate) use modo_foco_core::valve::{valvula_cpu_percent, valvula_ligada, ValvulaEscape};
pub(crate) use modo_foco_core::webview::{expand_webview_allowed, webview_groups, WEBVIEW_EXE};
pub(crate) use modo_foco_win::{JobCpu, PrioridadeProcesso};
pub(crate) use serde_json::Value;

pub(crate) use crate::ponte::{
    agora_epoch, aplicativos_que_desativam, foto_processos, jogos_rodando, mascara_fundo,
    niveis_da_sessao, prioridades_do_perfil, vinculos_abertos, EventoTrabalhador, Oferta,
    StatusCpu,
};

/// Instantâneo que a interface manda a cada mudança relevante.
pub struct ConfigTrabalhador {
    pub config: Value,
    pub dados_prioridade: Value,
    pub vinculos: BTreeMap<String, String>,
    pub foco_ativo: bool,
    pub permitidos: BTreeSet<String>,
    pub perfil_em_uso: String,
    pub aplicativo_sessao: Option<String>,
    pub prioridade_sessao: Option<Option<String>>,
}

pub enum ComandoTrabalhador {
    Config(Box<ConfigTrabalhador>),
    Parar,
}

pub fn iniciar(comandos: Receiver<ComandoTrabalhador>, eventos: Sender<EventoTrabalhador>) -> bool {
    std::thread::Builder::new()
        .name("modo-foco-trabalhador".to_string())
        .spawn(move || {
            let mut trabalhador = Trabalhador::novo(eventos);
            loop {
                match comandos.recv_timeout(Duration::from_millis(200)) {
                    Ok(ComandoTrabalhador::Config(cfg)) => {
                        // Panico num passo nao mata a vigilancia inteira:
                        // registra e segue com o estado anterior.
                        let r = std::panic::catch_unwind(
                            std::panic::AssertUnwindSafe(|| trabalhador.receber_config(*cfg)),
                        );
                        if r.is_err() {
                            trabalhador.enviar(EventoTrabalhador::Registro(
                                "Vigilância: erro interno ao receber configuração; segui com a anterior.".to_string()));
                        }
                    }
                    Ok(ComandoTrabalhador::Parar) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                let r = std::panic::catch_unwind(
                    std::panic::AssertUnwindSafe(|| trabalhador.ciclo()),
                );
                if r.is_err() {
                    trabalhador.enviar(EventoTrabalhador::Registro(
                        "Vigilância: erro interno num ciclo; o próximo ciclo tenta de novo.".to_string()));
                }
            }
            trabalhador.restaurar_tudo();
        })
        .is_ok()
}

struct Trabalhador {
    eventos: Sender<EventoTrabalhador>,
    cfg: Option<ConfigTrabalhador>,
    valvula: ValvulaEscape,
    valvula_ligada_atual: bool,
    valvula_limite_atual: f64,
    gatilho: Option<GatilhoCpu>,
    teto_atual: f64,
    espera_atual: i64,
    jobs: HashMap<String, JobCpu>,
    teto_aplicado: HashMap<String, f64>,
    job_pids: HashMap<String, BTreeSet<u32>>,
    falhou_job: HashSet<u32>,
    historico: HistoricoLimitadosCpu,
    desistidos: BTreeSet<String>,
    limitados_antes: HashMap<String, (String, BTreeSet<u32>)>,
    cpu_anterior: HashMap<u32, (f64, Instant)>,
    fundo_aplicado: HashMap<u32, FundoAplicado>,
    foto_anterior: Option<BTreeSet<String>>,
    jogos_anteriores: Option<BTreeSet<String>>,
    vinculado_visto: bool,
    vinculado_ausencias: u32,
    foco_anterior: bool,
    ultima_vigilancia: Instant,
    ultima_prioridade: Instant,
    ultimo_cpu: Instant,
    ultimo_fundo: Instant,
    ultimo_vinculo: Instant,
    erro_limitador: String,
    inativo_enviado: bool,
}

#[derive(Default)]
struct FundoAplicado {
    afinidade_original: Option<usize>,
    mascara: Option<usize>,
    disco_original: Option<i32>,
}


mod vinculos_vigilancia;
mod cpu;
mod fundo;


impl Trabalhador {
    fn novo(eventos: Sender<EventoTrabalhador>) -> Trabalhador {
        let agora = Instant::now();
        Trabalhador {
            eventos,
            cfg: None,
            valvula: ValvulaEscape::new(true, 10.0),
            valvula_ligada_atual: true,
            valvula_limite_atual: 10.0,
            gatilho: None,
            teto_atual: 0.0,
            espera_atual: -1,
            jobs: HashMap::new(),
            teto_aplicado: HashMap::new(),
            job_pids: HashMap::new(),
            falhou_job: HashSet::new(),
            historico: HistoricoLimitadosCpu::default(),
            desistidos: BTreeSet::new(),
            limitados_antes: HashMap::new(),
            cpu_anterior: HashMap::new(),
            fundo_aplicado: HashMap::new(),
            foto_anterior: None,
            jogos_anteriores: None,
            vinculado_visto: false,
            vinculado_ausencias: 0,
            foco_anterior: false,
            ultima_vigilancia: agora,
            ultima_prioridade: agora,
            ultimo_cpu: agora,
            ultimo_fundo: agora,
            ultimo_vinculo: agora,
            erro_limitador: String::new(),
            inativo_enviado: false,
        }
    }

    fn receber_config(&mut self, cfg: ConfigTrabalhador) {
        // Válvula só recria quando a configuração dela muda, para os
        // contadores de episódio não zerarem a cada instantâneo.
        let ligada = valvula_ligada(&cfg.config);
        let limite = valvula_cpu_percent(&cfg.config);
        if ligada != self.valvula_ligada_atual || (limite - self.valvula_limite_atual).abs() > f64::EPSILON {
            self.valvula = ValvulaEscape::new(ligada, limite);
            self.valvula_ligada_atual = ligada;
            self.valvula_limite_atual = limite;
        }
        if self.foco_anterior && !cfg.foco_ativo {
            self.encerrar_foco();
        }
        if !self.foco_anterior && cfg.foco_ativo {
            self.ultima_vigilancia = Instant::now();
            self.ultima_prioridade = Instant::now();
            // Limitador e fundo aplicam ja no primeiro ciclo da
            // ativacao, sem esperar o intervalo cheio (igual ao
            // Python, cujo trabalhador do fundo dorme 2s mas comeca
            // junto da ativacao).
            let agora = Instant::now();
            self.ultimo_cpu = agora.checked_sub(Duration::from_secs(2)).unwrap_or(agora);
            self.ultimo_fundo = agora.checked_sub(Duration::from_secs(2)).unwrap_or(agora);
            self.vinculado_visto = false;
            self.vinculado_ausencias = 0;
        }
        self.foco_anterior = cfg.foco_ativo;
        self.cfg = Some(cfg);
    }

    fn encerrar_foco(&mut self) {
        for job in self.jobs.values() {
            job.zerar();
        }
        self.jobs.clear();
        self.teto_aplicado.clear();
        self.job_pids.clear();
        self.falhou_job.clear();
        self.gatilho = None;
        self.historico.limpar();
        self.desistidos.clear();
        self.limitados_antes.clear();
        self.erro_limitador.clear();
        self.restaurar_fundo();
        self.enviar_limitados(Vec::new());
    }

    fn restaurar_tudo(&mut self) {
        for job in self.jobs.values() {
            job.zerar();
        }
        self.jobs.clear();
        self.teto_aplicado.clear();
        self.restaurar_fundo();
    }

    fn restaurar_fundo(&mut self) {
        for (pid, dados) in self.fundo_aplicado.drain() {
            if let Some(original) = dados.afinidade_original {
                modo_foco_win::definir_afinidade(pid, original);
            }
            if let Some(original) = dados.disco_original {
                modo_foco_win::definir_prioridade_disco(pid, original);
            }
        }
    }

    fn enviar(&self, evento: EventoTrabalhador) {
        let _ = self.eventos.send(evento);
    }

    fn enviar_limitados(&self, status: Vec<StatusCpu>) {
        self.enviar(EventoTrabalhador::Limitados {
            status,
            historico: self.historico.snapshot(),
            desistidos: self.desistidos.iter().cloned().collect(),
            erro: self.erro_limitador.clone(),
        });
    }

    fn registrar_erro(&mut self, parte: &str, mensagem: String) {
        self.enviar(EventoTrabalhador::Registro(format!(
            "Erro interno ({parte}): {mensagem}"
        )));
        if parte == "limitador" {
            self.erro_limitador = mensagem.clone();
        }
        if let Some(evento) = self.valvula.registrar_erro(
            &format!("{parte}:{mensagem}"),
            agora_epoch(),
            true,
            parte,
        ) {
            self.enviar(EventoTrabalhador::Valvula(evento));
        }
    }

    fn ciclo(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let foco_ativo = cfg.foco_ativo;
        let limitador_ligado = cfg
            .config
            .get("limitador_cpu_ligado")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let espera = cfg
            .config
            .get("limitador_cpu_gatilho_seg")
            .and_then(|v| v.as_f64())
            .unwrap_or(3.0);
        let agora = Instant::now();
        // Vínculos, jogos e desativar ao fechar: conferência de 4s.
        if agora.duration_since(self.ultimo_vinculo) >= Duration::from_secs(4) {
            self.ultimo_vinculo = agora;
            let resultado = catch_unwind(AssertUnwindSafe(|| self.ciclo_vinculos()));
            if let Err(erro) = resultado {
                self.registrar_erro("vigilancia", texto_panic(&erro));
            }
        }
        if !foco_ativo {
            return;
        }
        if agora.duration_since(self.ultima_vigilancia) >= Duration::from_secs(15) {
            self.ultima_vigilancia = agora;
            let resultado = catch_unwind(AssertUnwindSafe(|| self.ciclo_vigilancia()));
            if let Err(erro) = resultado {
                self.registrar_erro("vigilancia", texto_panic(&erro));
            }
        }
        if agora.duration_since(self.ultima_prioridade) >= Duration::from_secs(30) {
            self.ultima_prioridade = agora;
            let resultado = catch_unwind(AssertUnwindSafe(|| self.ciclo_prioridade()));
            if let Err(erro) = resultado {
                self.registrar_erro("vigilancia", texto_panic(&erro));
            }
        }
        let intervalo = intervalo_ciclo_cpu(espera, limitador_ligado);
        if agora.duration_since(self.ultimo_cpu) >= Duration::from_secs_f64(intervalo) {
            self.ultimo_cpu = agora;
            let resultado = catch_unwind(AssertUnwindSafe(|| self.ciclo_cpu()));
            if let Err(erro) = resultado {
                self.registrar_erro("limitador", texto_panic(&erro));
                self.enviar_limitados(Vec::new());
            }
        }
        if agora.duration_since(self.ultimo_fundo) >= Duration::from_secs(2) {
            self.ultimo_fundo = agora;
            let resultado = catch_unwind(AssertUnwindSafe(|| self.ciclo_fundo()));
            if let Err(erro) = resultado {
                self.registrar_erro("fundo", texto_panic(&erro));
            }
        }
    }
}

fn texto_panic(erro: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(texto) = erro.downcast_ref::<&str>() {
        texto.to_string()
    } else if let Some(texto) = erro.downcast_ref::<String>() {
        texto.clone()
    } else {
        "erro interno sem detalhe".to_string()
    }
}
