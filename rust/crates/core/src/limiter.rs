//! Limitador de CPU: logica pura. Job Object fica na crate win.
use crate::catalog::{aviso_forte, is_closeable_name, is_nao_oferecer, is_protected, nome_servico_launcher, servico_launcher_conferido};
use crate::identidade::caminho_dentro_windows;
use crate::types::Processo;
use crate::webview::{webview_groups, WEBVIEW_EXE};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const CPU_MIN_PERCENT: f64 = 0.1;
pub const CPU_MAX_PERCENT: f64 = 100.0;
pub const CPU_PERCENT_AVISO: f64 = 1.0;
pub const CPU_COMPENSACAO: f64 = 0.08; // com o teto enviado uma vez so, a media cola ~3% acima do efetivo (Jolyne, 29/12)
pub const CPU_TETO_EFETIVO_PISO: f64 = 0.5;
pub const CPU_TRIGGER_MAX_SECONDS: i64 = 30;

pub fn clamp_gatilho_segundos(valor: f64) -> i64 {
    // Compatibilidade de exibição: arredonda para cima, nunca
    // trunca 0,9 para 0 (limitar imediato sem a pessoa pedir).
    clamp_gatilho_segundos_f64(valor).ceil() as i64
}
/// Espera fracionária de verdade: 0,9 segundo é 0,9, não 0.
pub fn clamp_gatilho_segundos_f64(valor: f64) -> f64 {
    if !valor.is_finite() { return 3.0; }
    valor.clamp(0.0, CPU_TRIGGER_MAX_SECONDS as f64)
}
pub fn intervalo_ciclo_cpu(segundos_gatilho: f64, limitador_ligado: bool) -> f64 {
    if limitador_ligado && clamp_gatilho_segundos_f64(segundos_gatilho) < 1.0 {
        0.25
    } else {
        1.0
    }
}
pub fn clamp_percent(valor: f64, ultimo_valido: Option<f64>) -> f64 {
    if !valor.is_finite() {
        return match ultimo_valido { None => CPU_MIN_PERCENT, Some(u) => clamp_percent(u, None) };
    }
    valor.clamp(CPU_MIN_PERCENT, CPU_MAX_PERCENT)
}
pub fn parse_percent(texto: &str, ultimo_valido: f64) -> f64 {
    let limpo = texto.trim().replace(',', ".");
    match limpo.parse::<f64>() {
        Ok(v) => clamp_percent(v, Some(ultimo_valido)),
        Err(_) => clamp_percent(ultimo_valido, None),
    }
}
pub fn formatar_numero(valor: f64) -> String {
    let texto = format!("{valor:.2}");
    let texto = texto.trim_end_matches('0').trim_end_matches('.');
    texto.replace('.', ",")
}
pub fn formatar_percent(valor: f64) -> String { formatar_numero(clamp_percent(valor, None)) }
pub fn percent_para_nucleos(percent: f64, base: u32) -> f64 {
    clamp_percent(percent, None) * base.max(1) as f64 / 100.0
}
/// Etapa 20: porcentagem da CPU inteira, a mesma conta da coluna
/// CPU do Gerenciador de Tarefas. O denominador é a capacidade de
/// todos os processadores lógicos (threads), não um núcleo só:
/// 40% de um núcleo numa máquina de 16 threads é 2,5% da CPU
/// inteira. Toda porcentagem exibida, comparada com teto e
/// registrada passa por esta escala.
pub fn cpu_percent_total(delta_cpu_seg: f64, decorrido_seg: f64, logicos: u32) -> f64 {
    if !delta_cpu_seg.is_finite() || !decorrido_seg.is_finite() || decorrido_seg <= 0.0 {
        return 0.0;
    }
    (delta_cpu_seg.max(0.0) / decorrido_seg / logicos.max(1) as f64 * 100.0).min(100.0)
}
/// Converte uma leitura em "% de um núcleo" para "% da CPU
/// inteira" (coluna CPU do Gerenciador de Tarefas).
pub fn cpu_percent_de_um_nucleo(percent_um_nucleo: f64, logicos: u32) -> f64 {
    if !percent_um_nucleo.is_finite() { return 0.0; }
    (percent_um_nucleo.max(0.0) / logicos.max(1) as f64).min(100.0)
}
/// Uso de uma família: soma dos usos já em % da CPU inteira.
/// Somar na escala nova é somar direto, sem dividir de novo.
pub fn soma_cpu_familia(usos_percent_total: impl IntoIterator<Item = f64>) -> f64 {
    usos_percent_total.into_iter().filter(|u| u.is_finite()).map(|u| u.max(0.0)).sum::<f64>().min(100.0)
}
/// CpuRate enviado: escolhido menos 8%, piso min(escolhido, 0,5).
/// Nunca sobe acima do escolhido.
pub fn teto_efetivo_percent(escolhido: f64) -> f64 {
    let escolhido = clamp_percent(escolhido, None);
    let efetivo = escolhido * (1.0 - CPU_COMPENSACAO);
    let piso = escolhido.min(CPU_TETO_EFETIVO_PISO);
    piso.max(efetivo)
}
pub fn cpu_cap_percent(cores: u32, nucleos: f64) -> f64 {
    (nucleos * 100.0 / cores.max(1) as f64).clamp(0.01, 100.0)
}
pub fn cpu_rate_value(percent: f64) -> u32 {
    ((percent * 100.0).round() as i64).clamp(1, 10000) as u32
}
pub fn contar_nucleos_fisicos_ex(buffer: &[u8]) -> u32 {
    let mut count = 0;
    let mut offset = 0usize;
    while offset + 8 <= buffer.len() {
        let relationship = u32::from_le_bytes(buffer[offset..offset + 4].try_into().unwrap());
        let size = u32::from_le_bytes(buffer[offset + 4..offset + 8].try_into().unwrap()) as usize;
        if size < 8 || offset + size > buffer.len() { break; }
        if relationship == 0 { count += 1; }
        offset += size;
    }
    count
}
/// (opcao, teto %, personalizado %) migrando config antiga em nucleos.
pub fn teto_do_config(config: &Value, base: u32) -> (String, f64, f64) {
    let base = base.max(1);
    let cru = config.get("limitador_cpu_personalizado").and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v > 0.0).unwrap_or(1.0);
    let migrado = clamp_percent(cru * 100.0 / base as f64, None);
    let personalizado = match config.get("limitador_cpu_personalizado_percent") {
        None => migrado,
        Some(v) => match v.as_f64() { Some(n) => clamp_percent(n, Some(migrado)), None => parse_percent(v.as_str().unwrap_or(""), migrado) },
    };
    let opcao = config.get("limitador_cpu_opcao").and_then(|v| v.as_str()).unwrap_or("");
    // Percentual salvo sem opção é a escolha atual (o padrão novo
    // não grava mais núcleos legados ao lado do percentual).
    if opcao.is_empty() && config.get("limitador_cpu_personalizado_percent").is_some() {
        return ("Personalizado".into(), personalizado, personalizado);
    }
    let presets: [(&str, f64); 3] = [("Meio núcleo", 0.5), ("Um núcleo", 1.0), ("Dois núcleos", 2.0)];
    if opcao == "Personalizado" { return (opcao.into(), personalizado, personalizado); }
    if let Some((nome, nucleos)) = presets.iter().find(|(n, _)| *n == opcao) {
        return (nome.to_string(), cpu_cap_percent(base, (*nucleos).min(base as f64)), personalizado);
    }
    let salvo = config.get("limitador_cpu_nucleos").and_then(|v| v.as_f64()).unwrap_or(1.0);
    if let Some((nome, nucleos)) = presets.iter().find(|(_, v)| *v == salvo) {
        return (nome.to_string(), cpu_cap_percent(base, (*nucleos).min(base as f64)), personalizado);
    }
    ("Personalizado".into(), personalizado, personalizado)
}
pub fn texto_compensacao_teto(percent: f64) -> String {
    let percent = clamp_percent(percent, None);
    let efetivo = teto_efetivo_percent(percent);
    let mut texto = if efetivo < percent {
        format!("A média fica no limite escolhido ({}% na prática). Em medições bem curtas o uso pode passar um pouco, mas a média fica nele.", formatar_percent(efetivo))
    } else {
        "Limite tão baixo que vai sem ajuste. Em medições bem curtas o uso pode passar um pouco do limite, mas a média fica nele.".to_string()
    };
    if percent < CPU_PERCENT_AVISO {
        texto += " Abaixo de 1% o aplicativo limitado pode parecer travado.";
    }
    texto
}

