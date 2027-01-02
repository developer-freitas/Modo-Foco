//! Dados: relógio, JSON nos arquivos do Python e fotografia dos processos.

use super::*;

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

/// Viés total em minutos (UTC = local + viés): Bias mais o
/// viés do estado atual — horário de verão (2) soma
/// DaylightBias, padrão (1) soma StandardBias. Só Bias ignorava
/// o horário de verão e a hora do registro saía errada.
pub(crate) fn vies_total_minutos(
    bias: i32,
    standard_bias: i32,
    daylight_bias: i32,
    estado: u32,
) -> i64 {
    let extra = match estado {
        2 => daylight_bias,
        1 => standard_bias,
        _ => 0,
    };
    bias as i64 + extra as i64
}

#[cfg(windows)]
pub(crate) fn deslocamento_local_segundos() -> i64 {
    use windows::Win32::System::Time::{
        GetDynamicTimeZoneInformation, GetTimeZoneInformation, DYNAMIC_TIME_ZONE_INFORMATION,
        TIME_ZONE_INFORMATION,
    };
    // SAFETY: estruturas locais zeradas; o Windows preenche e
    // devolve o estado (1 padrão, 2 horário de verão) e os
    // vieses em minutos. Sem ponteiro externo.
    unsafe {
        let mut dinamica = DYNAMIC_TIME_ZONE_INFORMATION::default();
        let estado = GetDynamicTimeZoneInformation(&mut dinamica);
        if estado != u32::MAX {
            return -vies_total_minutos(
                dinamica.Bias,
                dinamica.StandardBias,
                dinamica.DaylightBias,
                estado,
            ) * 60;
        }
        let mut info = TIME_ZONE_INFORMATION::default();
        let estado = GetTimeZoneInformation(&mut info);
        if estado != u32::MAX {
            return -vies_total_minutos(info.Bias, info.StandardBias, info.DaylightBias, estado)
                * 60;
        }
    }
    0
}

#[cfg(not(windows))]
pub(crate) fn deslocamento_local_segundos() -> i64 {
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
    // Temporario unico por processo e por gravacao: duas
    // gravacoes seguidas nao disputam o mesmo arquivo.
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let numero = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let temporario = caminho.with_extension(format!(
        "json.tmp-{}-{numero}", std::process::id()));
    {
        use std::io::Write;
        let Ok(mut arquivo) = std::fs::File::create(&temporario) else {
            return false;
        };
        if arquivo.write_all(texto.as_bytes()).is_err()
            || arquivo.sync_all().is_err()
        {
            let _ = std::fs::remove_file(&temporario);
            return false;
        }
    }
    let ok = std::fs::rename(&temporario, caminho).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&temporario);
    }
    ok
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
        // Preenchida na foto com a sessão do próprio Modo Foco.
        sessao_do_usuario: None,
        is_system: p.sistema,
        servico: p.servico,
        criado_em: p.criado_em,
        command_line: p.linha_comando.clone(),
        memory: (p.memoria_mb.max(0.0) * 1024.0 * 1024.0) as u64,
    }
}

/// Identidade de quem abriu o Modo Foco, capturada uma vez na
/// primeira foto em que o pai aparece e nunca trocada depois:
/// pid do pai reusado por estranho não ganha a proteção de
/// "quem abriu" no fechamento nem no limitador.
static PAI_CAPTURADO: std::sync::Mutex<
    Option<modo_foco_core::types::IdentidadeProcesso>,
> = std::sync::Mutex::new(None);

