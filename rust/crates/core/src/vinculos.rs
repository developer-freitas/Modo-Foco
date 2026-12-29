use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
pub fn normalizar_vinculos_processo(dados: &Value, perfis_foco: &BTreeSet<String>) -> BTreeMap<String, String> {
    let mut resultado = BTreeMap::new();
    if let Some(obj) = dados.as_object() {
        for (nome, perfil) in obj {
            let lower = nome.trim().to_lowercase();
            if !lower.ends_with(".exe") || lower.contains('/') || lower.contains('\\') || lower.len() <= 4 { continue; }
            if let Some(perfil) = perfil.as_str() {
                if perfis_foco.contains(perfil) { resultado.insert(lower, perfil.to_string()); }
            }
        }
    }
    resultado
}
pub fn aplicativos_para_desativar_ao_fechar(vinculos: &BTreeMap<String, String>, perfil_atual: &str, aplicativo_sessao: Option<&str>) -> BTreeSet<String> {
    let mut r: BTreeSet<String> = vinculos.iter().filter(|(_, p)| *p == perfil_atual).map(|(e, _)| e.clone()).collect();
    if let Some(app) = aplicativo_sessao { r.insert(app.to_lowercase()); }
    r
}
/// anteriores None = primeira foto: quem ja estava aberto nao gera oferta.
pub fn vinculos_que_abriram(anteriores: Option<&BTreeSet<String>>, atuais: &BTreeSet<String>, vinculos: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let Some(anteriores) = anteriores else { return vec![] };
    atuais.difference(anteriores)
        .filter_map(|nome| vinculos.get(nome).map(|p| (nome.clone(), p.clone())))
        .collect()
}
pub fn prioridades_ligadas_ao_perfil(dados_prioridade: &Value, perfil_foco: &str) -> Vec<String> {
    let existentes = dados_prioridade.get("profiles").and_then(|v| v.as_object());
    dados_prioridade.get("links").and_then(|v| v.get(perfil_foco)).and_then(|v| v.as_array())
        .map(|links| links.iter().filter_map(|n| n.as_str())
            .filter(|n| existentes.map(|e| e.contains_key(*n)).unwrap_or(false))
            .map(|n| n.to_string()).collect())
        .unwrap_or_default()
}
pub fn opcoes_nucleos_fundo(nucleos_fisicos: i64) -> Vec<i64> {
    if nucleos_fisicos <= 1 { vec![1] } else { (1..nucleos_fisicos).collect() }
}
pub fn clamp_nucleos_fundo(valor: i64, nucleos_fisicos: i64) -> i64 {
    let opcoes = opcoes_nucleos_fundo(nucleos_fisicos);
    valor.clamp(opcoes[0], *opcoes.last().unwrap())
}
pub fn mascara_nucleos_fundo(nucleos_fundo: i64, nucleos_fisicos: i64, processadores_logicos: i64) -> u64 {
    let fisicos = nucleos_fisicos.max(1);
    let logicos = processadores_logicos.max(1);
    let escolhidos = clamp_nucleos_fundo(nucleos_fundo, fisicos);
    let por_nucleo = (logicos / fisicos).max(1);
    let quantidade = (escolhidos * por_nucleo).min(if logicos > 1 { logicos - 1 } else { 1 }).max(1);
    let mut mascara = 0u64;
    for indice in (logicos - quantidade)..logicos { mascara |= 1u64 << indice; }
    mascara
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn mascara_sobra_nucleo() {
        // 8 fisicos, 16 logicos, fundo em 2 nucleos = ultimos 4 logicos
        assert_eq!(mascara_nucleos_fundo(2, 8, 16), 0b1111 << 12);
        assert_eq!(opcoes_nucleos_fundo(8), vec![1,2,3,4,5,6,7]);
    }
    #[test] fn primeira_foto_sem_oferta() {
        let atuais: BTreeSet<String> = ["bf4.exe".into()].into_iter().collect();
        let vinculos: BTreeMap<String, String> = [("bf4.exe".into(), "Battlefield solo".into())].into_iter().collect();
        assert!(vinculos_que_abriram(None, &atuais, &vinculos).is_empty());
        assert_eq!(vinculos_que_abriram(Some(&BTreeSet::new()), &atuais, &vinculos).len(), 1);
    }
}