/// None se pode limitar; senao motivo em portugues simples.
pub fn motivo_nao_limitar(proc: &Processo, allowed: &BTreeSet<String>, by_pid: &HashMap<u32, &Processo>, meu_pid: u32, pai_pid: u32) -> Option<&'static str> {
    motivo_nao_limitar_com_pai(proc, allowed, by_pid, meu_pid, pai_pid, None)
}
/// Igual, com a identidade de quem abriu o Modo Foco capturada
/// na abertura: pid do pai reusado por estranho não protege o
/// estranho do teto. Sem identidade, só o pid confere.
pub fn motivo_nao_limitar_com_pai(
    proc: &Processo,
    allowed: &BTreeSet<String>,
    by_pid: &HashMap<u32, &Processo>,
    meu_pid: u32,
    pai_pid: u32,
    pai_identidade: Option<&crate::types::IdentidadeProcesso>,
) -> Option<&'static str> {
    if proc.pid == meu_pid { return Some("é o próprio Modo Foco"); }
    if crate::catalog::e_o_pai(proc, pai_pid, pai_identidade) {
        return Some("é quem abriu o Modo Foco");
    }
    if proc.lower == WEBVIEW_EXE { return Some("parte da tela de outro aplicativo; só limita junto com ele"); }
    // Etapa 18: serviço de launcher só não fecha; o limitador
    // pode dar teto mesmo com sinais reais de serviço/sessão 0/
    // sistema/pai services.exe. Quem está no perfil continua
    // nunca limitado, igual a qualquer aplicativo.
    if servico_launcher_conferido(proc) {
        if allowed.contains(&proc.lower) { return Some("está no perfil, pode rodar"); }
        return None;
    }
    // Nome de serviço de launcher sem caminho plausível não ganha
    // o tratamento de serviço real: cai nas regras comuns abaixo
    // (e, como desconhecido, só limita com identidade completa).
    if is_protected(&proc.lower) { return Some("protegido; nunca é tocado"); }
    if is_nao_oferecer(&proc.lower) { return Some("o Windows recria sozinho; não é tocado"); }
    if allowed.contains(&proc.lower) { return Some("está no perfil, pode rodar"); }
    // Mesma política de camadas do fechamento: aviso forte
    // (banco, VPN, senha, Docker, live, automação) não toma teto
    // automático; quem decide sobre ele é a pessoa, no perfil ou
    // no fechamento agressivo já confirmado.
    if aviso_forte(&proc.lower).is_some() {
        return Some("aviso forte: não limito sem você mandar");
    }
    match proc.servico {
        Some(true) => return Some("serviço do Windows; nunca é tocado"),
        Some(false) => {}
        None => return Some("não deu para confirmar se é serviço; na dúvida, não limita"),
    }
    match proc.session {
        None => return Some("não deu para confirmar se é parte do Windows; na dúvida, não limita"),
        Some(0) => return Some("parte interna do Windows; nunca é tocado"),
        _ => {}
    }
    match proc.is_system {
        Some(true) => return Some("parte interna do Windows; nunca é tocado"),
        Some(false) => {}
        None => return Some("não deu para confirmar de quem ele é; na dúvida, não limita"),
    }
    if proc.path.is_empty() { return Some("não deu para confirmar onde ele está; na dúvida, não limita"); }
    if crate::identidade::nome_do_caminho(&proc.path) != proc.lower {
        return Some("o caminho não confere com o nome; na dúvida, não limita");
    }
    if proc.sessao_do_usuario != proc.session {
        return Some("não deu para confirmar de quem ele é; na dúvida, não limita");
    }
    if proc.criado_em.map(|t| t == 0).unwrap_or(true) {
        return Some("não deu para confirmar qual processo é; na dúvida, não limita");
    }
    if caminho_dentro_windows(&proc.path) { return Some("parte do Windows; nunca é tocado"); }
    if let Some(parent) = by_pid.get(&proc.parent) {
        if parent.lower == "services.exe" && Processo::pai_valido(parent, proc) {
            return Some("ajudante de um serviço do Windows; nunca é tocado");
        }
    }
    let mut seen = HashSet::new();
    let mut atual = proc;
    loop {
        let Some(pai) = by_pid.get(&atual.parent) else { break };
        // Ancestral só com parentesco provado em cada degrau.
        if !Processo::pai_valido(pai, atual) { break; }
        if !seen.insert(pai.pid) { break; }
        if allowed.contains(&pai.lower) { return Some("ajudante de aplicativo do perfil, pode rodar"); }
        // Filho de aviso forte/protegido/serviço/sistema também
        // não toma teto: estrangular o ajudante estrangula o dono.
        if aviso_forte(&pai.lower).is_some()
            || is_protected(&pai.lower)
            || is_nao_oferecer(&pai.lower)
            || (pai.servico == Some(true) && !servico_launcher_conferido(pai))
            || pai.session == Some(0)
            || pai.is_system == Some(true)
        {
            return Some("ajudante de aplicativo que não é limitado");
        }
        atual = pai;
    }
    None
}
pub fn pode_limitar(proc: &Processo, allowed: &BTreeSet<String>, by_pid: &HashMap<u32, &Processo>, meu_pid: u32, pai_pid: u32) -> bool {
    motivo_nao_limitar(proc, allowed, by_pid, meu_pid, pai_pid).is_none()
}
/// Igual a [`pode_limitar`], com a identidade do pai capturada:
/// pid reusado não protege estranho do teto.
pub fn pode_limitar_com_pai(
    proc: &Processo,
    allowed: &BTreeSet<String>,
    by_pid: &HashMap<u32, &Processo>,
    meu_pid: u32,
    pai_pid: u32,
    pai_identidade: Option<&crate::types::IdentidadeProcesso>,
) -> bool {
    motivo_nao_limitar_com_pai(proc, allowed, by_pid, meu_pid, pai_pid, pai_identidade).is_none()
}
pub fn nome_base_cpu(nome: &str) -> String {
    for sufixo in [" (cópia ", " (pid "] {
        if let Some(pos) = nome.rfind(sufixo) {
            let resto = &nome[pos + sufixo.len()..];
            if resto.ends_with(')') && resto[..resto.len() - 1].bytes().all(|b| b.is_ascii_digit()) && resto.len() > 1 {
                return nome[..pos].to_string();
            }
        }
    }
    nome.to_string()
}
pub fn nome_exibicao_cpu(proc: &Processo) -> String {
    if servico_launcher_conferido(proc) {
        if let Some(nome) = nome_servico_launcher(&proc.lower) { return nome.to_string(); }
    }
    if is_closeable_name(&proc.lower) { proc.name.clone() }
    else { format!("{} (cópia {})", proc.name, proc.pid) }
}

