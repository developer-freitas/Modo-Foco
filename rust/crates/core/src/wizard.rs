use crate::data::{EtapaAssistente, ETAPAS_ASSISTENTE, NOVIDADES, VERSION};
use crate::version::version_parts;

pub fn etapas_assistente(versao_apresentada: Option<&str>, instalacao_pura: bool) -> Vec<&'static EtapaAssistente> {
    if instalacao_pura || versao_apresentada.map(|v| v.is_empty()).unwrap_or(true) {
        return ETAPAS_ASSISTENTE.iter().collect();
    }
    let vista = version_parts(versao_apresentada.unwrap());
    ETAPAS_ASSISTENTE.iter().filter(|e| version_parts(e.desde) > vista).collect()
}
pub fn proximo_item_assistente(itens_len: usize, indice: usize) -> Option<usize> {
    if indice + 1 < itens_len { Some(indice + 1) } else { None }
}
/// Pular etapa: salta a aba inteira.
pub fn pular_aba_assistente(itens: &[&EtapaAssistente], indice: usize) -> Option<usize> {
    let aba_atual = itens.get(indice)?.aba;
    (indice + 1..itens.len()).find(|&i| itens[i].aba != aba_atual)
}
pub fn posicao_na_aba_assistente(itens: &[&EtapaAssistente], indice: usize) -> (usize, usize) {
    let aba = itens[indice].aba;
    let da_aba: Vec<usize> = itens.iter().enumerate().filter(|(_, e)| e.aba == aba).map(|(i, _)| i).collect();
    (da_aba.iter().position(|i| *i == indice).unwrap() + 1, da_aba.len())
}
/// Nunca grava versao maior que a do aplicativo.
pub fn versao_apresentada_apos(etapas: &[&EtapaAssistente], versao_atual: &str) -> String {
    let atual = if versao_atual.is_empty() { VERSION } else { versao_atual };
    let maior = etapas.iter().map(|e| e.desde).chain([atual])
        .max_by(|a, b| version_parts(a).cmp(&version_parts(b))).unwrap_or(atual);
    if version_parts(maior) > version_parts(atual) { atual.to_string() } else { maior.to_string() }
}
pub fn novidades_recentes(limite: usize) -> &'static [(&'static str, &'static [(&'static str, &'static str)])] {
    &NOVIDADES[..limite.min(NOVIDADES.len())]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn instalacao_pura_tudo_atualizacao_so_novo() {
        assert_eq!(etapas_assistente(None, true).len(), 29);
        let novas = etapas_assistente(Some("1.13.0.0"), false);
        assert!(!novas.is_empty() && novas.iter().all(|e| version_parts(e.desde) > version_parts("1.13.0.0")));
        assert!(etapas_assistente(Some("1.14.0.0"), false).is_empty());
    }
    #[test] fn pular_aba_inteira() {
        let itens = etapas_assistente(None, true);
        let prox = pular_aba_assistente(&itens, 0).unwrap();
        assert_ne!(itens[prox].aba, itens[0].aba);
        assert_eq!(posicao_na_aba_assistente(&itens, 0), (1, 7));
    }
}
