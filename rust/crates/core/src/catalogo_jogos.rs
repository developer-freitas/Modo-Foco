//! Catálogo externo de jogos (fora do executável) e identificação ao
//! vivo. Formato texto v1, uma linha por jogo:
//! `appid<TAB>nome<TAB>exe1,exe2` (basename minúsculo). Cabeçalho
//! começa com `# modo-foco-catalogo-jogos formato=1 ...`.
//!
//! Reconhecer não autoriza fechar: quem usa decide pela marcação
//! manual. Executável genérico (serve a vários jogos) desempata por
//! pasta de instalação, título da janela e jogo que a Steam declara
//! rodando, nessa ordem (decisão do Josué em 2026-12-30).
//!
//! Memória (etapa 12, medido em 2026-12-31 com o catálogo real de
//! 151.481 jogos / 137.623 executáveis): a forma antiga guardava o
//! nome de cada jogo clonado em dois HashMap (um por executável, com
//! uma Vec alocada por executável, outro por appid) e retinha
//! ~56 MB de RSS. Agora os nomes e os executáveis moram uma única
//! vez em duas arenas de texto contínuas e os índices são vetores
//! ordenados de inteiros consultados por busca binária: o catálogo
//! inteiro cabe em ~11 MB, sem mudar nenhuma regra de identificação.

/// Um jogo do catálogo: o nome é uma fatia da arena `nomes`.
#[derive(Debug, Clone, Copy)]
struct Jogo {
    appid: u32,
    nome_inicio: u32,
    nome_len: u32,
}

/// Um executável único: o texto é uma fatia da arena `exes_texto` e
/// os candidatos são `candidatos[primeiro..primeiro + qtd]`, índices
/// em `lista_jogos` na ordem em que aparecem no arquivo.
#[derive(Debug, Clone, Copy)]
struct Exe {
    inicio: u32,
    len: u32,
    primeiro: u32,
    qtd: u32,
}

#[derive(Debug, Default)]
pub struct CatalogoJogos {
    pub versao_formato: u32,
    pub jogos: usize,
    nomes: Box<str>,
    lista_jogos: Box<[Jogo]>,
    exes_texto: Box<str>,
    /// Ordenado pelo texto do executável, para busca binária.
    exes: Box<[Exe]>,
    candidatos: Box<[u32]>,
    /// (appid, índice do jogo), ordenado por appid; em appid
    /// repetido vale o primeiro do arquivo, como antes.
    por_appid: Box<[(u32, u32)]>,
}

