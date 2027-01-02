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
pub(crate) use modo_foco_core::limiter::{
    base_cpu, familias_cpu_com_pai, intervalo_ciclo_cpu, motivo_nao_limitar_com_pai,
    nome_exibicao_cpu, cpu_percent_total, pode_limitar_com_pai, soma_cpu_familia,
    teto_do_config, teto_efetivo_percent, GatilhoCpu, HistoricoLimitadosCpu,
};
pub(crate) use modo_foco_core::types::Processo as ProcessoCore;
pub(crate) use modo_foco_core::valve::{
    valvula_cpu_percent, valvula_ligada, DecisaoFechamento, ValvulaEscape,
};
pub(crate) use modo_foco_core::types::IdentidadeProcesso;
pub(crate) use std::sync::{Arc, Mutex};
pub(crate) use modo_foco_core::webview::{expand_webview_allowed, WEBVIEW_EXE};
pub(crate) use modo_foco_win::{JobCpu, PrioridadeProcesso};
pub(crate) use serde_json::Value;

pub(crate) use crate::ponte::{
    agora_epoch, aplicativos_que_desativam, foto_processos_valida, identidade_pai, processo_core,
    jogos_rodando, mascara_fundo,
    niveis_da_sessao, prioridades_do_perfil, vinculos_abertos, EventoTrabalhador, Oferta,
    StatusCpu,
};

/// Instantâneo que a interface manda a cada mudança relevante.
#[derive(Clone)]
pub struct ConfigTrabalhador {
    pub config: Value,
    pub dados_prioridade: Value,
    pub vinculos: BTreeMap<String, String>,
    pub foco_ativo: bool,
    /// Id da sessão de foco atual: evento velho de sessão
    /// anterior é descartado na ponte, nunca desativa a próxima.
    pub sessao_foco: u64,
    pub permitidos: BTreeSet<String>,
    pub perfil_em_uso: String,
    pub aplicativo_sessao: Option<String>,
    pub prioridade_sessao: Option<Option<String>>,
    /// Válvula única compartilhada com a ponte.
    pub valvula: Arc<Mutex<ValvulaEscape>>,
    /// Identificados marcados para fechar (fecham como conhecido).
    pub fechar_manual: BTreeSet<String>,
    /// Prioridade original guardada na ativação, por identidade.
    pub prioridades_originais: BTreeMap<String, (IdentidadeProcesso, String)>,
    /// Negado pela válvula/desmarcado na sessão: vigilância não fecha.
    pub protegidos_sessao: BTreeSet<String>,
    /// Instâncias não confirmadas (abriram durante o diálogo).
    pub protegidos_instancias: BTreeSet<String>,
}

pub enum ComandoTrabalhador {
    Config(Box<ConfigTrabalhador>),
    /// Restaura fundo/prioridade/limitador agora e confirma:
    /// desativar e sair nao fingem restauracao assincrona.
    RestaurarSync(std::sync::mpsc::SyncSender<bool>),
    Parar(std::sync::mpsc::SyncSender<bool>),
}

