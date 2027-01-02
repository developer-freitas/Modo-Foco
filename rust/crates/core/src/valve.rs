//! Valvula de escape: ignora e avisa depois, desliga so na 10a
//! vez do mesmo problema. CPU propria e excecao: janela 10 de 30.
use crate::catalog::{is_closeable_name, is_nao_oferecer, nao_fecha};
use crate::limiter::nome_base_cpu;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

pub const VALVULA_ERROS_LIMITE: usize = 5;
fn agora_epoch() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}
pub const VALVULA_JANELA_SEG: f64 = 120.0;
pub const VALVULA_RENASCIMENTOS_LIMITE: usize = 5;
pub const VALVULA_IGNORADOS_LIMITE: usize = 10;
pub const VALVULA_CPU_ESPERA_SEG: f64 = 60.0;
pub const VALVULA_CPU_JANELA_SEG: f64 = 30.0;
pub const VALVULA_CPU_ACIMA_LIMITE: usize = 10;
/// Segundos acima do limite, somados na janela, para desligar.
/// A 1 verificação por segundo são 10 verificações; a cada 4
/// segundos, o tempo entre verificações acima nas duas pontas
/// também conta, senão amostragem esparsa nunca disparava.
pub const VALVULA_CPU_TEMPO_ACIMA_SEG: f64 = 10.0;
/// Contagem de ignorados expira: problema de semana passada não
/// soma com o de hoje para desligar a parte.
pub const VALVULA_IGNORADOS_JANELA_SEG: f64 = 3600.0;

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
/// Dono válido de um grupo WebView2: órfã sem dono, conhecido da
/// lista fechada/aviso forte ou identificado marcado para fechar.
/// Dono protegido/renascente/desconhecido não valida o grupo:
/// `webview2:explorer.exe` não passa pelo prefixo.
pub fn dono_webview_valido(dono: &str, marcados_identificados: &BTreeSet<String>) -> bool {
    let dono = dono.to_lowercase();
    !nao_fecha(&dono) && !is_nao_oferecer(&dono) && (dono == "orfa"
        || is_closeable_name(&dono)
        || marcados_identificados.contains(&dono))
}

/// Autorização de fechamento, separada da válvula: conhecido da
/// lista fechada/aviso forte, identificado marcado manualmente
/// para fechar (fecha como conhecido) e WebView2 de dono válido.
/// Válvula desligada não libera desconhecido: autorização vale
/// sempre, a válvula só conta e desliga a parte afetada.
pub fn fechamento_autorizado(nome: &str, marcados_identificados: &BTreeSet<String>) -> bool {
    let lower = nome.trim().to_lowercase();
    // Prefixo WebView2 valida o dono ANTES do conjunto de
    // marcados: `webview2:explorer.exe` marcado não autoriza
    // fechar o WebView2 de dono protegido.
    if let Some(dono) = lower.strip_prefix("webview2-orfa:") {
        return dono != "orfa" && dono_webview_valido(dono, marcados_identificados);
    }
    if let Some(dono) = lower.strip_prefix("webview2:") {
        return dono_webview_valido(dono, marcados_identificados);
    }
    if nao_fecha(&lower) || is_nao_oferecer(&lower) {
        return false;
    }
    is_closeable_name(&lower) || marcados_identificados.contains(&lower)
}
/// Chave única de "desistido" entre válvula e limpeza: o nome
/// do alvo (executável ou chave WebView2), sem sufixo de cópia,
/// minúsculo. Quem chama passa o `lower` do alvo, nunca o nome
/// de exibição.
pub fn chave_desistido(nome: &str) -> String {
    nome_base_cpu(&nome.trim().to_lowercase())
}