impl CatalogoJogos {
    pub fn de_texto(texto: &str) -> Option<CatalogoJogos> {
        // Arquivo absurdo recusa inteiro em vez de truncar as
        // arenas u32 em silêncio.
        if !tamanho_aceitavel(texto.len()) {
            return None;
        }
        let texto = texto.strip_prefix('\u{feff}').unwrap_or(texto);
        let mut versao_formato = 0u32;
        let mut jogos_declarados: Option<usize> = None;
        let mut primeira_linha = true;
        let mut nomes = String::new();
        let mut lista_jogos: Vec<Jogo> = Vec::new();
        // Pares (executável, jogo) antes de agrupar: o texto do
        // executável vai para uma arena temporária (com repetidos)
        // para a construção não alocar uma String e uma Vec por
        // executável; depois ordena, agrupa e a temporária some.
        let mut exes_brutos = String::new();
        let mut pares: Vec<(u32, u32, u32)> = Vec::new(); // (inicio, len, jogo)
        for linha in texto.lines() {
            let linha = linha.trim_end_matches('\r');
            let era_primeira = primeira_linha;
            primeira_linha = false;
            if linha.is_empty() {
                // Linha vazia antes do cabeçalho: não é o formato
                // gerado, recusa em vez de adivinhar.
                if era_primeira {
                    return None;
                }
                continue;
            }
            if let Some(cabecalho) = linha.strip_prefix('#') {
                // Cabeçalho só vale na primeira linha, com a
                // assinatura do formato: cache corrompido com
                // cabeçalho no meio ou sem assinatura não envenena
                // a identificação; quem chama cai para a cópia boa.
                if !era_primeira {
                    continue;
                }
                let mut assinatura = false;
                for parte in cabecalho.split_whitespace() {
                    if parte == "modo-foco-catalogo-jogos" {
                        assinatura = true;
                    }
                    if let Some(v) = parte.strip_prefix("jogos=") {
                        // Contagem ilegível recusa: sem ela, cache
                        // truncado passava como inteiro.
                        if jogos_declarados.is_some() {
                            return None;
                        }
                        jogos_declarados = Some(v.parse::<usize>().ok()?);
                    }
                    if let Some(v) = parte.strip_prefix("formato=") {
                        // Formato desconhecido é recusado inteiro:
                        // interpretar formato futuro como v1
                        // identificaria errado em silêncio. Dois
                        // formatos no cabeçalho também recusam.
                        if versao_formato != 0 {
                            return None;
                        }
                        versao_formato = match v.parse::<u32>() {
                            Ok(1) => 1,
                            _ => return None,
                        };
                    }
                }
                if !assinatura {
                    return None;
                }
                continue;
            }
            if era_primeira {
                return None; // primeira linha tem que ser o cabeçalho
            }
            // Linha malformada é pulada, não derruba o catálogo
            // inteiro de 151 mil jogos por uma linha torta.
            let mut campos = linha.splitn(3, '\t');
            let Some(appid) = campos.next().and_then(|c| c.trim().parse::<u32>().ok())
            else {
                continue;
            };
            let Some(nome) = campos.next().map(|c| c.trim()) else {
                continue;
            };
            let exes = campos.next().unwrap_or("");
            if nome.is_empty() || nome.chars().count() > 200 || exes.is_empty() {
                continue;
            }
            let indice_jogo = lista_jogos.len() as u32;
            lista_jogos.push(Jogo {
                appid,
                nome_inicio: nomes.len() as u32,
                nome_len: nome.len() as u32,
            });
            nomes.push_str(nome);
            for exe in exes.split(',') {
                // Vírgula e % dentro do nome vêm codificados no
                // catálogo (%2c/%25) para não quebrar o separador.
                let exe = exe
                    .trim()
                    .to_lowercase()
                    .replace("%2c", ",")
                    .replace("%25", "%");
                // Só basename de verdade: caminho ou só ".exe"
                // não entra no índice.
                if exe.len() > 4
                    && exe.ends_with(".exe")
                    && !exe.contains('/')
                    && !exe.contains('\\')
                    && !exe.contains(':')
                {
                    pares.push((exes_brutos.len() as u32, exe.len() as u32, indice_jogo));
                    exes_brutos.push_str(&exe);
                }
            }
        }
        if versao_formato == 0 || lista_jogos.is_empty() {
            return None;
        }
        // Contagem declarada não confere: cache truncado/corrompido
        // com cabeçalho bom não vale como catálogo inteiro.
        if let Some(declarados) = jogos_declarados {
            if declarados != lista_jogos.len() {
                return None;
            }
        }
        let jogos = lista_jogos.len();

        // Agrupa os pares pelo texto do executável. Ordenação
        // estável: dentro do mesmo executável, os candidatos ficam
        // na ordem do arquivo, como na forma antiga.
        pares.sort_by(|a, b| {
            let ta = &exes_brutos[a.0 as usize..(a.0 + a.1) as usize];
            let tb = &exes_brutos[b.0 as usize..(b.0 + b.1) as usize];
            ta.cmp(tb)
        });
        let mut exes_texto = String::new();
        let mut exes: Vec<Exe> = Vec::new();
        let mut candidatos: Vec<u32> = Vec::with_capacity(pares.len());
        // Executável repetido na linha do mesmo jogo não vira
        // genérico: candidato repetido do mesmo jogo entra uma vez.
        let mut jogos_do_exe_atual: std::collections::HashSet<u32> =
            std::collections::HashSet::new();
        for (inicio, len, jogo) in pares {
            let texto_exe = &exes_brutos[inicio as usize..(inicio + len) as usize];
            let mesmo = exes.last().is_some_and(|ultimo: &Exe| {
                &exes_texto[ultimo.inicio as usize..(ultimo.inicio + ultimo.len) as usize]
                    == texto_exe
            });
            if mesmo {
                if !jogos_do_exe_atual.insert(jogo) {
                    continue;
                }
                exes.last_mut().unwrap().qtd += 1;
            } else {
                jogos_do_exe_atual.clear();
                jogos_do_exe_atual.insert(jogo);
                exes.push(Exe {
                    inicio: exes_texto.len() as u32,
                    len,
                    primeiro: candidatos.len() as u32,
                    qtd: 1,
                });
                exes_texto.push_str(texto_exe);
            }
            candidatos.push(jogo);
        }
        drop(exes_brutos);

        // Índice por appid: ordenação estável + primeiro vence.
        let mut por_appid: Vec<(u32, u32)> = lista_jogos
            .iter()
            .enumerate()
            .filter(|(_, jogo)| jogo.appid > 0)
            .map(|(indice, jogo)| (jogo.appid, indice as u32))
            .collect();
        por_appid.sort_by_key(|(appid, _)| *appid);
        por_appid.dedup_by_key(|(appid, _)| *appid);

        // Sem folga: o que fica residente é só o dado, não a
        // capacidade que a construção usou no caminho.
        nomes.shrink_to_fit();
        lista_jogos.shrink_to_fit();
        exes_texto.shrink_to_fit();
        exes.shrink_to_fit();
        candidatos.shrink_to_fit();
        por_appid.shrink_to_fit();
        Some(CatalogoJogos {
            versao_formato,
            jogos,
            nomes: nomes.into_boxed_str(),
            lista_jogos: lista_jogos.into_boxed_slice(),
            exes_texto: exes_texto.into_boxed_str(),
            exes: exes.into_boxed_slice(),
            candidatos: candidatos.into_boxed_slice(),
            por_appid: por_appid.into_boxed_slice(),
        })
    }

    pub fn executaveis_unicos(&self) -> usize {
        self.exes.len()
    }

    /// Bytes que o catálogo retém em memória (arenas + índices),
    /// para a medição de RAM ser número, não chute.
    pub fn bytes_em_memoria(&self) -> usize {
        self.nomes.len()
            + self.lista_jogos.len() * std::mem::size_of::<Jogo>()
            + self.exes_texto.len()
            + self.exes.len() * std::mem::size_of::<Exe>()
            + self.candidatos.len() * std::mem::size_of::<u32>()
            + self.por_appid.len() * std::mem::size_of::<(u32, u32)>()
    }

    fn nome(&self, jogo: &Jogo) -> &str {
        &self.nomes[jogo.nome_inicio as usize..(jogo.nome_inicio + jogo.nome_len) as usize]
    }

    pub fn nome_por_appid(&self, appid: u32) -> Option<&str> {
        let posicao = self
            .por_appid
            .binary_search_by_key(&appid, |(id, _)| *id)
            .ok()?;
        let jogo = &self.lista_jogos[self.por_appid[posicao].1 as usize];
        Some(self.nome(jogo))
    }

