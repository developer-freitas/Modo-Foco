//! Limitador de CPU: medição, famílias, Job Object e histórico de limitados.

use super::*;

impl Trabalhador {
    /// Uso de CPU por pid: delta de segundos de CPU / tempo decorrido
    /// / processadores lógicos × 100 (% do total da máquina).
    pub(crate) fn uso_cpu_por_pid(&mut self, processos: &[modo_foco_win::Processo]) -> HashMap<u32, f64> {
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
    pub(crate) fn ciclo_cpu(&mut self) {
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
            self.teto_aplicado.clear();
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
                self.teto_aplicado.remove(chave);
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
            // Redefinir o teto a cada ciclo (0,25s) reinicia a
            // contabilidade do Job Object e a media escapa do limite
            // (medido na Jolyne em 29/12: 7,9% com teto de 6,25%).
            // So envia quando o valor muda.
            let efetivo = teto_efetivo_percent(teto);
            if self.teto_aplicado.get(chave).copied() != Some(efetivo) {
                let job = &self.jobs[chave];
                if !job.definir_teto_percentual(Some(efetivo)) {
                    marcar_recusa(&mut status, nome);
                    continue;
                }
                self.teto_aplicado.insert(chave.clone(), efetivo);
            }
            let dentro = self.job_pids.entry(chave.clone()).or_default();
            for pid in pids {
                if !dentro.contains(pid) && !self.falhou_job.contains(pid) {
                    if self.jobs[chave].adicionar(*pid) {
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

}

pub(crate) fn marcar_recusa(status: &mut [StatusCpu], nome: &str) {
    for item in status.iter_mut() {
        if item.nome == nome && item.motivo.is_empty() {
            item.motivo = "o Windows recusou aplicar o limite".to_string();
        }
    }
}

pub(crate) fn somar_uso(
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
