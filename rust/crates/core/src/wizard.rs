use crate::data::{EtapaAssistente, ETAPAS_ASSISTENTE, NOVIDADES, VERSION};
#[cfg(test)]
use crate::data::HELP_TEXT;
use crate::version::version_parts;

pub fn etapas_assistente(versao_apresentada: Option<&str>, instalacao_pura: bool) -> Vec<&'static EtapaAssistente> {
    // Versão ilegível ou maior que a do aplicativo ("999") não
    // esconde o assistente para sempre: mostra tudo.
    let versao_ok = versao_apresentada
        .map(|v| {
            crate::version::versao_plausivel(v)
                && version_parts(v) <= version_parts(VERSION)
        })
        .unwrap_or(false);
    if instalacao_pura || !versao_ok {
        return ETAPAS_ASSISTENTE.iter().collect();
    }
    let vista = version_parts(versao_apresentada.unwrap());
    ETAPAS_ASSISTENTE.iter().filter(|e| version_parts(e.desde) > vista).collect()
}
pub fn proximo_item_assistente(itens_len: usize, indice: usize) -> Option<usize> {
    indice.checked_add(1).filter(|proximo| *proximo < itens_len)
}
/// Pular esta aba: salta a aba inteira.
pub fn pular_aba_assistente(itens: &[&EtapaAssistente], indice: usize) -> Option<usize> {
    let aba_atual = itens.get(indice)?.aba;
    (indice.checked_add(1)?..itens.len()).find(|&i| itens[i].aba != aba_atual)
}
pub fn posicao_na_aba_assistente(itens: &[&EtapaAssistente], indice: usize) -> (usize, usize) {
    let Some(etapa) = itens.get(indice) else {
        return (0, 0);
    };
    let da_aba: Vec<usize> = itens.iter().enumerate().filter(|(_, e)| e.aba == etapa.aba).map(|(i, _)| i).collect();
    (
        da_aba.iter().position(|i| *i == indice).map(|p| p + 1).unwrap_or(0),
        da_aba.len(),
    )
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
        assert_eq!(etapas_assistente(None, true).len(), 9);
        let novas = etapas_assistente(Some("1.13.0.0"), false);
        assert!(!novas.is_empty() && novas.iter().all(|e| version_parts(e.desde) > version_parts("1.13.0.0")));
        assert!(!etapas_assistente(Some("1.14.0.0"), false).is_empty());
        assert!(etapas_assistente(Some("2.1.0.0"), false).is_empty());
    }
    #[test] fn textos_dizem_o_padrao_real_e_as_nove_abas() {
        // Leva 3: Ajuda/Novidades/assistente nao prometem o contrario.
        for trecho in [
            "Limitador de CPU ligado em 1%", "mais de 1 MB",
            "fundo em 1 núcleo", "prioridade de disco ligada",
            "reabrir ao desativar desligado", "minimizar para os ícones ocultos desligado",
            "%APPDATA%", "Conexões",
            "Conhecidos — marque o que pode rodar",
            "Desconhecidos — marque o que quer fechar",
            "Não sei o que são nem se são seguros. Marque só o que você conhece.",
            "CPU é porcentagem da CPU inteira.",
            "encerra mesmo se a pergunta de salvar ainda estiver aberta",
            "Aplicar agora aos marcados",
            "Abrir o site do Modo Foco — histórico completo de versões",
        ] {
            assert!(HELP_TEXT.contains(trecho), "ajuda sem: {trecho}");
        }
        // Etapa 21: origem e termo interno fora de todo texto visível.
        for proibido in [
            "Gerenciador de Tarefas", "prateleira", "identificado ao vivo",
            "identificados ao vivo", "lista fechada", "vigilância", "relanç",
            "telinha", "caixinha", "caso declarado", "casos declarados",
            "151.482", "SHA", "Pular etapa", "dois botões vermelhos",
            "do jeito que o autor usa", "9 abas",
        ] {
            assert!(!HELP_TEXT.to_lowercase().contains(&proibido.to_lowercase()),
                "ajuda com termo proibido: {proibido}");
            for (_, assuntos) in NOVIDADES {
                for (titulo, texto) in *assuntos {
                    assert!(!titulo.to_lowercase().contains(&proibido.to_lowercase())
                        && !texto.to_lowercase().contains(&proibido.to_lowercase()),
                        "novidade com termo proibido: {proibido}");
                }
            }
            for etapa in ETAPAS_ASSISTENTE {
                assert!(!etapa.titulo.to_lowercase().contains(&proibido.to_lowercase())
                    && !etapa.texto.to_lowercase().contains(&proibido.to_lowercase()),
                    "assistente com termo proibido: {proibido}");
            }
        }
        assert_eq!(NOVIDADES.len(), 3);
        assert!(NOVIDADES[0].1.iter().any(|(t, _)| *t == "CPU e memória"));
        // Um cartão por aba.
        assert_eq!(ETAPAS_ASSISTENTE.len(), 9);
        let abas: std::collections::BTreeSet<&str> =
            ETAPAS_ASSISTENTE.iter().map(|e| e.aba).collect();
        assert_eq!(abas.len(), 9, "{abas:?}");
        assert!(ETAPAS_ASSISTENTE.iter().all(|e| !e.texto.contains("Nasce desligado")));
    }
    #[test] fn explicacoes_nenhuma_vazia() {
        use crate::data::{EXPLICACOES, TITULOS_EXPLICACOES};
        for (chave, texto) in EXPLICACOES {
            assert!(!texto.trim().is_empty(), "explicação vazia: {chave}");
        }
        for (chave, _titulo) in TITULOS_EXPLICACOES {
            assert!(EXPLICACOES.iter().any(|(k, _)| k == chave),
                "título sem explicação: {chave}");
        }
        assert!(!crate::data::HELP_TEXT.contains("recusar fechar fica aberto"));
    }
    #[test] fn pular_aba_inteira() {
        let itens = etapas_assistente(None, true);
        let prox = pular_aba_assistente(&itens, 0).unwrap();
        assert_ne!(itens[prox].aba, itens[0].aba);
        // Um cartão por aba: posição 1 de 1 em cada aba.
        assert_eq!(posicao_na_aba_assistente(&itens, 0), (1, 1));
    }
}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn indice_fora_e_versao_ilegivel() {
        let itens = etapas_assistente(None, true);
        assert_eq!(posicao_na_aba_assistente(&itens, 999), (0, 0));
        assert_eq!(proximo_item_assistente(9, usize::MAX), None);
        assert_eq!(pular_aba_assistente(&itens, usize::MAX), None);
        assert_eq!(etapas_assistente(Some("999"), false).len(), 9);
        assert_eq!(etapas_assistente(Some("abc"), false).len(), 9);
        assert!(etapas_assistente(Some(crate::data::VERSION), false).is_empty());
    }
    #[test]
    fn textos_nao_prometem_contrario() {
        use crate::data::{EXPLICACOES, HELP_TEXT};
        let mut tudo = HELP_TEXT.to_lowercase();
        for (_, texto) in EXPLICACOES {
            tudo.push_str(&texto.to_lowercase());
        }
        for (_, assuntos) in NOVIDADES {
            for (_, texto) in *assuntos {
                tudo.push_str(&texto.to_lowercase());
            }
        }
        for etapa in ETAPAS_ASSISTENTE {
            tudo.push_str(&etapa.texto.to_lowercase());
        }
        for proibido in [
            "uma única vez",
            "sem catálogo, o jogo não aparece",
            "sem sobrescrever o seu. só entra aplicativo conhecido;",
            "limitador desiste dele",
            "nenhuma proteção dela age",
            "acalmar abaixo do limite",
            "desconhecido e parte interna do windows nunca são tocados",
            "10 das 30 verificações",
        ] {
            assert!(!tudo.contains(proibido), "texto proibido: {proibido}");
        }
        for exigido in [
            "lote semanal",
            "escolher substituir",
            "90% do limite",
            "mesmo com a válvula desligada",
            "desiste de fechar",
        ] {
            assert!(tudo.contains(exigido), "texto sem: {exigido}");
        }
    }
}
