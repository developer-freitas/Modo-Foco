//! Catálogo externo de jogos + prateleira de identificados ao vivo.
//!
//! O catálogo mora fora do executável: cache em
//! `%APPDATA%\ModoFoco\catalogo-jogos.txt`; no zip de teste ele
//! acompanha ao lado do executável e é copiado para o cache na
//! primeira leitura. Atualização pela rede só com permissão única
//! da pessoa, da URL padrão do site do projeto (docs/catalogo/,
//! publicado pelo workflow junto do site com comando do dono;
//! até publicar, o download falha com espera crescente e o
//! cache vale). Na pasta visível vai só o executável.

use super::*;
use modo_foco_core::atualizacao_catalogo::{
    aplicar_incremental, apos_falha, apos_sucesso, decidir, deve_parar_download, sha256_hex,
    DecisaoAtualizacao, EstadoAtualizacao,
};
use modo_foco_core::catalog::is_closeable_name;
use modo_foco_core::webview::WEBVIEW_EXE;
use modo_foco_core::catalogo_jogos::{
    ler_installerdata_ea, CatalogoJogos, FonteIdentificacao, Identificacao,
};
use modo_foco_core::prateleiras::{
    e_essencial, identificar_ao_vivo_com_pai, risco_de, GrupoIdentificado, Risco, Sinais,
};
use std::sync::Mutex;

pub(crate) const ARQUIVO_CATALOGO: &str = "catalogo-jogos.txt";
pub(crate) const ARQUIVO_CATALOGO_ZIP: &str = "catalogo-jogos-v1.txt";

/// Jogos EA instalados com carimbo e executáveis já vistos:
/// relê por tempo ou quando aparece processo desconhecido novo
/// (jogo EA instalado com o app aberto não fica invisível).
static EA_INSTALADOS: Mutex<Option<EaCache>> = Mutex::new(None);

struct EaCache {
    lista: Vec<(String, String)>,
    lido_em: std::time::Instant,
    vistos: BTreeSet<String>,
}

pub(crate) const EA_VALIDADE_SEG: u64 = 60;

/// Relê os manifestos EA quando o cache venceu ou apareceu
/// executável desconhecido que ainda não foi visto.
pub(crate) fn ea_precisa_reler(idade_seg: u64, desconhecido_novo: bool) -> bool {
    idade_seg >= EA_VALIDADE_SEG || desconhecido_novo
}

/// Trava do arquivo de cache: lista (cópia do zip) e download
/// nunca escrevem o cache ao mesmo tempo nem um por cima do outro.
static TRAVA_CACHE_CATALOGO: Mutex<()> = Mutex::new(());

fn trava_cache() -> std::sync::MutexGuard<'static, ()> {
    TRAVA_CACHE_CATALOGO.lock().unwrap_or_else(|e| e.into_inner())
}

/// Etapa 13 — catálogo sob demanda de verdade.
///
/// Antes o catálogo inteiro (~12,5 MB medidos na etapa 12) ficava
/// residente desde a primeira lista. Agora ele só é lido quando a
/// lista de processos é montada E há processo ainda não
/// identificado; ao fim da montagem ele é liberado. O que fica em
/// repouso é só o resultado de identificação dos processos que
/// estão rodando (cache pequeno, podado a cada foto aos processos
/// da foto atual).
///
/// Por que não recarregar a cada foto: a lista remonta a cada 4 s
/// (tique de 250 ms, listas a cada 16 tiques) e o parse medido do
/// catálogo real é ~108 ms — recarregar sempre custaria ~2,7% de
/// um núcleo para sempre. Com o cache, remontagem sem processo
/// novo não lê o catálogo; processo novo paga uma leitura só, e
/// vários novos na mesma foto dividem a mesma leitura.
#[derive(Default)]
struct CacheIdentificacao {
    /// (executável, caminho, jogo da Steam) -> resultado do
    /// catálogo. Título fora da chave: título que muda (aba,
    /// carregamento) não relê o catálogo inteiro; resultado
    /// definitivo serve sempre, "não achou" e genérico têm prazo.
    mapa: std::collections::HashMap<ChaveIdentificacao, EntradaIdentificacao>,
    /// appid que a Steam declara rodando -> nome no catálogo.
    steam: std::collections::HashMap<u32, Option<String>>,
}

struct EntradaIdentificacao {
    resultado: Option<Identificacao>,
    titulo: String,
    quando: std::time::Instant,
}

type ChaveIdentificacao = (String, String, Option<String>);

/// Cache de identificação serve sem reler o catálogo?
/// Definitivo (fonte que não é genérico) serve sempre; "não
/// achou" serve por 60s (negativo com prazo); genérico serve
/// com o mesmo título ou por 15s de título mudando.
pub(crate) fn cache_identificacao_serve(
    resultado: &Option<Identificacao>,
    titulo_igual: bool,
    idade_seg: u64,
) -> bool {
    match resultado {
        Some(id) if id.fonte != FonteIdentificacao::Generico => true,
        Some(_) => titulo_igual || idade_seg < 15,
        None => idade_seg < 60,
    }
}

static CACHE_IDENTIFICACAO: Mutex<Option<CacheIdentificacao>> = Mutex::new(None);

