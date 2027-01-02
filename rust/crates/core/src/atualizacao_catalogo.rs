//! Atualização do catálogo de jogos (desenho aprovado em
//! 2026-12-31): permissão uma vez só, lote semanal no máximo, nunca
//! durante foco/jogo, para na hora se ativar foco/jogo (só entra
//! inteiro e conferido), incremental nunca recria do zero (completo
//! só na primeira vez), falha retenta com espera crescente e na
//! próxima abertura, silêncio para a pessoa, cache antigo sempre
//! valendo. Lógica pura; rede e disco ficam no app.

pub const SEMANA_SEG: i64 = 7 * 24 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisaoAtualizacao {
    /// Sem permissão: perguntar uma vez (só quando não há foco/jogo).
    PerguntarPermissao,
    /// Pode baixar agora.
    Baixar,
    /// Não é hora / bloqueado: silêncio, cache antigo vale.
    Esperar,
}

#[derive(Debug, Clone, Default)]
pub struct EstadoAtualizacao {
    /// None = nunca perguntou; Some(true/false) = resposta guardada.
    pub permissao: Option<bool>,
    pub ultima_checagem_epoch: i64,
    pub falhas_seguidas: u32,
    pub proxima_tentativa_epoch: i64,
    pub tem_cache: bool,
}

/// Espera crescente entre tentativas que falharam: 1h, 6h, 1 dia,
/// depois semanal. Nunca martela o servidor.
pub fn espera_apos_falha(falhas_seguidas: u32) -> i64 {
    match falhas_seguidas {
        0 => 0,
        1 => 3600,
        2 => 6 * 3600,
        3 => 24 * 3600,
        _ => SEMANA_SEG,
    }
}

pub fn decidir(
    estado: &EstadoAtualizacao,
    agora_epoch: i64,
    foco_ativo: bool,
    jogo_rodando: bool,
) -> DecisaoAtualizacao {
    if foco_ativo || jogo_rodando {
        return DecisaoAtualizacao::Esperar;
    }
    match estado.permissao {
        None => DecisaoAtualizacao::PerguntarPermissao,
        Some(false) => DecisaoAtualizacao::Esperar,
        Some(true) => {
            // Relógio que voltou (ou estado gravado com data
            // impossível no futuro) não pode travar a atualização
            // para sempre: data mais de um dia à frente do relógio
            // é tratada como vencida, não como espera eterna.
            let futuro_impossivel = |epoch: i64| epoch > agora_epoch.saturating_add(24 * 3600);
            if agora_epoch < estado.proxima_tentativa_epoch
                && !futuro_impossivel(estado.proxima_tentativa_epoch)
            {
                return DecisaoAtualizacao::Esperar;
            }
            // Lote semanal no máximo. Última checagem recente
            // segura mesmo sem cache (senão, sem arquivo, baixava
            // de novo a cada abertura); nunca checou (0) é já.
            if estado.ultima_checagem_epoch > 0
                && !futuro_impossivel(estado.ultima_checagem_epoch)
                && agora_epoch.saturating_sub(estado.ultima_checagem_epoch) < SEMANA_SEG
            {
                return DecisaoAtualizacao::Esperar;
            }
            let _ = estado.tem_cache;
            DecisaoAtualizacao::Baixar
        }
    }
}

/// Durante o download: foco ou jogo ativou, para na hora. O parcial
/// nunca entra; o cache antigo continua valendo inteiro.
pub fn deve_parar_download(foco_ativo: bool, jogo_rodando: bool) -> bool {
    foco_ativo || jogo_rodando
}

/// Resultado de uma tentativa, para gravar no config: falha soma
/// e empurra a proxima tentativa (espera crescente); sucesso zera.
pub fn apos_falha(falhas_seguidas: u32, agora_epoch: i64) -> (u32, i64) {
    let falhas = falhas_seguidas.saturating_add(1);
    (falhas, agora_epoch.saturating_add(espera_apos_falha(falhas)))
}
pub fn apos_sucesso() -> (u32, i64) { (0, 0) }

