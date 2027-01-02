//! Limitador de CPU: medição, famílias, Job Object e histórico de limitados.

use super::*;

/// Limitador ligado por padrão: sem a chave no config, ligado
/// (igual à ponte). Decisão pura, sem foto de processos — o
/// teste dela não pode depender de a máquina ser Windows ou
/// Linux, porque a foto validada só é inválida fora do Windows.
pub(crate) fn limitador_ligado(config: &serde_json::Value) -> bool {
    config
        .get("limitador_cpu_ligado")
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

impl Trabalhador {
    /// Uso de CPU por pid em % da CPU inteira, igual à coluna CPU
    /// do Gerenciador de Tarefas: delta de segundos de CPU / tempo
    /// decorrido / processadores lógicos × 100. Primeira aparição
    /// (ajudante curto que nasceu entre fotos) estima pela idade:
    /// o CPU acumulado dele caiu dentro do intervalo, então o
    /// denominador é o maior entre idade e intervalo — sem isso
    /// ajudante curto somava 0 e a família escapava do teto.
    /// Um sistema só contando: o `AcumuladorCpuFamilia` do core
    /// não entra aqui (janela deslizante suavizaria o número
    /// para longe do instantâneo do Gerenciador, e ajudante que
    /// nasce e morre entre fotos não é observado por nenhum).
    pub(crate) fn uso_cpu_por_pid(
        &mut self,
        processos: &[modo_foco_win::Processo],
        intervalo_nominal: f64,
    ) -> HashMap<u32, f64> {
        let logicos = modo_foco_win::nucleos_logicos().unwrap_or(1).max(1);
        let agora = Instant::now();
        let agora_epoch = agora_epoch();
        let mut uso: HashMap<u32, f64> = HashMap::new();
        let mut nova_foto: HashMap<(u32, Option<u64>), (f64, Instant)> = HashMap::new();
        for processo in processos {
            if let Some(segundos) = processo.cpu_segundos {
                // Chave com hora de criação: pid reusado não herda
                // o tempo de CPU do processo anterior.
                let chave = (processo.pid, processo.criado_em);
                match self.cpu_anterior.get(&chave) {
                    Some((antes, instante)) => {
                        let decorrido = agora.duration_since(*instante).as_secs_f64();
                        if decorrido > 0.0 && segundos >= *antes {
                            uso.insert(
                                processo.pid,
                                cpu_percent_total(segundos - antes, decorrido, logicos as u32),
                            );
                        }
                    }
                    None => {
                        let idade = idade_segundos(processo.criado_em, agora_epoch);
                        let estimado =
                            uso_primeira_aparicao(segundos, idade, intervalo_nominal, logicos as u32);
                        if estimado > 0.0 {
                            uso.insert(processo.pid, estimado);
                        }
                    }
                }
                nova_foto.insert(chave, (segundos, agora));
            }
        }
        self.cpu_anterior = nova_foto;
        uso
    }

    /// CPU própria da válvula, amostrada leve (um processo só),
    /// sem depender do ciclo pesado das famílias: ciclo lento
    /// não espaça a amostra nem faz a válvula contar 0%.
    /// Leitura que falha não registra amostra nenhuma.
    pub(crate) fn amostrar_cpu_propria(&mut self) {
        if self.ultima_amostra_cpu_propria.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.ultima_amostra_cpu_propria = Instant::now();
        let Some(segundos) = modo_foco_win::cpu_segundos_processo(std::process::id()) else {
            return;
        };
        let agora = Instant::now();
        let logicos = modo_foco_win::nucleos_logicos().unwrap_or(1).max(1);
        let anterior = self
            .cpu_propria_anterior
            .map(|(cpu, instante)| (cpu, agora.duration_since(instante).as_secs_f64()));
        // Delta curto demais é ruído: guarda a base e só registra
        // com cerca de 1s de janela (a válvula conta 1 por segundo).
        if let Some((_, decorrido)) = anterior {
            if decorrido < 0.9 {
                return;
            }
        }
        let uso = uso_cpu_propria(anterior, segundos, logicos as u32);
        self.cpu_propria_anterior = Some((segundos, agora));
        let Some(meu_uso) = uso else {
            return;
        };
        let evento = self
            .valvula
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .registrar_cpu_propria(meu_uso, agora_epoch());
        if let Some(evento) = evento {
            self.enviar_valvula(evento);
            self.enviar(EventoTrabalhador::DesativarFoco(self.sessao_atual));
        }
    }

    /// Ciclo do limitador (a CPU própria da válvula é amostrada
    /// leve em `amostrar_cpu_propria`, antes das famílias).
    pub(crate) fn ciclo_cpu(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let config = cfg.config.clone();
        let permitidos_base = cfg.permitidos.clone();
        let limitador_ligado = limitador_ligado(&config);
        // Foto inválida não decide e não toca na medição:
        // cpu_anterior e válvula ficam como estavam, sem contar
        // 0% nem apagar a base do próximo delta.
        let Some(brutos) = modo_foco_win::listar_processos_validado() else {
            return;
        };
        let meu_pid = std::process::id();
        let pai_pid = brutos
            .iter()
            .find(|p| p.pid == meu_pid)
            .map(|p| p.ppid)
            .unwrap_or(0);
        let sessao_usuario = brutos.iter().find(|p| p.pid == meu_pid).and_then(|p| p.sessao);
        let mut processos: Vec<ProcessoCore> = brutos.iter().map(processo_core).collect();
        for processo in &mut processos {
            processo.sessao_do_usuario = sessao_usuario;
        }
        if !modo_foco_core::identidade::foto_valida(&processos, meu_pid) {
            return;
        }
        // Identidade de quem abriu, capturada uma vez: pid do
        // pai reusado não protege estranho do teto.
        let pai_identidade = identidade_pai(&processos, meu_pid, pai_pid);
        let _meu_criado_em = brutos.iter().find(|p| p.pid == meu_pid).and_then(|p| p.criado_em);
        let espera_config = config
            .get("limitador_cpu_gatilho_seg")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        let uso_pid = self.uso_cpu_por_pid(
            &brutos,
            intervalo_ciclo_cpu(espera_config, limitador_ligado),
        );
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
        // Gatilho do core, espera fracionária de verdade (0,9 é
        // 0,9, não 0 nem 1): mudar teto/espera não zera quem já
        // estava acima, reinício herda pela base com decaimento.
        match &mut self.gatilho {
            None => self.gatilho = Some(GatilhoCpu::new(teto, espera_config)),
            Some(gatilho) => gatilho.atualizar_limite(teto, espera_config),
        }
        let janelas: HashSet<u32> = modo_foco_win::janelas_visiveis()
            .into_iter()
            .map(|j| j.pid)
            .collect();
        let grupos = modo_foco_core::groups::group_apps_com_pai(
            &processos, &janelas, meu_pid, pai_pid, pai_identidade.as_ref());
        let permitidos = expand_webview_allowed(&permitidos_base, &grupos);
        let by_pid: HashMap<u32, &ProcessoCore> =
            processos.iter().map(|p| (p.pid, p)).collect();
        // Famílias em lote do core (uma passada, sem cpu_family
        // por processo) e excluídos com motivo. Quem está numa
        // família (WebView2 do dono inclusive) não vira excluído
        // também: uso não conta duas vezes no status.
        let lote = familias_cpu_com_pai(
            &processos, &permitidos, meu_pid, pai_pid, pai_identidade.as_ref());
        let mut familias: BTreeMap<String, (String, Vec<u32>, f64)> = BTreeMap::new();
        for (chave, nome, pids) in lote.values() {
            familias.entry(chave.clone()).or_insert_with(|| {
                let uso = soma_cpu_familia(
                    pids.iter().map(|pid| uso_pid.get(pid).copied().unwrap_or(0.0)),
                );
                (nome.clone(), pids.clone(), uso)
            });
        }
        let em_familia: HashSet<u32> = familias
            .values()
            .flat_map(|(_, pids, _)| pids.iter().copied())
            .collect();
        // (nome, lower, pids, uso, motivo)
        let mut excluidos: BTreeMap<String, (String, String, Vec<u32>, f64, String)> =
            BTreeMap::new();
        for processo in &processos {
            if em_familia.contains(&processo.pid) {
                continue;
            }
            let motivo = if modo_foco_core::catalog::e_o_pai(
                processo, pai_pid, pai_identidade.as_ref())
            {
                // Pai não é o próprio Modo Foco: motivo honesto.
                motivo_pai().to_string()
            } else {
                motivo_nao_limitar_com_pai(
                    processo,
                    &permitidos,
                    &by_pid,
                    meu_pid,
                    pai_pid,
                    pai_identidade.as_ref(),
                )
                .unwrap_or("não deu para avaliar; não limitei")
                .to_string()
            };
            let conhecido = is_closeable_name(&processo.lower)
                || is_protected(&processo.lower)
                || modo_foco_core::catalog::is_servico_launcher(&processo.lower)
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
            let entrada = excluidos.entry(chave).or_insert_with(|| {
                (nome, processo.lower.clone(), Vec::new(), 0.0, motivo)
            });
            entrada.2.push(processo.pid);
            entrada.3 += uso_pid.get(&processo.pid).copied().unwrap_or(0.0);
        }
        // Identidade da raiz + base de continuidade (lower +
        // caminho, `base_cpu`) + lower de cada família: pid
        // reusado por outro caminho não herda gatilho/job;
        // reinício do mesmo aplicativo herda a espera.
        let mut familias_info: BTreeMap<String, (String, String, String)> = BTreeMap::new();
        for (chave, (_, pids, _)) in &familias {
            let raiz_pid = raiz_da_chave(chave)
                .filter(|pid| pids.contains(pid))
                .or_else(|| pids.first().copied());
            if let Some(raiz) = raiz_pid.and_then(|pid| by_pid.get(&pid)) {
                familias_info.insert(
                    chave.clone(),
                    (
                        raiz.identidade().chave(),
                        base_cpu(raiz),
                        raiz.lower.clone(),
                    ),
                );
            }
        }
        let identidades_vivas: BTreeSet<String> =
            processos.iter().map(|p| p.identidade().chave()).collect();
        // Decisão do ciclo (gatilho do core + desistidos +
        // excluídos acima). Desistido casa pela chave única do
        // lower, igual à válvula e à limpeza.
        let agora = agora_epoch();
        let mut status: Vec<StatusCpu> = Vec::new();
        let mut para_limitar: Vec<String> = Vec::new();
        let gatilho = self.gatilho.as_mut().expect("gatilho criado acima");
        for (chave, (nome, pids, uso)) in &familias {
            let (_, base, lower) = familias_info
                .get(chave)
                .cloned()
                .unwrap_or_else(|| (chave.clone(), chave.clone(), nome.clone()));
            if self
                .desistidos_limitar
                .contains(&modo_foco_core::valve::chave_desistido(&lower))
            {
                gatilho.forget(chave);
                if *uso > teto {
                    status.push(StatusCpu {
                        nome: nome.clone(),
                        lower: lower.clone(),
                        uso: *uso,
                        teto,
                        processos: pids.len(),
                        motivo: "reabre toda hora; desisti de limitar desta vez"
                            .to_string(),
                    });
                }
                continue;
            }
            if gatilho.update_com_base(chave, &base, *uso, agora) {
                para_limitar.push(chave.clone());
                status.push(StatusCpu {
                    nome: nome.clone(),
                    lower: lower.clone(),
                    uso: *uso,
                    teto,
                    processos: pids.len(),
                    motivo: String::new(),
                });
            } else if *uso > teto {
                status.push(StatusCpu {
                    nome: nome.clone(),
                    lower: lower.clone(),
                    uso: *uso,
                    teto,
                    processos: pids.len(),
                    motivo: "acima do limite; esperando a espera escolhida"
                        .to_string(),
                });
            }
        }
        for (nome, lower, pids, uso, motivo) in excluidos.values() {
            if *uso > teto {
                status.push(StatusCpu {
                    nome: nome.clone(),
                    lower: lower.clone(),
                    uso: *uso,
                    teto,
                    processos: pids.len(),
                    motivo: motivo.clone(),
                });
            }
        }
        // Família morta (raiz saiu) não vaza job/vigia: reinício
        // do mesmo aplicativo (nome base + caminho, candidato
        // único) reusa o job e o vigia; sem candidato único, o
        // job é zerado, podado e o vigia morre junto.
        let mortas: Vec<(String, String)> = self
            .familias_anteriores
            .iter()
            .filter(|(chave, (identidade, _))| {
                !familias.contains_key(*chave) && !identidades_vivas.contains(identidade)
            })
            .map(|(chave, (_, continuidade))| (chave.clone(), continuidade.clone()))
            .collect();
        let vivas_sem_job: Vec<(String, String)> = familias_info
            .iter()
            .filter(|(chave, _)| !self.jobs.contains_key(*chave))
            .map(|(chave, (_, base, _))| (chave.clone(), base.clone()))
            .collect();
        let transferencia = mapa_transferencia(&mortas, &vivas_sem_job);
        let chaves_mortas: Vec<String> = mortas.iter().map(|(c, _)| c.clone()).collect();
        for (_, job) in aplicar_transferencia(&mut self.jobs, &transferencia, &chaves_mortas) {
            // Zera antes de soltar o handle: ajudante que sobrou
            // da família morta não fica com teto órfão.
            job.zerar();
        }
        aplicar_transferencia(&mut self.job_pids, &transferencia, &chaves_mortas);
        for (_, mut vigia) in
            aplicar_transferencia(&mut self.vigias, &transferencia, &chaves_mortas)
        {
            let _ = vigia.kill();
            let _ = vigia.wait();
        }
        // Teto aplicado não transfere: job reusado redefine o
        // teto no próximo uso, sem confiar no estado antigo.
        for chave in &chaves_mortas {
            self.teto_aplicado.remove(chave);
        }
        // Quem saiu do gatilho: teto desligado no job.
        let limitar_set: BTreeSet<&String> = para_limitar.iter().collect();
        for (chave, job) in &self.jobs {
            if !limitar_set.contains(chave) {
                job.zerar();
                self.teto_aplicado.remove(chave);
            }
        }
        // Identidade, não pid solto: pid reusado não herda falha
        // nem "já está no job".
        podar_falhas_mortas(&mut self.falhou_job, &identidades_vivas);
        for dentro in self.job_pids.values_mut() {
            podar_identidades_mortas(dentro, &identidades_vivas);
        }
        let mut limitados_agora: HashMap<String, (String, String, BTreeSet<String>)> = HashMap::new();
        for chave in &para_limitar {
            let (nome, pids, uso) = &familias[chave];
            if !self.jobs.contains_key(chave) {
                match JobCpu::criar() {
                    Some(job) => {
                        // Vigia: se o Modo Foco morrer sem restaurar,
                        // ele desliga o teto deste job pelo nome.
                        #[cfg(windows)]
                        if let Ok(exe) = std::env::current_exe() {
                            if let Ok(vigia) = std::process::Command::new(exe)
                                .args([
                                    "--vigia-teto",
                                    &std::process::id().to_string(),
                                    job.nome(),
                                    // Hora de criação do dono: pid
                                    // reusado antes de o vigia abrir
                                    // não segura o vigia nem limpa
                                    // teto alheio. 0 = ilegível.
                                    &_meu_criado_em.unwrap_or(0).to_string(),
                                ])
                                .stdin(std::process::Stdio::null())
                                .stdout(std::process::Stdio::null())
                                .stderr(std::process::Stdio::null())
                                .spawn()
                            {
                                // Guardado para matar quando o job
                                // for podado: vigia não acumula.
                                self.vigias.insert(chave.clone(), vigia);
                            }
                        }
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
                let identidade = by_pid.get(pid).map(|p| p.identidade());
                let chave_id = identidade.as_ref().map(|id| id.chave());
                if let Some(chave_id) = &chave_id {
                    if !dentro.contains(chave_id) && !self.falhou_job.contains(chave_id) {
                        let adicionou = match &identidade {
                            Some(identidade) => self.jobs[chave].adicionar_identidade(
                                *pid,
                                &identidade.lower,
                                &identidade.path,
                                identidade.criado_em,
                            ),
                            None => false,
                        };
                        if adicionou {
                            dentro.insert(chave_id.clone());
                        } else {
                            // Já em outro job incompatível: não briga de novo.
                            self.falhou_job.insert(chave_id.clone());
                        }
                    }
                }
            }
            if pids.iter().any(|pid| {
                by_pid
                    .get(pid)
                    .map(|p| dentro.contains(&p.identidade().chave()))
                    .unwrap_or(false)
            }) {
                let lower = familias_info
                    .get(chave)
                    .map(|(_, _, lower)| lower.clone())
                    .unwrap_or_else(|| nome.clone());
                limitados_agora.insert(
                    chave.clone(),
                    (
                        nome.clone(),
                        lower.clone(),
                        pids.iter()
                            .filter_map(|pid| by_pid.get(pid).map(|p| p.identidade().chave()))
                            .collect(),
                    ),
                );
                // Histórico pela chave da família: cópias do
                // mesmo nome não fundem num item só.
                self.historico.registrar_limitado_com_chave(
                    chave, nome, &lower, pids, *uso, teto, agora);
            } else {
                marcar_recusa(&mut status, nome);
            }
        }
        // Renascimento: família limitada some, pids mortos e o
        // mesmo executável volta em família nova. A chave é a do
        // lower, igual à válvula/limpeza (nome de exibição de
        // serviço de launcher não casa com nada).
        let chaves_agora: BTreeSet<String> = familias_info
            .values()
            .map(|(_, _, lower)| modo_foco_core::valve::chave_desistido(lower))
            .collect();
        let anteriores = std::mem::take(&mut self.limitados_antes);
        for (chave_antes, (nome_antes, lower_antes, ids_antes)) in &anteriores {
            if limitados_agora.contains_key(chave_antes) {
                continue;
            }
            if ids_antes.iter().any(|id| identidades_vivas.contains(id)) {
                continue; // acalmou ou saiu: não renasceu
            }
            let chave_desistido = modo_foco_core::valve::chave_desistido(lower_antes);
            if chaves_agora.contains(&chave_desistido) {
                let evento = self
                    .valvula
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .registrar_renascimento_com_chave(nome_antes, &chave_desistido, agora);
                if let Some(evento) = evento {
                    let desistir = evento.acao == "desistir";
                    self.enviar_valvula(evento);
                    if desistir {
                        // Desistir de limitar não desiste de fechar.
                        self.desistidos_limitar.insert(chave_desistido);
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
        let evento_recusas = self
            .valvula
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .registrar_recusas_teto(recusas, para_limitar.len() as i64);
        if let Some(evento) = evento_recusas {
            self.enviar_valvula(evento);
        }
        // Histórico: uso atual de quem já foi limitado, pela
        // chave da família (cópias não fundem); excluído entra
        // pela chave de desistido do lower, que é o fallback do
        // histórico para família que saiu do limitável.
        let mut usos_atuais: BTreeMap<String, (String, Vec<u32>, f64)> = BTreeMap::new();
        for (chave, (nome, pids, uso)) in &familias {
            somar_uso(&mut usos_atuais, chave, nome, pids, *uso);
        }
        for (nome, lower, pids, uso, _) in excluidos.values() {
            somar_uso(
                &mut usos_atuais,
                &modo_foco_core::valve::chave_desistido(lower),
                nome,
                pids,
                *uso,
            );
        }
        let limitados_chaves: BTreeSet<String> =
            limitados_agora.keys().cloned().collect();
        self.historico.atualizar(&usos_atuais, &limitados_chaves);
        self.familias_anteriores = familias_info
            .into_iter()
            .map(|(chave, (identidade, base, _))| (chave, (identidade, base)))
            .collect();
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
    chave: &str,
    nome: &str,
    pids: &[u32],
    uso: f64,
) {
    let chave = chave.to_string();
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


pub(crate) fn motivo_pai() -> &'static str {
    "é quem abriu o Modo Foco; não limito"
}

/// Poda por identidade (pid:criação): pid reusado é outra
/// identidade e não herda job/falha do processo anterior.
pub(crate) fn podar_identidades_mortas(
    conjunto: &mut BTreeSet<String>,
    vivas: &BTreeSet<String>,
) {
    conjunto.retain(|chave| vivas.contains(chave));
}

pub(crate) fn podar_falhas_mortas(
    conjunto: &mut HashSet<String>,
    vivas: &BTreeSet<String>,
) {
    conjunto.retain(|chave| vivas.contains(chave));
}

/// Idade do processo em segundos, da hora de criação FILETIME
/// (100ns desde 1601). Sem criação legível ou no futuro, `None`:
/// sem idade não se estima uso de primeira aparição.
pub(crate) fn idade_segundos(criado_em: Option<u64>, agora_epoch: f64) -> Option<f64> {
    let criado = criado_em?;
    if criado == 0 || !agora_epoch.is_finite() {
        return None;
    }
    let criado_epoch = criado as f64 / 10_000_000.0 - 11_644_473_600.0;
    let idade = agora_epoch - criado_epoch;
    (idade >= 0.0).then_some(idade)
}

/// Uso estimado na primeira aparição: CPU acumulado desde o
/// nascimento dividido pelo maior entre idade e intervalo do
/// ciclo (teto no intervalo: ajudante de 0,1s não vira 100% de
/// um núcleo anualizado, mas o que ele queimou dentro do
/// intervalo soma na família em vez de somar 0).
pub(crate) fn uso_primeira_aparicao(
    cpu_segundos: f64,
    idade: Option<f64>,
    intervalo: f64,
    logicos: u32,
) -> f64 {
    if !cpu_segundos.is_finite() || cpu_segundos <= 0.0 {
        return 0.0;
    }
    let Some(idade) = idade.filter(|i| i.is_finite() && *i >= 0.0) else {
        return 0.0;
    };
    let denominador = idade.max(intervalo.max(0.01));
    cpu_percent_total(cpu_segundos, denominador, logicos.max(1)).min(100.0)
}

/// Uso da CPU própria entre amostras leves. Primeira amostra só
/// vira base (`None`): sem delta não há uso, e a válvula nunca
/// conta 0% por falta de leitura.
pub(crate) fn uso_cpu_propria(
    anterior: Option<(f64, f64)>,
    cpu_segundos: f64,
    logicos: u32,
) -> Option<f64> {
    let (antes, decorrido) = anterior?;
    if !cpu_segundos.is_finite() || !antes.is_finite() || decorrido <= 0.0 || cpu_segundos < antes {
        return None;
    }
    Some(cpu_percent_total(cpu_segundos - antes, decorrido, logicos.max(1)))
}

/// Pid da raiz embutido na chave de família do core
/// (`lower@pid:criado:caminho` ou `pid:pid:criado:caminho`).
pub(crate) fn raiz_da_chave(chave: &str) -> Option<u32> {
    if let Some(resto) = chave.strip_prefix("pid:") {
        return resto.split(':').next().and_then(|pid| pid.parse().ok());
    }
    chave
        .rsplit_once('@')
        .and_then(|(_, resto)| resto.split(':').next())
        .and_then(|pid| pid.parse().ok())
}

/// Quem herda de quem na poda de famílias mortas: família morta
/// transfere para a viva sem job de mesma continuidade só
/// quando o candidato é único — duas cópias vivas do mesmo
/// caminho, não se adivinha qual é o reinício.
pub(crate) fn mapa_transferencia(
    mortas: &[(String, String)],
    vivas_sem: &[(String, String)],
) -> BTreeMap<String, String> {
    let mut transferencia: BTreeMap<String, String> = BTreeMap::new();
    let mut destinos_usados: BTreeSet<String> = BTreeSet::new();
    for (chave_morta, continuidade) in mortas {
        let candidatos: Vec<&String> = vivas_sem
            .iter()
            .filter(|(chave, cont)| {
                cont == continuidade && !destinos_usados.contains(chave)
            })
            .map(|(chave, _)| chave)
            .collect();
        if candidatos.len() == 1 {
            destinos_usados.insert(candidatos[0].clone());
            transferencia.insert(chave_morta.clone(), candidatos[0].clone());
        }
    }
    transferencia
}

/// Aplica a transferência num mapa por chave de família e
/// devolve os removidos (morta sem herdeiro) para quem chama
/// zerar/matar antes de soltar.
pub(crate) fn aplicar_transferencia<T>(
    mapa: &mut HashMap<String, T>,
    transferencia: &BTreeMap<String, String>,
    chaves_mortas: &[String],
) -> Vec<(String, T)> {
    let mut removidos = Vec::new();
    for chave in chaves_mortas {
        if let Some(valor) = mapa.remove(chave) {
            match transferencia.get(chave) {
                Some(destino) if !mapa.contains_key(destino) => {
                    mapa.insert(destino.clone(), valor);
                }
                _ => removidos.push((chave.clone(), valor)),
            }
        }
    }
    removidos
}

#[cfg(test)]
mod testes_cpu {
    use super::*;

    #[test]
    fn ajudante_curto_soma_pela_idade_com_teto_no_intervalo() {
        // Nasceu há 0,2s, queimou 0,2s de CPU, intervalo de 1s,
        // 8 lógicos: 0,2/1/8 = 2,5% da CPU inteira (não 0, não
        // 12,5% anualizado pela idade).
        let uso = uso_primeira_aparicao(0.2, Some(0.2), 1.0, 8);
        assert!((uso - 2.5).abs() < 0.001, "{uso}");
        // Velho de primeira aparição: média da vida dele.
        let uso = uso_primeira_aparicao(30.0, Some(60.0), 1.0, 8);
        assert!((uso - 6.25).abs() < 0.001, "{uso}");
        // Sem idade legível não estima; CPU zerada soma zero.
        assert_eq!(uso_primeira_aparicao(5.0, None, 1.0, 8), 0.0);
        assert_eq!(uso_primeira_aparicao(0.0, Some(0.1), 1.0, 8), 0.0);
        // Idade do FILETIME: criado 10s atrás.
        let agora = 1_800_000_000.0;
        let criado = ((agora - 10.0 + 11_644_473_600.0) * 10_000_000.0) as u64;
        assert!((idade_segundos(Some(criado), agora).unwrap() - 10.0).abs() < 0.01);
        assert!(idade_segundos(None, agora).is_none());
        assert!(idade_segundos(Some(0), agora).is_none());
    }

    #[test]
    fn cpu_propria_sem_base_nao_conta_zero() {
        assert!(uso_cpu_propria(None, 10.0, 8).is_none());
        assert!(uso_cpu_propria(Some((10.0, 1.0)), 9.0, 8).is_none(), "delta negativo");
        let uso = uso_cpu_propria(Some((10.0, 2.0)), 11.0, 8).unwrap();
        assert!((uso - 6.25).abs() < 0.001, "{uso}");
    }

    #[test]
    fn job_de_familia_morta_transfere_ou_poda() {
        let mortas = vec![
            ("chrome.exe@42".to_string(), "chrome.exe|c:\\apps\\chrome.exe".to_string()),
            ("discord.exe@9".to_string(), "discord.exe|c:\\apps\\discord.exe".to_string()),
        ];
        let vivas_sem = vec![
            ("chrome.exe@77".to_string(), "chrome.exe|c:\\apps\\chrome.exe".to_string()),
            ("discord.exe@10".to_string(), "discord.exe|c:\\apps\\discord.exe".to_string()),
            ("discord.exe@11".to_string(), "discord.exe|c:\\apps\\discord.exe".to_string()),
        ];
        let transferencia = mapa_transferencia(&mortas, &vivas_sem);
        assert_eq!(
            transferencia.get("chrome.exe@42").map(|s| s.as_str()),
            Some("chrome.exe@77"),
            "reinício único reusa o job"
        );
        assert!(
            !transferencia.contains_key("discord.exe@9"),
            "duas cópias: não adivinha herdeiro"
        );
        let mut jobs: HashMap<String, i32> = [
            ("chrome.exe@42".to_string(), 1),
            ("discord.exe@9".to_string(), 2),
        ]
        .into_iter()
        .collect();
        let chaves: Vec<String> = mortas.iter().map(|(c, _)| c.clone()).collect();
        let removidos = aplicar_transferencia(&mut jobs, &transferencia, &chaves);
        assert_eq!(jobs.get("chrome.exe@77"), Some(&1));
        assert_eq!(removidos, vec![("discord.exe@9".to_string(), 2)]);
        assert_eq!(raiz_da_chave("chrome.exe@42:100:c:\\apps\\chrome.exe"), Some(42));
        assert_eq!(raiz_da_chave("pid:77:200:c:\\apps\\x.exe"), Some(77));
        assert_eq!(raiz_da_chave("fora:chrome.exe"), None);
    }
}