    /// Identifica o processo. `caminho` é o caminho completo do exe,
    /// `titulo_janela` o título da janela visível dele (se houver) e
    /// `steam_rodando` o nome do jogo que a Steam declara rodando.
    pub fn identificar(
        &self,
        exe_minusculo: &str,
        caminho: &str,
        titulo_janela: &str,
        steam_rodando: Option<&str>,
    ) -> Option<Identificacao> {
        self.identificar_com_appid_steam(
            exe_minusculo,
            caminho,
            titulo_janela,
            steam_rodando.map(|nome| (0, nome)),
        )
    }

    /// Igual a `identificar`, com o appid que a Steam declara
    /// rodando junto do nome: acha o jogo da Steam por busca binária
    /// em vez de varrer o catálogo inteiro pelo nome.
    ///
    /// Etapa 14 (2027-01-01), defeito do Assetto Corsa invisível:
    /// launcher + executável filho é padrão em muito jogo, e a
    /// colheita só via o launcher. Três correções na raiz:
    /// - Steam declarando um jogo + pasta ou título conferindo com
    ///   esse nome identifica o processo mesmo se o executável não
    ///   for candidato dele no catálogo;
    /// - genérico sem desempate, havendo título de janela de
    ///   verdade, é nomeado pelo título (selo de genérico fica),
    ///   em vez de "Jogo (exe)" esconder o nome da pesquisa;
    /// - sem sinal nenhum, continua genérico sem cravar qual jogo:
    ///   reconhecer nunca autoriza fechar sozinho.
    pub fn identificar_com_appid_steam(
        &self,
        exe_minusculo: &str,
        caminho: &str,
        titulo_janela: &str,
        steam_rodando: Option<(u32, &str)>,
    ) -> Option<Identificacao> {
        let candidatos: Vec<&Jogo> = match self.exes.binary_search_by(|exe| {
            self.exes_texto[exe.inicio as usize..(exe.inicio + exe.len) as usize]
                .cmp(exe_minusculo)
        }) {
            Ok(posicao) => {
                let exe = &self.exes[posicao];
                self.candidatos[exe.primeiro as usize..(exe.primeiro + exe.qtd) as usize]
                    .iter()
                    .map(|indice| &self.lista_jogos[*indice as usize])
                    .collect()
            }
            Err(_) => Vec::new(),
        };
        let pasta = pasta_de_instalacao(caminho);
        // Genérico: pasta de instalação primeiro.
        if candidatos.len() > 1 && !pasta.is_empty() {
            let mut achados: Vec<&Jogo> = candidatos
                .iter()
                .copied()
                .filter(|j| combina(&pasta, self.nome(j)))
                .collect();
            dedup_por_nome(self, &mut achados);
            if achados.len() == 1 {
                return Some(Identificacao {
                    nome: self.nome(achados[0]).to_string(),
                    appid: achados[0].appid,
                    fonte: FonteIdentificacao::Pasta,
                    generico: true,
                });
            }
            // Título da janela conferindo com a pasta: certeza.
            if !titulo_janela.is_empty() {
                if let Some(jogo) = achados
                    .iter()
                    .find(|j| combina(titulo_janela, self.nome(j)))
                {
                    return Some(Identificacao {
                        nome: self.nome(jogo).to_string(),
                        appid: jogo.appid,
                        fonte: FonteIdentificacao::PastaEJanela,
                        generico: true,
                    });
                }
            }
        }
        if candidatos.len() > 1 && !titulo_janela.is_empty() {
            let mut achados: Vec<&Jogo> = candidatos
                .iter()
                .copied()
                .filter(|j| combina(titulo_janela, self.nome(j)))
                .collect();
            dedup_por_nome(self, &mut achados);
            if achados.len() == 1 {
                return Some(Identificacao {
                    nome: self.nome(achados[0]).to_string(),
                    appid: achados[0].appid,
                    fonte: FonteIdentificacao::Janela,
                    generico: true,
                });
            }
        }
        // Pasta e título concordando entre si e discordando de
        // todos os candidatos e do jogo que a Steam declara:
        // contradição forte, a Steam não vence — é outra coisa
        // com o mesmo nome de executável, genérico pelo título.
        if !pasta.is_empty() && !titulo_janela.trim().is_empty() {
            let pasta_titulo_concordam =
                combina(&pasta, titulo_janela) || combina(titulo_janela, &pasta);
            let discorda_candidatos = !candidatos.is_empty()
                && candidatos
                    .iter()
                    .all(|j| !combina(&pasta, self.nome(j)) && !combina(titulo_janela, self.nome(j)));
            let discorda_steam = steam_rodando
                .map(|(_, rodando)| {
                    !combina(&pasta, rodando) && !combina(titulo_janela, rodando)
                })
                .unwrap_or(true);
            if pasta_titulo_concordam && discorda_candidatos && discorda_steam {
                return Some(Identificacao {
                    nome: titulo_janela.trim().to_string(),
                    appid: 0,
                    fonte: FonteIdentificacao::Generico,
                    generico: true,
                });
            }
        }
        // Steam declarando + pasta/título conferindo: identifica
        // mesmo fora dos candidatos do executável (filho que a
        // colheita não viu). Só o processo do próprio jogo tem
        // pasta ou título combinando com o nome declarado, então
        // vizinho rodando junto não é nomeado pelo jogo alheio.
        if let Some((appid_steam, rodando)) = steam_rodando {
            if let Some(jogo) = self.jogo_da_steam(appid_steam, rodando) {
                let nome = self.nome(jogo);
                let confere = (!pasta.is_empty() && combina(&pasta, nome))
                    || (!titulo_janela.is_empty() && combina(titulo_janela, nome));
                if confere {
                    return Some(Identificacao {
                        nome: nome.to_string(),
                        appid: jogo.appid,
                        fonte: FonteIdentificacao::Steam,
                        // Fora da lista do executável, o selo de
                        // genérico fica; candidato, é desempate comum.
                        generico: !candidatos.iter().any(|c| c.appid == jogo.appid && self.nome(c) == nome),
                    });
                }
            }
            if let Some(jogo) = candidatos.iter().find(|j| combina(rodando, self.nome(j))) {
                return Some(Identificacao {
                    nome: self.nome(jogo).to_string(),
                    appid: jogo.appid,
                    fonte: FonteIdentificacao::Steam,
                    // Candidato único desempate não é genérico;
                    // selo só quando o exe serve a vários jogos.
                    generico: candidatos.len() > 1,
                });
            }
        }
        if candidatos.len() == 1 {
            let nome_candidato = self.nome(candidatos[0]);
            // Candidato único contraditório não crava: pasta e
            // título concordando entre si e discordando do
            // candidato é prova de que é outra coisa com o mesmo
            // nome de executável.
            // Pasta de instalação com nome de verdade discordando
            // já é contradição, mesmo sem título: executável com o
            // mesmo nome na pasta de outro jogo não crava o
            // candidato. Pasta curta/genérica ("x") não contradiz.
            let pasta_significativa =
                normalizar(&pasta).len() >= 4 && !combina(&pasta, nome_candidato);
            let contraditorio = pasta_significativa
                && (titulo_janela.trim().is_empty()
                    || !combina(titulo_janela, nome_candidato));
            if !contraditorio {
                return Some(Identificacao {
                    nome: nome_candidato.to_string(),
                    appid: candidatos[0].appid,
                    fonte: FonteIdentificacao::Catalogo,
                    generico: false,
                });
            }
            let titulo = titulo_janela.trim();
            return Some(Identificacao {
                nome: if titulo.chars().count() >= 3 {
                    titulo.to_string()
                } else if pasta.chars().count() >= 3 {
                    pasta.clone()
                } else {
                    format!("Jogo ({})", exe_minusculo)
                },
                appid: 0,
                fonte: FonteIdentificacao::Generico,
                generico: true,
            });
        }
        if candidatos.is_empty() {
            return None;
        }
        // Genérico sem desempate: título de janela de verdade nomeia
        // (selo de genérico fica); sem título, reconhece como jogo
        // sem cravar qual.
        let titulo = titulo_janela.trim();
        Some(Identificacao {
            nome: if titulo.chars().count() >= 3 {
                titulo.to_string()
            } else {
                format!("Jogo ({})", exe_minusculo)
            },
            appid: 0,
            fonte: FonteIdentificacao::Generico,
            generico: true,
        })
    }