/// Catálogo carregado sob demanda dentro de uma montagem de lista:
/// nasce vazio, lê do disco (cache primeiro, zip depois) só no
/// primeiro uso e morre com a montagem, liberando os ~12,5 MB.
struct CatalogoSobDemanda<'a> {
    pasta_dados: &'a Path,
    pasta_app: &'a Path,
    carregado: Option<Option<CatalogoJogos>>,
}

impl<'a> CatalogoSobDemanda<'a> {
    fn novo(pasta_dados: &'a Path, pasta_app: &'a Path) -> Self {
        Self { pasta_dados, pasta_app, carregado: None }
    }

    fn obter(&mut self) -> Option<&CatalogoJogos> {
        if self.carregado.is_none() {
            let _trava = trava_cache();
            let texto = carregar_texto_catalogo(self.pasta_dados, self.pasta_app);
            self.carregado =
                Some(texto.as_deref().and_then(CatalogoJogos::de_texto));
        }
        self.carregado.as_ref().and_then(|c| c.as_ref())
    }

    /// Nome do jogo que a Steam declara rodando, pelo cache; só
    /// lê o catálogo se esse appid ainda não foi resolvido.
    fn nome_steam(&mut self, appid: u32) -> Option<String> {
        if let Ok(guarda) = CACHE_IDENTIFICACAO.lock() {
            if let Some(cache) = &*guarda {
                if let Some(pronto) = cache.steam.get(&appid) {
                    return pronto.clone();
                }
            }
        }
        let nome = self
            .obter()
            .and_then(|c| c.nome_por_appid(appid).map(|n| n.to_string()));
        if let Ok(mut guarda) = CACHE_IDENTIFICACAO.lock() {
            guarda
                .get_or_insert_with(CacheIdentificacao::default)
                .steam
                .insert(appid, nome.clone());
        }
        nome
    }

    /// Identificação pelo catálogo, pelo cache quando o processo
    /// (executável + caminho + título + Steam) já foi resolvido.
    fn identificar(
        &mut self,
        lower: &str,
        caminho: &str,
        titulo: &str,
        steam_rodando: Option<&str>,
        appid_steam: Option<u32>,
        usadas: &mut std::collections::HashSet<ChaveIdentificacao>,
    ) -> Option<Identificacao> {
        let chave: ChaveIdentificacao = (
            lower.to_string(),
            caminho.to_string(),
            steam_rodando.map(|s| s.to_string()),
        );
        usadas.insert(chave.clone());
        if let Ok(guarda) = CACHE_IDENTIFICACAO.lock() {
            if let Some(cache) = &*guarda {
                if let Some(entrada) = cache.mapa.get(&chave) {
                    if cache_identificacao_serve(
                        &entrada.resultado,
                        entrada.titulo == titulo,
                        entrada.quando.elapsed().as_secs(),
                    ) {
                        return entrada.resultado.clone();
                    }
                }
            }
        }
        let resultado = self.obter().and_then(|c| {
            c.identificar_com_appid_steam(
                lower,
                caminho,
                titulo,
                steam_rodando.map(|nome| (appid_steam.unwrap_or(0), nome)),
            )
        });
        if let Ok(mut guarda) = CACHE_IDENTIFICACAO.lock() {
            guarda
                .get_or_insert_with(CacheIdentificacao::default)
                .mapa
                .insert(
                    chave,
                    EntradaIdentificacao {
                        resultado: resultado.clone(),
                        titulo: titulo.to_string(),
                        quando: std::time::Instant::now(),
                    },
                );
        }
        resultado
    }
}

/// Cabeçalho do catálogo para comparar idade sem ler o arquivo
/// inteiro: (data gerado, referências). Data maior vence; na
/// mesma data, mais referências vence.
fn cabecalho_catalogo(caminho: &Path) -> Option<(String, u64)> {
    use std::io::BufRead;
    let arquivo = std::fs::File::open(caminho).ok()?;
    let mut primeira = String::new();
    std::io::BufReader::new(arquivo)
        .read_line(&mut primeira)
        .ok()?;
    let mut gerado = String::new();
    let mut referencias = 0u64;
    for parte in primeira.split_whitespace() {
        if let Some(v) = parte.strip_prefix("gerado=") {
            gerado = v.to_string();
        } else if let Some(v) = parte.strip_prefix("referencias=") {
            referencias = v.parse().unwrap_or(0);
        }
    }
    if gerado.is_empty() {
        None
    } else {
        Some((gerado, referencias))
    }
}

/// Poda o cache ao que está rodando nesta foto: processo que
/// fechou sai, então o cache nunca cresce além dos processos
/// vivos da prateleira de identificados.
fn podar_cache_identificacao(
    usadas: &std::collections::HashSet<ChaveIdentificacao>,
    appid_steam: Option<u32>,
) {
    if let Ok(mut guarda) = CACHE_IDENTIFICACAO.lock() {
        if let Some(cache) = &mut *guarda {
            cache.mapa.retain(|chave, _| usadas.contains(chave));
            cache.steam.retain(|appid, _| Some(*appid) == appid_steam);
        }
    }
}

