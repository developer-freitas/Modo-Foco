//! Thread trabalhadora: vigilância, limitador de CPU, afinidade e
//! disco do fundo, válvula (CPU própria, renascimento, recusas),
//! ofertas de vínculo/jogo e desativar ao fechar o vinculado.
//!
//! A interface manda instantâneos de configuração e recebe eventos;
//! nada aqui desenha tela nem pergunta nada. Erro interno de um ciclo
//! é capturado por parte (vigilância/limitador/fundo), registrado e
//! vai para a válvula: ignorar e avisar, desligar só na décima vez.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use modo_foco_core::catalog::{is_closeable_name, is_protected, priority_level};
use modo_foco_core::config::over_ram_limit;
use modo_foco_core::limiter::{
    cpu_family, intervalo_ciclo_cpu, motivo_nao_limitar, nome_base_cpu, nome_exibicao_cpu,
    pode_limitar, teto_do_config, teto_efetivo_percent, GatilhoCpu, HistoricoLimitadosCpu,
};
use modo_foco_core::types::Processo as ProcessoCore;
use modo_foco_core::valve::{valvula_cpu_percent, valvula_ligada, ValvulaEscape};
use modo_foco_core::webview::{expand_webview_allowed, webview_groups, WEBVIEW_EXE};
use modo_foco_win::{JobCpu, PrioridadeProcesso};
use serde_json::Value;