/// Chave de família com identidade completa da cópia raiz:
/// `lower@pid:criado_em:caminho`. Pid reusado por outro processo
/// (outra criação/caminho) não herda gatilho nem estado limitado.
/// A chave é opaca: quem chama não parseia, usa nome e pids.
fn chave_copia(raiz: &Processo) -> String {
    format!(
        "{}@{}:{}:{}",
        raiz.lower,
        raiz.pid,
        raiz.criado_em.unwrap_or(0),
        raiz.path.replace('/', "\\").to_lowercase()
    )
}
/// Identidade-base para continuidade do gatilho entre reinícios
/// rápidos do mesmo aplicativo: nome + caminho, sem pid.
pub fn base_cpu(proc: &Processo) -> String {
    format!(
        "{}|{}",
        proc.lower,
        proc.path.replace('/', "\\").to_lowercase()
    )
}

/// Contexto de uma foto: pode_limitar e representante de cada pid
/// calculados uma vez só, com memoização na cadeia de pais.
/// Antes, cpu_family por processo recalculava a família de todos
/// subindo a cadeia de cada um: cúbico numa cadeia longa.
struct ContextoCpu<'a> {
    by_pid: HashMap<u32, &'a Processo>,
    filhos_por_pai: HashMap<u32, Vec<u32>>,
    pode: HashMap<u32, bool>,
    representante: HashMap<u32, Option<u32>>, // pid -> pid da cópia raiz
}
impl<'a> ContextoCpu<'a> {
    fn novo(
        processes: &'a [Processo],
        allowed: &BTreeSet<String>,
        meu_pid: u32,
        pai_pid: u32,
        pai_identidade: Option<&crate::types::IdentidadeProcesso>,
    ) -> Self {
        let by_pid: HashMap<u32, &Processo> =
            processes.iter().map(|p| (p.pid, p)).collect();
        let mut filhos_por_pai: HashMap<u32, Vec<u32>> = HashMap::new();
        for outro in processes {
            filhos_por_pai.entry(outro.parent).or_default().push(outro.pid);
        }
        let pode: HashMap<u32, bool> = processes
            .iter()
            .map(|p| (p.pid, pode_limitar_com_pai(p, allowed, &by_pid, meu_pid, pai_pid, pai_identidade)))
            .collect();
        Self { by_pid, filhos_por_pai, pode, representante: HashMap::new() }
    }
    fn conhecido_de(p: &Processo) -> bool {
        is_closeable_name(&p.lower) || servico_launcher_conferido(p)
    }
    /// Pid da cópia raiz da família deste processo, ou None se
    /// não pode limitar. Sobe a cadeia uma vez por pid (memo).
    fn raiz(&mut self, pid: u32) -> Option<u32> {
        if let Some(r) = self.representante.get(&pid) {
            return *r;
        }
        // Caminho subido, para gravar o memo de todos de uma vez.
        let mut caminho: Vec<u32> = Vec::new();
        let mut atual = pid;
        let resultado = loop {
            if let Some(r) = self.representante.get(&atual) {
                break *r;
            }
            let Some(proc) = self.by_pid.get(&atual).copied() else {
                break None;
            };
            if !self.pode.get(&atual).copied().unwrap_or(false) {
                break None;
            }
            if caminho.contains(&atual) {
                break None; // ciclo de pais: ninguém é raiz
            }
            caminho.push(atual);
            // Pai válido e limitável: a família é a dele, salvo
            // quando ele é desconhecido de outra família (nome
            // diferente e mais de um filho) — aí a raiz é o
            // conhecido/desconhecido mais alto deste ramo.
            let pai = self
                .by_pid
                .get(&proc.parent)
                .copied()
                .filter(|pai| Processo::pai_valido(pai, proc));
            match pai {
                Some(pai)
                    if self.pode.get(&pai.pid).copied().unwrap_or(false)
                        && (Self::conhecido_de(pai)
                            || Self::conhecido_de(proc)
                            || pai.lower == proc.lower
                            || self
                                .filhos_por_pai
                                .get(&pai.pid)
                                .map(|f| f.len() == 1)
                                .unwrap_or(false)) =>
                {
                    atual = pai.pid;
                }
                _ => break Some(atual),
            }
        };
        // Quem subiu até uma raiz conhecida/desconhecida compartilha
        // a raiz; mas um conhecido no meio do caminho é a própria
        // cópia quando o ancestral acima é desconhecido de outra
        // família — a regra do passo acima já parou nele, então o
        // resultado vale para todo o caminho exceto quando o topo
        // é desconhecido e há conhecido abaixo dele.
        let mut raiz_final = resultado;
        if let Some(raiz_pid) = resultado {
            if let Some(raiz_proc) = self.by_pid.get(&raiz_pid).copied() {
                if !Self::conhecido_de(raiz_proc) {
                    // Conhecido mais alto abaixo da raiz desconhecida
                    // é a cópia (ajudante conhecido de pai estranho).
                    if let Some(conhecido) = caminho
                        .iter()
                        .rev()
                        .find(|pid| {
                            self.by_pid
                                .get(pid)
                                .map(|p| Self::conhecido_de(p))
                                .unwrap_or(false)
                        })
                    {
                        raiz_final = Some(*conhecido);
                    }
                }
            }
        }
        // caminho vai do processo para cima: até o conhecido
        // escolhido, a família é ele; acima dele (desconhecidos),
        // a família é a raiz desconhecida deles.
        let pos_escolhido = raiz_final
            .and_then(|r| caminho.iter().position(|pid| *pid == r));
        for (i, pid_caminho) in caminho.into_iter().enumerate() {
            let valor = match (raiz_final, pos_escolhido) {
                (Some(r), Some(pos)) if i <= pos => Some(r),
                _ => resultado,
            };
            self.representante.insert(pid_caminho, valor);
        }
        self.representante.get(&pid).copied().flatten()
    }
}
/// Todas as famílias da foto de uma vez: pid -> (chave, nome,
/// pids da família). É a API para a trabalhadora usar por ciclo,
/// em vez de chamar cpu_family processo a processo.
pub fn familias_cpu(
    processes: &[Processo],
    allowed: &BTreeSet<String>,
    meu_pid: u32,
    pai_pid: u32,
) -> BTreeMap<u32, (String, String, Vec<u32>)> {
    familias_cpu_com_pai(processes, allowed, meu_pid, pai_pid, None)
}
/// Igual a [`familias_cpu`], com a identidade do pai capturada:
/// pid do pai reusado por estranho não tira o estranho do teto.
pub fn familias_cpu_com_pai(
    processes: &[Processo],
    allowed: &BTreeSet<String>,
    meu_pid: u32,
    pai_pid: u32,
    pai_identidade: Option<&crate::types::IdentidadeProcesso>,
) -> BTreeMap<u32, (String, String, Vec<u32>)> {
    let mut ctx = ContextoCpu::novo(processes, allowed, meu_pid, pai_pid, pai_identidade);
    // raiz -> membros
    let mut membros: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut raiz_de: HashMap<u32, u32> = HashMap::new();
    for proc in processes {
        if let Some(raiz) = ctx.raiz(proc.pid) {
            membros.entry(raiz).or_default().push(proc.pid);
            raiz_de.insert(proc.pid, raiz);
        }
    }
    // Cópias independentes do mesmo conhecido: nome distingue.
    let mut copias_por_lower: HashMap<String, usize> = HashMap::new();
    for raiz in membros.keys() {
        if let Some(p) = ctx.by_pid.get(raiz) {
            if ContextoCpu::conhecido_de(p) {
                *copias_por_lower.entry(p.lower.clone()).or_default() += 1;
            }
        }
    }
    // WebView2 do dono soma na cópia dele (dono vivo, árvore
    // conferida); com várias cópias, só na cópia que é pai dele.
    let mut webview_por_raiz: HashMap<u32, Vec<u32>> = HashMap::new();
    for group in webview_groups(processes) {
        if group.orphan {
            continue;
        }
        for (raiz, pids) in &membros {
            let Some(dono) = ctx.by_pid.get(raiz) else { continue };
            if dono.lower != group.owner {
                continue;
            }
            let copias = copias_por_lower.get(&dono.lower).copied().unwrap_or(1);
            let pai_na_copia = group.parents.iter().enumerate().any(|(i, pai)| {
                pids.contains(pai)
                    && group
                        .parents_criados
                        .get(i)
                        .copied()
                        .flatten()
                        .map(|criado| {
                            ctx.by_pid
                                .get(pai)
                                .and_then(|p| p.criado_em)
                                .map(|c| c == criado)
                                .unwrap_or(false)
                        })
                        .unwrap_or(false)
            });
            if copias <= 1 || pai_na_copia {
                webview_por_raiz
                    .entry(*raiz)
                    .or_default()
                    .extend(group.pids.iter().copied());
            }
        }
    }
    let mut resultado: BTreeMap<u32, (String, String, Vec<u32>)> = BTreeMap::new();
    for (raiz, pids) in &membros {
        let Some(raiz_proc) = ctx.by_pid.get(raiz).copied() else { continue };
        let chave = if ContextoCpu::conhecido_de(raiz_proc) {
            chave_copia(raiz_proc)
        } else {
            format!(
                "pid:{}:{}:{}",
                raiz_proc.pid,
                raiz_proc.criado_em.unwrap_or(0),
                raiz_proc.path.replace('/', "\\").to_lowercase()
            )
        };
        let nome = if ContextoCpu::conhecido_de(raiz_proc) {
            let base_nome = if servico_launcher_conferido(raiz_proc) {
                nome_servico_launcher(&raiz_proc.lower)
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| raiz_proc.name.clone())
            } else {
                raiz_proc.name.clone()
            };
            if copias_por_lower.get(&raiz_proc.lower).copied().unwrap_or(1) > 1 {
                format!("{base_nome} (cópia {})", raiz_proc.pid)
            } else {
                base_nome
            }
        } else {
            nome_exibicao_cpu(raiz_proc)
        };
        let mut todos: BTreeSet<u32> = pids.iter().copied().collect();
        if let Some(wv) = webview_por_raiz.get(raiz) {
            todos.extend(wv.iter().copied());
        }
        let familia = (chave, nome, todos.into_iter().collect::<Vec<u32>>());
        for pid in pids {
            resultado.insert(*pid, familia.clone());
        }
    }
    let _ = raiz_de;
    resultado
}