    /// Jogo que a Steam declara rodando: pelo appid quando ele vem
    /// junto (busca binária); só pelo nome, varre o catálogo
    /// comparando normalizado (caminho de teste/compatibilidade,
    /// o app sempre passa o appid).
    fn jogo_da_steam(&self, appid: u32, nome_steam: &str) -> Option<&Jogo> {
        if appid > 0 {
            if let Ok(posicao) =
                self.por_appid.binary_search_by_key(&appid, |(id, _)| *id)
            {
                let jogo = &self.lista_jogos[self.por_appid[posicao].1 as usize];
                // Appid com nome divergente do declarado não crava:
                // cai para a busca pelo nome declarado.
                if nome_steam.trim().is_empty() || combina(nome_steam, self.nome(jogo)) {
                    return Some(jogo);
                }
            }
            // Appid fora do catálogo: o nome declarado ainda
            // identifica, em vez de desistir.
        }
        self.lista_jogos
            .iter()
            .find(|jogo| combina(nome_steam, self.nome(jogo)))
    }
}

/// Dedup por nome em qualquer posição (não só consecutivos):
/// candidato repetido longe na lista não vira dois jogos.
fn dedup_por_nome(catalogo: &CatalogoJogos, achados: &mut Vec<&Jogo>) {
    let mut vistos: std::collections::HashSet<&str> = std::collections::HashSet::new();
    achados.retain(|j| vistos.insert(catalogo.nome(j)));
}
/// Teto do arquivo do catálogo: as arenas guardam posição em
/// u32; acima disso recusa em vez de truncar.
pub fn tamanho_aceitavel(bytes: usize) -> bool {
    bytes <= (u32::MAX as usize).saturating_sub(1024)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FonteIdentificacao {
    Catalogo,
    Pasta,
    PastaEJanela,
    Janela,
    Steam,
    Generico,
    InstaladoEa,
    AoVivo,
}

impl FonteIdentificacao {
    pub fn rotulo(&self) -> &'static str {
        match self {
            FonteIdentificacao::Catalogo => "catálogo de jogos",
            FonteIdentificacao::Pasta => "pasta de instalação",
            FonteIdentificacao::PastaEJanela => "pasta e janela conferem",
            FonteIdentificacao::Janela => "título da janela",
            FonteIdentificacao::Steam => "Steam declara rodando",
            FonteIdentificacao::Generico => "executável de jogo genérico",
            FonteIdentificacao::InstaladoEa => "jogo EA instalado",
            FonteIdentificacao::AoVivo => "identificado ao vivo",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Identificacao {
    pub nome: String,
    pub appid: u32,
    pub fonte: FonteIdentificacao,
    pub generico: bool,
}

/// Pasta que provavelmente nomeia o jogo: sobe pastas genéricas
/// (bin, win64, game...) até uma com nome de verdade.
pub fn pasta_de_instalacao(caminho: &str) -> String {
    const GENERICAS: &[&str] = &[
        "bin", "binaries", "win64", "win32", "x64", "x86", "game", "games",
        "steamapps", "common", "release", "shipping", "engine", "system",
        "downloads", "desktop", "documents", "documentos", "users",
        "appdata", "local", "roaming", "temp", "tmp", "program files",
        "program files (x86)", "programdata", "windows", "system32",
        "pictures", "music", "videos", "public", "onedrive", "steam",
        "epic games", "origin games", "gog games", "ubisoft", "jogos",
        "electronic arts", "riot games", "battle.net",
    ];
    let partes: Vec<&str> = caminho
        .split(['\\', '/'])
        .filter(|p| !p.is_empty())
        .collect();
    // Última parte é o exe; anda para trás pulando genéricas.
    for parte in partes.iter().rev().skip(1) {
        let minuscula = parte.to_lowercase();
        // Unidade (C:) não é pasta de instalação.
        if minuscula.len() == 2 && minuscula.ends_with(':') {
            continue;
        }
        if !GENERICAS.contains(&minuscula.as_str()) {
            return parte.to_string();
        }
    }
    String::new()
}

/// Normaliza para comparar nome de jogo com pasta/título: minúsculas,
/// sem acento comum, só letras e dígitos.
pub fn normalizar(texto: &str) -> String {
    let mut saida = String::new();
    for c in texto.chars() {
        // Acento decomposto (letra + marca combinante) normaliza
        // igual ao pré-composto.
        if ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'ñ' | 'Ñ' => 'n',
            outro => outro,
        };
        if c.is_alphanumeric() {
            saida.extend(c.to_lowercase());
        }
    }
    saida
}

/// `texto` (pasta/título) combina com o nome do jogo quando, já
/// normalizados, são iguais sem espaços ("assettocorsa" =
/// "Assetto Corsa") ou o nome inteiro aparece como sequência de
/// palavras do texto ("Portal 2" no título "Portal 2 - Steam").
/// Substring solta não combina: pasta "Portal 2" não é o jogo
/// "Portal", e pasta "Portal" não crava "Portal 2".
pub fn combina(texto: &str, nome_jogo: &str) -> bool {
    let a = normalizar(texto);
    let b = normalizar(nome_jogo);
    if a.len() < 3 || b.len() < 3 {
        return false;
    }
    if a == b {
        return true;
    }
    let palavras = |t: &str| -> Vec<String> {
        t.split(|c: char| !c.is_alphanumeric())
            .filter(|p| !p.is_empty())
            .map(normalizar)
            .filter(|p| !p.is_empty())
            .collect()
    };
    let texto_palavras = palavras(texto);
    let nome_palavras = palavras(nome_jogo);
    if nome_palavras.is_empty() || nome_palavras.len() > texto_palavras.len() {
        return false;
    }
    // Nome inteiro dentro do texto, cercado só de enchimento
    // ("Portal 2 - Steam"). Palavra de verdade fora do nome
    // ("Portal 2" para o jogo "Portal", "Assetto Corsa
    // Competizione" para "Assetto Corsa") é outro jogo.
    const ENCHIMENTO: &[&str] = &["steam", "launcher", "client", "game", "jogo"];
    texto_palavras
        .windows(nome_palavras.len())
        .enumerate()
        .any(|(inicio, janela)| {
            janela == nome_palavras.as_slice()
                && texto_palavras[..inicio]
                    .iter()
                    .chain(texto_palavras[inicio + nome_palavras.len()..].iter())
                    .all(|p| ENCHIMENTO.contains(&p.as_str()))
        })
}

/// Lê o `installerdata.xml` de um jogo EA instalado: título e
/// executável (`filePath`). Parser mínimo, sem dependência: o arquivo
/// é do EA App e os campos são estáveis.
pub fn ler_installerdata_ea(xml: &str) -> Option<(String, String)> {
    let titulo = campo_xml(xml, "gameTitle")
        .or_else(|| campo_xml(xml, "title"))?;
    let caminho = campo_xml(xml, "filePath")?;
    let exe = caminho
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if titulo.trim().is_empty() || !exe.ends_with(".exe") {
        return None;
    }
    Some((titulo.trim().to_string(), exe))
}

fn campo_xml(xml: &str, campo: &str) -> Option<String> {
    // <campo>valor</campo> ou <campo ...>valor</campo>, com a tag
    // exata: <gameTitleExtra> não é <gameTitle>.
    let abertura = format!("<{campo}");
    let mut busca = 0usize;
    loop {
        let inicio = xml[busca..].find(&abertura).map(|i| busca + i)?;
        let depois = &xml[inicio + abertura.len()..];
        let proximo = depois.chars().next()?;
        if proximo != '>' && !proximo.is_whitespace() {
            busca = inicio + abertura.len();
            continue;
        }
        let fecha_tag = depois.find('>')?;
        // Tag de fechamento automático não tem valor.
        if depois[..fecha_tag].trim_end().ends_with('/') {
            return None;
        }
        let resto = &depois[fecha_tag + 1..];
        let fechamento = format!("</{campo}>");
        let fim = resto.find(&fechamento)?;
        let valor = resto[..fim].trim();
        if valor.is_empty() || valor.contains('<') {
            return None;
        }
        return Some(decodificar_entidades_xml(valor));
    }
}
fn decodificar_entidades_xml(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(pos) = resto.find('&') {
        saida.push_str(&resto[..pos]);
        let depois = &resto[pos + 1..];
        let Some(fim) = depois.find(';').filter(|f| *f <= 10) else {
            saida.push('&');
            resto = depois;
            continue;
        };
        let entidade = &depois[..fim];
        let decodificado = match entidade {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entidade
                .strip_prefix("#x")
                .or_else(|| entidade.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| {
                    entidade.strip_prefix('#').and_then(|d| d.parse::<u32>().ok())
                })
                .and_then(char::from_u32),
        };
        match decodificado {
            Some(c) => {
                saida.push(c);
                resto = &depois[fim + 1..];
            }
            None => {
                saida.push('&');
                resto = depois;
            }
        }
    }
    saida.push_str(resto);
    saida
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalogo() -> CatalogoJogos {
        CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1 gerado=2026-12-31 jogos=4\n\
             220\tHalf-Life 2\thl2.exe\n\
             400\tPortal\thl2.exe\n\
             0\tBattlefield 4\tbf4.exe,bf4x86.exe\n\
             570\tDota 2\tdota2.exe\n",
        )
        .unwrap()
    }

    #[test]
    fn unico_reconhece_direto() {
        let c = catalogo();
        let id = c.identificar("dota2.exe", "C:\\Steam\\dota2.exe", "", None).unwrap();
        assert_eq!(id.nome, "Dota 2");
        assert!(!id.generico);
        assert!(c.identificar("nada.exe", "", "", None).is_none());
    }

    #[test]
    fn generico_desempata_pasta_janela_steam() {
        let c = catalogo();
        let id = c
            .identificar("hl2.exe", "C:\\Steam\\common\\Portal\\hl2.exe", "", None)
            .unwrap();
        assert_eq!(id.nome, "Portal");
        assert_eq!(id.fonte, FonteIdentificacao::Pasta);
        let id = c
            .identificar("hl2.exe", "D:\\jogos\\x\\hl2.exe", "Half-Life 2", None)
            .unwrap();
        assert_eq!(id.nome, "Half-Life 2");
        let id = c
            .identificar("hl2.exe", "D:\\jogos\\x\\hl2.exe", "", Some("Portal"))
            .unwrap();
        assert_eq!(id.nome, "Portal");
        assert_eq!(id.fonte, FonteIdentificacao::Steam);
        let id = c.identificar("hl2.exe", "", "", None).unwrap();
        assert!(id.generico && id.appid == 0);
    }

    #[test]
    fn compacto_preserva_regras_antigas() {
        // appid repetido: vale o primeiro; %2c/%25 no executável;
        // jogo sem executável válido conta e entra por appid.
        let c = CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1\n\
             10\tPrimeiro\tjogo%2clegal.exe\n\
             10\tSegundo\tjogo%2clegal.exe\n\
             20\tSem Exe Valido\tleia-me.txt\n\
             0\tCem Por Cento\t100%25.exe\n",
        )
        .unwrap();
        assert_eq!(c.jogos, 4);
        assert_eq!(c.executaveis_unicos(), 2);
        assert_eq!(c.nome_por_appid(10), Some("Primeiro"));
        assert_eq!(c.nome_por_appid(20), Some("Sem Exe Valido"));
        assert_eq!(c.nome_por_appid(999), None);
        // Genérico com os dois candidatos na ordem do arquivo:
        // desempate por janela acha o segundo.
        let id = c
            .identificar("jogo,legal.exe", "", "Segundo", None)
            .unwrap();
        assert_eq!(id.nome, "Segundo");
        let id = c.identificar("100%.exe", "", "", None).unwrap();
        assert_eq!(id.nome, "Cem Por Cento");
        assert!(c.bytes_em_memoria() > 0);
    }

    fn catalogo_assetto() -> CatalogoJogos {
        // Como o catálogo real depois da correção de executáveis
        // secundários: acs.exe serve ao Assetto e a outros jogos.
        CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1 gerado=2027-01-01 jogos=4\n\
             244210\tAssetto Corsa\tacs.exe,acs_x86.exe,assettocorsa.exe\n\
             368500\tAssassin's Creed Syndicate\tacs.exe\n\
             1018420\tuuu so smislom\tacs.exe\n\
             570\tDota 2\tdota2.exe\n",
        )
        .unwrap()
    }

    #[test]
    fn acs_na_pasta_assettocorsa_nomeia_assetto() {
        let c = catalogo_assetto();
        let id = c
            .identificar(
                "acs.exe",
                "C:\\Program Files (x86)\\Steam\\steamapps\\common\\assettocorsa\\acs.exe",
                "",
                None,
            )
            .unwrap();
        assert_eq!(id.nome, "Assetto Corsa");
        assert_eq!(id.appid, 244210);
        assert_eq!(id.fonte, FonteIdentificacao::Pasta);
        // O filho de 32 bits, único no catálogo, reconhece direto.
        let id = c
            .identificar("acs_x86.exe", "C:\\Steam\\common\\assettocorsa\\acs_x86.exe", "", None)
            .unwrap();
        assert_eq!(id.nome, "Assetto Corsa");
    }

    #[test]
    fn acs_sem_sinal_continua_generico() {
        let c = catalogo_assetto();
        let id = c.identificar("acs.exe", "D:\\x\\acs.exe", "", None).unwrap();
        assert_eq!(id.nome, "Jogo (acs.exe)");
        assert!(id.generico && id.appid == 0);
        assert_eq!(id.fonte, FonteIdentificacao::Generico);
    }

    #[test]
    fn acs_de_outro_jogo_nao_vira_assetto() {
        let c = catalogo_assetto();
        // Pasta e título do Syndicate: é Syndicate, mesmo com a
        // Steam declarando Assetto Corsa rodando ao lado.
        let id = c
            .identificar_com_appid_steam(
                "acs.exe",
                "C:\\Steam\\common\\Assassin's Creed Syndicate\\acs.exe",
                "Assassin's Creed Syndicate",
                Some((244210, "Assetto Corsa")),
            )
            .unwrap();
        assert_eq!(id.nome, "Assassin's Creed Syndicate");
        assert_eq!(id.appid, 368500);
    }

    #[test]
    fn titulo_nomeia_generico_sem_desempate() {
        let c = catalogo_assetto();
        // Título que não combina com nenhum candidato: nomeia pelo
        // título, selo de genérico fica, appid não é cravado.
        let id = c
            .identificar("acs.exe", "D:\\x\\acs.exe", "Corrida Maluca 2", None)
            .unwrap();
        assert_eq!(id.nome, "Corrida Maluca 2");
        assert!(id.generico && id.appid == 0);
        assert_eq!(id.fonte, FonteIdentificacao::Generico);
    }

    #[test]
    fn steam_e_pasta_identifica_fora_dos_candidatos() {
        // Catálogo sem a correção: acs.exe nem é candidato do
        // Assetto. Steam declarando + pasta conferindo nomeia.
        let c = CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1 jogos=3\n\
             244210\tAssetto Corsa\tassettocorsa.exe\n\
             368500\tAssassin's Creed Syndicate\tacs.exe\n\
             1018420\tuuu so smislom\tacs.exe\n",
        )
        .unwrap();
        let caminho = "C:\\Steam\\steamapps\\common\\assettocorsa\\acs.exe";
        let id = c
            .identificar_com_appid_steam("acs.exe", caminho, "", Some((244210, "Assetto Corsa")))
            .unwrap();
        assert_eq!(id.nome, "Assetto Corsa");
        assert_eq!(id.appid, 244210);
        assert_eq!(id.fonte, FonteIdentificacao::Steam);
        assert!(id.generico, "fora da lista do executável, selo fica");
        // Executável filho que o catálogo nem conhece: idem, pelo
        // título conferindo com o jogo declarado.
        let id = c
            .identificar_com_appid_steam(
                "filho-desconhecido.exe",
                "D:\\x\\filho-desconhecido.exe",
                "Assetto Corsa",
                Some((244210, "Assetto Corsa")),
            )
            .unwrap();
        assert_eq!(id.nome, "Assetto Corsa");
        // Vizinho sem pasta/título conferindo não é nomeado pelo
        // jogo que a Steam declara.
        assert!(c
            .identificar_com_appid_steam(
                "filho-desconhecido.exe",
                "D:\\outra\\filho-desconhecido.exe",
                "Outra Janela",
                Some((244210, "Assetto Corsa")),
            )
            .is_none());
        let id = c
            .identificar_com_appid_steam(
                "acs.exe",
                "D:\\x\\acs.exe",
                "",
                Some((244210, "Assetto Corsa")),
            )
            .unwrap();
        assert_eq!(id.nome, "Jogo (acs.exe)", "Steam sozinha, sem pasta/título, não crava");
    }

    #[test]
    fn linha_malformada_pula_e_formato_desconhecido_recusa() {
        let c = CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1\n\
             linha torta sem tab\n\
             abc\tNome\tjogo.exe\n\
             570\tDota 2\tdota2.exe\n\
             999\n\
             400\tPortal\thl2.exe\n",
        )
        .unwrap();
        assert_eq!(c.jogos, 2);
        assert_eq!(c.identificar("dota2.exe", "", "", None).unwrap().nome, "Dota 2");
        assert!(CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=999\n570\tDota 2\tdota2.exe\n"
        )
        .is_none());
        assert!(CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=abc\n570\tDota 2\tdota2.exe\n"
        )
        .is_none());
        assert!(CatalogoJogos::de_texto("570\tDota 2\tdota2.exe\n").is_none());
    }

    #[test]
    fn exe_duplicado_no_mesmo_jogo_nao_vira_generico() {
        let c = CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1\n\
             570\tDota 2\tdota2.exe,dota2.exe\n",
        )
        .unwrap();
        let id = c.identificar("dota2.exe", "", "", None).unwrap();
        assert_eq!(id.nome, "Dota 2");
        assert!(!id.generico);
    }

    #[test]
    fn desempate_nao_confunde_sequencia() {
        let c = CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1\n\
             400\tPortal\thl2.exe\n\
             620\tPortal 2\thl2.exe\n",
        )
        .unwrap();
        let id = c
            .identificar("hl2.exe", "C:\\Steam\\common\\Portal 2\\hl2.exe", "", None)
            .unwrap();
        assert_eq!(id.nome, "Portal 2");
        let id = c
            .identificar("hl2.exe", "C:\\Steam\\common\\Portal\\hl2.exe", "", None)
            .unwrap();
        assert_eq!(id.nome, "Portal");
        assert!(!combina("Portal 2", "Portal"));
        assert!(!combina("Portal", "Portal 2"));
        assert!(combina("assettocorsa", "Assetto Corsa"));
        assert!(combina("Portal 2 - Steam", "Portal 2"));
    }

    #[test]
    fn candidato_unico_contraditorio_nao_crava() {
        let c = catalogo();
        // dota2.exe na pasta e com título de outro jogo: não crava
        // Dota 2, fica genérico nomeado pelo título.
        let id = c
            .identificar("dota2.exe", "C:\\Steam\\common\\Portal 2\\dota2.exe", "Portal 2", None)
            .unwrap();
        assert!(id.generico && id.appid == 0, "{id:?}");
        assert_eq!(id.nome, "Portal 2");
        // Sem contradição forte, candidato único reconhece direto.
        let id = c
            .identificar("dota2.exe", "D:\\jogos\\x\\dota2.exe", "Janela qualquer", None)
            .unwrap();
        assert_eq!(id.nome, "Dota 2");
        assert!(!id.generico);
    }

    #[test]
    fn installerdata_ea() {
        let xml = "<game><gameTitle>Battlefield 4</gameTitle>\
                   <executable><filePath>[HKEY_LOCAL_MACHINE\\SOFTWARE\\EA]\\bf4.exe</filePath></executable></game>";
        let (titulo, exe) = ler_installerdata_ea(xml).unwrap();
        assert_eq!(titulo, "Battlefield 4");
        assert_eq!(exe, "bf4.exe");
        assert!(ler_installerdata_ea("<x/>").is_none());
    }
    #[test]
    fn cache_corrompido_com_cabecalho_nao_envenena() {
        // Cabeçalho declara 151 mil, arquivo tem 1 linha: truncado.
        assert!(CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1 jogos=151481\n570\tDota 2\tdota2.exe\n"
        )
        .is_none());
        // Cabeçalho fora da primeira linha não vale.
        assert!(CatalogoJogos::de_texto(
            "570\tDota 2\tdota2.exe\n# modo-foco-catalogo-jogos formato=1\n"
        )
        .is_none());
        // Contagem conferindo entra.
        assert!(CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1 jogos=1\n570\tDota 2\tdota2.exe\n"
        )
        .is_some());
    }

    #[test]
    fn contradicao_parcial_de_pasta_nao_crava() {
        let c = catalogo();
        // Pasta de outro jogo, sem título: não crava Dota 2.
        let id = c
            .identificar("dota2.exe", "C:\\Steam\\common\\Portal 2\\dota2.exe", "", None)
            .unwrap();
        assert!(id.generico && id.appid == 0, "{id:?}");
        assert_eq!(id.nome, "Portal 2");
        // Pasta genérica de usuário não contradiz nem nomeia.
        let id = c
            .identificar("dota2.exe", "C:\\Users\\x\\Downloads\\dota2.exe", "", None)
            .unwrap();
        assert_eq!(id.nome, "Dota 2");
    }

}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn steam_nao_vence_contradicao_pasta_titulo() {
        let c = CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1 jogos=2\n\
             244210\tAssetto Corsa\tacs.exe\n\
             368500\tAssassin's Creed Syndicate\tacs.exe\n",
        )
        .unwrap();
        // Pasta e título concordam entre si (outro jogo) e
        // discordam da Steam e dos candidatos.
        let id = c
            .identificar_com_appid_steam(
                "acs.exe",
                "C:\\Steam\\common\\Corrida Maluca\\acs.exe",
                "Corrida Maluca",
                Some((244210, "Assetto Corsa")),
            )
            .unwrap();
        assert!(id.generico && id.appid == 0, "{id:?}");
        assert_eq!(id.nome, "Corrida Maluca");
    }
    #[test]
    fn dedup_nao_consecutivo_e_appid_fallback() {
        let c = CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1 jogos=3\n\
             400\tPortal\thl2.exe\n\
             220\tHalf-Life 2\thl2.exe\n\
             401\tPortal\thl2.exe\n",
        )
        .unwrap();
        let id = c.identificar("hl2.exe", "D:\\x\\hl2.exe", "Portal", None).unwrap();
        assert_eq!(id.nome, "Portal");
        assert_eq!(id.appid, 400);
        // Appid fora do catálogo: nome declarado identifica.
        let id = c
            .identificar_com_appid_steam(
                "filho.exe",
                "C:\\Steam\\common\\Portal\\filho.exe",
                "",
                Some((999999, "Portal")),
            )
            .unwrap();
        assert_eq!(id.nome, "Portal");
        // Appid com nome divergente não crava o do appid.
        let id = c
            .identificar_com_appid_steam(
                "filho.exe",
                "C:\\Steam\\common\\Portal\\filho.exe",
                "",
                Some((220, "Portal")),
            )
            .unwrap();
        assert_eq!(id.nome, "Portal");
        assert_ne!(id.appid, 220);
    }
    #[test]
    fn pasta_raiz_e_xml_tag_exata_e_entidades() {
        assert_eq!(pasta_de_instalacao("C:\\dota2.exe"), "");
        let xml = "<gameTitleExtra>Errado</gameTitleExtra>\
                   <gameTitle>Tom &amp; Jerry &#8212; Jogo</gameTitle>\
                   <filePath>C:\\Jogos\\tom.exe</filePath>";
        let (titulo, exe) = ler_installerdata_ea(xml).unwrap();
        assert_eq!(titulo, "Tom & Jerry — Jogo");
        assert_eq!(exe, "tom.exe");
    }
    #[test]
    fn cabecalho_assinatura_contagem_e_exe() {
        assert!(CatalogoJogos::de_texto(
            "# formato=1 jogos=1\n570\tDota 2\tdota2.exe\n"
        )
        .is_none(), "sem assinatura");
        assert!(CatalogoJogos::de_texto(
            "\n# modo-foco-catalogo-jogos formato=1 jogos=1\n570\tDota 2\tdota2.exe\n"
        )
        .is_none(), "cabeçalho após linha vazia");
        assert!(CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1 jogos=abc\n570\tDota 2\tdota2.exe\n"
        )
        .is_none(), "jogos ilegível");
        assert!(CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=999 formato=1 jogos=1\n570\tDota 2\tdota2.exe\n"
        )
        .is_none());
        let c = CatalogoJogos::de_texto(
            "# modo-foco-catalogo-jogos formato=1 jogos=2\n\
             1\tUm\tpasta/jogo.exe\n\
             2\tDois\t.exe\n",
        )
        .unwrap();
        assert_eq!(c.executaveis_unicos(), 0, "exe com caminho ou só .exe não entra");
        assert!(!tamanho_aceitavel(usize::MAX));
        assert!(tamanho_aceitavel(1024));
    }
}