/// Esquece as identificações guardadas (catálogo novo baixado:
/// a próxima lista resolve tudo pelo catálogo novo).
fn limpar_cache_identificacao() {
    if let Ok(mut guarda) = CACHE_IDENTIFICACAO.lock() {
        *guarda = None;
    }
}

fn ea_instalados(desconhecidos: &BTreeSet<String>) -> Vec<(String, String)> {
    if let Ok(mut guarda) = EA_INSTALADOS.lock() {
        let precisa = match &*guarda {
            None => true,
            Some(cache) => ea_precisa_reler(
                cache.lido_em.elapsed().as_secs(),
                desconhecidos.iter().any(|d| !cache.vistos.contains(d)),
            ),
        };
        if precisa {
            let lista: Vec<(String, String)> = modo_foco_win::manifestos_ea_instalados()
                .iter()
                .filter_map(|xml| ler_installerdata_ea(xml))
                .collect();
            *guarda = Some(EaCache {
                lista,
                lido_em: std::time::Instant::now(),
                vistos: desconhecidos.clone(),
            });
        } else if let Some(cache) = &mut *guarda {
            cache.vistos.extend(desconhecidos.iter().cloned());
        }
        return guarda
            .as_ref()
            .map(|cache| cache.lista.clone())
            .unwrap_or_default();
    }
    Vec::new()
}

/// Grava texto de forma atômica (temporário único + rename):
/// queda no meio não deixa cache pela metade.
pub(crate) fn gravar_texto_atomico(caminho: &Path, texto: &str) -> bool {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let numero = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let temporario = caminho.with_extension(format!(
        "txt.tmp-{}-{numero}",
        std::process::id()
    ));
    if std::fs::write(&temporario, texto).is_err() {
        return false;
    }
    let ok = std::fs::rename(&temporario, caminho).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&temporario);
    }
    ok
}

/// Texto do catálogo: cache válido manda (zip mais novo
/// substitui); cache corrompido cai para o zip em vez de ficar
/// sem catálogo para sempre. Cópia para o cache é atômica.
pub(crate) fn carregar_texto_catalogo(pasta_dados: &Path, pasta_app: &Path) -> Option<String> {
    let cache = pasta_dados.join(ARQUIVO_CATALOGO);
    let do_zip = pasta_app.join(ARQUIVO_CATALOGO_ZIP);
    let texto_cache = std::fs::read_to_string(&cache).ok();
    let cache_valido = texto_cache
        .as_deref()
        .map(|t| CatalogoJogos::de_texto(t).is_some())
        .unwrap_or(false);
    // Etapa 14: catálogo que acompanha o executável mais novo
    // que o cache substitui o cache; cache baixado mais novo
    // continua vencendo. Compara só o cabeçalho.
    let zip_mais_novo = match (cabecalho_catalogo(&cache), cabecalho_catalogo(&do_zip)) {
        (Some(cache_cab), Some(zip_cab)) => zip_cab > cache_cab,
        (None, Some(_)) => true,
        _ => false,
    };
    if cache_valido && !zip_mais_novo {
        return texto_cache;
    }
    if let Some(texto_zip) = std::fs::read_to_string(&do_zip)
        .ok()
        .filter(|t| CatalogoJogos::de_texto(t).is_some())
    {
        // Primeira leitura, zip mais novo ou cache corrompido:
        // o zip vira o cache, atomicamente.
        let _ = std::fs::create_dir_all(pasta_dados);
        if gravar_texto_atomico(&cache, &texto_zip) {
            limpar_cache_identificacao();
        }
        return Some(texto_zip);
    }
    // Sem zip válido, cache válido ainda vale; corrompido sem
    // fallback é nenhum catálogo (identificação ao vivo segue).
    if cache_valido {
        texto_cache
    } else {
        None
    }
}