/// Aplica um lote incremental sobre o catálogo atual. Formato do
/// lote: linhas `+appid<TAB>nome<TAB>exes` (entra/atualiza) e
/// `-appid` (sai). Devolve o texto novo completo, ou None se o lote
/// estiver quebrado (nada entra pela metade).
pub fn aplicar_incremental(atual: &str, lote: &str) -> Option<String> {
    // Índice por chave e por appid: o catálogo real tem 151 mil
    // linhas e busca linear por linha era quadrática (G5). A ordem
    // do arquivo é preservada com buracos (None) onde algo saiu ou
    // foi renomeado, sem deslocar o resto.
    use std::collections::HashMap;
    let mut cabecalho = String::new();
    let mut linhas: Vec<Option<((u32, String), String)>> = Vec::new();
    let mut por_chave: HashMap<(u32, String), usize> = HashMap::new();
    let mut por_appid: HashMap<u32, Vec<usize>> = HashMap::new();
    let mut primeira = true;
    for linha in atual.lines() {
        let linha = linha.trim_end_matches('\r');
        let era_primeira = primeira;
        primeira = false;
        if linha.starts_with('#') {
            // Cabeçalho só na primeira linha, mesma régua do
            // parser: assinatura + formato=1 exato (formato=10
            // não passa por conter "formato=1").
            if !era_primeira || !cabecalho_valido(linha) {
                return None;
            }
            cabecalho = linha.to_string();
            continue;
        }
        if linha.trim().is_empty() {
            if era_primeira {
                return None;
            }
            continue;
        }
        if era_primeira {
            return None;
        }
        // Linha do cache que não reconhece aborta o lote: pular
        // em silêncio (nome maior que o limite, exe torto)
        // apagaria jogo do catálogo sem ninguém ver. O cache
        // antigo continua valendo inteiro.
        let Some(chave) = chave_linha(linha) else {
            return None;
        };
        if !exes_validos(linha) {
            return None;
        }
        if let Some(&posicao) = por_chave.get(&chave) {
            if let Some(existente) = &mut linhas[posicao] {
                existente.1 = linha.to_string();
            }
        } else {
            let posicao = linhas.len();
            por_chave.insert(chave.clone(), posicao);
            if chave.0 > 0 {
                por_appid.entry(chave.0).or_default().push(posicao);
            }
            linhas.push(Some((chave, linha.to_string())));
        }
    }
    if cabecalho.is_empty() {
        return None;
    }
    let mut operacoes = 0usize;
    for linha in lote.lines() {
        let linha = linha.trim_end_matches('\r');
        if linha.is_empty() || linha.starts_with('#') {
            continue;
        }
        operacoes += 1;
        if operacoes > 100_000 {
            return None;
        }
        if let Some(resto) = linha.strip_prefix('+') {
            let (appid, nome) = chave_linha(resto)?;
            // Linha de entrada completa: appid, nome e executáveis
            // válidos. Sem executável ela entraria no arquivo e
            // sumiria na leitura, em silêncio.
            if !exes_validos(resto) {
                return None;
            }
            if appid > 0 {
                // Renomear: appid é a identidade do jogo na Steam;
                // linha velha com o mesmo appid e outro nome sai,
                // sem deixar duplicado fantasma. A nova entra na
                // posição da primeira velha, para a ordem dos
                // candidatos não mudar.
                if let Some(posicoes) = por_appid.remove(&appid) {
                    let primeira = posicoes[0];
                    for posicao in &posicoes {
                        if let Some((chave_velha, _)) = linhas[*posicao].take() {
                            por_chave.remove(&chave_velha);
                        }
                    }
                    let chave = (appid, nome);
                    por_chave.insert(chave.clone(), primeira);
                    por_appid.insert(appid, vec![primeira]);
                    linhas[primeira] = Some((chave, resto.to_string()));
                    continue;
                }
            }
            let chave = (appid, nome);
            if let Some(&posicao) = por_chave.get(&chave) {
                if let Some(existente) = &mut linhas[posicao] {
                    existente.1 = resto.to_string();
                }
            } else {
                let posicao = linhas.len();
                por_chave.insert(chave.clone(), posicao);
                if appid > 0 {
                    por_appid.entry(appid).or_default().push(posicao);
                }
                linhas.push(Some((chave, resto.to_string())));
            }
        } else if let Some(resto) = linha.strip_prefix('-') {
            let appid: u32 = resto.trim().parse().ok()?;
            // `-0` apagaria todos os jogos EA (appid 0 é vários):
            // lote quebrado, nada entra, cache antigo vale.
            if appid == 0 {
                return None;
            }
            if let Some(posicoes) = por_appid.remove(&appid) {
                for posicao in posicoes {
                    if let Some((chave_velha, _)) = linhas[posicao].take() {
                        por_chave.remove(&chave_velha);
                    }
                }
            }
        } else {
            return None;
        }
    }
    if operacoes == 0 {
        return None;
    }
    let restantes: Vec<&String> = linhas
        .iter()
        .filter_map(|l| l.as_ref().map(|(_, texto)| texto))
        .collect();
    if restantes.is_empty() {
        return None;
    }
    // Cabeçalho com a contagem nova: contagem velha faria o parser
    // recusar o arquivo como cache corrompido.
    let mut saida = String::new();
    saida.push_str(&cabecalho_com_contagem(&cabecalho, restantes.len()));
    saida.push('\n');
    for linha in restantes {
        saida.push_str(linha);
        saida.push('\n');
    }
    Some(saida)
}

