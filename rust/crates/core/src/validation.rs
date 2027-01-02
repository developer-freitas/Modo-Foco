//! Validacao de caixas: caractere invalido nao entra, nem colando.
pub fn entrada_inteira_valida(texto: &str, maximo: Option<u64>) -> bool {
    if texto.is_empty() { return true; }
    if !texto.bytes().all(|b| b.is_ascii_digit()) { return false; }
    match maximo {
        None => true,
        Some(m) => texto.parse::<u64>().map(|v| v <= m).unwrap_or(false),
    }
}
pub fn entrada_decimal_valida(texto: &str) -> bool {
    if texto.is_empty() { return true; }
    let mut separadores = 0;
    let mut digitos = 0;
    for c in texto.chars() {
        if c.is_ascii_digit() { digitos += 1; continue; }
        if c == ',' || c == '.' { separadores += 1; if separadores > 1 { return false; } continue; }
        return false;
    }
    // "," ou "." sozinho não é número.
    digitos > 0
}
pub fn entrada_texto_valida(texto: &str) -> bool {
    // Controle de direção e invisível não entra: nome de perfil
    // com U+202E etc. mostra uma coisa e guarda outra.
    texto.chars().all(|c| {
        let n = c as u32;
        n >= 32 && n != 127
            && !matches!(n, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F
                | 0x061C | 0xFEFF | 0x00AD | 0x180E | 0x034F
                | 0xFE00..=0xFE0F | 0xE0100..=0xE01EF | 0xFFF9..=0xFFFB)
    })
}
/// Nome de perfil válido: texto válido, sem controle de direção,
/// com limite de tamanho (nome gigante quebra lista, arquivo e
/// exportação).
pub const LIMITE_NOME_PERFIL: usize = 80;
pub fn nome_perfil_valido(nome: &str) -> bool {
    let nome = nome.trim();
    !nome.is_empty()
        && nome != "."
        && nome != ".."
        && nome.chars().count() <= LIMITE_NOME_PERFIL
        && entrada_texto_valida(nome)
        // Caractere de caminho/arquivo não entra em nome de perfil.
        && !nome.chars().any(|c| matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*'))
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TipoEntrada { Inteiro, Decimal, Texto }
pub fn validar_entrada(tipo: TipoEntrada, texto: &str, maximo: Option<u64>) -> bool {
    match tipo {
        TipoEntrada::Inteiro => entrada_inteira_valida(texto, maximo),
        TipoEntrada::Decimal => entrada_decimal_valida(texto),
        TipoEntrada::Texto => entrada_texto_valida(texto),
    }
}
pub fn largura_texto_reativo(largura_janela: i64, margem: i64) -> Option<i64> {
    if largura_janela < 240 || margem < 0 || margem > largura_janela {
        return None;
    }
    // Nunca passa da janela, nem pelo piso de leitura.
    Some((largura_janela - margem).clamp(80.min(largura_janela), largura_janela))
}
pub fn setinha_explicacao(aberta: bool) -> &'static str { if aberta { "\u{25bc}" } else { "\u{25b6}" } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn inteiro() {
        assert!(entrada_inteira_valida("", None));
        assert!(entrada_inteira_valida("123", Some(200)));
        assert!(!entrada_inteira_valida("yes", None));
        assert!(!entrada_inteira_valida("201", Some(200)));
    }
    #[test] fn decimal() {
        assert!(entrada_decimal_valida("6,2"));
        assert!(entrada_decimal_valida(",5"));
        assert!(!entrada_decimal_valida("1,2,3"));
        assert!(!entrada_decimal_valida("-1"));
    }
    #[test] fn texto() {
        assert!(entrada_texto_valida("Perfil ção"));
        assert!(!entrada_texto_valida("a\tb"));
        assert!(!entrada_texto_valida("Estudo\u{202e}odutsE"), "controle de direção não entra");
        assert!(!entrada_texto_valida("a\u{200b}b"));
        assert!(nome_perfil_valido("Battlefield + WhatsApp"));
        assert!(!nome_perfil_valido(&"a".repeat(81)));
        assert!(!nome_perfil_valido("  "));
    }
}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn decimal_invisiveis_nome_e_largura() {
        assert!(!entrada_decimal_valida(","));
        assert!(!entrada_decimal_valida("."));
        assert!(entrada_decimal_valida("1,5"));
        for invisivel in ['\u{2060}', '\u{00ad}', '\u{fe0f}', '\u{e0100}'] {
            assert!(
                !entrada_texto_valida(&format!("a{invisivel}b")),
                "{invisivel:?}"
            );
        }
        assert!(!nome_perfil_valido("a/b"));
        assert!(!nome_perfil_valido("a\\b"));
        assert!(!nome_perfil_valido("a:b"));
        assert!(nome_perfil_valido("Meu perfil"));
        assert_eq!(largura_texto_reativo(240, 200), Some(80));
        assert_eq!(largura_texto_reativo(240, 300), None);
        assert!(largura_texto_reativo(300, 10).unwrap() <= 300);
    }
}