/// Grupos da prateleira de identificados: tudo que não é essencial
/// nem conhecido da lista fechada. Nascem desmarcados; reconhecer
/// não autoriza fechar.
pub(crate) fn grupos_identificados(
    processos: &[ProcessoCore],
    meu_pid: u32,
    pai_pid: u32,
    pai_identidade: Option<&modo_foco_core::types::IdentidadeProcesso>,
    pasta_dados: &Path,
    pasta_app: &Path,
) -> Vec<GrupoIdentificado> {
    // Sob demanda: só lê o catálogo se aparecer processo (ou jogo
    // da Steam) ainda não resolvido pelo cache; liberado ao fim
    // desta montagem, quando `catalogo` sai de escopo.
    let mut catalogo = CatalogoSobDemanda::novo(pasta_dados, pasta_app);
    let titulos = modo_foco_win::titulos_janelas();
    let appid_steam = modo_foco_win::steam_app_rodando();
    let steam_rodando = appid_steam.and_then(|appid| catalogo.nome_steam(appid));
    let mut chaves_usadas: std::collections::HashSet<ChaveIdentificacao> =
        std::collections::HashSet::new();
    let desconhecidos: BTreeSet<String> = processos
        .iter()
        .filter(|p| !is_closeable_name(&p.lower) && p.lower != WEBVIEW_EXE)
        .map(|p| p.lower.clone())
        .collect();
    let ea = ea_instalados(&desconhecidos);
    let por_pid: std::collections::HashMap<u32, &ProcessoCore> =
        processos.iter().map(|p| (p.pid, p)).collect();

    let mut grupos: BTreeMap<String, GrupoIdentificado> = BTreeMap::new();
    for processo in processos {
        // Quem abriu o Modo Foco não aparece para fechar; pid
        // reusado por estranho aparece (identidade capturada).
        if processo.pid == meu_pid
            || modo_foco_core::catalog::e_o_pai(processo, pai_pid, pai_identidade)
        {
            continue;
        }
        if is_closeable_name(&processo.lower) {
            continue; // prateleira de conhecidos
        }
        if processo.lower == WEBVIEW_EXE {
            // WebView2 só aparece com dono identificado, na
            // prateleira de conhecidos ("WebView2 do X"); dono
            // incerto ou do Windows nem aparece. Nunca genérico
            // solto duplicando o conjunto do dono.
            continue;
        }
        let titulo = titulos.get(&processo.pid).cloned().unwrap_or_default();
        let sinais = sinais_de(processo, &titulo);
        if e_essencial(&processo.lower, &sinais) {
            continue; // essencial nem aparece para fechar
        }
        // Parentesco só com pai presente e criado antes do
        // filho: pid de pai morto reusado por processo novo não
        // vira família falsa.
        let pai_valido = por_pid
            .get(&processo.parent)
            .filter(|pai| parentesco_valido(pai.criado_em, processo.criado_em))
            .copied();
        // Catálogo primeiro (pelo cache sob demanda); sem achado
        // nele, os sinais ao vivo de sempre (EA, janela, pai),
        // na mesma ordem de antes.
        let do_catalogo = catalogo.identificar(
            &processo.lower,
            &processo.path,
            &titulo,
            steam_rodando.as_deref(),
            appid_steam,
            &mut chaves_usadas,
        );
        // Etapa 14: genérico sem desempate não bloqueia a
        // identificação ao vivo. Jogo EA instalado nomeia de
        // verdade; ajudante de conhecido nomeia mantendo o selo
        // de genérico; título de janela o próprio genérico já
        // carrega como nome, com o selo.
        let identificacao = match do_catalogo {
            Some(id) if id.fonte != FonteIdentificacao::Generico => Some(id),
            generico => {
                // Pai da foto com parentesco conferido: nome do
                // pai sozinho não prova nada (pid reusado).
                let vivo = identificar_ao_vivo_com_pai(
                    processo,
                    &titulo,
                    None,
                    steam_rodando.as_deref(),
                    &ea,
                    pai_valido,
                );
                match (generico, vivo) {
                    (Some(_), Some(vivo))
                        if vivo.fonte == FonteIdentificacao::InstaladoEa =>
                    {
                        Some(vivo)
                    }
                    (Some(generico), Some(vivo)) if generico.nome.starts_with("Jogo (") => {
                        Some(Identificacao { generico: true, ..vivo })
                    }
                    (Some(generico), _) => Some(generico),
                    (None, vivo) => vivo,
                }
            }
        };
        let (risco, motivo) = risco_de(&processo.lower, &sinais, identificacao.is_some());
        if risco == Risco::NaoFecha {
            continue;
        }
        let nome_exibicao = identificacao
            .as_ref()
            .map(|i| i.nome.clone())
            .unwrap_or_else(|| processo.name.clone());
        let grupo = grupos
            .entry(processo.lower.clone())
            .or_insert_with(|| GrupoIdentificado {
                lower: processo.lower.clone(),
                nome_exibicao,
                pids: Vec::new(),
                identidades: Vec::new(),
                parents: Vec::new(),
                memoria: 0,
                caminho: processo.path.clone(),
                tem_janela: false,
                identificacao: identificacao.clone(),
                risco,
                motivo_risco: motivo.clone(),
                familia: Vec::new(),
            });
        grupo.pids.push(processo.pid);
        grupo.identidades.push(processo.identidade());
        if pai_valido.is_some() {
            grupo.parents.push(processo.parent);
        }
        grupo.memoria += processo.memory;
        if !titulo.is_empty() {
            grupo.tem_janela = true;
        }
        if grupo.caminho.is_empty() && !processo.path.is_empty() {
            grupo.caminho = processo.path.clone();
        }
    }
    // Família: filhos diretos e mesma pasta de instalação vão junto
    // quando a pessoa marca o pai para fechar (marcar marca família).
    let lowers: Vec<String> = grupos.keys().cloned().collect();
    for lower in lowers {
        let (pids, pasta) = {
            let g = &grupos[&lower];
            (g.pids.clone(), pasta_de(&g.caminho))
        };
        let mut familia: BTreeSet<String> = BTreeSet::new();
        for outro in grupos.values() {
            if outro.lower == lower {
                continue;
            }
            let filho = outro.parents.iter().any(|p| pids.contains(p));
            // Pasta específica compartilhada, nunca pasta genérica
            // (Program Files, AppData, bin...) nem camada 2 por
            // vizinhança: família é pai/filho ou pasta própria.
            let mesma_pasta = pasta_especifica(&pasta)
                && pasta_de(&outro.caminho) == pasta
                && modo_foco_core::catalog::aviso_forte(&outro.lower).is_none();
            if filho || mesma_pasta {
                familia.insert(outro.lower.clone());
            }
        }
        if let Some(g) = grupos.get_mut(&lower) {
            g.familia = familia.into_iter().collect();
        }
    }
    let mut lista: Vec<GrupoIdentificado> = grupos.into_values().collect();
    lista.sort_by(|a, b| b.memoria.cmp(&a.memoria));
    podar_cache_identificacao(&chaves_usadas, appid_steam);
    lista
}