fn cabecalho_com_contagem(cabecalho: &str, jogos: usize) -> String {
    let mut partes: Vec<String> = Vec::new();
    let mut tem_contagem = false;
    for parte in cabecalho.split_whitespace() {
        if parte.starts_with("jogos=") {
            partes.push(format!("jogos={jogos}"));
            tem_contagem = true;
        } else {
            partes.push(parte.to_string());
        }
    }
    if !tem_contagem {
        partes.push(format!("jogos={jogos}"));
    }
    partes.join(" ")
}

/// Mesma régua do parser do catálogo para o cabeçalho.
fn cabecalho_valido(linha: &str) -> bool {
    let Some(cabecalho) = linha.strip_prefix('#') else {
        return false;
    };
    let mut assinatura = false;
    let mut formato = false;
    for parte in cabecalho.split_whitespace() {
        if parte == "modo-foco-catalogo-jogos" {
            assinatura = true;
        } else if let Some(v) = parte.strip_prefix("formato=") {
            if formato || v != "1" {
                return false;
            }
            formato = true;
        } else if let Some(v) = parte.strip_prefix("jogos=") {
            if v.parse::<usize>().is_err() {
                return false;
            }
        }
    }
    assinatura && formato
}
fn exes_validos(linha: &str) -> bool {
    let mut campos = linha.splitn(3, '\t');
    let _ = campos.next();
    let _ = campos.next();
    let Some(exes) = campos.next() else {
        return false;
    };
    !exes.trim().is_empty()
        && exes.split(',').all(|exe| {
            let exe = exe.trim().to_lowercase().replace("%2c", ",").replace("%25", "%");
            exe.len() > 4
                && exe.ends_with(".exe")
                && !exe.contains('/')
                && !exe.contains('\\')
                && !exe.contains(':')
        })
}
fn chave_linha(linha: &str) -> Option<(u32, String)> {
    let mut campos = linha.splitn(3, '\t');
    let appid: u32 = campos.next()?.trim().parse().ok()?;
    let nome = campos.next()?.trim().to_string();
    if nome.is_empty() || nome.chars().count() > 200 {
        return None;
    }
    Some((appid, nome))
}

