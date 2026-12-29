//! Limitador de CPU: logica pura. Job Object fica na crate win.
use crate::catalog::{is_closeable_name, is_protected};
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
    if !valor.is_finite() { return 3; }
    (valor as i64).clamp(0, CPU_TRIGGER_MAX_SECONDS)
}
pub fn intervalo_ciclo_cpu(segundos_gatilho: f64, limitador_ligado: bool) -> f64 {
    if limitador_ligado && clamp_gatilho_segundos(segundos_gatilho) == 0 { 0.25 } else { 1.0 }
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
        format!("Para a média ficar no limite escolhido, o Windows recebe um valor um pouco menor ({}%). Em medições bem curtas o uso pode passar um pouco do limite, mas a média fica nele.", formatar_percent(efetivo))
    } else {
        "Limite tão baixo que vai sem ajuste. Em medições bem curtas o uso pode passar um pouco do limite, mas a média fica nele.".to_string()
    };
    if percent < CPU_PERCENT_AVISO {
        texto += " Abaixo de 1% o aplicativo limitado pode parecer travado.";
    }
    texto
}

fn path_in_windows(path: &str) -> bool {
    let n = path.replace('/', "\\").to_lowercase();
    let b = n.as_bytes();
    b.len() >= 10 && b[0].is_ascii_alphabetic() && &n[1..10] == ":\\windows"
        && (n.len() == 10 || n.as_bytes()[10] == b'\\')
}
/// None se pode limitar; senao motivo em portugues simples.
pub fn motivo_nao_limitar(proc: &Processo, allowed: &BTreeSet<String>, by_pid: &HashMap<u32, &Processo>, meu_pid: u32, pai_pid: u32) -> Option<&'static str> {
    if proc.pid == meu_pid || proc.pid == pai_pid { return Some("é o próprio Modo Foco"); }
    if proc.lower == WEBVIEW_EXE { return Some("parte da tela de outro aplicativo; só limita junto com ele"); }
    if is_protected(&proc.lower) { return Some("protegido; nunca é tocado"); }
    if allowed.contains(&proc.lower) { return Some("está no perfil, pode rodar"); }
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
    if path_in_windows(&proc.path) { return Some("parte do Windows; nunca é tocado"); }
    if let Some(parent) = by_pid.get(&proc.parent) {
        if parent.lower == "services.exe" { return Some("ajudante de um serviço do Windows; nunca é tocado"); }
    }
    let mut seen = HashSet::new();
    let mut atual = proc;
    loop {
        let Some(pai) = by_pid.get(&atual.parent) else { break };
        if !seen.insert(pai.pid) { break; }
        if allowed.contains(&pai.lower) { return Some("ajudante de aplicativo do perfil, pode rodar"); }
        atual = pai;
    }
    None
}
pub fn pode_limitar(proc: &Processo, allowed: &BTreeSet<String>, by_pid: &HashMap<u32, &Processo>, meu_pid: u32, pai_pid: u32) -> bool {
    motivo_nao_limitar(proc, allowed, by_pid, meu_pid, pai_pid).is_none()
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
    if is_closeable_name(&proc.lower) { proc.name.clone() }
    else { format!("{} (cópia {})", proc.name, proc.pid) }
}

fn representante_cpu(proc: &Processo, by_pid: &HashMap<u32, &Processo>, filhos_por_pai: &HashMap<u32, Vec<u32>>,
                     allowed: &BTreeSet<String>, meu_pid: u32, pai_pid: u32) -> Option<String> {
    if !pode_limitar(proc, allowed, by_pid, meu_pid, pai_pid) { return None; }
    let mut conhecido: Option<&Processo> = if is_closeable_name(&proc.lower) { Some(proc) } else { None };
    let mut atual = proc;
    let mut vistos: HashSet<u32> = [proc.pid].into_iter().collect();
    loop {
        let Some(pai) = by_pid.get(&atual.parent) else { break };
        if vistos.contains(&pai.pid) || !pode_limitar(pai, allowed, by_pid, meu_pid, pai_pid) { break; }
        vistos.insert(pai.pid);
        if is_closeable_name(&pai.lower) { conhecido = Some(pai); }
        atual = pai;
    }
    if let Some(c) = conhecido { return Some(c.lower.clone()); }
    let mut raiz = proc;
    let mut vistos: HashSet<u32> = [proc.pid].into_iter().collect();
    loop {
        let Some(pai) = by_pid.get(&raiz.parent) else { break };
        if vistos.contains(&pai.pid) || is_closeable_name(&pai.lower)
            || !pode_limitar(pai, allowed, by_pid, meu_pid, pai_pid) { break; }
        let unico_filho = filhos_por_pai.get(&pai.pid).map(|f| f.len() == 1).unwrap_or(false);
        if pai.lower != raiz.lower && !unico_filho { break; }
        vistos.insert(pai.pid);
        raiz = pai;
    }
    Some(format!("pid:{}", raiz.pid))
}
/// (chave, nome, pids) da familia; None se nao pode limitar.
pub fn cpu_family(proc: &Processo, processes: &[Processo], allowed: &BTreeSet<String>, meu_pid: u32, pai_pid: u32)
    -> Option<(String, String, Vec<u32>)> {
    let by_pid: HashMap<u32, &Processo> = processes.iter().map(|p| (p.pid, p)).collect();
    let mut filhos_por_pai: HashMap<u32, Vec<u32>> = HashMap::new();
    for outro in processes { filhos_por_pai.entry(outro.parent).or_default().push(outro.pid); }
    let chave = representante_cpu(proc, &by_pid, &filhos_por_pai, allowed, meu_pid, pai_pid)?;
    let mut pids: BTreeSet<u32> = BTreeSet::new();
    let mut raiz: Option<&Processo> = None;
    for outro in processes {
        if representante_cpu(outro, &by_pid, &filhos_por_pai, allowed, meu_pid, pai_pid).as_deref() != Some(&chave) { continue; }
        pids.insert(outro.pid);
        if chave == format!("pid:{}", outro.pid) { raiz = Some(outro); }
    }
    if is_closeable_name(&chave) {
        let nome = processes.iter().find(|p| p.lower == chave).map(|p| p.name.clone()).unwrap_or_else(|| chave.clone());
        for group in webview_groups(processes) {
            if group.owner == chave && !group.orphan { pids.extend(group.pids); }
        }
        return Some((chave, nome, pids.into_iter().collect()));
    }
    let raiz = raiz.unwrap_or(proc);
    Some((chave, nome_exibicao_cpu(raiz), pids.into_iter().collect()))
}