/// Decide a captura a partir de uma foto (puro, para teste):
/// já capturado fica; candidato que nasceu antes do Modo Foco
/// (pai de verdade) captura; candidato nascido depois é pid
/// reusado — captura uma identidade que nunca casa, para o
/// estranho não herdar proteção pelo pid solto. Pai ausente da
/// foto não captura nada ainda (pode aparecer na próxima, e aí
/// a mesma conferência decide).
pub(crate) fn capturar_pai(
    capturado: &mut Option<modo_foco_core::types::IdentidadeProcesso>,
    processos: &[ProcessoCore],
    meu_pid: u32,
    pai_pid: u32,
) -> Option<modo_foco_core::types::IdentidadeProcesso> {
    if capturado.is_none() && pai_pid != 0 && pai_pid != meu_pid {
        let eu = processos.iter().find(|p| p.pid == meu_pid);
        let candidato = processos.iter().find(|p| p.pid == pai_pid);
        if let (Some(eu), Some(candidato)) = (eu, candidato) {
            if ProcessoCore::pai_valido(candidato, eu)
                && !candidato.path.trim().is_empty()
                && !candidato.lower.is_empty()
            {
                *capturado = Some(candidato.identidade());
            } else if matches!(
                (candidato.criado_em, eu.criado_em),
                (Some(pai_criado), Some(eu_criado))
                    if pai_criado > 0 && eu_criado > 0 && pai_criado > eu_criado
            ) {
                // Provadamente nasceu depois do Modo Foco: pid
                // reusado. Sentinela que nunca casa, para o
                // estranho não herdar proteção pelo pid solto.
                *capturado = Some(modo_foco_core::types::IdentidadeProcesso {
                    pid: pai_pid,
                    lower: "\u{0}nao-e-quem-abriu".to_string(),
                    path: "\u{0}".to_string(),
                    criado_em: Some(1),
                });
            }
            // Criação/caminho ilegível: não captura ainda e o
            // pid sozinho protege nesta foto; próxima foto tenta
            // de novo. Capturar sentinela aqui desprotegeria o
            // pai de verdade por falha de leitura.
        }
    }
    capturado.clone()
}

/// Identidade do pai para esta foto, capturando na primeira
/// oportunidade (ver [`capturar_pai`]).
pub(crate) fn identidade_pai(
    processos: &[ProcessoCore],
    meu_pid: u32,
    pai_pid: u32,
) -> Option<modo_foco_core::types::IdentidadeProcesso> {
    let mut capturado = PAI_CAPTURADO.lock().unwrap_or_else(|e| e.into_inner());
    capturar_pai(&mut capturado, processos, meu_pid, pai_pid)
}

/// Foto atual dos processos no formato do núcleo + janelas
/// visíveis + identidade capturada de quem abriu o Modo Foco.
pub(crate) fn foto_processos(
) -> (
    Vec<ProcessoCore>,
    HashSet<u32>,
    u32,
    u32,
    Option<modo_foco_core::types::IdentidadeProcesso>,
) {
    foto_processos_valida()
        .unwrap_or_else(|| (Vec::new(), HashSet::new(), std::process::id(), 0, None))
}