/// (chave, nome, pids) da familia; None se nao pode limitar.
pub fn cpu_family(proc: &Processo, processes: &[Processo], allowed: &BTreeSet<String>, meu_pid: u32, pai_pid: u32)
    -> Option<(String, String, Vec<u32>)> {
    familias_cpu(processes, allowed, meu_pid, pai_pid)
        .remove(&proc.pid)
}

#[derive(Debug, Clone, Default)]
struct EstadoBaseCpu {
    acima_desde: Option<f64>,
    abaixo_desde: Option<f64>,
    limitado: bool,
    ultimo_visto: f64,
}
/// Janela de continuidade entre reinícios e poda de chaves mortas.
pub const GATILHO_CONTINUIDADE_SEG: f64 = 30.0;
pub const GATILHO_PODA_SEG: f64 = 120.0;

#[derive(Debug)]
pub struct GatilhoCpu {
    pub limite: f64,
    /// Espera em segundos inteiros (exibição/compatibilidade).
    pub segundos: i64,
    /// Espera de verdade, fracionária (0,9 não vira 0).
    pub segundos_f64: f64,
    pub segundos_saida: i64,
    pub segundos_saida_f64: f64,
    acima_desde: HashMap<String, f64>,
    abaixo_desde: HashMap<String, f64>,
    pub limitados: HashSet<String>,
    base_por_chave: HashMap<String, String>,
    estado_base: HashMap<String, EstadoBaseCpu>,
    ultimo_visto: HashMap<String, f64>,
}
impl GatilhoCpu {
    pub fn new(limite_percent: f64, segundos: f64) -> Self {
        let segundos_f64 = clamp_gatilho_segundos_f64(segundos);
        let saida = if segundos_f64 == 0.0 { 3.0 } else { segundos_f64 };
        Self { limite: limite_percent, segundos: segundos_f64.ceil() as i64,
               segundos_f64,
               segundos_saida: saida.ceil() as i64,
               segundos_saida_f64: saida,
               acima_desde: HashMap::new(), abaixo_desde: HashMap::new(),
               limitados: HashSet::new(), base_por_chave: HashMap::new(),
               estado_base: HashMap::new(), ultimo_visto: HashMap::new() }
    }
    /// Teto/espera novos sem zerar quem já estava acima nem quem
    /// já estava limitado: a espera cumprida continua valendo
    /// sob o teto novo (a trabalhadora chama a cada ciclo).
    pub fn atualizar_limite(&mut self, limite_percent: f64, segundos: f64) {
        self.limite = limite_percent;
        self.segundos_f64 = clamp_gatilho_segundos_f64(segundos);
        self.segundos = self.segundos_f64.ceil() as i64;
        let saida = if self.segundos_f64 == 0.0 { 3.0 } else { self.segundos_f64 };
        self.segundos_saida_f64 = saida;
        self.segundos_saida = saida.ceil() as i64;
    }
    fn podar(&mut self, agora: f64) {
        // Chave morta não vaza no mapa para sempre; base recente
        // fica para o reinício rápido herdar o estado.
        let mortas: Vec<String> = self
            .ultimo_visto
            .iter()
            .filter(|(_, visto)| agora - **visto > GATILHO_PODA_SEG)
            .map(|(k, _)| k.clone())
            .collect();
        for chave in mortas {
            self.limitados.remove(&chave);
            self.acima_desde.remove(&chave);
            self.abaixo_desde.remove(&chave);
            self.base_por_chave.remove(&chave);
            self.ultimo_visto.remove(&chave);
        }
        self.estado_base
            .retain(|_, e| agora - e.ultimo_visto <= GATILHO_PODA_SEG);
    }
    pub fn update(&mut self, key: &str, uso_percent: f64, agora: f64) -> bool {
        self.update_com_base(key, key, uso_percent, agora)
    }
    /// Igual a `update`, com a identidade-base (nome+caminho, ver
    /// `base_cpu`): aplicativo que reinicia antes da espera não
    /// zera o relógio — a cópia nova herda o tempo acima do
    /// limite da base, com decaimento pelo tempo fora do ar, e
    /// herda o estado limitado. Ajudante curto que morre e volta
    /// soma no mesmo relógio em vez de escapar para sempre.
    pub fn update_com_base(
        &mut self,
        key: &str,
        base: &str,
        uso_percent: f64,
        agora: f64,
    ) -> bool {
        if !uso_percent.is_finite() || !agora.is_finite() || !self.limite.is_finite() {
            return self.limitados.contains(key);
        }
        self.podar(agora);
        self.ultimo_visto.insert(key.to_string(), agora);
        let base_anterior = self.base_por_chave.insert(key.to_string(), base.to_string());
        // Chave nova (ou base trocou): herda da base se ela foi
        // vista há pouco.
        if base_anterior.as_deref() != Some(base)
            && !self.limitados.contains(key)
            && !self.acima_desde.contains_key(key)
        {
            if let Some(estado) = self.estado_base.get(base).cloned() {
                let gap = agora - estado.ultimo_visto;
                if gap >= 0.0 && gap <= GATILHO_CONTINUIDADE_SEG {
                    if estado.limitado {
                        self.limitados.insert(key.to_string());
                        if let Some(desde) = estado.abaixo_desde {
                            self.abaixo_desde.insert(key.to_string(), desde + gap);
                        }
                    } else if let Some(desde) = estado.acima_desde {
                        // Decaimento: o tempo fora do ar conta
                        // uma vez e meia contra o relógio acima.
                        self.acima_desde
                            .insert(key.to_string(), desde + gap * 1.5);
                    }
                }
            }
        }
        let resultado = self.update_interno(key, uso_percent, agora);
        // Guarda o estado na base para o próximo reinício.
        let estado = self.estado_base.entry(base.to_string()).or_default();
        estado.acima_desde = self.acima_desde.get(key).copied();
        estado.abaixo_desde = self.abaixo_desde.get(key).copied();
        estado.limitado = self.limitados.contains(key);
        estado.ultimo_visto = agora;
        resultado
    }
    fn update_interno(&mut self, key: &str, uso_percent: f64, agora: f64) -> bool {
        if self.limitados.contains(key) {
            if uso_percent >= self.limite * 0.9 {
                self.abaixo_desde.remove(key);
                return true;
            }
            let desde = *self.abaixo_desde.entry(key.to_string()).or_insert(agora);
            // Relógio para trás não congela: recomeça a contagem.
            let desde = if agora < desde {
                self.abaixo_desde.insert(key.to_string(), agora);
                agora
            } else {
                desde
            };
            if agora - desde >= self.segundos_saida_f64 {
                self.limitados.remove(key);
                self.abaixo_desde.remove(key);
                self.acima_desde.remove(key);
                return false;
            }
            return true;
        }
        if uso_percent <= self.limite {
            self.acima_desde.remove(key);
            return false;
        }
        let desde = *self.acima_desde.entry(key.to_string()).or_insert(agora);
        let desde = if agora < desde {
            self.acima_desde.insert(key.to_string(), agora);
            agora
        } else {
            desde
        };
        if agora - desde >= self.segundos_f64 {
            self.limitados.insert(key.to_string());
            self.acima_desde.remove(key);
            return true;
        }
        false
    }
    pub fn forget(&mut self, key: &str) {
        // Esquece a cópia, não a base: reinício rápido do mesmo
        // aplicativo herda o estado (com decaimento).
        if let Some(base) = self.base_por_chave.remove(key) {
            let estado = self.estado_base.entry(base).or_default();
            estado.acima_desde = self.acima_desde.get(key).copied().or(estado.acima_desde);
            estado.abaixo_desde = self.abaixo_desde.get(key).copied().or(estado.abaixo_desde);
            estado.limitado = estado.limitado || self.limitados.contains(key);
            if let Some(visto) = self.ultimo_visto.get(key) {
                estado.ultimo_visto = (*visto).max(estado.ultimo_visto);
            }
        }
        self.limitados.remove(key);
        self.acima_desde.remove(key);
        self.abaixo_desde.remove(key);
        self.ultimo_visto.remove(key);
    }
}