#[derive(Debug)]
pub struct GatilhoCpu {
    pub limite: f64,
    pub segundos: i64,
    pub segundos_saida: i64,
    acima_desde: HashMap<String, f64>,
    abaixo_desde: HashMap<String, f64>,
    pub limitados: HashSet<String>,
}
impl GatilhoCpu {
    pub fn new(limite_percent: f64, segundos: f64) -> Self {
        let segundos = clamp_gatilho_segundos(segundos);
        Self { limite: limite_percent, segundos,
               segundos_saida: if segundos == 0 { 3 } else { segundos },
               acima_desde: HashMap::new(), abaixo_desde: HashMap::new(), limitados: HashSet::new() }
    }
    pub fn update(&mut self, key: &str, uso_percent: f64, agora: f64) -> bool {
        if self.limitados.contains(key) {
            if uso_percent >= self.limite * 0.9 {
                self.abaixo_desde.remove(key);
                return true;
            }
            let desde = *self.abaixo_desde.entry(key.to_string()).or_insert(agora);
            if agora - desde >= self.segundos_saida as f64 {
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
        if agora - desde >= self.segundos as f64 {
            self.limitados.insert(key.to_string());
            self.acima_desde.remove(key);
            return true;
        }
        false
    }
    pub fn forget(&mut self, key: &str) {
        self.limitados.remove(key);
        self.acima_desde.remove(key);
        self.abaixo_desde.remove(key);
    }
}

#[derive(Debug, Clone)]
pub struct ItemHistorico {
    pub name: String, pub uso: Option<f64>, pub teto: f64,
    pub processos: usize, pub pico: f64, pub desde: f64,
    pub limitado_agora: bool, pub rodando: Option<bool>,
}
#[derive(Debug, Default)]
pub struct HistoricoLimitadosCpu { itens: BTreeMap<String, ItemHistorico> }
impl HistoricoLimitadosCpu {
    pub fn limpar(&mut self) { self.itens.clear(); }
    pub fn registrar_limitado(&mut self, name: &str, pids: &[u32], uso: f64, teto: f64, agora: f64) {
        let chave = name.to_lowercase();
        match self.itens.get_mut(&chave) {
            None => { self.itens.insert(chave, ItemHistorico { name: name.into(), uso: Some(uso), teto,
                processos: pids.len(), pico: uso, desde: agora, limitado_agora: true, rodando: Some(true) }); }
            Some(item) => {
                item.name = name.into(); item.uso = Some(uso); item.teto = teto;
                item.processos = pids.len(); item.pico = item.pico.max(uso);
                item.limitado_agora = true; item.rodando = Some(true);
            }
        }
    }
    pub fn atualizar(&mut self, usos_atuais: &BTreeMap<String, (String, Vec<u32>, f64)>, limitados: &BTreeSet<String>) {
        for (chave, item) in self.itens.iter_mut() {
            match usos_atuais.get(chave) {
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
            p.session = Some(1); p.is_system = Some(false);
            p.path = "C:\\Program Files\\nodejs\\node.exe".into();
            procs.push(p);
        }
        let allowed = BTreeSet::new();
        let chaves: BTreeSet<String> = procs[1..].iter()
            .map(|p| cpu_family(p, &procs, &allowed, 999, 998).unwrap().0).collect();
        assert_eq!(chaves.len(), 10);
    }
    #[test] fn na_duvida_nao_limita() {
        let p = Processo::novo(50, 0, "estranho.exe");
        let by_pid: HashMap<u32, &Processo> = [(50, &p)].into_iter().collect();
        assert!(motivo_nao_limitar(&p, &BTreeSet::new(), &by_pid, 1, 2).is_some());
    }
}