/// SHA-256 puro, para conferir integridade do catálogo baixado sem
/// dependência nova no executável.
pub fn sha256_hex(dados: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1,
        0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
        0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
        0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147,
        0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
        0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
        0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c,
        0x1f83d9ab, 0x5be0cd19,
    ];
    // Sem copiar a mensagem inteira: processa os blocos do
    // próprio dado e monta só o bloco final com o preenchimento.
    let bits = (dados.len() as u64).saturating_mul(8);
    let blocos_cheios = dados.len() / 64;
    let resto = &dados[blocos_cheios * 64..];
    let mut cauda = resto.to_vec();
    cauda.push(0x80);
    while cauda.len() % 64 != 56 {
        cauda.push(0);
    }
    cauda.extend_from_slice(&bits.to_be_bytes());
    for bloco in dados[..blocos_cheios * 64]
        .chunks_exact(64)
        .chain(cauda.chunks_exact(64))
    {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                bloco[i * 4],
                bloco[i * 4 + 1],
                bloco[i * 4 + 2],
                bloco[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permissao_semanal_e_foco_bloqueia() {
        let mut estado = EstadoAtualizacao::default();
        assert_eq!(decidir(&estado, 1000, false, false), DecisaoAtualizacao::PerguntarPermissao);
        assert_eq!(decidir(&estado, 1000, true, false), DecisaoAtualizacao::Esperar);
        estado.permissao = Some(true);
        assert_eq!(decidir(&estado, 1000, false, false), DecisaoAtualizacao::Baixar);
        estado.tem_cache = true;
        estado.ultima_checagem_epoch = 1000;
        assert_eq!(decidir(&estado, 1000 + 3600, false, false), DecisaoAtualizacao::Esperar);
        assert_eq!(
            decidir(&estado, 1000 + SEMANA_SEG, false, false),
            DecisaoAtualizacao::Baixar
        );
        assert_eq!(
            decidir(&estado, 1000 + SEMANA_SEG, false, true),
            DecisaoAtualizacao::Esperar
        );
        estado.permissao = Some(false);
        assert_eq!(
            decidir(&estado, 1000 + SEMANA_SEG, false, false),
            DecisaoAtualizacao::Esperar
        );
    }

    #[test]
    fn incremental_nao_recria_e_quebrado_nao_entra() {
        let atual = "# modo-foco-catalogo-jogos formato=1\n220\tHalf-Life 2\thl2.exe\n400\tPortal\thl2.exe\n";
        let lote = "+570\tDota 2\tdota2.exe\n-400\n";
        let novo = aplicar_incremental(atual, lote).unwrap();
        assert!(novo.contains("Dota 2") && !novo.contains("Portal"));
        assert!(novo.contains("Half-Life 2"));
        assert!(aplicar_incremental(atual, "lixo").is_none());
    }

    #[test]
    fn incremental_menos_zero_e_renomear() {
        let atual = "# modo-foco-catalogo-jogos formato=1\n0\tBattlefield 4\tbf4.exe\n0\tFIFA\tfifa.exe\n400\tPortal\thl2.exe\n620\tPortal 2\thl2.exe\n";
        // -0 não apaga os EA: lote recusado inteiro.
        assert!(aplicar_incremental(atual, "-0\n").is_none());
        // Renomear pelo appid não deixa a linha velha.
        let novo = aplicar_incremental(atual, "+400\tPortal Remaster\thl2.exe\n").unwrap();
        assert!(novo.contains("Portal Remaster"), "{novo}");
        assert!(!novo.lines().any(|l| l == "400\tPortal\thl2.exe"), "{novo}");
        // Ordem preservada: Portal (renomeado) continua antes do
        // Portal 2 na ordem dos candidatos do hl2.exe.
        let pos_remaster = novo.find("Portal Remaster").unwrap();
        let pos_portal2 = novo.find("Portal 2").unwrap();
        assert!(pos_remaster < pos_portal2, "{novo}");
        // EA (appid 0) atualiza pelo nome, sem apagar os outros.
        let novo = aplicar_incremental(atual, "+0\tBattlefield 4\tbf4.exe,bf4x86.exe\n").unwrap();
        assert!(novo.contains("FIFA") && novo.contains("bf4x86.exe"), "{novo}");
    }

    #[test]
    fn incremental_em_escala_e_lote_torto_recusado() {
        // G5: 30 mil linhas + lote de 5 mil não pode ser quadrático
        // (com busca linear seriam ~150 milhões de comparações).
        let mut atual = String::from("# modo-foco-catalogo-jogos formato=1 jogos=30000\n");
        for i in 0..30_000u32 {
            atual.push_str(&format!("{}\tJogo {i}\tjogo{i}.exe\n", 1000 + i));
        }
        let mut lote = String::new();
        for i in 0..5_000u32 {
            lote.push_str(&format!("+{}\tJogo {i} Novo\tjogo{i}.exe\n", 1000 + i));
        }
        lote.push_str("-30999\n+999999\tEstreia\testreia.exe\n");
        let novo = aplicar_incremental(&atual, &lote).unwrap();
        assert!(novo.contains("jogos=30000"), "contagem do cabeçalho acompanha");
        assert!(novo.contains("Jogo 0 Novo") && novo.contains("Estreia"));
        assert!(!novo.contains("\tJogo 29999\t"), "removido sai");
        // Lote torto não entra pela metade.
        assert!(aplicar_incremental(&atual, "+5\tSem Exe\n").is_none());
        assert!(aplicar_incremental(&atual, "+5\tSem Exe\t\n").is_none());
        assert!(aplicar_incremental(&atual, "+5\tCaminho\tC:\\x.exe\n").is_none());
        assert!(aplicar_incremental(&atual, "").is_none(), "lote vazio não é sucesso");
        assert!(aplicar_incremental("1000\tJogo\tjogo.exe\n", "+5\tNovo\tnovo.exe\n").is_none(),
            "atual sem cabeçalho não é catálogo");
    }

    #[test]
    fn relogio_que_voltou_nao_trava_atualizacao() {
        let mut estado = EstadoAtualizacao {
            permissao: Some(true),
            tem_cache: true,
            ultima_checagem_epoch: 10_000_000,
            proxima_tentativa_epoch: 10_000_000,
            falhas_seguidas: 3,
        };
        // Relógio voltou para antes da última checagem gravada.
        assert_eq!(decidir(&estado, 1_000, false, false), DecisaoAtualizacao::Baixar);
        estado.ultima_checagem_epoch = 1_000;
        estado.proxima_tentativa_epoch = 1_000 + 3600;
        assert_eq!(decidir(&estado, 1_000, false, false), DecisaoAtualizacao::Esperar,
            "espera curta legítima continua valendo");
    }

    #[test]
    fn sha256_conhecido() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn incremental_cabecalho_e_linha_cache_rigorosos() {
        let lote = "+570\tDota 2\tdota2.exe\n";
        // formato=10 não passa por conter "formato=1".
        assert!(aplicar_incremental(
            "# modo-foco-catalogo-jogos formato=10\n400\tPortal\thl2.exe\n",
            lote
        )
        .is_none());
        // Cabeçalho no meio do cache aborta.
        assert!(aplicar_incremental(
            "# modo-foco-catalogo-jogos formato=1\n400\tPortal\thl2.exe\n# modo-foco-catalogo-jogos formato=1\n",
            lote
        )
        .is_none());
        // Linha de cache com nome maior que o limite aborta o
        // lote em vez de sumir em silêncio.
        let nome_longo = "x".repeat(201);
        let atual = format!(
            "# modo-foco-catalogo-jogos formato=1\n400\t{nome_longo}\thl2.exe\n"
        );
        assert!(aplicar_incremental(&atual, lote).is_none());
        // Sem assinatura também.
        assert!(aplicar_incremental("# formato=1\n400\tPortal\thl2.exe\n", lote).is_none());
    }
    #[test]
    fn decidir_sem_cache_ultima_checagem_segura() {
        let estado = EstadoAtualizacao {
            permissao: Some(true),
            ultima_checagem_epoch: 10_000,
            falhas_seguidas: 0,
            proxima_tentativa_epoch: 0,
            tem_cache: false,
        };
        assert_eq!(decidir(&estado, 10_360, false, false), DecisaoAtualizacao::Esperar);
        assert_eq!(
            decidir(&estado, 10_000 + SEMANA_SEG, false, false),
            DecisaoAtualizacao::Baixar
        );
        // Data futura impossível é vencida.
        let estado = EstadoAtualizacao {
            ultima_checagem_epoch: 10_000 + 2 * 24 * 3600,
            ..estado
        };
        assert_eq!(decidir(&estado, 10_000, false, false), DecisaoAtualizacao::Baixar);
    }
    #[test]
    fn sha256_sem_copia_blocos_e_cauda() {
        assert_eq!(
            sha256_hex(&vec![b'a'; 1000]),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
    }
}