fn pasta_de(caminho: &str) -> String {
    let normalizado = caminho.replace('/', "\\").to_lowercase();
    match normalizado.rfind('\\') {
        Some(i) => normalizado[..i].to_string(),
        None => String::new(),
    }
}

fn pasta_especifica(pasta: &str) -> bool {
    let componentes: Vec<&str> = pasta.split('\\').filter(|c| !c.is_empty()).collect();
    if componentes.len() < 3 {
        return false;
    }
    let ultimo = componentes[componentes.len() - 1];
    !modo_foco_core::data::GENERIC_FOLDERS.contains(&ultimo)
        && !matches!(
            ultimo,
            "bin" | "binaries" | "win64" | "win32" | "x64" | "x86" | "common"
                | "steamapps" | "release" | "shipping" | "engine" | "system"
                | "programs" | "apps" | "games" | "jogos"
        )
}

fn sinais_de(processo: &ProcessoCore, titulo: &str) -> Sinais {
    let caminho = processo.path.to_lowercase().replace('/', "\\");
    Sinais {
        sessao_zero: processo.session == Some(0),
        sistema: processo.is_system == Some(true),
        pasta_windows: modo_foco_core::identidade::caminho_dentro_windows(&processo.path),
        servico: processo.servico == Some(true),
        driver: caminho.contains("\\drivers\\"),
        anticheat: false,
        licenca: false,
        tem_janela: !titulo.is_empty(),
        pai_conhecido: false,
        editora: String::new(),
        // Desconhecido não vira seguro: sessão/conta/serviço sem
        // confirmação, caminho vazio ou caminho de outro
        // executável tornam o processo essencial (nem aparece).
        identidade_incerta: !modo_foco_core::identidade::identidade_forte(processo),
    }
}

/// Grupo identificado no formato Grupo, para o fechamento educado
/// reaproveitar o caminho de sempre.
pub(crate) fn grupo_para_fechar(identificado: &GrupoIdentificado) -> Grupo {
    Grupo {
        name: identificado.nome_exibicao.clone(),
        lower: identificado.lower.clone(),
        pids: identificado.pids.clone(),
        identidades: identificado.identidades.clone(),
        memory: identificado.memoria,
        path: identificado.caminho.clone(),
        has_window: identificado.tem_janela,
        parents: identificado.parents.clone(),
        ..Default::default()
    }
}

// ---- atualização do catálogo -------------------------------------

impl EstadoPonte {
    pub fn catalogo_permissao(&self) -> Option<bool> {
        self.config.get("catalogo_permissao").and_then(|v| v.as_bool())
    }

    pub fn definir_catalogo_permissao(&mut self, permitido: bool) {
        if self.transicao_bloqueia("mudei a permissão do catálogo") {
            return;
        }
        self.definir_config("catalogo_permissao", json!(permitido));
    }

    fn estado_atualizacao_catalogo(&self) -> EstadoAtualizacao {
        EstadoAtualizacao {
            permissao: self.catalogo_permissao(),
            ultima_checagem_epoch: self
                .config
                .get("catalogo_ultima_checagem")
                .and_then(|v| v.as_i64())
                .unwrap_or(0),
            falhas_seguidas: self
                .config
                .get("catalogo_falhas")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32,
            proxima_tentativa_epoch: self
                .config
                .get("catalogo_proxima_tentativa")
                .and_then(|v| v.as_i64())
                .unwrap_or(0),
            tem_cache: self.pasta_dados.join(ARQUIVO_CATALOGO).exists(),
        }
    }