/// Soma acumulada de CPU por família numa janela deslizante, em
/// % da CPU inteira. Biblioteca testada com propósito declarado;
/// NÃO é o caminho da trabalhadora: lá, a estimativa por idade
/// da primeira aparição já soma o ajudante curto visto na foto
/// no ciclo em que ele aparece, e ajudante que nasce e morre
/// entre duas fotos não é observado por nenhum dos dois. Um
/// sistema só contando: janela deslizante aqui suavizaria o
/// número para longe do instantâneo do Gerenciador de Tarefas.
#[derive(Debug, Default)]
pub struct AcumuladorCpuFamilia {
    deltas: HashMap<String, Vec<(f64, f64)>>, // família -> (quando, delta_seg)
}
impl AcumuladorCpuFamilia {
    pub fn new() -> Self {
        Self::default()
    }
    /// Registra `delta_cpu_seg` da família e devolve o uso dela
    /// nos últimos `janela_seg`, em % da CPU inteira.
    pub fn registrar_delta(
        &mut self,
        familia: &str,
        delta_cpu_seg: f64,
        agora: f64,
        janela_seg: f64,
        logicos: u32,
    ) -> f64 {
        if !delta_cpu_seg.is_finite() || !agora.is_finite() || janela_seg <= 0.0 {
            return self.uso(familia, agora, janela_seg, logicos);
        }
        let lista = self.deltas.entry(familia.to_string()).or_default();
        lista.push((agora, delta_cpu_seg.max(0.0)));
        lista.retain(|(quando, _)| agora - quando <= janela_seg);
        self.uso(familia, agora, janela_seg, logicos)
    }
    pub fn uso(&self, familia: &str, agora: f64, janela_seg: f64, logicos: u32) -> f64 {
        if janela_seg <= 0.0 || !agora.is_finite() {
            return 0.0;
        }
        let soma: f64 = self
            .deltas
            .get(familia)
            .map(|lista| {
                lista
                    .iter()
                    .filter(|(quando, _)| agora - quando <= janela_seg)
                    .map(|(_, d)| *d)
                    .sum()
            })
            .unwrap_or(0.0);
        cpu_percent_total(soma, janela_seg, logicos)
    }
    pub fn forget(&mut self, familia: &str) {
        self.deltas.remove(familia);
    }
    /// Poda famílias sem delta recente (mapa não vaza).
    pub fn podar(&mut self, agora: f64, janela_seg: f64) {
        self.deltas.retain(|_, lista| {
            lista.retain(|(quando, _)| agora - quando <= janela_seg);
            !lista.is_empty()
        });
    }
}

