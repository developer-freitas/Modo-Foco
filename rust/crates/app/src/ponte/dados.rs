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

#[cfg(windows)]
pub(crate) fn deslocamento_local_segundos() -> i64 {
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
#[allow(dead_code)]
pub fn nome_arquivo_exportacao(tipo: &str, nome: &str) -> String {
    nome_arquivo_perfil(tipo, nome)
}