    /// URL do catálogo: a padrão do site, salvo escrita outra
    /// dentro do mesmo host/pasta do projeto (host fixo).
    pub fn catalogo_url(&self) -> String {
        let escrita = self.config
            .get("catalogo_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .trim_end_matches('/')
            .to_string();
        if escrita.starts_with("https://developer-freitas.github.io/Modo-Foco") {
            escrita
        } else {
            modo_foco_core::config::CATALOGO_URL_PADRAO.to_string()
        }
    }

    /// Grava o resultado da tentativa: falha soma e empurra a
    /// próxima (backoff gravado, não só na memória).
    pub(crate) fn registrar_resultado_catalogo(&mut self, sucesso: bool) {
        let agora = agora_epoch() as i64;
        let (falhas, proxima) = if sucesso {
            apos_sucesso()
        } else {
            apos_falha(self.estado_atualizacao_catalogo().falhas_seguidas, agora)
        };
        if let Some(obj) = self.config.as_object_mut() {
            obj.insert("catalogo_ultima_checagem".into(), json!(agora));
            obj.insert("catalogo_falhas".into(), json!(falhas));
            obj.insert("catalogo_proxima_tentativa".into(), json!(proxima));
        }
        self.salvar_config();
    }

    /// Precisa perguntar a permissão única agora? Só com URL
    /// configurada, sem foco e sem jogo rodando.
    pub fn catalogo_precisa_permissao(&self) -> bool {
        if self.foco_ativo || self.transicao_foco {
            return false;
        }
        decidir(
            &self.estado_atualizacao_catalogo(),
            agora_epoch() as i64,
            self.foco_ativo,
            modo_foco_win::steam_app_rodando().is_some(),
        ) == DecisaoAtualizacao::PerguntarPermissao
    }

    /// Dispara a atualização em segundo plano se for hora. Silêncio
    /// para a pessoa; cache antigo sempre valendo.
    pub fn talvez_atualizar_catalogo(&mut self) {
        if self.catalogo_baixando || self.transicao_foco || self.foco_ativo {
            return;
        }
        let url = self.catalogo_url();
        let agora = agora_epoch() as i64;
        let decisao = decidir(
            &self.estado_atualizacao_catalogo(),
            agora,
            self.foco_ativo,
            modo_foco_win::steam_app_rodando().is_some(),
        );
        if decisao != DecisaoAtualizacao::Baixar {
            return;
        }
        let pasta_dados = self.pasta_dados.clone();
        // Flag viva compartilhada: ativar o foco muda esta mesma
        // flag e o download para na hora (nada de foto morta).
        let foco = self.foco_compartilhado.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.catalogo_rx = Some(rx);
        self.catalogo_baixando = true;
        std::thread::spawn(move || {
            // Pânico no download não deixa catalogo_baixando ligado:
            // sempre manda resultado (0 falha, 1 sucesso, 2 parado).
            let resultado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                atualizar_catalogo_rede(&url, &pasta_dados, &foco)
            }));
            let _ = tx.send(resultado.unwrap_or(0));
        });
    }
}

/// Baixa manifesto + lote incremental, confere SHA-256 e só então
/// troca o cache inteiro (temporário + rename). Foco/jogo ativando
/// no meio para na hora e o parcial é descartado.
fn atualizar_catalogo_rede(
    url_base: &str,
    pasta_dados: &Path,
    foco: &std::sync::atomic::AtomicBool,
) -> u8 {
    use std::sync::atomic::Ordering;
    let parar = || {
        deve_parar_download(
            foco.load(Ordering::Relaxed),
            modo_foco_win::steam_app_rodando().is_some(),
        )
    };
    if parar() {
        return 2; // parado por foco/jogo: não é falha, sem backoff
    }
    let base = url_base.trim_end_matches('/');
    // Manifesto: {"lote":"catalogo-lote.txt","sha256":"..."}
    let Some(manifesto) = modo_foco_win::baixar_https_com_timeout(&format!("{base}/catalogo-manifesto.json"), 64 * 1024, 5)
    else {
        return 0;
    };
    if parar() {
        return 2; // parado por foco/jogo: não é falha, sem backoff
    }
    let Ok(manifesto) = serde_json::from_slice::<Value>(&manifesto) else {
        return 0;
    };
    let Some(lote_nome) = manifesto.get("lote").and_then(|v| v.as_str()) else {
        return 0;
    };
    let Some(sha_esperado) = manifesto.get("sha256").and_then(|v| v.as_str()) else {
        return 0;
    };
    // Nome do lote e so nome de arquivo simples, dentro da
    // mesma pasta do manifesto (sem caminho, sem host novo).
    if lote_nome.is_empty() || lote_nome.len() > 80
        || !lote_nome.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        || lote_nome.contains("..")
    {
        return 0;
    }
    let Some(lote) = modo_foco_win::baixar_https_com_timeout(
        &format!("{base}/{lote_nome}"), 16 * 1024 * 1024, 20)
    else {
        return 0;
    };
    if parar() {
        return 2; // parado por foco/jogo: não é falha, sem backoff
    }
    if parar() {
        return 2; // foco/jogo ativou: descarta sem processar
    }
    if sha256_hex(&lote) != sha_esperado.to_lowercase() {
        return 0; // integridade não conferiu: nada entra
    }
    let Ok(lote_texto) = String::from_utf8(lote) else {
        return 0;
    };
    let cache = pasta_dados.join(ARQUIVO_CATALOGO);
    let atual = {
        let _trava = trava_cache();
        std::fs::read_to_string(&cache).unwrap_or_default()
    };
    // Completo só na primeira vez: sem cache, o lote é o catálogo
    // inteiro; com cache, incremental sobre ele, nunca do zero.
    // Lote completo (cabecalho do catalogo) substitui inteiro,
    // conferido pelo SHA; incremental (+/-) aplica sobre o cache.
    if parar() {
        return 2; // antes do incremental: descarta sem processar
    }
    let novo = if atual.trim().is_empty()
        || lote_texto.starts_with("# modo-foco-catalogo-jogos")
    {
        lote_texto
    } else {
        match aplicar_incremental(&atual, &lote_texto) {
            Some(novo) => novo,
            None => return 0,
        }
    };
    if parar() {
        return 2; // antes do parse pesado: descarta sem processar
    }
    if CatalogoJogos::de_texto(&novo).is_none() {
        return 0;
    }
    if parar() {
        return 2;
    }
    // Troca sob trava e conferindo que o cache não mudou no meio
    // (cópia do zip da lista): mudou, não pisa por cima.
    let _trava = trava_cache();
    if cache_mudou(&atual, &std::fs::read_to_string(&cache).unwrap_or_default()) {
        return 0;
    }
    if parar() {
        return 2;
    }
    let temporario = pasta_dados.join(format!(
        "catalogo-jogos.txt.tmp-{}", std::process::id()));
    if std::fs::write(&temporario, &novo).is_err() {
        return 0;
    }
    if std::fs::rename(&temporario, &cache).is_err() {
        let _ = std::fs::remove_file(&temporario);
        return 0;
    }
    // Catálogo novo no cache: identificações guardadas saem, a
    // próxima lista resolve pelo catálogo novo.
    limpar_cache_identificacao();
    1
}