use crate::ponte::{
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

pub fn iniciar(comandos: Receiver<ComandoTrabalhador>, eventos: Sender<EventoTrabalhador>) {
    std::thread::Builder::new()
        .name("modo-foco-trabalhador".to_string())
        .spawn(move || {
            let mut trabalhador = Trabalhador::novo(eventos);
            loop {
                match comandos.recv_timeout(Duration::from_millis(200)) {
                    Ok(ComandoTrabalhador::Config(cfg)) => trabalhador.receber_config(*cfg),
                    Ok(ComandoTrabalhador::Parar) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                trabalhador.ciclo();
            }
            trabalhador.restaurar_tudo();
        })
        .ok();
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

    /// Ofertas de vínculo/jogo (foco desligado) e desativar ao fechar
    /// o vinculado ao perfil em uso (foco ligado).
    fn ciclo_vinculos(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let (processos, _, _, _) = foto_processos();
        let nomes: BTreeSet<String> = processos.iter().map(|p| p.lower.clone()).collect();
        if cfg.foco_ativo {
            if cfg
                .config
                .get("restaurar_ao_fechar_jogo")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                let alvos = aplicativos_que_desativam(
                    &cfg.vinculos,
                    &cfg.perfil_em_uso,
                    cfg.aplicativo_sessao.as_deref(),
                );
                if !alvos.is_empty() {
                    if alvos.iter().any(|a| nomes.contains(a)) {
                        self.vinculado_visto = true;
                        self.vinculado_ausencias = 0;
                    } else if self.vinculado_visto {
                        self.vinculado_ausencias += 1;
                        // Duas conferências de 4s sem o vinculado.
                        if self.vinculado_ausencias >= 2 {
                            self.vinculado_visto = false;
                            self.vinculado_ausencias = 0;
                            self.enviar(EventoTrabalhador::DesativarFoco);
                        }
                    }
                }
            }
            self.foto_anterior = Some(nomes);
            self.jogos_anteriores = Some(jogos_rodando(&processos));
            return;
        }
        // Foco desligado: oferece perfil quando vinculado abre.
        let abertos = vinculos_abertos(self.foto_anterior.as_ref(), &nomes, &cfg.vinculos);
        let mut ofertados: BTreeSet<String> = BTreeSet::new();
        for (exe, perfil) in abertos {
            ofertados.insert(exe.clone());
            let prioridade = prioridades_do_perfil(&cfg.dados_prioridade, &perfil)
                .into_iter()
                .next();
            self.enviar(EventoTrabalhador::Oferta(Oferta {
                aplicativo: exe,
                perfil,
                prioridade,
                jogo: false,
            }));
        }
        // Jogo conhecido abrindo: oferta separada, sem duplicar vínculo.
        if cfg
            .config
            .get("ativar_ao_abrir_jogo")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            let jogos = jogos_rodando(&processos);
            if let Some(anteriores) = &self.jogos_anteriores {
                for jogo in jogos.difference(anteriores) {
                    if ofertados.contains(jogo) {
                        continue;
                    }
                    let perfil = cfg
                        .config
                        .get("perfil_foco_selecionado")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    if !perfil.is_empty() {
                        let prioridade =
                            prioridades_do_perfil(&cfg.dados_prioridade, &perfil)
                                .into_iter()
                                .next();
                        self.enviar(EventoTrabalhador::Oferta(Oferta {
                            aplicativo: jogo.clone(),
                            perfil,
                            prioridade,
                            jogo: true,
                        }));
                    }
                }
            }
            self.jogos_anteriores = Some(jogos);
        } else {
            self.jogos_anteriores = Some(jogos_rodando(&processos));
        }
        self.foto_anterior = Some(nomes);
    }

    /// Fecha de novo quem voltar fora do perfil acima da memória
    /// escolhida. Desligado (0) = ninguém fecha de novo. Só lista
    /// fechada; WebView2 só órfão.
    fn ciclo_vigilancia(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let limite_mb = cfg
            .config
            .get("limitador_ram_mb")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        if limite_mb <= 0.0 {
            return;
        }
        let permitidos = cfg.permitidos.clone();
        let (processos, _, _, _) = foto_processos();
        let mut memoria: HashMap<String, f64> = HashMap::new();
        let mut pids: HashMap<String, Vec<u32>> = HashMap::new();
        for processo in &processos {
            if is_closeable_name(&processo.lower) && !permitidos.contains(&processo.lower) {
                *memoria.entry(processo.lower.clone()).or_insert(0.0) +=
                    processo.memory as f64 / (1024.0 * 1024.0);
                pids.entry(processo.lower.clone())
                    .or_default()
                    .push(processo.pid);
            }
        }
        for (lower, lista) in pids {
            if !over_ram_limit(memoria[&lower], limite_mb) {
                continue;
            }
            if let Some(evento) = self.valvula.conferir_fechamento(&lower) {
                let acao = evento.acao.clone();
                self.enviar(EventoTrabalhador::Valvula(evento));
                if acao == "tudo" {
                    self.enviar(EventoTrabalhador::DesativarFoco);
                    return;
                }
                continue;
            }
            for pid in lista {
                modo_foco_win::encerrar(pid);
            }
            self.enviar(EventoTrabalhador::Registro(format!(
                "{lower} voltou acima de {limite_mb:.0} MB e foi fechado de novo."
            )));
        }
        let vivos: BTreeSet<String> = processos.iter().map(|p| p.lower.clone()).collect();
        for grupo in webview_groups(&processos) {
            if !grupo.orphan || vivos.contains(&grupo.owner) {
                continue;
            }
            let memoria_mb = grupo.memory as f64 / (1024.0 * 1024.0);
            if !over_ram_limit(memoria_mb, limite_mb) {
                continue;
            }
            for pid in &grupo.pids {
                modo_foco_win::encerrar(*pid);
            }
        }
    }

    /// Prioridade do perfil reaplicada a cada 30s, só durante o foco.
    fn ciclo_prioridade(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let niveis = niveis_da_sessao(
            &cfg.dados_prioridade,
            &cfg.perfil_em_uso,
            &cfg.prioridade_sessao,
        );
        if niveis.is_empty() {
            return;
        }
        let (processos, _, _, _) = foto_processos();
        for processo in &processos {
            if let Some(nivel) = niveis.get(&processo.lower) {
                if let Some(classe) = priority_level(nivel) {
                    if let Some(prioridade) = PrioridadeProcesso::de_valor(classe) {
                        modo_foco_win::definir_prioridade_processo(processo.pid, prioridade);
                    }
                }
            }
        }
    }

    /// Uso de CPU por pid: delta de segundos de CPU / tempo decorrido
    /// / processadores lógicos × 100 (% do total da máquina).
    fn uso_cpu_por_pid(&mut self, processos: &[modo_foco_win::Processo]) -> HashMap<u32, f64> {
        let logicos = modo_foco_win::nucleos_logicos().unwrap_or(1).max(1) as f64;
        let agora = Instant::now();
        let mut uso: HashMap<u32, f64> = HashMap::new();
        let mut nova_foto: HashMap<u32, (f64, Instant)> = HashMap::new();
        for processo in processos {
            if let Some(segundos) = processo.cpu_segundos {
                if let Some((antes, instante)) = self.cpu_anterior.get(&processo.pid) {
                    let decorrido = agora.duration_since(*instante).as_secs_f64();
                    if decorrido > 0.0 && segundos >= *antes {
                        uso.insert(
                            processo.pid,
                            (segundos - antes) / decorrido / logicos * 100.0,
                        );
                    }
                }
                nova_foto.insert(processo.pid, (segundos, agora));
            }
        }
        self.cpu_anterior = nova_foto;
        uso
    }

    /// Ciclo do limitador + CPU própria da válvula.
    fn ciclo_cpu(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let config = cfg.config.clone();
        let permitidos_base = cfg.permitidos.clone();
        let limitador_ligado = config
            .get("limitador_cpu_ligado")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let brutos = modo_foco_win::listar_processos();
        let uso_pid = self.uso_cpu_por_pid(&brutos);
        // CPU própria da válvula (exceção: desliga o foco na hora).
        let meu_uso = uso_pid.get(&std::process::id()).copied().unwrap_or(0.0);
        if let Some(evento) = self.valvula.registrar_cpu_propria(meu_uso, agora_epoch()) {
            self.enviar(EventoTrabalhador::Valvula(evento));
            self.enviar(EventoTrabalhador::DesativarFoco);
            return;
        }
        if !limitador_ligado {
            for job in self.jobs.values() {
                job.zerar();
            }
            if !self.inativo_enviado {
                self.historico.marcar_inativos();
                self.enviar_limitados(Vec::new());
                self.inativo_enviado = true;
            }
            return;
        }
        self.inativo_enviado = false;
        let fisicos = modo_foco_win::nucleos_fisicos()
            .or_else(modo_foco_win::nucleos_logicos)
            .unwrap_or(1)
            .max(1);
        let (_, teto, _) = teto_do_config(&config, fisicos);
        let espera = config
            .get("limitador_cpu_gatilho_seg")
            .and_then(|v| v.as_i64())
            .unwrap_or(3)
            .clamp(0, 30);
        if self.gatilho.is_none()
            || (teto - self.teto_atual).abs() > f64::EPSILON
            || espera != self.espera_atual
        {
            self.gatilho = Some(GatilhoCpu::new(teto, espera as f64));
            self.teto_atual = teto;
            self.espera_atual = espera;
        }
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = modo_foco_core::groups::group_apps(&processos, &janelas, meu_pid, pai_pid);
        let permitidos = expand_webview_allowed(&permitidos_base, &grupos);
        let by_pid: HashMap<u32, &ProcessoCore> =
            processos.iter().map(|p| (p.pid, p)).collect();
        // Famílias candidatas e excluídos com motivo.
        let mut familias: BTreeMap<String, (String, Vec<u32>, f64)> = BTreeMap::new();
        let mut excluidos: BTreeMap<String, (String, Vec<u32>, f64, String)> = BTreeMap::new();
        let mut vistos: HashSet<u32> = HashSet::new();
        for processo in &processos {
            if vistos.contains(&processo.pid) {
                continue;
            }
            match cpu_family(processo, &processos, &permitidos, meu_pid, pai_pid) {
                None => {
                    vistos.insert(processo.pid);
                    let motivo = motivo_nao_limitar(
                        processo,
                        &permitidos,
                        &by_pid,
                        meu_pid,
                        pai_pid,
                    )
                    .unwrap_or("erro ao avaliar este processo, na dúvida não limita")
                    .to_string();
                    let conhecido = is_closeable_name(&processo.lower)
                        || is_protected(&processo.lower)
                        || permitidos.contains(&processo.lower)
                        || processo.lower == WEBVIEW_EXE;
                    let (chave, nome) = if conhecido {
                        (format!("fora:{}", processo.lower), processo.name.clone())
                    } else {
                        (
                            format!("fora:pid:{}", processo.pid),
                            nome_exibicao_cpu(processo),
                        )
                    };
                    let entrada = excluidos
                        .entry(chave)
                        .or_insert_with(|| (nome, Vec::new(), 0.0, motivo));
                    entrada.1.push(processo.pid);
                    entrada.2 += uso_pid.get(&processo.pid).copied().unwrap_or(0.0);
                }
                Some((chave, nome, pids)) => {
                    for pid in &pids {
                        vistos.insert(*pid);
                    }
                    familias.entry(chave).or_insert_with(|| {
                        let uso = pids
                            .iter()
                            .map(|pid| uso_pid.get(pid).copied().unwrap_or(0.0))
                            .sum();
                        (nome, pids, uso)
                    });
                }
            }
        }
        // Decisão do ciclo (gatilho + desistidos + excluídos acima).
        let agora = agora_epoch();
        let desistidos_base: BTreeSet<String> = self
            .desistidos
            .iter()
            .map(|n| nome_base_cpu(n).to_lowercase())
            .collect();
        let mut status: Vec<StatusCpu> = Vec::new();
        let mut para_limitar: Vec<String> = Vec::new();
        let gatilho = self.gatilho.as_mut().expect("gatilho criado acima");
        for (chave, (nome, pids, uso)) in &familias {
            if desistidos_base.contains(&nome_base_cpu(nome).to_lowercase()) {
                gatilho.forget(chave);
                if *uso > teto {
                    status.push(StatusCpu {
                        nome: nome.clone(),
                        uso: *uso,
                        teto,
                        processos: pids.len(),
                        motivo: "abre de novo toda hora; o limitador desistiu desta vez"
                            .to_string(),
                    });
                }
                continue;
            }
            if gatilho.update(chave, *uso, agora) {
                para_limitar.push(chave.clone());
                status.push(StatusCpu {
                    nome: nome.clone(),
                    uso: *uso,
                    teto,
                    processos: pids.len(),
                    motivo: String::new(),
                });
            } else if *uso > teto {
                status.push(StatusCpu {
                    nome: nome.clone(),
                    uso: *uso,
                    teto,
                    processos: pids.len(),
                    motivo: "acima do limite, esperando o tempo escolhido para limitar"
                        .to_string(),
                });
            }
        }
        for (nome, pids, uso, motivo) in excluidos.values() {
            if *uso > teto {
                status.push(StatusCpu {
                    nome: nome.clone(),
                    uso: *uso,
                    teto,
                    processos: pids.len(),
                    motivo: motivo.clone(),
                });
            }
        }
        // Quem saiu do gatilho: teto desligado no job.
        let limitar_set: BTreeSet<&String> = para_limitar.iter().collect();
        for (chave, job) in &self.jobs {
            if !limitar_set.contains(chave) {
                job.zerar();
            }
        }
        self.falhou_job.retain(|pid| by_pid.contains_key(pid));
        let mut limitados_agora: HashMap<String, (String, BTreeSet<u32>)> = HashMap::new();
        for chave in &para_limitar {
            let (nome, pids, uso) = &familias[chave];
            if !self.jobs.contains_key(chave) {
                match JobCpu::criar() {
                    Some(job) => {
                        self.jobs.insert(chave.clone(), job);
                        self.job_pids.insert(chave.clone(), BTreeSet::new());
                    }
                    None => {
                        marcar_recusa(&mut status, nome);
                        continue;
                    }
                }
            }
            let job = &self.jobs[chave];
            if !job.definir_teto_percentual(Some(teto_efetivo_percent(teto))) {
                marcar_recusa(&mut status, nome);
                continue;
            }
            let dentro = self.job_pids.entry(chave.clone()).or_default();
            for pid in pids {
                if !dentro.contains(pid) && !self.falhou_job.contains(pid) {
                    if job.adicionar(*pid) {
                        dentro.insert(*pid);
                    } else {
                        // Já em outro job incompatível: não briga de novo.
                        self.falhou_job.insert(*pid);
                    }
                }
            }
            if pids.iter().any(|pid| dentro.contains(pid)) {
                limitados_agora.insert(
                    chave.clone(),
                    (nome.clone(), pids.iter().copied().collect()),
                );
                self.historico
                    .registrar_limitado(nome, pids, *uso, teto, agora);
            } else {
                marcar_recusa(&mut status, nome);
            }
        }
        // Renascimento: família limitada some, pids mortos e mesmo
        // nome base volta em família nova.
        let bases_agora: BTreeSet<String> = familias
            .values()
            .map(|(nome, _, _)| nome_base_cpu(nome).to_lowercase())
            .collect();
        let anteriores = std::mem::take(&mut self.limitados_antes);
        for (chave_antes, (nome_antes, pids_antes)) in &anteriores {
            if limitados_agora.contains_key(chave_antes) {
                continue;
            }
            if pids_antes.iter().any(|pid| by_pid.contains_key(pid)) {
                continue; // acalmou ou saiu: não renasceu
            }
            let base = nome_base_cpu(nome_antes).to_lowercase();
            if bases_agora.contains(&base) {
                if let Some(evento) =
                    self.valvula.registrar_renascimento(nome_antes, agora)
                {
                    let desistir = evento.acao == "desistir";
                    self.enviar(EventoTrabalhador::Valvula(evento));
                    if desistir {
                        self.desistidos.insert(base);
                    }
                }
            }
        }
        self.limitados_antes = limitados_agora.clone();
        // Recusas em massa vão para a válvula.
        let recusas = status
            .iter()
            .filter(|s| s.motivo.contains("Windows recusou"))
            .count() as i64;
        if let Some(evento) = self
            .valvula
            .registrar_recusas_teto(recusas, para_limitar.len() as i64)
        {
            self.enviar(EventoTrabalhador::Valvula(evento));
        }
        // Histórico: uso atual de quem já foi limitado.
        let mut usos_atuais: BTreeMap<String, (String, Vec<u32>, f64)> = BTreeMap::new();
        for (nome, pids, uso) in familias.values() {
            somar_uso(&mut usos_atuais, nome, pids, *uso);
        }
        for (nome, pids, uso, _) in excluidos.values() {
            somar_uso(&mut usos_atuais, nome, pids, *uso);
        }
        let limitados_nomes: BTreeSet<String> = limitados_agora
            .values()
            .map(|(nome, _)| nome.to_lowercase())
            .collect();
        self.historico.atualizar(&usos_atuais, &limitados_nomes);
        self.erro_limitador.clear();
        self.enviar_limitados(status);
    }

    /// Afinidade e disco do fundo: só quem poderia ser limitado,
    /// original lido antes, restaura ao desligar/entrar no perfil.
    fn ciclo_fundo(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let quer_afinidade = cfg
            .config
            .get("afinidade_ligada")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let quer_disco = cfg
            .config
            .get("prioridade_disco_ligada")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !quer_afinidade && !quer_disco {
            self.restaurar_fundo();
            return;
        }
        let permitidos_base = cfg.permitidos.clone();
        let nucleos_fundo = cfg
            .config
            .get("afinidade_nucleos_fundo")
            .and_then(|v| v.as_i64())
            .unwrap_or(2);
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = modo_foco_core::groups::group_apps(&processos, &janelas, meu_pid, pai_pid);
        let permitidos = expand_webview_allowed(&permitidos_base, &grupos);
        let by_pid: HashMap<u32, &ProcessoCore> =
            processos.iter().map(|p| (p.pid, p)).collect();
        let fisicos = modo_foco_win::nucleos_fisicos()
            .or_else(modo_foco_win::nucleos_logicos)
            .unwrap_or(1)
            .max(1);
        let logicos = modo_foco_win::nucleos_logicos().unwrap_or(1).max(1);
        let mascara = mascara_fundo(nucleos_fundo, fisicos, logicos);
        let mut ajustaveis: BTreeSet<u32> = BTreeSet::new();
        for processo in &processos {
            if !pode_limitar(processo, &permitidos, &by_pid, meu_pid, pai_pid) {
                continue;
            }
            ajustaveis.insert(processo.pid);
            let dados = self.fundo_aplicado.entry(processo.pid).or_default();
            if quer_afinidade && dados.afinidade_original.is_none() {
                if let Some(original) = modo_foco_win::afinidade_atual(processo.pid) {
                    if original != 0
                        && modo_foco_win::definir_afinidade(processo.pid, mascara)
                    {
                        dados.afinidade_original = Some(original);
                        dados.mascara = Some(mascara);
                    }
                }
            } else if quer_afinidade && dados.mascara != Some(mascara) {
                if modo_foco_win::definir_afinidade(processo.pid, mascara) {
                    dados.mascara = Some(mascara);
                }
            } else if !quer_afinidade {
                if let Some(original) = dados.afinidade_original.take() {
                    modo_foco_win::definir_afinidade(processo.pid, original);
                    dados.mascara = None;
                }
            }
            if quer_disco && dados.disco_original.is_none() {
                if let Some(original) = modo_foco_win::prioridade_disco_atual(processo.pid) {
                    if modo_foco_win::definir_prioridade_disco(
                        processo.pid,
                        modo_foco_win::PRIORIDADE_DISCO_BAIXA,
                    ) {
                        dados.disco_original = Some(original);
                    }
                }
            } else if !quer_disco {
                if let Some(original) = dados.disco_original.take() {
                    modo_foco_win::definir_prioridade_disco(processo.pid, original);
                }
            }
        }
        // Quem saiu dos ajustáveis restaura (se ainda vive) e sai da lista.
        let aplicados: Vec<u32> = self.fundo_aplicado.keys().copied().collect();
        for pid in aplicados {
            if !ajustaveis.contains(&pid) {
                if let Some(dados) = self.fundo_aplicado.remove(&pid) {
                    if by_pid.contains_key(&pid) {
                        if let Some(original) = dados.afinidade_original {
                            modo_foco_win::definir_afinidade(pid, original);
                        }
                        if let Some(original) = dados.disco_original {
                            modo_foco_win::definir_prioridade_disco(pid, original);
                        }
                    }
                }
            }
        }
    }
}

fn marcar_recusa(status: &mut [StatusCpu], nome: &str) {
    for item in status.iter_mut() {
        if item.nome == nome && item.motivo.is_empty() {
            item.motivo = "o Windows recusou aplicar o limite".to_string();
        }
    }
}

fn somar_uso(
    usos: &mut BTreeMap<String, (String, Vec<u32>, f64)>,
    nome: &str,
    pids: &[u32],
    uso: f64,
) {
    let chave = nome.to_lowercase();
    match usos.get_mut(&chave) {
        Some((_, pids_antes, uso_antes)) => {
            for pid in pids {
                if !pids_antes.contains(pid) {
                    pids_antes.push(*pid);
                }
            }
            *uso_antes += uso;
        }
        None => {
            usos.insert(chave, (nome.to_string(), pids.to_vec(), uso));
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
