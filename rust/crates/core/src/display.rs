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
    if limite == 0 { return String::new(); }
    if len_chars(nome) <= limite { return nome.to_string(); }
    if limite < 4 {
        // Limite pequeno demais para sufixo: corta seco, nunca
        // devolve maior que o limite.
        return cortar_chars(nome, limite);
    }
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
    let inicio_txt = cortar_chars(nome, limite.saturating_sub(len_chars(&suf)));
    let exibido = format!("{}{}", inicio_txt.trim_end(), suf);
    if len_chars(&exibido) > limite {
        cortar_chars(&exibido, limite)
    } else {
        exibido
    }
}

/// {texto exibido: nome completo}; cortado igual ganha " (2)".
pub fn mapa_exibicao(nomes: &[String], limite: usize) -> BTreeMap<String, String> {
    let mut mapa: BTreeMap<String, String> = BTreeMap::new();
    for nome in nomes {
        let exibido = nome_exibicao(nome, limite);
        // Mesmo nome repetido também desempata com (2): são dois
        // itens na lista, não um só.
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
    #[test] fn memoria_com_virgula_e_casa_decimal() {
        assert_eq!(formatar_memoria(123 * 1024 * 1024 + 512 * 1024), "123,5 MB");
        assert_eq!(formatar_memoria(1536 * 1024 * 1024), "1,5 GB");
        assert_eq!(formatar_memoria(0), "0,0 MB");
    }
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

/// Memória como na coluna do Gerenciador: uma casa decimal com
/// vírgula, GB a partir de 1024 MB. MB inteiro escondia diferença
/// real entre cópias e o ponto decimal fugia do padrão da tela.
pub fn formatar_memoria(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    // 1023,96 MB arredonda para 1024,0: mostra 1,0 GB, igual à
    // régua de quem lê.
    if mb >= 1023.95 {
        format!("{} GB", format!("{:.1}", mb / 1024.0).replace('.', ","))
    } else {
        format!("{} MB", format!("{mb:.1}").replace('.', ","))
    }
}

/// Normaliza para a pesquisa: minúsculas e sem acento, para
/// "assetto" achar "Assetto Corsa" e "configuracao" achar
/// "Configuração". Mora no núcleo para o teste rodar fora do
/// Windows também (a página que usa é só-Windows).
pub fn normalizar_pesquisa(texto: &str) -> String {
    texto
        .trim()
        .to_lowercase()
        .chars()
        // Acento decomposto normaliza igual ao pré-composto.
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            outro => outro,
        })
        .collect()
}

/// Algum dos textos combina com a pesquisa (já normalizada)?
/// Etapa 14: quem chama inclui o caminho do executável, porque
/// "assetto" tem que achar ...\common\assettocorsa\acs.exe mesmo
/// quando o nome exibido ainda é genérico. Pesquisa vazia mostra
/// tudo.
pub fn pesquisa_combina<'a>(
    textos: impl IntoIterator<Item = &'a str>,
    pesquisa_normalizada: &str,
) -> bool {
    pesquisa_normalizada.is_empty()
        || textos
            .into_iter()
            .any(|texto| normalizar_pesquisa(texto).contains(pesquisa_normalizada))
}

#[cfg(test)]
mod tests_pesquisa {
    use super::*;

    #[test]
    fn pesquisa_assetto_acha_pelo_caminho() {
        // Nome ainda genérico: só o caminho tem "assetto".
        let textos = [
            "Jogo (acs.exe)",
            "acs.exe",
            "C:\\Program Files (x86)\\Steam\\steamapps\\common\\assettocorsa\\acs.exe",
        ];
        assert!(pesquisa_combina(textos, &normalizar_pesquisa("assetto")));
        assert!(pesquisa_combina(textos, &normalizar_pesquisa("acs")));
        assert!(!pesquisa_combina(textos, &normalizar_pesquisa("battlefield")));
        assert!(pesquisa_combina(textos, ""));
        // Nome identificado continua achando pelo nome, sem acento.
        assert!(pesquisa_combina(
            ["Assetto Corsa", "acs.exe", ""],
            &normalizar_pesquisa("assetto")
        ));
        assert!(pesquisa_combina(
            ["Configuração"],
            &normalizar_pesquisa("configuracao")
        ));
    }
}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn limite_pequeno_duplicado_memoria_e_acento() {
        for limite in [0usize, 1, 2, 3, 5] {
            assert!(
                nome_exibicao("Discord + Battlefield", limite).chars().count() <= limite,
                "limite {limite}"
            );
        }
        let nomes = vec!["Estudo".to_string(), "Estudo".to_string()];
        let mapa = mapa_exibicao(&nomes, 36);
        assert_eq!(mapa.len(), 2, "{mapa:?}");
        assert!(mapa.contains_key("Estudo (2)"));
        let bytes = (1023.96 * 1024.0 * 1024.0) as u64;
        assert_eq!(formatar_memoria(bytes), "1,0 GB");
        // Acento decomposto: a + marca combinante.
        assert_eq!(normalizar_pesquisa("Configurac\u{327}a\u{303}o"), "configuracao");
    }
}