pub fn iniciar(comandos: Receiver<ComandoTrabalhador>, eventos: Sender<EventoTrabalhador>) -> Option<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("modo-foco-trabalhador".to_string())
        .spawn(move || {
            let mut trabalhador = Trabalhador::novo(eventos);
            'principal: loop {
                match comandos.recv_timeout(Duration::from_millis(200)) {
                    Ok(primeiro) => {
                        // Rajada de Config (modal longo, arrastar
                        // controle) não atrasa RestaurarSync/Parar:
                        // drena a fila, síncrono fura a fila e só o
                        // último Config vale.
                        let mut lote = vec![primeiro];
                        while let Ok(comando) = comandos.try_recv() {
                            lote.push(comando);
                        }
                        for comando in coalescer_comandos(lote) {
                            if trabalhador.processar_comando(comando) {
                                break 'principal;
                            }
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                let r = std::panic::catch_unwind(
                    std::panic::AssertUnwindSafe(|| trabalhador.ciclo()),
                );
                if r.is_err() {
                    trabalhador.enviar(EventoTrabalhador::Registro(
                        "Erro interno; tento de novo no próximo ciclo. Nada foi fechado por causa disso.".to_string()));
                }
            }
        })
        .ok()
}

/// Coalesce uma rajada da fila: comandos síncronos
/// (RestaurarSync/Parar) furam a fila na ordem em que vieram e
/// só o último Config é aplicado — Config velho de modal longo
/// não atrasa restaurar/parar até o timeout de quem espera.
pub(crate) fn coalescer_comandos(lote: Vec<ComandoTrabalhador>) -> Vec<ComandoTrabalhador> {
    let mut sincronos: Vec<ComandoTrabalhador> = Vec::new();
    let mut ultimo_config: Option<ComandoTrabalhador> = None;
    for comando in lote {
        match comando {
            ComandoTrabalhador::Config(_) => ultimo_config = Some(comando),
            sincrono => sincronos.push(sincrono),
        }
    }
    if let Some(config) = ultimo_config {
        sincronos.push(config);
    }
    sincronos
}

struct Trabalhador {
    eventos: Sender<EventoTrabalhador>,
    cfg: Option<ConfigTrabalhador>,
    sessao_atual: u64,
    valvula: Arc<Mutex<ValvulaEscape>>,
    /// Gatilho do core (um só caminho de decisão): identidade
    /// completa da cópia + continuidade por nome/caminho com
    /// decaimento + poda de chave morta.
    gatilho: Option<GatilhoCpu>,
    /// Vigia de cada job (chave da família): job podado mata o
    /// vigia dele; vigia não acumula por família morta.
    vigias: HashMap<String, std::process::Child>,
    /// Amostra leve da CPU própria (segundos acumulados, instante),
    /// fora do ciclo pesado das famílias.
    cpu_propria_anterior: Option<(f64, Instant)>,
    ultima_amostra_cpu_propria: Instant,
    jobs: HashMap<String, JobCpu>,
    teto_aplicado: HashMap<String, f64>,
    /// Identidades (pid:criação) dentro de cada job: pid reusado
    /// não herda "já está no job".
    job_pids: HashMap<String, BTreeSet<String>>,
    falhou_job: HashSet<String>,
    historico: HistoricoLimitadosCpu,
    /// Desistir de fechar e desistir de limitar são separados:
    /// a válvula desliga só a parte afetada.
    desistidos_fechar: BTreeSet<String>,
    desistidos_limitar: BTreeSet<String>,
    /// chave da família -> (nome de exibição, lower, identidades)
    limitados_antes: HashMap<String, (String, String, BTreeSet<String>)>,
    /// Famílias do ciclo anterior: chave -> (identidade da raiz,
    /// continuidade nome base + caminho), para transferir
    /// gatilho/job no reinício e podar família morta.
    familias_anteriores: BTreeMap<String, (String, String)>,
    cpu_anterior: HashMap<(u32, Option<u64>), (f64, Instant)>,
    fundo_aplicado: HashMap<u32, FundoAplicado>,
    /// Prioridade original de quem a sessão alterou, por chave de
    /// identidade, para devolver o nível de verdade.
    prioridade_original: BTreeMap<String, (IdentidadeProcesso, PrioridadeProcesso)>,
    /// Nível que a sessão aplicou, por identidade: nível removido
    /// do perfil durante o foco restaura o original.
    prioridade_aplicada: BTreeMap<String, (IdentidadeProcesso, PrioridadeProcesso)>,
    fundo_restauracao_avisada: bool,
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
    identidade: Option<IdentidadeProcesso>,
    afinidade_original: Option<usize>,
    mascara: Option<usize>,
    disco_original: Option<i32>,
    disco_aplicado: Option<i32>,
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
            sessao_atual: 0,
            valvula: Arc::new(Mutex::new(ValvulaEscape::new(true, 10.0))),
            gatilho: None,
            vigias: HashMap::new(),
            cpu_propria_anterior: None,
            ultima_amostra_cpu_propria: agora
                .checked_sub(Duration::from_secs(2))
                .unwrap_or(agora),
            jobs: HashMap::new(),
            teto_aplicado: HashMap::new(),
            job_pids: HashMap::new(),
            falhou_job: HashSet::new(),
            historico: HistoricoLimitadosCpu::default(),
            desistidos_fechar: BTreeSet::new(),
            desistidos_limitar: BTreeSet::new(),
            limitados_antes: HashMap::new(),
            familias_anteriores: BTreeMap::new(),
            cpu_anterior: HashMap::new(),
            fundo_aplicado: HashMap::new(),
            prioridade_original: BTreeMap::new(),
            prioridade_aplicada: BTreeMap::new(),
            fundo_restauracao_avisada: false,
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

    /// Processa um comando já coalescido. `true` = parar a thread.
    fn processar_comando(&mut self, comando: ComandoTrabalhador) -> bool {
        match comando {
            ComandoTrabalhador::Config(cfg) => {
                // Panico num passo nao mata a vigilancia inteira:
                // registra e segue com o estado anterior.
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    self.receber_config(*cfg)
                }));
                if r.is_err() {
                    self.enviar(EventoTrabalhador::Registro(
                        "Erro interno ao receber a configuração; segui com a anterior. Nada mudou."
                            .to_string(),
                    ));
                }
                false
            }
            ComandoTrabalhador::RestaurarSync(confirmacao) => {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    self.restaurar_tudo_confere()
                }));
                let ok = r.unwrap_or(false);
                let _ = confirmacao.send(ok);
                // Restaurar no meio da sessão (desativar que
                // falhou/timeout) não deixa o foco pelado:
                // vigilância, prioridade, limitador e fundo
                // reaplicam já no próximo ciclo.
                self.reaplicar_apos_restaurar();
                false
            }
            ComandoTrabalhador::Parar(confirmacao) => {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    self.restaurar_tudo_confere()
                }));
                let ok = r.unwrap_or(false);
                let _ = confirmacao.send(ok);
                if ok {
                    return true;
                }
                // Não restaurou: a thread fica viva para a
                // próxima tentativa/ativação ter vigilância.
                self.reaplicar_apos_restaurar();
                false
            }
        }
    }

    /// Evento da válvula carimbado com a sessão atual: a ponte
    /// descarta evento de sessão anterior.
    fn enviar_valvula(&self, evento: modo_foco_core::valve::EventoValvula) {
        self.enviar(EventoTrabalhador::Valvula {
            evento,
            sessao: self.sessao_atual,
        });
    }

    /// Mata os vigias dos jobs que saíram (teto já zerado por
    /// quem chama): vigia de família morta não acumula.
    fn matar_vigias(&mut self, chaves: &[String]) {
        for chave in chaves {
            if let Some(mut vigia) = self.vigias.remove(chave) {
                let _ = vigia.kill();
                let _ = vigia.wait();
            }
        }
    }

    fn matar_todos_vigias(&mut self) {
        let chaves: Vec<String> = self.vigias.keys().cloned().collect();
        self.matar_vigias(&chaves);
    }

    fn receber_config(&mut self, cfg: ConfigTrabalhador) {
        self.sessao_atual = cfg.sessao_foco;
        // Alvo/opção de desativar ao fechar mudou: o "já vi o
        // vinculado" velho não desativa o foco pela configuração
        // nova. Mesma assinatura, visto e ausências ficam.
        let assinatura_mudou = self
            .cfg
            .as_ref()
            .map(|antes| assinatura_vinculado(antes) != assinatura_vinculado(&cfg))
            .unwrap_or(false);
        if assinatura_mudou {
            self.vinculado_visto = false;
            self.vinculado_ausencias = 0;
        }
        // Válvula única compartilhada com a ponte: adota a mesma
        // instância e atualiza a configuração sem zerar contador.
        self.valvula = cfg.valvula.clone();
        self.valvula
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .atualizar_config(valvula_ligada(&cfg.config), valvula_cpu_percent(&cfg.config));
        // Originais da ativação são a verdade para restaurar;
        // entram antes de qualquer reaplicação da sessão.
        for (chave, (identidade, nivel)) in &cfg.prioridades_originais {
            if let Some(classe) = priority_level(nivel) {
                if let Some(prioridade) = PrioridadeProcesso::de_valor(classe) {
                    self.prioridade_original
                        .entry(chave.clone())
                        .or_insert_with(|| (identidade.clone(), prioridade));
                }
            }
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
        self.matar_todos_vigias();
        self.jobs.clear();
        self.teto_aplicado.clear();
        self.job_pids.clear();
        self.falhou_job.clear();
        self.gatilho = None;
        self.cpu_propria_anterior = None;
        self.vinculado_visto = false;
        self.vinculado_ausencias = 0;
        self.historico.limpar();
        self.desistidos_fechar.clear();
        self.desistidos_limitar.clear();
        self.limitados_antes.clear();
        self.familias_anteriores.clear();
        self.erro_limitador.clear();
        if !self.restaurar_fundo() || !self.restaurar_prioridade() {
            self.enviar(EventoTrabalhador::Registro(
                "Nem tudo do fundo/prioridade voltou ao normal; o original ficou guardado para tentar de novo ao desativar.".to_string()));
        }
        self.enviar_limitados(Vec::new());
    }

    /// Devolve a prioridade original de cada processo alterado
    /// na sessão, só se o pid ainda for o mesmo processo.
    /// Devolve originais conferindo: processo que ja saiu nao e
    /// falha; processo vivo recusando e falha e o original fica
    /// guardado para tentar de novo (nada some em silencio).
    fn restaurar_prioridade(&mut self) -> bool {
        let mut tudo = true;
        let pendentes: Vec<(String, (IdentidadeProcesso, PrioridadeProcesso))> =
            self.prioridade_original.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for (chave, (identidade, original)) in pendentes {
            let vivo = modo_foco_win::conferir_identidade(
                identidade.pid, &identidade.lower, &identidade.path, identidade.criado_em);
            if !vivo {
                self.prioridade_original.remove(&chave);
                self.prioridade_aplicada.remove(&chave);
                continue;
            }
            if modo_foco_win::definir_prioridade_processo_identidade(
                identidade.pid, original, &identidade.lower,
                &identidade.path, identidade.criado_em)
            {
                self.prioridade_original.remove(&chave);
                self.prioridade_aplicada.remove(&chave);
            } else {
                tudo = false;
            }
        }
        tudo
    }

    fn restaurar_tudo_confere(&mut self) -> bool {
        for job in self.jobs.values() {
            job.zerar();
        }
        self.matar_todos_vigias();
        self.jobs.clear();
        self.teto_aplicado.clear();
        // Job novo não herda pid de job velho nem falha velha.
        self.job_pids.clear();
        self.falhou_job.clear();
        self.gatilho = None;
        self.cpu_propria_anterior = None;
        let fundo = self.restaurar_fundo();
        let prioridade = self.restaurar_prioridade();
        fundo && prioridade
    }

    /// Depois de restaurar no meio da sessão, reaplica tudo já:
    /// timers vencidos e originais relidos do estado restaurado.
    fn reaplicar_apos_restaurar(&mut self) {
        let foco = self.cfg.as_ref().map(|c| c.foco_ativo).unwrap_or(false);
        if !foco {
            return;
        }
        let agora = Instant::now();
        let vencido = agora.checked_sub(Duration::from_secs(60)).unwrap_or(agora);
        self.ultima_vigilancia = vencido;
        self.ultima_prioridade = vencido;
        self.ultimo_cpu = vencido;
        self.ultimo_fundo = vencido;
    }

    fn restaurar_fundo(&mut self) -> bool {
        let mut tudo = true;
        let pids: Vec<u32> = self.fundo_aplicado.keys().copied().collect();
        for pid in pids {
            let Some(dados) = self.fundo_aplicado.get(&pid) else { continue };
            let Some(identidade) = dados.identidade.clone() else {
                self.fundo_aplicado.remove(&pid);
                continue;
            };
            let vivo = modo_foco_win::conferir_identidade(
                pid, &identidade.lower, &identidade.path, identidade.criado_em);
            if !vivo {
                self.fundo_aplicado.remove(&pid);
                continue;
            }
            let mut ok = true;
            if let Some(original) = dados.afinidade_original {
                ok &= modo_foco_win::definir_afinidade_identidade(
                    pid, original, &identidade.lower,
                    &identidade.path, identidade.criado_em);
            }
            if let Some(original) = dados.disco_original {
                ok &= modo_foco_win::definir_prioridade_disco_identidade(
                    pid, original, &identidade.lower,
                    &identidade.path, identidade.criado_em);
            }
            if ok {
                self.fundo_aplicado.remove(&pid);
            } else {
                tudo = false;
            }
        }
        tudo
    }

    fn enviar(&self, evento: EventoTrabalhador) {
        let _ = self.eventos.send(evento);
    }

    fn enviar_limitados(&self, status: Vec<StatusCpu>) {
        self.enviar(EventoTrabalhador::Limitados {
            status,
            historico: self.historico.snapshot(),
            desistidos: self.desistidos_limitar.iter().cloned().collect(),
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
        let evento = self
            .valvula
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .registrar_erro(
            &format!("{parte}:{mensagem}"),
            agora_epoch(),
            true,
            parte,
        );
        if let Some(evento) = evento {
            self.enviar_valvula(evento);
        }
    }

    fn ciclo(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let foco_ativo = cfg.foco_ativo;
        // Padrões iguais aos da ponte/core quando a chave some.
        let limitador_ligado = cfg
            .config
            .get("limitador_cpu_ligado")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let espera = cfg
            .config
            .get("limitador_cpu_gatilho_seg")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        let agora = Instant::now();
        // CPU própria da válvula amostrada leve, antes das
        // famílias: ciclo pesado não espaça a amostra dela.
        if foco_ativo {
            let resultado = catch_unwind(AssertUnwindSafe(|| self.amostrar_cpu_propria()));
            if let Err(erro) = resultado {
                self.registrar_erro("limitador", texto_panic(&erro));
            }
        }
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

/// Assinatura do que decide desativar ao fechar o vinculado:
/// vínculos, perfil em uso, aplicativo da sessão e a opção.
/// Mudou qualquer um, o visto anterior não vale para o novo alvo.
pub(crate) fn assinatura_vinculado(
    cfg: &ConfigTrabalhador,
) -> (BTreeMap<String, String>, String, Option<String>, bool) {
    (
        cfg.vinculos.clone(),
        cfg.perfil_em_uso.clone(),
        cfg.aplicativo_sessao.clone(),
        cfg.config
            .get("restaurar_ao_fechar_jogo")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    )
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

#[cfg(test)]
mod testes_trabalhador {
    use super::*;

    fn cfg_teste() -> ConfigTrabalhador {
        ConfigTrabalhador {
            config: serde_json::json!({}),
            dados_prioridade: serde_json::json!({"profiles": {}, "links": {}}),
            vinculos: BTreeMap::new(),
            foco_ativo: true,
            sessao_foco: 1,
            permitidos: BTreeSet::new(),
            perfil_em_uso: "Jogo".to_string(),
            aplicativo_sessao: None,
            prioridade_sessao: None,
            valvula: Arc::new(Mutex::new(ValvulaEscape::new(true, 10.0))),
            fechar_manual: BTreeSet::new(),
            prioridades_originais: BTreeMap::new(),
            protegidos_sessao: BTreeSet::new(),
            protegidos_instancias: BTreeSet::new(),
        }
    }

    #[test]
    fn desistidos_fechar_e_limitar_separados() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut trabalhador = Trabalhador::novo(tx);
        trabalhador.desistidos_fechar.insert("chrome.exe".to_string());
        trabalhador.desistidos_limitar.insert("discord.exe".to_string());
        trabalhador.enviar_limitados(Vec::new());
        match rx.try_recv().unwrap() {
            EventoTrabalhador::Limitados { desistidos, .. } => {
                assert_eq!(desistidos, ["discord.exe"], "só limitar vai para a lista do limitador");
            }
            _ => panic!("evento errado"),
        }
        assert!(trabalhador.desistidos_fechar.contains("chrome.exe"));
    }

    #[test]
    fn pid_reusado_nao_herda_job_nem_falha() {
        let antiga = IdentidadeProcesso {
            pid: 42,
            lower: "chrome.exe".to_string(),
            path: "C:\\Apps\\chrome.exe".to_string(),
            criado_em: Some(100),
        };
        let nova = IdentidadeProcesso { criado_em: Some(200), ..antiga.clone() };
        assert_ne!(antiga.chave(), nova.chave());
        let vivas: BTreeSet<String> = [nova.chave()].into_iter().collect();
        let mut dentro: BTreeSet<String> = [antiga.chave()].into_iter().collect();
        super::cpu::podar_identidades_mortas(&mut dentro, &vivas);
        assert!(dentro.is_empty(), "cópia nova não está no job velho");
        let mut falhas: HashSet<String> = [antiga.chave()].into_iter().collect();
        super::cpu::podar_falhas_mortas(&mut falhas, &vivas);
        assert!(falhas.is_empty());
    }

    #[test]
    fn prioridade_removida_restaura_e_ilegivel_nao_aplica() {
        assert!(!super::vinculos_vigilancia::pode_aplicar_prioridade(false, false));
        assert!(super::vinculos_vigilancia::pode_aplicar_prioridade(false, true));
        assert!(super::vinculos_vigilancia::pode_aplicar_prioridade(true, false));
        assert!(super::vinculos_vigilancia::sobrou_apos_encerrar(false, true));
        assert!(!super::vinculos_vigilancia::sobrou_apos_encerrar(true, true));
        assert!(!super::vinculos_vigilancia::sobrou_apos_encerrar(false, false));

        let (tx, _rx) = std::sync::mpsc::channel();
        let mut trabalhador = Trabalhador::novo(tx);
        trabalhador.cfg = Some(cfg_teste());
        let identidade = IdentidadeProcesso {
            pid: 42,
            lower: "bf4.exe".to_string(),
            path: "C:\\Apps\\bf4.exe".to_string(),
            criado_em: Some(100),
        };
        trabalhador.prioridade_original.insert(
            identidade.chave(),
            (identidade.clone(), PrioridadeProcesso::Normal),
        );
        trabalhador.prioridade_aplicada.insert(
            identidade.chave(),
            (identidade.clone(), PrioridadeProcesso::Alta),
        );
        // Níveis vazios (removido/excluído): tenta devolver e limpa
        // quem já saiu, sem ficar preso no original.
        trabalhador.ciclo_prioridade();
        assert!(trabalhador.prioridade_aplicada.is_empty());
        assert!(trabalhador.prioridade_original.is_empty());
    }

    #[test]
    fn restaurar_limpa_job_e_reaplicar_vence_timers() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut trabalhador = Trabalhador::novo(tx);
        trabalhador.cfg = Some(cfg_teste());
        trabalhador.job_pids.insert(
            "chrome.exe".to_string(),
            ["42:100".to_string()].into_iter().collect(),
        );
        trabalhador.falhou_job.insert("42:100".to_string());
        assert!(trabalhador.restaurar_tudo_confere());
        assert!(trabalhador.job_pids.is_empty());
        assert!(trabalhador.falhou_job.is_empty());
        trabalhador.ultima_vigilancia = Instant::now();
        trabalhador.reaplicar_apos_restaurar();
        assert!(
            Instant::now().duration_since(trabalhador.ultima_vigilancia)
                >= Duration::from_secs(15),
            "vigilância reaplica já, sem esperar o ciclo"
        );
    }

    #[test]
    fn rajada_config_nao_atrasa_sincrono_e_so_ultimo_vale() {
        let mut cfg1 = cfg_teste();
        cfg1.perfil_em_uso = "Velho".to_string();
        let mut cfg2 = cfg_teste();
        cfg2.perfil_em_uso = "Novo".to_string();
        let (tx, _rx) = std::sync::mpsc::sync_channel(1);
        let lote = vec![
            ComandoTrabalhador::Config(Box::new(cfg1)),
            ComandoTrabalhador::Config(Box::new(cfg_teste())),
            ComandoTrabalhador::RestaurarSync(tx),
            ComandoTrabalhador::Config(Box::new(cfg2)),
        ];
        let coalescido = coalescer_comandos(lote);
        assert_eq!(coalescido.len(), 2, "síncrono + só o último Config");
        assert!(matches!(coalescido[0], ComandoTrabalhador::RestaurarSync(_)));
        match &coalescido[1] {
            ComandoTrabalhador::Config(cfg) => assert_eq!(cfg.perfil_em_uso, "Novo"),
            _ => panic!("último Config tinha que sobrar"),
        }
    }

    #[test]
    fn vinculado_visto_zera_quando_alvo_ou_opcao_muda() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut trabalhador = Trabalhador::novo(tx);
        let mut cfg = cfg_teste();
        cfg.config = serde_json::json!({"restaurar_ao_fechar_jogo": true});
        cfg.vinculos.insert("acs.exe".to_string(), "Jogo".to_string());
        trabalhador.receber_config(cfg.clone());
        trabalhador.vinculado_visto = true;
        trabalhador.vinculado_ausencias = 1;
        // Mesma assinatura: visto fica.
        trabalhador.receber_config(cfg.clone());
        assert!(trabalhador.vinculado_visto);
        // Alvo mudou: visto velho não desativa pela config nova.
        cfg.vinculos.insert("bf4.exe".to_string(), "Jogo".to_string());
        trabalhador.receber_config(cfg.clone());
        assert!(!trabalhador.vinculado_visto);
        assert_eq!(trabalhador.vinculado_ausencias, 0);
        // Opção desligou: zera também.
        trabalhador.vinculado_visto = true;
        cfg.config = serde_json::json!({"restaurar_ao_fechar_jogo": false});
        trabalhador.receber_config(cfg);
        assert!(!trabalhador.vinculado_visto);
    }

    #[test]
    fn motivo_do_pai_e_honesto() {
        assert_eq!(
            super::cpu::motivo_pai(),
            "é quem abriu o Modo Foco; não limito"
        );
    }
    #[test]
    fn vigilancia_respeita_protegido_e_padrao_limitador_ligado() {
        let mut cfg = cfg_teste();
        cfg.fechar_manual.insert("coisa.exe".to_string());
        cfg.protegidos_sessao.insert("coisa.exe".to_string());
        assert!(super::vinculos_vigilancia::permitidos_vigilancia(&cfg).contains("coisa.exe"));
        assert!(!super::vinculos_vigilancia::fechar_manual_vigilancia(&cfg).contains("coisa.exe"));
        // Sem a chave, limitador ligado (igual à ponte). Decisão
        // pura: rodar o ciclo aqui dependeria da foto de
        // processos da máquina — no Windows ela é válida e o
        // ciclo manda o evento de limitados; fora dele, para na
        // foto inválida. O padrão é o que se prova, nos dois.
        assert!(
            super::cpu::limitador_ligado(&cfg.config),
            "sem a chave, não tratou como desligado"
        );
        assert!(super::cpu::limitador_ligado(
            &serde_json::json!({"limitador_cpu_ligado": true})
        ));
        assert!(!super::cpu::limitador_ligado(
            &serde_json::json!({"limitador_cpu_ligado": false})
        ));
    }

}