pub(crate) fn cache_mudou(antes: &str, agora: &str) -> bool {
    antes != agora
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sob_demanda_cache_e_poda() {
        let _trava = super::super::trava_testes_catalogo();
        limpar_cache_identificacao();
        let base = std::env::temp_dir().join(format!(
            "modo-foco-etapa13-{}",
            std::process::id()
        ));
        let dados = base.join("dados");
        let app = base.join("app");
        std::fs::create_dir_all(&dados).unwrap();
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(
            dados.join(ARQUIVO_CATALOGO),
            "# modo-foco-catalogo-jogos formato=1 jogos=1\n570\tDota 2\tdota2.exe\n",
        )
        .unwrap();

        // Primeira montagem: processo novo lê o catálogo e resolve.
        let mut usadas = std::collections::HashSet::new();
        {
            let mut catalogo = CatalogoSobDemanda::novo(&dados, &app);
            assert!(catalogo.carregado.is_none(), "nasce sem ler nada");
            let id = catalogo
                .identificar("dota2.exe", "C:\\Steam\\dota2.exe", "", None, None, &mut usadas)
                .unwrap();
            assert_eq!(id.nome, "Dota 2");
            assert!(catalogo.carregado.is_some(), "leu no primeiro uso");
            // Desconhecido também fica guardado (não relê a cada foto).
            assert!(catalogo
                .identificar("nada.exe", "", "", None, None, &mut usadas)
                .is_none());
        } // catálogo liberado aqui; só o cache pequeno fica.
        podar_cache_identificacao(&usadas, None);

        // Apaga o arquivo: remontagem com os mesmos processos tem
        // que responder pelo cache, sem tocar no disco.
        std::fs::remove_file(dados.join(ARQUIVO_CATALOGO)).unwrap();
        let mut usadas2 = std::collections::HashSet::new();
        {
            let mut catalogo = CatalogoSobDemanda::novo(&dados, &app);
            let id = catalogo
                .identificar("dota2.exe", "C:\\Steam\\dota2.exe", "", None, None, &mut usadas2)
                .unwrap();
            assert_eq!(id.nome, "Dota 2");
            assert!(
                catalogo.carregado.is_none(),
                "sem processo novo, não lê o catálogo"
            );
        }

        // Poda: só quem estava na última foto continua no cache.
        podar_cache_identificacao(&usadas2, None);
        let guarda = CACHE_IDENTIFICACAO.lock().unwrap();
        let cache = guarda.as_ref().unwrap();
        assert_eq!(cache.mapa.len(), 1, "nada.exe fechou e saiu do cache");
        drop(guarda);

        // Etapa 14: catálogo do zip mais novo que o cache
        // substitui o cache (correção de dado chega a quem já
        // tinha cache antigo); zip mais velho não volta atrás.
        limpar_cache_identificacao();
        std::fs::write(
            dados.join(ARQUIVO_CATALOGO),
            "# modo-foco-catalogo-jogos formato=1 gerado=2026-12-31 referencias=1\n570\tDota 2\tdota2.exe\n",
        )
        .unwrap();
        std::fs::write(
            app.join(ARQUIVO_CATALOGO_ZIP),
            "# modo-foco-catalogo-jogos formato=1 gerado=2027-01-01 referencias=3\n244210\tAssetto Corsa\tacs.exe,acs_x86.exe,assettocorsa.exe\n368500\tAssassin's Creed Syndicate\tacs.exe\n",
        )
        .unwrap();
        let mut usadas3 = std::collections::HashSet::new();
        {
            let mut catalogo = CatalogoSobDemanda::novo(&dados, &app);
            let id = catalogo
                .identificar(
                    "acs.exe",
                    "C:\\Steam\\steamapps\\common\\assettocorsa\\acs.exe",
                    "",
                    None,
                    None,
                    &mut usadas3,
                )
                .unwrap();
            assert_eq!(id.nome, "Assetto Corsa", "zip novo venceu o cache velho");
        }
        let cache_texto = std::fs::read_to_string(dados.join(ARQUIVO_CATALOGO)).unwrap();
        assert!(cache_texto.contains("acs.exe"), "cache atualizado: {cache_texto}");

        limpar_cache_identificacao();
        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn cache_corrompido_cai_para_zip_e_copia_atomica() {
        let _trava = super::super::trava_testes_catalogo();
        limpar_cache_identificacao();
        let base = std::env::temp_dir().join(format!(
            "modo-foco-catalogo-corrompido-{}",
            std::process::id()
        ));
        let dados = base.join("dados");
        let app = base.join("app");
        std::fs::create_dir_all(&dados).unwrap();
        std::fs::create_dir_all(&app).unwrap();
        // Cache com cabeçalho novo mas corpo corrompido; zip válido.
        std::fs::write(
            dados.join(ARQUIVO_CATALOGO),
            "# modo-foco-catalogo-jogos formato=1 gerado=2027-01-02 referencias=9\nlixo sem tab\n",
        )
        .unwrap();
        std::fs::write(
            app.join(ARQUIVO_CATALOGO_ZIP),
            "# modo-foco-catalogo-jogos formato=1 gerado=2027-01-01 referencias=1\n570\tDota 2\tdota2.exe\n",
        )
        .unwrap();
        let texto = carregar_texto_catalogo(&dados, &app).unwrap();
        assert!(texto.contains("Dota 2"), "fallback do zip: {texto}");
        let cache = std::fs::read_to_string(dados.join(ARQUIVO_CATALOGO)).unwrap();
        assert!(cache.contains("Dota 2"), "cache refeito do zip: {cache}");
        let restantes: Vec<_> = std::fs::read_dir(&dados).unwrap().collect();
        assert_eq!(restantes.len(), 1, "temporário atômico não fica para trás");
        limpar_cache_identificacao();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn parentesco_ea_e_cache_titulo() {
        assert!(parentesco_valido(Some(100), Some(200)));
        assert!(parentesco_valido(Some(100), Some(100)));
        assert!(!parentesco_valido(Some(300), Some(200)), "pai criado depois: pid reusado");
        assert!(!parentesco_valido(None, Some(200)));
        assert!(!parentesco_valido(Some(100), None));
        assert!(ea_precisa_reler(EA_VALIDADE_SEG, false));
        assert!(ea_precisa_reler(0, true), "desconhecido novo relê");
        assert!(!ea_precisa_reler(0, false));
        // Título mudando não relê catálogo para definitivo nem
        // para negativo dentro do prazo; genérico com título
        // novo depois do prazo curto relê.
        let definitivo = Some(Identificacao {
            nome: "Dota 2".to_string(),
            appid: 570,
            fonte: FonteIdentificacao::Catalogo,
            generico: false,
        });
        assert!(cache_identificacao_serve(&definitivo, false, 9999));
        assert!(cache_identificacao_serve(&None, false, 30));
        assert!(!cache_identificacao_serve(&None, false, 61));
        let generico = Some(Identificacao {
            nome: "Jogo (acs.exe)".to_string(),
            appid: 0,
            fonte: FonteIdentificacao::Generico,
            generico: true,
        });
        assert!(cache_identificacao_serve(&generico, true, 9999));
        assert!(cache_identificacao_serve(&generico, false, 5));
        assert!(!cache_identificacao_serve(&generico, false, 20));
    }

    #[test]
    fn familia_falsa_pai_morto_pid_reusado_nao_entra() {
        let _trava = super::super::trava_testes_catalogo();
        limpar_cache_identificacao();
        let base = std::env::temp_dir().join(format!(
            "modo-foco-familia-falsa-{}",
            std::process::id()
        ));
        let dados = base.join("dados");
        let app = base.join("app");
        std::fs::create_dir_all(&dados).unwrap();
        std::fs::create_dir_all(&app).unwrap();
        // Filho criado antes do "pai" (pid reusado): sem família.
        let mut pai = ProcessoCore::de_usuario(50, 0, "pai.exe");
        pai.criado_em = Some(9_000_000);
        let mut filho = ProcessoCore::de_usuario(10, 50, "filho.exe");
        filho.criado_em = Some(1_000_000);
        let grupos = grupos_identificados(&[pai, filho], 999, 0, None, &dados, &app);
        let grupo_pai = grupos.iter().find(|g| g.lower == "pai.exe").unwrap();
        assert!(
            !grupo_pai.familia.contains(&"filho.exe".to_string()),
            "família falsa: {:?}",
            grupo_pai.familia
        );
        let grupo_filho = grupos.iter().find(|g| g.lower == "filho.exe").unwrap();
        assert!(grupo_filho.parents.is_empty());
        limpar_cache_identificacao();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn download_para_com_foco_sem_virar_falha_e_cache_mudou() {
        let foco = std::sync::atomic::AtomicBool::new(true);
        let pasta = std::env::temp_dir();
        // Foco ativo: para na hora (2), sem rede e sem backoff.
        assert_eq!(
            atualizar_catalogo_rede("https://exemplo.invalid", &pasta, &foco),
            2
        );
        assert!(cache_mudou("antes", "depois"));
        assert!(!cache_mudou("igual", "igual"));
    }

}


/// Pai de verdade: presente na foto e criado antes (ou junto)
/// do filho. Sem hora de criação dos dois lados, não prova
/// parentesco — pid reusado não vira família.
pub(crate) fn parentesco_valido(pai_criado_em: Option<u64>, filho_criado_em: Option<u64>) -> bool {
    match (pai_criado_em, filho_criado_em) {
        (Some(pai), Some(filho)) => pai > 0 && filho > 0 && pai <= filho,
        _ => false,
    }
}