/// Foto conferida para decidir: `None` quando a leitura falhou ou
/// a foto não contém o próprio Modo Foco / repete pid. Foto
/// inválida não decide nada (não fecha, não limita, não restaura
/// por cima de processo reusado); quem chama mantém o estado e
/// tenta no próximo ciclo.
pub(crate) fn foto_processos_valida() -> Option<(
    Vec<ProcessoCore>,
    HashSet<u32>,
    u32,
    u32,
    Option<modo_foco_core::types::IdentidadeProcesso>,
)> {
    let brutos = modo_foco_win::listar_processos_validado()?;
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
    let janelas: HashSet<u32> = modo_foco_win::janelas_visiveis()
        .into_iter()
        .map(|j| j.pid)
        .collect();
    if !modo_foco_core::identidade::foto_valida(&processos, meu_pid) {
        return None;
    }
    let pai_identidade = identidade_pai(&processos, meu_pid, pai_pid);
    Some((processos, janelas, meu_pid, pai_pid, pai_identidade))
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
        Some(Some(nome)) => {
            // Prioridade multipla coerente: todas as ligadas ao
            // perfil valem juntas (como a tela lista); a escolhida
            // na oferta entra por cima em caso de conflito, sem
            // apagar as outras em silencio.
            let mut niveis = linked_levels(dados, perfil_em_uso);
            if let Some(obj) = dados.get("profiles").and_then(|p| p.get(nome))
                .and_then(|v| v.as_object())
            {
                for (exe, nivel) in obj {
                    if let Some(n) = nivel.as_str() {
                        niveis.insert(exe.clone(), n.to_string());
                    }
                }
            }
            niveis
        }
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





/// Desempenho do próprio Modo Foco, medido de verdade: memória
/// privada (coluna Memória do Gerenciador de Tarefas) e CPU em %
/// da CPU inteira (coluna CPU), desde a última foto. Etapa 20:
/// antes a CPU era "% de um núcleo" e pulava 40/30/20 parecendo
/// peso, quando era cerca de 2-3% da CPU inteira.
pub(crate) fn desempenho_proprio() -> String {
    use std::sync::Mutex;
    static ANTERIOR: Mutex<Option<(f64, f64)>> = Mutex::new(None);
    let meu_pid = std::process::id();
    let memoria_mb = modo_foco_win::memoria_processo_mb(meu_pid);
    let cpu_seg = modo_foco_win::cpu_segundos_processo(meu_pid).unwrap_or(0.0);
    let agora = agora_epoch();
    let mut cpu_percent = 0.0;
    if let Ok(mut guarda) = ANTERIOR.lock() {
        if let Some((cpu_antes, quando)) = *guarda {
            let dt = agora - quando;
            if dt > 0.2 {
                let logicos = modo_foco_win::nucleos_logicos().unwrap_or(1);
                cpu_percent = modo_foco_core::limiter::cpu_percent_total(
                    cpu_seg - cpu_antes,
                    dt,
                    logicos,
                );
            }
        }
        *guarda = Some((cpu_seg, agora));
    }
    format!(
        "Modo Foco agora: {} MB de memória, {}% de CPU",
        format!("{memoria_mb:.1}").replace('.', ","),
        format!("{cpu_percent:.1}").replace('.', ",")
    )
}

#[cfg(test)]
mod testes_dados {
    use super::*;

    #[test]
    fn vies_local_soma_horario_de_verao() {
        // Bias 180 (UTC-3), horário de verão -60: total 120.
        assert_eq!(vies_total_minutos(180, 0, -60, 2), 120);
        assert_eq!(vies_total_minutos(180, 0, -60, 1), 180);
        assert_eq!(vies_total_minutos(180, 0, -60, 0), 180);
        assert_eq!(vies_total_minutos(-60, 0, -60, 2), -120);
    }

    #[test]
    fn pai_capturado_uma_vez_e_reusado_nao_protege() {
        let eu = ProcessoCore::de_usuario(50, 7, "modofoco.exe");
        let pai = ProcessoCore::de_usuario(7, 0, "steam.exe");
        let mut capturado = None;
        let id = capturar_pai(&mut capturado, &[eu.clone(), pai.clone()], 50, 7).unwrap();
        assert_eq!(id.lower, "steam.exe");
        // Pai morreu e o pid foi reusado: captura não troca.
        let mut estranho = pai.clone();
        estranho.criado_em = Some(9_999_999);
        let id2 = capturar_pai(&mut capturado, &[eu.clone(), estranho.clone()], 50, 7).unwrap();
        assert_eq!(id2, id);
        assert!(!id2.mesma(&estranho.identidade()));
        // Primeira foto já com pid reusado (nascido depois do
        // Modo Foco): sentinela que nunca casa com o estranho.
        let mut capturado = None;
        let mut reusado = pai.clone();
        reusado.criado_em = Some(eu.criado_em.unwrap() + 1000);
        let id3 = capturar_pai(&mut capturado, &[eu.clone(), reusado.clone()], 50, 7).unwrap();
        assert!(!id3.mesma(&reusado.identidade()));
        // Pai ausente: nada capturado ainda.
        let mut capturado = None;
        assert!(capturar_pai(&mut capturado, &[eu.clone()], 50, 7).is_none());
        assert!(capturado.is_none());
        // Pai presente mas criação ilegível: não captura (o pid
        // protege nesta foto), em vez de desproteger o pai real.
        let mut pai_ilegivel = pai.clone();
        pai_ilegivel.criado_em = None;
        let mut capturado = None;
        assert!(capturar_pai(&mut capturado, &[eu, pai_ilegivel], 50, 7).is_none());
        assert!(capturado.is_none());
    }

    #[test]
    fn gravar_json_grava_inteiro_e_sem_temporario() {
        let base = std::env::temp_dir().join(format!(
            "modo-foco-dados-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let caminho = base.join("configuracoes.json");
        assert!(gravar_json(&caminho, &json!({"a": 1})));
        assert_eq!(ler_json_objeto(&caminho).unwrap()["a"], json!(1));
        let restantes: Vec<_> = std::fs::read_dir(&base).unwrap().collect();
        assert_eq!(restantes.len(), 1, "temporário não fica para trás");
        let _ = std::fs::remove_dir_all(&base);
    }
}
