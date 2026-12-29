use std::collections::BTreeMap;
pub const NOME_PERFIL_LIMITE_FOCO: usize = 36;
pub const NOME_PERFIL_LIMITE_PRIORIDADE: usize = 27;
pub const NOME_PERFIL_LIMITE_VINCULO: usize = 30;
pub const NOME_PERFIL_LIMITE_MENSAGEM: usize = 60;

fn trecho_e_palavra(trecho: &str) -> bool {
    let letras = trecho.chars().filter(|c| c.is_alphabetic()).count();
    let digitos = trecho.chars().filter(|c| c.is_ascii_digit()).count();
    letras >= 2 || digitos >= 2
}
fn sufixo(quantidade: usize) -> String {
    if quantidade == 0 { " \u{2026}".to_string() } else { format!(" +{quantidade}") }
}
fn cortar_chars(s: &str, n: usize) -> String { s.chars().take(n).collect() }
fn len_chars(s: &str) -> usize { s.chars().count() }

/// Nome para mostrar: inicio que cabe + " +N" (palavras de verdade
/// fora de vista). Nunca passa do limite, em caracteres.
pub fn nome_exibicao(nome: &str, limite: usize) -> String {
    if len_chars(nome) <= limite { return nome.to_string(); }
    // trechos separados por espaco, com fim em caracteres
    let mut trechos: Vec<(usize, &str)> = Vec::new(); // (fim_char, texto)
    let mut char_idx = 0usize;
    let mut inicio: Option<(usize, usize)> = None; // (byte, char)
    for (byte, c) in nome.char_indices() {
        if c.is_whitespace() {
            if let Some((b0, _)) = inicio.take() {
                trechos.push((char_idx, &nome[b0..byte]));
            }
        } else if inicio.is_none() {
            inicio = Some((byte, char_idx));
        }
        char_idx += 1;
    }
    if let Some((b0, _)) = inicio { trechos.push((char_idx, &nome[b0..])); }
    if trechos.is_empty() { return cortar_chars(nome, limite); }
    let e_palavra: Vec<bool> = trechos.iter().map(|(_, t)| trecho_e_palavra(t)).collect();
    let total: usize = e_palavra.iter().filter(|b| **b).count();
    let mut ocultas_depois = Vec::new();
    let mut restantes = total;
    for p in &e_palavra {
        if *p { restantes -= 1; }
        ocultas_depois.push(restantes);
    }
    for mostrados in (1..trechos.len()).rev() {
        if !e_palavra[mostrados - 1] { continue; }
        let inicio_txt = cortar_chars(nome, trechos[mostrados - 1].0);
        let exibido = format!("{}{}", inicio_txt, sufixo(ocultas_depois[mostrados - 1]));
        if len_chars(&exibido) <= limite { return exibido; }
    }
    let suf = sufixo(total);
    let inicio_txt = cortar_chars(nome, limite.saturating_sub(len_chars(&suf)).max(1));
    format!("{}{}", inicio_txt.trim_end(), suf)
}

/// {texto exibido: nome completo}; cortado igual ganha " (2)".
pub fn mapa_exibicao(nomes: &[String], limite: usize) -> BTreeMap<String, String> {
    let mut mapa: BTreeMap<String, String> = BTreeMap::new();
    for nome in nomes {
        let exibido = nome_exibicao(nome, limite);
        if !mapa.contains_key(&exibido) { mapa.insert(exibido, nome.clone()); continue; }
        let mut numero = 2;
        loop {
            let marca = format!(" ({numero})");
            // sufixo do corte fica; inicio encolhe
            let (inicio, suf) = separar_sufixo(&exibido);
            let candidato = if !suf.is_empty() {
                let corte = limite.saturating_sub(len_chars(&suf) + len_chars(&marca)).max(1);
                format!("{}{}{}", cortar_chars(&inicio, corte).trim_end(), suf, marca)
            } else {
                format!("{}{}", cortar_chars(&exibido, limite.saturating_sub(len_chars(&marca))).trim_end(), marca)
            };
            if !mapa.contains_key(&candidato) { mapa.insert(candidato, nome.clone()); break; }
            numero += 1;
        }
    }
    mapa
}
fn separar_sufixo(s: &str) -> (String, String) {
    if let Some(pos) = s.rfind(" +") {
        let resto = &s[pos + 2..];
        if !resto.is_empty() && resto.bytes().all(|b| b.is_ascii_digit()) {
            return (s[..pos].to_string(), s[pos..].to_string());
        }
    }
    if let Some(stripped) = s.strip_suffix(" \u{2026}") {
        return (stripped.to_string(), " \u{2026}".to_string());
    }
    (s.to_string(), String::new())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn curto_inteiro() { assert_eq!(nome_exibicao("Estudo", 36), "Estudo"); }
    #[test] fn longo_com_mais_n() {
        let nome = "Discord + Battlefield + WhatsApp + Chrome + Steam + Spotify";
        let e = nome_exibicao(nome, 36);
        assert!(e.chars().count() <= 36, "{e}");
        assert!(e.contains(" +"), "{e}");
    }
    #[test] fn so_sinais_ocultos_sem_mais_zero() {
        let e = nome_exibicao("Discord + + + + + + + + + + + + + + + +", 20);
        assert!(!e.contains("+0"), "{e}");
    }
    #[test] fn mapa_desempata() {
        let nomes = vec!["Discord + Battlefield + WhatsApp + Chrome".to_string(),
                         "Discord + Battlefield + WhatsApp + Spotify".to_string()];
        let m = mapa_exibicao(&nomes, 30);
        assert_eq!(m.len(), 2);
    }
}
