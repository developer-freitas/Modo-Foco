//! Valvula de escape: ignora e avisa depois, desliga so na 10a
//! vez do mesmo problema. CPU propria e excecao: janela 10 de 30.
use crate::catalog::is_closeable_name;
use crate::limiter::nome_base_cpu;
use serde_json::Value;
use std::collections::HashMap;

pub const VALVULA_ERROS_LIMITE: usize = 5;
pub const VALVULA_JANELA_SEG: f64 = 120.0;
pub const VALVULA_RENASCIMENTOS_LIMITE: usize = 5;
pub const VALVULA_IGNORADOS_LIMITE: usize = 10;
pub const VALVULA_CPU_ESPERA_SEG: f64 = 60.0;
pub const VALVULA_CPU_JANELA_SEG: f64 = 30.0;
pub const VALVULA_CPU_ACIMA_LIMITE: usize = 10;

pub fn clamp_valvula_cpu_percent(valor: f64) -> f64 {
    if !valor.is_finite() { return 10.0; }
    valor.clamp(1.0, 50.0)
}
pub fn valvula_cpu_percent(config: &Value) -> f64 {
    match config.get("valvula_cpu_propria_percent") {
        Some(v) => clamp_valvula_cpu_percent(v.as_f64()
            .unwrap_or_else(|| v.as_str().unwrap_or("").replace(',', ".").parse().unwrap_or(10.0))),
        None => 10.0,
    }
}
pub fn valvula_ligada(config: &Value) -> bool {
    config.get("valvula_escape_ligada").and_then(|v| v.as_bool()).unwrap_or(true)
}
pub fn pode_fechar_pela_valvula(nome: &str) -> bool {
    let lower = nome.to_lowercase();
    lower.starts_with("webview2:") || is_closeable_name(&lower)
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventoValvula {
    pub tipo: String,
    /// "ignorar" abaixo do limite; senao limitador/foco/tudo/fundo/desistir
    pub acao: String,
    pub grave: bool,
    pub ignorado: bool,
    pub vezes: usize,
    pub motivo: String,
}

#[derive(Debug)]
pub struct ValvulaEscape {
    pub ligada: bool,
    pub limite_cpu_percent: f64,
    erros: HashMap<String, Vec<f64>>,
    renascimentos: HashMap<String, Vec<f64>>,
    ignorados: HashMap<String, usize>,
    recusas_episodio: bool,
    cpu_ciclo_inicio: Option<f64>,
    cpu_amostras: usize,
    cpu_acima: usize,
    cpu_ultima_amostra: Option<f64>,
}
impl ValvulaEscape {
    pub fn new(ligada: bool, limite_cpu_percent: f64) -> Self {
        Self { ligada, limite_cpu_percent: clamp_valvula_cpu_percent(limite_cpu_percent),
               erros: HashMap::new(), renascimentos: HashMap::new(), ignorados: HashMap::new(),
               recusas_episodio: false, cpu_ciclo_inicio: None, cpu_amostras: 0,
               cpu_acima: 0, cpu_ultima_amostra: None }
    }
    fn contar(mapa: &mut HashMap<String, Vec<f64>>, chave: &str, agora: f64, limite: usize) -> bool {
        let tempos = mapa.entry(chave.to_string()).or_default();
        tempos.retain(|t| agora - t <= VALVULA_JANELA_SEG);
        tempos.push(agora);
        tempos.len() >= limite
    }
    fn evento(&mut self, chave_problema: &str, tipo: &str, acao_final: &str, descricao: &str, desligou: &str) -> EventoValvula {
        let vezes = self.ignorados.get(chave_problema).copied().unwrap_or(0) + 1;
        if vezes < VALVULA_IGNORADOS_LIMITE {
            self.ignorados.insert(chave_problema.to_string(), vezes);
            EventoValvula { tipo: tipo.into(), acao: "ignorar".into(), grave: false, ignorado: true, vezes,
                motivo: format!("{descricao} Ignorei e continuei rodando ({vezes} de {VALVULA_IGNORADOS_LIMITE}); nada foi desligado. Se o mesmo problema chegar a {VALVULA_IGNORADOS_LIMITE} vezes, desligo a parte com problema e aviso.") }
        } else {
            self.ignorados.remove(chave_problema);
            EventoValvula { tipo: tipo.into(), acao: acao_final.into(), grave: false, ignorado: false, vezes,
                motivo: format!("{descricao} O mesmo problema chegou a {VALVULA_IGNORADOS_LIMITE} vezes, então {desligou} Continuar ignorando esconderia o defeito.") }
        }
    }
    pub fn registrar_erro(&mut self, chave: &str, agora: f64, impede_vigilancia: bool, parte: &str) -> Option<EventoValvula> {
        if !self.ligada || !impede_vigilancia { return None; }
        if !Self::contar(&mut self.erros, chave, agora, VALVULA_ERROS_LIMITE) { return None; }
        self.erros.insert(chave.to_string(), vec![]);
        let (acao, desligou) = match parte {
            "vigilancia" => ("foco", "desliguei o foco inteiro."),
            "fundo" => ("fundo", "desliguei mandar o fundo para poucos núcleos e baixar a prioridade de disco dele."),
            _ => ("limitador", "desliguei só o limitador de CPU."),
        };
        Some(self.evento(&format!("erro:{parte}:{chave}"), "erro_interno", acao,
            &format!("O mesmo erro interno se repetiu {VALVULA_ERROS_LIMITE} vezes em {VALVULA_JANELA_SEG:.0} segundos e estava impedindo o trabalho."),
            desligou))
    }
    pub fn registrar_renascimento(&mut self, nome: &str, agora: f64) -> Option<EventoValvula> {
        if !self.ligada { return None; }
        let base = nome_base_cpu(nome).to_lowercase();
        if !Self::contar(&mut self.renascimentos, &base, agora, VALVULA_RENASCIMENTOS_LIMITE) { return None; }
        self.renascimentos.insert(base.clone(), vec![]);
        Some(self.evento(&format!("renasce:{base}"), "renascendo", "desistir",
            &format!("{nome} fechou e voltou {VALVULA_RENASCIMENTOS_LIMITE} vezes em {VALVULA_JANELA_SEG:.0} segundos."),
            "o limitador desistiu dele desta vez, sem brigar."))
    }
    pub fn registrar_recusas_teto(&mut self, recusas: i64, total: i64) -> Option<EventoValvula> {
        if !self.ligada { return None; }
        if total < 3 || recusas * 2 <= total {
            self.recusas_episodio = false;
            return None;
        }
        if self.recusas_episodio { return None; }
        self.recusas_episodio = true;
        Some(self.evento("recusas", "windows_recusando", "limitador",
            "O Windows recusou o limite de CPU em mais da metade dos aplicativos de uma vez.",
            "desliguei só o limitador; o foco continua."))
    }
    pub fn registrar_cpu_propria(&mut self, uso_percent: f64, agora: f64) -> Option<EventoValvula> {
        if !self.ligada {
            self.cpu_ciclo_inicio = None; self.cpu_amostras = 0;
            self.cpu_acima = 0; self.cpu_ultima_amostra = None;
            return None;
        }
        if !uso_percent.is_finite() || !agora.is_finite() { return None; }
        let limite = clamp_valvula_cpu_percent(self.limite_cpu_percent);
        let ciclo = VALVULA_CPU_ESPERA_SEG + VALVULA_CPU_JANELA_SEG;
        let Some(mut inicio) = self.cpu_ciclo_inicio else {
            self.cpu_ciclo_inicio = Some(agora);
            self.cpu_amostras = 0; self.cpu_acima = 0; self.cpu_ultima_amostra = None;
            return None;
        };
        while agora - inicio >= ciclo {
            inicio += ciclo;
            self.cpu_amostras = 0; self.cpu_acima = 0; self.cpu_ultima_amostra = None;
        }
        self.cpu_ciclo_inicio = Some(inicio);
        if agora - inicio < VALVULA_CPU_ESPERA_SEG { return None; }
        if let Some(ultima) = self.cpu_ultima_amostra {
            if agora - ultima < 1.0 { return None; }
        }
        self.cpu_ultima_amostra = Some(agora);
        self.cpu_amostras += 1;
        if uso_percent > limite { self.cpu_acima += 1; }
        if self.cpu_acima < VALVULA_CPU_ACIMA_LIMITE { return None; }
        let acima = self.cpu_acima;
        let amostras = self.cpu_amostras;
        self.cpu_ciclo_inicio = None; self.cpu_amostras = 0;
        self.cpu_acima = 0; self.cpu_ultima_amostra = None;
        let limite_texto = if limite == limite.trunc() { format!("{limite:.0}") }
            else { format!("{limite:.1}").replace('.', ",") };
        Some(EventoValvula { tipo: "cpu_propria".into(), acao: "foco".into(), grave: true,
            ignorado: false, vezes: acima,
            motivo: format!("O próprio Modo Foco passou de {limite_texto}% do processador em {acima} de {amostras} verificações na janela de {VALVULA_CPU_JANELA_SEG:.0} segundos. Peso atrapalha na hora, então desliguei o foco inteiro e avisei, sem esperar repetir. Quem deveria liberar o PC não pode virar o peso.") })
    }
    /// None = pode fechar. Evento = fora da lista, nao fecha.
    pub fn conferir_fechamento(&mut self, nome: &str) -> Option<EventoValvula> {
        if pode_fechar_pela_valvula(nome) || !self.ligada { return None; }
        Some(self.evento(&format!("fechamento:{}", nome.to_lowercase()),
            "fechamento_fora_da_lista", "tudo",
            &format!("Algo tentou fechar {nome}, que não está na lista de aplicativos conhecidos. Não fechei nada dele. Isso nunca deveria acontecer; é defeito nosso."),
            "desliguei o foco inteiro."))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ignora_nove_desliga_na_decima() {
        let mut v = ValvulaEscape::new(true, 10.0);
        for i in 1..10 {
            let e = v.conferir_fechamento("jogo-desconhecido.exe").unwrap();
            assert_eq!(e.acao, "ignorar"); assert_eq!(e.vezes, i);
        }
        let e = v.conferir_fechamento("jogo-desconhecido.exe").unwrap();
        assert_eq!(e.acao, "tudo");
        // conta zerou
        assert_eq!(v.conferir_fechamento("jogo-desconhecido.exe").unwrap().vezes, 1);
    }
    #[test] fn conhecido_nunca_soma() {
        let mut v = ValvulaEscape::new(true, 10.0);
        for _ in 0..20 { assert!(v.conferir_fechamento("chrome.exe").is_none()); }
    }
    #[test] fn cpu_propria_janela_10_de_30() {
        let mut v = ValvulaEscape::new(true, 10.0);
        assert!(v.registrar_cpu_propria(50.0, 0.0).is_none());
        // espera de 60s nao conta
        for t in 1..60 { assert!(v.registrar_cpu_propria(50.0, t as f64).is_none()); }
        let mut evento = None;
        for t in 60..90 {
            evento = v.registrar_cpu_propria(50.0, t as f64);
            if evento.is_some() { break; }
        }
        let e = evento.expect("desliga na janela");
        assert_eq!(e.acao, "foco"); assert_eq!(e.vezes, 10);
    }
    #[test] fn recusas_minimo_tres() {
        let mut v = ValvulaEscape::new(true, 10.0);
        assert!(v.registrar_recusas_teto(1, 1).is_none());
        assert!(v.registrar_recusas_teto(2, 3).is_some());
        // mesmo episodio nao conta de novo
        assert!(v.registrar_recusas_teto(2, 3).is_none());
    }
}
