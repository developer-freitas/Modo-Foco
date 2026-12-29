//! Textos do produto: a fonte única é a crate `modo-foco-core`
//! (extraída do Python v1.14). Aqui só os rótulos da janela.

#[cfg_attr(not(windows), allow(unused_imports))]
pub use modo_foco_core::data::{
    HELP_TEXT as AJUDA, NOVIDADES, SITE_MODO_FOCO as SITE, TITULOS_EXPLICACOES, VERSION as VERSAO,
};

pub const ABAS: [&str; 7] = [
    "Foco",
    "Prioridade",
    "Limitador de CPU",
    "Válvula de escape",
    "Configurações",
    "Novidades",
    "Ajuda",
];

#[allow(dead_code)]
pub fn titulo_explicacao(chave: &str) -> Option<&'static str> {
    TITULOS_EXPLICACOES
        .iter()
        .find(|(c, _)| *c == chave)
        .map(|(_, t)| *t)
}
