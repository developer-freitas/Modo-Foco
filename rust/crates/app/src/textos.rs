//! Textos do produto: a fonte única é a crate `modo-foco-core`
//! (extraída do Python v1.14). Aqui só os rótulos da janela.

#[cfg_attr(not(windows), allow(unused_imports))]
pub use modo_foco_core::data::{
    HELP_TEXT as AJUDA, NOVIDADES, SITE_MODO_FOCO as SITE, VERSION as VERSAO,
};

pub const ABAS: [&str; 9] = [
    "Foco",
    "Perfis",
    "Conexões",
    "Prioridade",
    "Limitador de CPU",
    "Válvula de escape",
    "Configurações",
    "Novidades",
    "Ajuda",
];


#[cfg(test)]
mod testes {
    use super::ABAS;

    #[test]
    fn conexoes_depois_de_perfis() {
        assert_eq!(ABAS.len(), 9);
        assert_eq!(ABAS[1], "Perfis");
        assert_eq!(ABAS[2], "Conexões");
        assert_eq!(ABAS[3], "Prioridade");
    }
}