#[derive(Debug, Clone)]
pub struct ItemHistorico {
    pub name: String,
    /// Executável da raiz (`lower`): chave de desistido casa por
    /// ele, nunca pelo nome de exibição (serviço de launcher tem
    /// nome de exibição diferente do executável).
    pub lower: String,
    pub uso: Option<f64>, pub teto: f64,
    pub processos: usize, pub pico: f64, pub desde: f64,
    pub limitado_agora: bool, pub rodando: Option<bool>,
}
#[derive(Debug, Default)]
pub struct HistoricoLimitadosCpu { itens: BTreeMap<String, ItemHistorico> }
impl HistoricoLimitadosCpu {
    pub fn limpar(&mut self) { self.itens.clear(); }
    pub fn registrar_limitado(&mut self, name: &str, pids: &[u32], uso: f64, teto: f64, agora: f64) {
        self.registrar_limitado_com_chave(
            &name.to_lowercase(), name, &crate::valve::chave_desistido(name), pids, uso, teto, agora);
    }
    /// Histórico por chave da família: cópias do mesmo nome não
    /// fundem num item só. A trabalhadora passa a chave de
    /// `familias_cpu`; `atualizar` usa a mesma chave.
    pub fn registrar_limitado_com_chave(&mut self, chave: &str, name: &str, lower: &str, pids: &[u32], uso: f64, teto: f64, agora: f64) {
        let chave = chave.to_string();
        match self.itens.get_mut(&chave) {
            None => { self.itens.insert(chave, ItemHistorico { name: name.into(), lower: lower.into(), uso: Some(uso), teto,
                processos: pids.len(), pico: uso, desde: agora, limitado_agora: true, rodando: Some(true) }); }
            Some(item) => {
                item.name = name.into(); item.lower = lower.into(); item.uso = Some(uso); item.teto = teto;
                item.processos = pids.len(); item.pico = item.pico.max(uso);
                item.limitado_agora = true; item.rodando = Some(true);
            }
        }
    }
    /// `usos_atuais` pela chave da família; família que saiu do
    /// limitável (entrou no perfil, por exemplo) cai no uso
    /// agregado pela chave de desistido do executável, para não
    /// fingir que fechou. `limitados` também pela chave da
    /// família: cópia limitada não marca a outra.
    pub fn atualizar(&mut self, usos_atuais: &BTreeMap<String, (String, Vec<u32>, f64)>, limitados: &BTreeSet<String>) {
        for (chave, item) in self.itens.iter_mut() {
            let atual = usos_atuais
                .get(chave)
                .or_else(|| usos_atuais.get(&crate::valve::chave_desistido(&item.lower)));
            match atual {
                None => { item.uso = None; item.rodando = Some(false); }
                Some((_, pids, uso)) => {
                    item.uso = Some(*uso); item.processos = pids.len();
                    item.pico = item.pico.max(*uso); item.rodando = Some(true);
                }
            }
            item.limitado_agora = limitados.contains(chave);
        }
    }
    pub fn marcar_inativos(&mut self) {
        for item in self.itens.values_mut() {
            item.limitado_agora = false; item.uso = None; item.rodando = None;
        }
    }
    pub fn snapshot(&self) -> Vec<ItemHistorico> { self.itens.values().cloned().collect() }
    pub fn len(&self) -> usize { self.itens.len() }
    pub fn is_empty(&self) -> bool { self.itens.is_empty() }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn teto_nunca_acima_do_escolhido() {
        assert_eq!(teto_efetivo_percent(0.1), 0.1);
        assert_eq!(teto_efetivo_percent(0.5), 0.5);
        assert!((teto_efetivo_percent(6.25) - 5.75).abs() < 1e-9);
        assert!(teto_efetivo_percent(12.5) < 12.5);
    }
    #[test] fn gatilho_zero_limita_e_sai_com_calmaria() {
        let mut g = GatilhoCpu::new(10.0, 0.0);
        assert!(g.update("a", 20.0, 0.0));
        assert!(g.update("a", 5.0, 1.0));
        assert!(!g.update("a", 5.0, 4.0));
    }
    #[test] fn dez_copias_dez_familias() {
        let mut procs = vec![Processo::novo(1, 0, "pyw.exe")];
        for i in 0..10 {
            let mut p = Processo::novo(100 + i, 1, "node.exe");
            p.session = Some(1); p.sessao_do_usuario = Some(1);
            p.is_system = Some(false); p.servico = Some(false);
            p.criado_em = Some(1000 + i as u64);
            p.path = "C:\\Program Files\\nodejs\\node.exe".into();
            procs.push(p);
        }
        let allowed = BTreeSet::new();
        let chaves: BTreeSet<String> = procs[1..].iter()
            .map(|p| cpu_family(p, &procs, &allowed, 999, 998).unwrap().0).collect();
        assert_eq!(chaves.len(), 10);
    }
    #[test] fn aviso_forte_servico_e_permitido_nao_tomam_teto() {
        let mut postgres = Processo::de_usuario(10, 0, "postgres.exe");
        let by_pid: HashMap<u32, &Processo> = [(10, &postgres)].into_iter().collect();
        assert!(motivo_nao_limitar(&postgres, &BTreeSet::new(), &by_pid, 1, 2).is_some(),
            "banco não toma teto automático");
        // Permitido (perfil/identificado pode rodar) nunca limita.
        let jogo = Processo::de_usuario(11, 0, "acs.exe");
        let by_pid: HashMap<u32, &Processo> = [(11, &jogo)].into_iter().collect();
        let allowed: BTreeSet<String> = ["acs.exe".to_string()].into_iter().collect();
        assert!(motivo_nao_limitar(&jogo, &allowed, &by_pid, 1, 2).is_some());
        assert!(motivo_nao_limitar(&jogo, &BTreeSet::new(), &by_pid, 1, 2).is_none(),
            "desconhecido de usuário fora do perfil pode limitar");
        // Serviço e sinal desconhecido não limitam.
        postgres.lower = "desconhecido.exe".into();
        postgres.path = "C:\\Apps\\desconhecido.exe".into();
        postgres.servico = Some(true);
        let by_pid: HashMap<u32, &Processo> = [(10, &postgres)].into_iter().collect();
        assert!(motivo_nao_limitar(&postgres, &BTreeSet::new(), &by_pid, 1, 2).is_some());
        postgres.servico = None;
        let by_pid: HashMap<u32, &Processo> = [(10, &postgres)].into_iter().collect();
        assert!(motivo_nao_limitar(&postgres, &BTreeSet::new(), &by_pid, 1, 2).is_some());
        // Filho de aviso forte também não.
        let pai = Processo::de_usuario(20, 0, "obs64.exe");
        let filho = Processo::de_usuario(21, 20, "ajudante.exe");
        let by_pid: HashMap<u32, &Processo> = [(20, &pai), (21, &filho)].into_iter().collect();
        assert!(motivo_nao_limitar(&filho, &BTreeSet::new(), &by_pid, 1, 2).is_some());
    }
    #[test] fn servico_de_launcher_toma_teto_mas_protegido_nao() {
        // Etapa 18, com sinais reais de serviço do Windows.
        for nome in ["eabackgroundservice.exe","steamservice.exe",
                     "epiconlineserviceshost.exe","galaxyclientservice.exe",
                     "gamingservices.exe"] {
            let mut p = Processo::de_usuario(10, 4, nome);
            let pasta = match nome {
                "eabackgroundservice.exe" => "Electronic Arts\\EA Desktop",
                "steamservice.exe" => "Steam",
                "epiconlineserviceshost.exe" => "Epic Games",
                "galaxyclientservice.exe" => "GOG Galaxy",
                _ => "WindowsApps\\Microsoft.GamingServices_1",
            };
            p.path = format!("C:\\Program Files\\{pasta}\\{nome}");
            p.servico = Some(true);
            p.session = Some(0);
            p.is_system = Some(true);
            let pai = Processo::de_usuario(4, 0, "services.exe");
            let by_pid: HashMap<u32, &Processo> = [(10, &p), (4, &pai)].into_iter().collect();
            assert!(motivo_nao_limitar(&p, &BTreeSet::new(), &by_pid, 1, 2).is_none(), "{nome}");
            let familia = cpu_family(&p, &[pai.clone(), p.clone()], &BTreeSet::new(), 1, 2).unwrap();
            assert!(familia.0.starts_with(&format!("{nome}@10:")), "{}", familia.0);
            assert_eq!(familia.2, vec![10]);
            // No perfil, nunca limitado, igual ao resto.
            let allowed: BTreeSet<String> = [nome.to_string()].into_iter().collect();
            assert!(motivo_nao_limitar(&p, &allowed, &by_pid, 1, 2).is_some(), "{nome}");
        }
        for nome in ["explorer.exe", "msmpeng.exe", "narrator.exe", "vgc.exe"] {
            let p = Processo::de_usuario(10, 0, nome);
            let by_pid: HashMap<u32, &Processo> = [(10, &p)].into_iter().collect();
            assert!(motivo_nao_limitar(&p, &BTreeSet::new(), &by_pid, 1, 2).is_some(), "{nome}");
        }
    }
    #[test] fn cpu_percent_e_da_cpu_inteira_igual_gerenciador() {
        // 40% de um núcleo em 16 threads = 2,5% da CPU inteira.
        assert!((cpu_percent_de_um_nucleo(40.0, 16) - 2.5).abs() < 1e-9);
        // 0,4s de CPU em 1s decorrido, 16 threads: os mesmos 2,5%.
        assert!((cpu_percent_total(0.4, 1.0, 16) - 2.5).abs() < 1e-9);
        // Um thread saturado inteiro = 6,25% em 16, nunca 100%.
        assert!((cpu_percent_total(1.0, 1.0, 16) - 6.25).abs() < 1e-9);
        // Todos os threads saturados = 100%, teto da escala.
        assert_eq!(cpu_percent_total(16.0, 1.0, 16), 100.0);
        assert_eq!(cpu_percent_total(f64::NAN, 1.0, 16), 0.0);
        assert_eq!(cpu_percent_total(1.0, 0.0, 16), 0.0);
    }
    #[test] fn soma_de_familia_na_escala_nova() {
        // Duas partes a 2,5% e 1,25% da CPU inteira somam 3,75%,
        // sem dividir pelas threads outra vez.
        assert!((soma_cpu_familia([2.5, 1.25]) - 3.75).abs() < 1e-9);
        assert_eq!(soma_cpu_familia([80.0, 40.0]), 100.0);
        assert_eq!(soma_cpu_familia([f64::NAN, 1.0]), 1.0);
    }
    #[test] fn teto_salvo_antigo_mantem_o_mesmo_efeito() {
        // Personalizado já era "% do processador" (CPU inteira):
        // 5% salvo continua 5%, sem conversão que mude o efeito.
        let cfg = serde_json::json!({"limitador_cpu_opcao": "Personalizado",
            "limitador_cpu_personalizado_percent": 5.0});
        assert_eq!(teto_do_config(&cfg, 8), ("Personalizado".into(), 5.0, 5.0));
        // Preset antigo também mantém o efeito: "Um núcleo" numa
        // máquina de 8 núcleos físicos continua teto de 12,5% da
        // CPU inteira (2 threads de 16), igual ao que já valia.
        let cfg = serde_json::json!({"limitador_cpu_opcao": "Um núcleo",
            "limitador_cpu_personalizado_percent": 1.0});
        let (opcao, teto, _) = teto_do_config(&cfg, 8);
        assert_eq!(opcao, "Um núcleo");
        assert!((teto - 12.5).abs() < 1e-9);
        // Válvula salva em 10 continua 10% da CPU inteira.
        assert_eq!(crate::valve::valvula_cpu_percent(
            &serde_json::json!({"valvula_cpu_propria_percent": 10.0})), 10.0);
    }
    #[test] fn gatilho_nan_nao_limita() {
        let mut g = GatilhoCpu::new(10.0, 0.0);
        assert!(!g.update("a", f64::NAN, 0.0));
        assert!(!g.update("a", f64::INFINITY, 0.0));
    }
    #[test] fn na_duvida_nao_limita() {
        let p = Processo::novo(50, 0, "estranho.exe");
        let by_pid: HashMap<u32, &Processo> = [(50, &p)].into_iter().collect();
        assert!(motivo_nao_limitar(&p, &BTreeSet::new(), &by_pid, 1, 2).is_some());
    }
    #[test] fn copias_de_conhecido_tem_teto_proprio() {
        // Texto promete limite por cópia: duas cópias independentes
        // do Chrome não dividem um teto só; o ajudante de cada uma
        // soma na cópia dele.
        let procs = vec![
            Processo::de_usuario(10, 0, "chrome.exe"),
            Processo::de_usuario(11, 10, "chrome.exe"),
            Processo::de_usuario(20, 0, "chrome.exe"),
            Processo::de_usuario(21, 20, "ajudante.exe"),
        ];
        let allowed = BTreeSet::new();
        let a = cpu_family(&procs[0], &procs, &allowed, 999, 998).unwrap();
        let b = cpu_family(&procs[2], &procs, &allowed, 999, 998).unwrap();
        assert_ne!(a.0, b.0, "cópias independentes, chaves diferentes");
        assert_eq!(a.2, [10, 11]);
        assert_eq!(b.2, [20, 21]);
        assert!(a.1.contains("(cópia 10)"), "{}", a.1);
        assert!(b.1.contains("(cópia 20)"), "{}", b.1);
        // Ajudante resolve para a família da cópia dele.
        let filho = cpu_family(&procs[3], &procs, &allowed, 999, 998).unwrap();
        assert_eq!(filho.0, b.0);
    }
    #[test] fn servico_de_launcher_falso_nao_toma_teto_pelo_nome() {
        let mut falso = Processo::de_usuario(10, 4, "eabackgroundservice.exe");
        falso.path = "C:\\Users\\x\\Downloads\\EABackgroundService.exe".into();
        falso.servico = Some(true);
        falso.session = Some(0);
        falso.is_system = Some(true);
        let by_pid: HashMap<u32, &Processo> = [(10, &falso)].into_iter().collect();
        assert!(motivo_nao_limitar(&falso, &BTreeSet::new(), &by_pid, 1, 2).is_some(),
            "falso em Downloads não limita como serviço real");
        assert_eq!(nome_exibicao_cpu(&falso), "eabackgroundservice.exe (cópia 10)");
    }

}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn chave_pid_reusado_nao_herda() {
        let a = Processo::de_usuario(10, 0, "chrome.exe");
        let mut b = a.clone();
        b.criado_em = Some(9_999_999);
        let fa = cpu_family(&a, std::slice::from_ref(&a), &BTreeSet::new(), 999, 998).unwrap();
        let fb = cpu_family(&b, std::slice::from_ref(&b), &BTreeSet::new(), 999, 998).unwrap();
        assert_ne!(fa.0, fb.0, "pid reusado, chave diferente");
    }
    #[test]
    fn gatilho_reinicio_rapido_herda_com_decaimento_e_poda() {
        let mut g = GatilhoCpu::new(10.0, 3.0);
        assert!(!g.update_com_base("chrome@1", "chrome.exe|c:\\apps", 50.0, 0.0));
        assert!(!g.update_com_base("chrome@1", "chrome.exe|c:\\apps", 50.0, 2.0));
        g.forget("chrome@1");
        // Reiniciou meio segundo depois: herda o relógio (com
        // decaimento), limita bem antes de 3s da cópia nova.
        assert!(!g.update_com_base("chrome@2", "chrome.exe|c:\\apps", 50.0, 2.5));
        assert!(g.update_com_base("chrome@2", "chrome.exe|c:\\apps", 50.0, 3.8));
        // Chave morta some do mapa depois da poda.
        g.update_com_base("outro", "outro", 0.0, 1000.0);
        assert!(!g.limitados.contains("chrome@2"));
    }
    #[test]
    fn espera_fracionaria_e_relogio_para_tras() {
        assert_eq!(clamp_gatilho_segundos(0.9), 1);
        assert_eq!(clamp_gatilho_segundos_f64(0.9), 0.9);
        let mut g = GatilhoCpu::new(10.0, 0.9);
        assert!(!g.update("a", 50.0, 0.0));
        assert!(!g.update("a", 50.0, 0.5), "0,9 não é imediato");
        assert!(g.update("a", 50.0, 0.95));
        let mut g = GatilhoCpu::new(10.0, 3.0);
        assert!(!g.update("a", 50.0, 100.0));
        assert!(!g.update("a", 50.0, 50.0), "relógio para trás recomeça");
        assert!(g.update("a", 50.0, 53.5));
    }
    #[test]
    fn ajudante_curto_soma_no_acumulador() {
        let mut acc = AcumuladorCpuFamilia::new();
        // Ajudante viveu 0,5s de CPU e morreu; o principal, 0,5s.
        acc.registrar_delta("chrome@1", 0.5, 1.0, 1.0, 10);
        let uso = acc.registrar_delta("chrome@1", 0.5, 1.0, 1.0, 10);
        assert!((uso - 10.0).abs() < 1e-9, "1s de CPU em 1s, 10 lógicos = 10%: {uso}");
        acc.podar(100.0, 1.0);
        assert_eq!(acc.uso("chrome@1", 100.0, 1.0, 10), 0.0);
    }
    #[test]
    fn familias_em_lote_cadeia_longa_sem_explosao() {
        // Cadeia de 2000 ajudantes desconhecidos: lote resolve
        // uma família só, sem o custo cúbico de antes.
        let mut procs = Vec::new();
        for i in 0..2000u32 {
            let pai = if i == 0 { 0 } else { 100 + i - 1 };
            let mut p = Processo::de_usuario(100 + i, pai, "ajudante.exe");
            p.criado_em = Some(1000 + i as u64);
            procs.push(p);
        }
        let inicio = std::time::Instant::now();
        let familias = familias_cpu(&procs, &BTreeSet::new(), 999_999, 999_998);
        assert!(inicio.elapsed().as_secs() < 10, "{:?}", inicio.elapsed());
        assert_eq!(familias.len(), 2000);
        let chaves: BTreeSet<&String> = familias.values().map(|f| &f.0).collect();
        assert_eq!(chaves.len(), 1);
        assert_eq!(familias[&100].2.len(), 2000);
    }
    #[test]
    fn historico_copias_nao_fundem() {
        let mut h = HistoricoLimitadosCpu::default();
        h.registrar_limitado_com_chave("chrome@10", "Chrome", "chrome.exe", &[10], 5.0, 1.0, 0.0);
        h.registrar_limitado_com_chave("chrome@20", "Chrome", "chrome.exe", &[20], 7.0, 1.0, 0.0);
        assert_eq!(h.len(), 2);
    }
    #[test]
    fn atualizar_limite_nao_zera_espera_nem_limitado() {
        let mut g = GatilhoCpu::new(10.0, 3.0);
        assert!(!g.update_com_base("a@1", "a.exe|c:\\a", 50.0, 0.0));
        g.atualizar_limite(20.0, 3.0);
        assert!(g.update_com_base("a@1", "a.exe|c:\\a", 50.0, 3.0),
            "espera cumprida vale sob o teto novo");
        g.atualizar_limite(5.0, 0.9);
        assert!(g.update_com_base("a@1", "a.exe|c:\\a", 50.0, 3.5),
            "limitado não zera ao mudar teto/espera");
        assert_eq!(g.segundos_f64, 0.9);
    }
    #[test]
    fn motivo_pai_honesto_e_reusado_limita() {
        let pai = Processo::de_usuario(7, 0, "steam.exe");
        let by_pid: HashMap<u32, &Processo> = [(7, &pai)].into_iter().collect();
        assert_eq!(
            motivo_nao_limitar(&pai, &BTreeSet::new(), &by_pid, 1, 7),
            Some("é quem abriu o Modo Foco")
        );
        let identidade = pai.identidade();
        let mut estranho = pai.clone();
        estranho.criado_em = Some(9_999_999);
        let by_pid: HashMap<u32, &Processo> = [(7, &estranho)].into_iter().collect();
        assert!(motivo_nao_limitar_com_pai(
            &estranho,
            &BTreeSet::new(),
            &by_pid,
            1,
            7,
            Some(&identidade)
        )
        .is_none());
    }
    #[test]
    fn ancestral_reusado_nao_bloqueia_nem_libera() {
        // Filho de "pai" permitido com pid reusado (nasceu antes
        // dele): não é ajudante do perfil, pode limitar.
        let mut pai = Processo::de_usuario(10, 0, "steam.exe");
        pai.criado_em = Some(500);
        let mut filho = Processo::de_usuario(11, 10, "ajudante.exe");
        filho.criado_em = Some(100);
        let by_pid: HashMap<u32, &Processo> =
            [(10, &pai), (11, &filho)].into_iter().collect();
        let allowed: BTreeSet<String> = ["steam.exe".to_string()].into_iter().collect();
        assert!(motivo_nao_limitar(&filho, &allowed, &by_pid, 1, 2).is_none());
    }
}