/// Aplica no config a ação final da válvula. Devolve a linha de
/// registro quando a ação muda configuração. "limitador" desliga
/// o limitador de verdade (`false`), nunca religa.
pub fn aplicar_acao_no_config(acao: &str, config: &mut Value) -> Option<&'static str> {
    let objeto = config.as_object_mut()?;
    match acao {
        "limitador" => {
            objeto.insert("limitador_cpu_ligado".to_string(), Value::Bool(false));
            Some("Válvula de escape desligou o limitador de CPU.")
        }
        "fundo" => {
            objeto.insert("afinidade_ligada".to_string(), Value::Bool(false));
            objeto.insert("prioridade_disco_ligada".to_string(), Value::Bool(false));
            Some("Válvula de escape desligou núcleos e disco do fundo.")
        }
        _ => None,
    }
}

/// Decisão sobre uma tentativa de fechamento.
#[derive(Debug, Clone, PartialEq)]
pub enum DecisaoFechamento {
    /// Autorizado: fecha (fechamento continua agressivo).
    Autorizado,
    /// Fora da autorização: não fecha. Evento presente quando a
    /// válvula está ligada e contou o problema; desligada, nega
    /// igual, só não conta nem desliga nada.
    Negado(Option<EventoValvula>),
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
    ignorados: HashMap<String, (usize, f64)>,
    recusas_episodio: bool,
    cpu_ciclo_inicio: Option<f64>,
    cpu_amostras: usize,
    cpu_acima: usize,
    cpu_tempo_acima: f64,
    cpu_ultima_acima: bool,
    cpu_ultima_amostra: Option<f64>,
}
impl ValvulaEscape {
    pub fn new(ligada: bool, limite_cpu_percent: f64) -> Self {
        Self { ligada, limite_cpu_percent: clamp_valvula_cpu_percent(limite_cpu_percent),
               erros: HashMap::new(), renascimentos: HashMap::new(), ignorados: HashMap::new(),
               recusas_episodio: false, cpu_ciclo_inicio: None, cpu_amostras: 0,
               cpu_acima: 0, cpu_tempo_acima: 0.0, cpu_ultima_acima: false, cpu_ultima_amostra: None }
    }
    /// Atualiza liga/desliga e limite sem zerar contadores: sair
    /// de um campo sem mudar valor não pode apagar a contagem, e
    /// ponte e trabalhadora compartilham a mesma instância.
    pub fn atualizar_config(&mut self, ligada: bool, limite_cpu_percent: f64) {
        self.ligada = ligada;
        self.limite_cpu_percent = clamp_valvula_cpu_percent(limite_cpu_percent);
    }
    fn contar(mapa: &mut HashMap<String, Vec<f64>>, chave: &str, agora: f64, limite: usize) -> bool {
        let tempos = mapa.entry(chave.to_string()).or_default();
        tempos.retain(|t| agora - t <= VALVULA_JANELA_SEG);
        tempos.push(agora);
        tempos.len() >= limite
    }
    fn evento_em(&mut self, chave_problema: &str, tipo: &str, acao_final: &str, descricao: &str, desligou: &str, agora: f64) -> EventoValvula {
        // Contagem velha expira: episódio de outro dia não soma.
        let anterior = self
            .ignorados
            .get(chave_problema)
            .copied()
            .filter(|(_, quando)| agora - quando <= VALVULA_IGNORADOS_JANELA_SEG)
            .map(|(vezes, _)| vezes)
            .unwrap_or(0);
        let vezes = anterior + 1;
        if vezes < VALVULA_IGNORADOS_LIMITE {
            self.ignorados.insert(chave_problema.to_string(), (vezes, agora));
            EventoValvula { tipo: tipo.into(), acao: "ignorar".into(), grave: false, ignorado: true, vezes,
                motivo: format!("{descricao} Ignorei e continuei rodando ({vezes} de {VALVULA_IGNORADOS_LIMITE}); nada foi desligado. Se o mesmo problema chegar a {VALVULA_IGNORADOS_LIMITE} vezes, desligo a parte com problema e aviso.") }
        } else {
            self.ignorados.remove(chave_problema);
            // Desligar o foco inteiro é grave; desistir de um
            // aplicativo ou desligar só o limitador, não.
            let grave = matches!(acao_final, "tudo" | "foco");
            EventoValvula { tipo: tipo.into(), acao: acao_final.into(), grave, ignorado: false, vezes,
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
            "limitador" => ("limitador", "desliguei só o limitador de CPU."),
            // Parte desconhecida não desliga o limitador por
            // padrão: sem saber onde é o defeito, desliga o foco.
            _ => ("foco", "desliguei o foco inteiro, porque não deu para saber qual parte estava com problema."),
        };
        Some(self.evento_em(&format!("erro:{parte}:{chave}"), "erro_interno", acao,
            &format!("O mesmo erro interno se repetiu {VALVULA_ERROS_LIMITE} vezes em {VALVULA_JANELA_SEG:.0} segundos e estava impedindo o trabalho."),
            desligou, agora))
    }
    pub fn registrar_renascimento(&mut self, nome: &str, agora: f64) -> Option<EventoValvula> {
        self.registrar_renascimento_com_chave(nome, &chave_desistido(nome), agora)
    }
    /// Igual, com a chave de desistido vinda do `lower` do alvo:
    /// nome de exibição (serviço de launcher, cópia numerada)
    /// aparece no motivo, mas quem conta é a chave única que a
    /// limpeza e a trabalhadora também usam.
    pub fn registrar_renascimento_com_chave(
        &mut self,
        nome: &str,
        chave: &str,
        agora: f64,
    ) -> Option<EventoValvula> {
        if !self.ligada { return None; }
        let base = chave_desistido(chave);
        if !Self::contar(&mut self.renascimentos, &base, agora, VALVULA_RENASCIMENTOS_LIMITE) { return None; }
        self.renascimentos.insert(base.clone(), vec![]);
        Some(self.evento_em(&format!("renasce:{base}"), "renascendo", "desistir",
            &format!("{nome} fechou e voltou {VALVULA_RENASCIMENTOS_LIMITE} vezes em {VALVULA_JANELA_SEG:.0} segundos."),
            "desisti de fechar ele nesta ativação, sem brigar. Limitar continua valendo.", agora))
    }
    pub fn registrar_recusas_teto(&mut self, recusas: i64, total: i64) -> Option<EventoValvula> {
        self.registrar_recusas_teto_em(recusas, total, agora_epoch())
    }
    pub fn registrar_recusas_teto_em(&mut self, recusas: i64, total: i64, agora: f64) -> Option<EventoValvula> {
        if !self.ligada { return None; }
        // Sem multiplicar: recusas gigante não estoura i64.
        if total < 3 || recusas <= total / 2 {
            self.recusas_episodio = false;
            return None;
        }
        if self.recusas_episodio { return None; }
        self.recusas_episodio = true;
        Some(self.evento_em("recusas", "windows_recusando", "limitador",
            "O Windows recusou o limite de CPU em mais da metade dos aplicativos de uma vez.",
            "desliguei só o limitador; o foco continua.", agora))
    }
    pub fn registrar_cpu_propria(&mut self, uso_percent: f64, agora: f64) -> Option<EventoValvula> {
        if !self.ligada {
            self.cpu_ciclo_inicio = None; self.cpu_amostras = 0;
            self.cpu_acima = 0; self.cpu_tempo_acima = 0.0;
            self.cpu_ultima_acima = false; self.cpu_ultima_amostra = None;
            return None;
        }
        if !uso_percent.is_finite() || !agora.is_finite() { return None; }
        let limite = clamp_valvula_cpu_percent(self.limite_cpu_percent);
        let ciclo = VALVULA_CPU_ESPERA_SEG + VALVULA_CPU_JANELA_SEG;
        let Some(mut inicio) = self.cpu_ciclo_inicio else {
            self.cpu_ciclo_inicio = Some(agora);
            self.cpu_amostras = 0; self.cpu_acima = 0; self.cpu_tempo_acima = 0.0;
            self.cpu_ultima_acima = false; self.cpu_ultima_amostra = None;
            return None;
        };
        while agora - inicio >= ciclo {
            inicio += ciclo;
            self.cpu_amostras = 0; self.cpu_acima = 0; self.cpu_tempo_acima = 0.0;
            self.cpu_ultima_acima = false; self.cpu_ultima_amostra = None;
        }
        self.cpu_ciclo_inicio = Some(inicio);
        if agora < inicio {
            // Relógio para trás: recomeça o ciclo, sem travar.
            self.cpu_ciclo_inicio = Some(agora);
            self.cpu_amostras = 0; self.cpu_acima = 0;
            self.cpu_tempo_acima = 0.0; self.cpu_ultima_acima = false;
            self.cpu_ultima_amostra = None;
            return None;
        }
        if agora - inicio < VALVULA_CPU_ESPERA_SEG { return None; }
        if let Some(ultima) = self.cpu_ultima_amostra {
            if agora - ultima < 1.0 { return None; }
        }
        let acima_agora = uso_percent > limite;
        // Tempo acima somado: intervalo com as duas pontas acima
        // conta inteiro (amostragem a cada 4s também dispara);
        // a primeira verificação acima conta 1 segundo.
        if acima_agora {
            match self.cpu_ultima_amostra {
                Some(ultima) if self.cpu_ultima_acima => {
                    let fim_janela = inicio + VALVULA_CPU_ESPERA_SEG + VALVULA_CPU_JANELA_SEG;
                    self.cpu_tempo_acima += (agora.min(fim_janela) - ultima).max(0.0);
                }
                _ => self.cpu_tempo_acima += 1.0,
            }
        }
        self.cpu_ultima_amostra = Some(agora);
        self.cpu_ultima_acima = acima_agora;
        self.cpu_amostras += 1;
        if acima_agora { self.cpu_acima += 1; }
        if self.cpu_tempo_acima < VALVULA_CPU_TEMPO_ACIMA_SEG { return None; }
        let acima = self.cpu_acima;
        let amostras = self.cpu_amostras;
        self.cpu_ciclo_inicio = None; self.cpu_amostras = 0;
        self.cpu_acima = 0; self.cpu_tempo_acima = 0.0;
        self.cpu_ultima_acima = false; self.cpu_ultima_amostra = None;
        let limite_texto = if limite == limite.trunc() { format!("{limite:.0}") }
            else { format!("{limite:.1}").replace('.', ",") };
        Some(EventoValvula { tipo: "cpu_propria".into(), acao: "foco".into(), grave: true,
            ignorado: false, vezes: acima,
            motivo: format!("O próprio Modo Foco passou de {limite_texto}% da CPU inteira por 10 segundos somados na janela de verificação ({acima} de {amostras} verificações acima). Desliguei o foco e avisei.") })
    }
    /// Autorização primeiro, válvula depois: conhecido, aviso
    /// forte, identificado marcado e WebView2 de dono válido
    /// fecham; desconhecido não fecha nem com a válvula desligada
    /// (desligada só não conta/desliga a parte afetada).
    pub fn conferir_fechamento(
        &mut self,
        nome: &str,
        marcados_identificados: &BTreeSet<String>,
    ) -> DecisaoFechamento {
        self.conferir_fechamento_em(nome, marcados_identificados, agora_epoch())
    }
    pub fn conferir_fechamento_em(
        &mut self,
        nome: &str,
        marcados_identificados: &BTreeSet<String>,
        agora: f64,
    ) -> DecisaoFechamento {
        if fechamento_autorizado(nome, marcados_identificados) {
            return DecisaoFechamento::Autorizado;
        }
        if !self.ligada {
            return DecisaoFechamento::Negado(None);
        }
        DecisaoFechamento::Negado(Some(self.evento_em(
            &format!("fechamento:{}", nome.to_lowercase()),
            "fechamento_fora_da_lista", "tudo",
            &format!("Algo tentou fechar {nome}, que não é conhecido nem foi marcado para fechar. Não fechei nada dele."),
            "desliguei o foco inteiro.", agora)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn negado(decisao: DecisaoFechamento) -> EventoValvula {
        match decisao {
            DecisaoFechamento::Negado(Some(e)) => e,
            outra => panic!("esperava negado com evento: {outra:?}"),
        }
    }
    #[test] fn ignora_nove_desliga_na_decima() {
        let mut v = ValvulaEscape::new(true, 10.0);
        let marcados = BTreeSet::new();
        for i in 1..10 {
            let e = negado(v.conferir_fechamento("jogo-desconhecido.exe", &marcados));
            assert_eq!(e.acao, "ignorar"); assert_eq!(e.vezes, i);
        }
        let e = negado(v.conferir_fechamento("jogo-desconhecido.exe", &marcados));
        assert_eq!(e.acao, "tudo");
        // conta zerou
        assert_eq!(negado(v.conferir_fechamento("jogo-desconhecido.exe", &marcados)).vezes, 1);
    }
    #[test] fn conhecido_e_identificado_marcado_nunca_somam() {
        let mut v = ValvulaEscape::new(true, 10.0);
        let marcados: BTreeSet<String> = ["acs.exe".to_string()].into_iter().collect();
        for _ in 0..20 {
            assert_eq!(v.conferir_fechamento("chrome.exe", &marcados), DecisaoFechamento::Autorizado);
            // Identificado marcado fecha como conhecido, sem somar
            // para abortar a ativação na décima vez.
            assert_eq!(v.conferir_fechamento("acs.exe", &marcados), DecisaoFechamento::Autorizado);
            assert_eq!(v.conferir_fechamento("postgres.exe", &marcados), DecisaoFechamento::Autorizado);
        }
    }
    #[test] fn desligada_nao_libera_desconhecido() {
        let mut v = ValvulaEscape::new(false, 10.0);
        let marcados = BTreeSet::new();
        for _ in 0..20 {
            assert_eq!(
                v.conferir_fechamento("jogo-desconhecido.exe", &marcados),
                DecisaoFechamento::Negado(None),
                "válvula desligada nega igual, só não conta"
            );
        }
        assert_eq!(v.conferir_fechamento("chrome.exe", &marcados), DecisaoFechamento::Autorizado);
    }
    #[test] fn dono_webview_e_validado() {
        let marcados: BTreeSet<String> = ["acs.exe".to_string()].into_iter().collect();
        assert!(fechamento_autorizado("webview2:discord.exe", &marcados));
        assert!(fechamento_autorizado("webview2:orfa", &marcados));
        assert!(fechamento_autorizado("webview2-orfa:discord.exe", &marcados));
        assert!(fechamento_autorizado("webview2:acs.exe", &marcados));
        assert!(!fechamento_autorizado("webview2:explorer.exe", &marcados));
        let marcados_servico: BTreeSet<String> = ["eabackgroundservice.exe".to_string()].into_iter().collect();
        assert!(!fechamento_autorizado("eabackgroundservice.exe", &marcados_servico));
        assert!(!fechamento_autorizado("webview2:eabackgroundservice.exe", &marcados_servico));
        assert!(!fechamento_autorizado("webview2:searchhost.exe", &marcados));
        assert!(!fechamento_autorizado("webview2:desconhecido.exe", &marcados));
        assert!(!fechamento_autorizado("webview2:webview2:discord.exe", &marcados));
        assert!(!fechamento_autorizado("webview2:", &marcados));
        assert!(!fechamento_autorizado("webview2-orfa:explorer.exe", &marcados));
    }
    #[test] fn acao_limitador_desliga_de_verdade() {
        let mut config = serde_json::json!({"limitador_cpu_ligado": true});
        let registro = aplicar_acao_no_config("limitador", &mut config).unwrap();
        assert_eq!(config["limitador_cpu_ligado"], false);
        assert!(registro.contains("desligou o limitador"));
        // Já desligado continua desligado, nunca religa.
        aplicar_acao_no_config("limitador", &mut config);
        assert_eq!(config["limitador_cpu_ligado"], false);
        let mut config = serde_json::json!({"afinidade_ligada": true, "prioridade_disco_ligada": true});
        aplicar_acao_no_config("fundo", &mut config);
        assert_eq!(config["afinidade_ligada"], false);
        assert_eq!(config["prioridade_disco_ligada"], false);
    }
    #[test] fn contagem_unica_ponte_e_trabalhadora() {
        // Ponte e trabalhadora compartilham a mesma instância:
        // tentativa vista por uma conta para a outra, e atualizar
        // a configuração sem mudar valor não zera a contagem.
        use std::sync::{Arc, Mutex};
        let compartilhada = Arc::new(Mutex::new(ValvulaEscape::new(true, 10.0)));
        let ponte = compartilhada.clone();
        let trabalhadora = compartilhada.clone();
        let marcados = BTreeSet::new();
        for _ in 0..5 {
            negado(ponte.lock().unwrap().conferir_fechamento("x.exe", &marcados));
        }
        ponte.lock().unwrap().atualizar_config(true, 10.0);
        let mut ultima = None;
        for _ in 0..5 {
            ultima = Some(negado(trabalhadora.lock().unwrap().conferir_fechamento("x.exe", &marcados)));
        }
        assert_eq!(ultima.unwrap().acao, "tudo", "5 da ponte + 5 da trabalhadora = décima");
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

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn marcado_webview_de_protegido_nao_autoriza() {
        let marcados: BTreeSet<String> = [
            "webview2:explorer.exe".to_string(),
            "webview2-orfa:explorer.exe".to_string(),
        ]
        .into_iter()
        .collect();
        assert!(!fechamento_autorizado("webview2:explorer.exe", &marcados));
        assert!(!fechamento_autorizado("webview2-orfa:explorer.exe", &marcados));
    }
    #[test]
    fn cpu_propria_amostragem_esparsa_dispara() {
        let mut v = ValvulaEscape::new(true, 10.0);
        assert!(v.registrar_cpu_propria(50.0, 0.0).is_none());
        let mut evento = None;
        // A cada 4 segundos, sempre acima: dispara na janela.
        for t in (60..=88).step_by(4) {
            evento = v.registrar_cpu_propria(50.0, t as f64);
            if evento.is_some() {
                break;
            }
        }
        let e = evento.expect("4s sempre acima dispara");
        assert_eq!(e.acao, "foco");
        assert!(e.grave);
        assert!(e.motivo.contains("10 segundos somados"), "{}", e.motivo);
    }
    #[test]
    fn recusas_gigante_nao_estoura_e_parte_desconhecida() {
        let mut v = ValvulaEscape::new(true, 10.0);
        assert!(v.registrar_recusas_teto(i64::MAX, i64::MAX).is_some());
        // Parte desconhecida de erro não desliga o limitador.
        let mut v = ValvulaEscape::new(true, 10.0);
        let mut ultimo = None;
        for episodio in 0..10 {
            for i in 0..5 {
                ultimo = v.registrar_erro(
                    "x",
                    (episodio * 1000 + i) as f64,
                    true,
                    "parte-estranha",
                );
            }
        }
        let e = ultimo.expect("décimo episódio desliga");
        assert_eq!(e.acao, "foco");
        assert!(e.grave, "desligar tudo é grave");
    }
    #[test]
    fn ignorados_expiram() {
        let mut v = ValvulaEscape::new(true, 10.0);
        let marcados = BTreeSet::new();
        for i in 0..9 {
            v.conferir_fechamento_em("x.exe", &marcados, i as f64);
        }
        // Muito depois, a contagem velha não soma para desligar.
        match v.conferir_fechamento_em("x.exe", &marcados, 100_000.0) {
            DecisaoFechamento::Negado(Some(e)) => {
                assert_eq!(e.vezes, 1);
                assert_eq!(e.acao, "ignorar");
            }
            outra => panic!("{outra:?}"),
        }
    }
    #[test]
    fn chave_desistido_unificada() {
        assert_eq!(chave_desistido("Discord.exe (cópia 10)"), "discord.exe");
        assert_eq!(
            chave_desistido("webview2-orfa:discord.exe"),
            "webview2-orfa:discord.exe"
        );
    }
}
