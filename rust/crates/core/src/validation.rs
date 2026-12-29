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
    for c in texto.chars() {
        if c.is_ascii_digit() { continue; }
        if c == ',' || c == '.' { separadores += 1; if separadores > 1 { return false; } continue; }
        return false;
    }
    true
}
pub fn entrada_texto_valida(texto: &str) -> bool {
    texto.chars().all(|c| (c as u32) >= 32 && (c as u32) != 127)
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
    if largura_janela < 240 || margem < 0 { return None; }
    Some((largura_janela - margem).max(80))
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
    }
}
