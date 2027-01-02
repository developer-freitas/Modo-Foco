//! Exportar/importar perfil: importar e entrada nao confiavel,
//! tudo validado antes de tocar em perfil existente.
use crate::catalog::{aplicativos_conhecidos_perfil, is_nao_oferecer, is_protected, nao_fecha};
use crate::data::PRIORITY_LEVELS;
use crate::display::nome_exibicao;
use crate::validation::{entrada_texto_valida, nome_perfil_valido};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const FORMATO_PERFIL: &str = "modo-foco-perfil";
pub const FORMATO_PERFIS: &str = "modo-foco-perfis";
pub const VERSAO_FORMATO_PERFIL: u64 = 2;
pub const LIMITE_APLICATIVOS_PERFIL: usize = 500;
pub const LIMITE_NOME_APLICATIVO: usize = 260;
pub const LIMITE_PERFIS_ARQUIVO: usize = 500;
pub const LIMITE_VINCULOS_PERFIL: usize = 500;
pub const LIMITE_ENTRADAS_ARQUIVO_PERFIS: usize = 20000;
pub const LIMITE_ARQUIVO_PERFIL_BYTES: usize = 5 * 1024 * 1024;

/// Prévia de importação com alertas obrigatórios para a tela
/// mostrar antes de aplicar: válvula desligando/enfraquecendo e
/// prioridade Tempo real não entram em silêncio. URL fora do
/// oficial e versão maior que a atual são recusadas na validação.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviaImportacao {
    pub exportacoes: Vec<Value>,
    pub alertas: Vec<String>,
}
fn alertas_da_exportacao(exportacao: &Value) -> Vec<String> {
    let mut alertas = Vec::new();
    if let Some(ajustes) = exportacao.get("ajustes").and_then(|v| v.as_object()) {
        if ajustes.get("valvula_escape_ligada").and_then(|v| v.as_bool()) == Some(false) {
            alertas.push(
                "Este arquivo desliga a válvula de escape. Sem ela, problema repetido não desliga a parte com defeito sozinho."
                    .to_string(),
            );
        }
        if let Some(percent) = ajustes
            .get("valvula_cpu_propria_percent")
            .and_then(|v| v.as_f64())
        {
            if percent > 10.0 {
                alertas.push(format!(
                    "Este arquivo sobe o limite da válvula de CPU própria para {percent:.0}%: o Modo Foco só desliga o foco se passar disso."
                ));
            }
        }
    }
    if let Some(niveis) = exportacao.get("niveis").and_then(|v| v.as_object()) {
        let tempo_real: Vec<&str> = niveis
            .iter()
            .filter(|(_, v)| v.as_str() == Some("Tempo real"))
            .map(|(k, _)| k.as_str())
            .collect();
        if !tempo_real.is_empty() {
            alertas.push(format!(
                "Este arquivo põe {} em prioridade Tempo real, que pode travar o PC.",
                tempo_real.join(", ")
            ));
        }
    }
    alertas
}
/// URL do catálogo só do host oficial (ou vazia = não baixar):
/// backup não redireciona o download para outro servidor.
pub fn catalogo_url_oficial(url: &str) -> bool {
    let url = url.trim();
    if url.is_empty() {
        return true;
    }
    let Some(resto) = url.strip_prefix("https://developer-freitas.github.io") else {
        return false;
    };
    resto.is_empty()
        || (resto.starts_with('/')
            && !resto.contains('@')
            && crate::validation::entrada_texto_valida(resto))
}
/// Versão de assistente/silêncio importável: plausível e não
/// maior que a versão atual do aplicativo.
fn versao_importavel(texto: &str) -> bool {
    crate::version::versao_plausivel(texto)
        && crate::version::version_parts(texto)
            <= crate::version::version_parts(crate::data::VERSION)
}
/// Nome de perfil exportável: limpa o que a importação recusaria
/// (caractere de caminho, tamanho), para exportar sair importável.
fn nome_limpo_exportacao(nome: &str) -> String {
    let limpo: String = nome
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
                || (c as u32) < 32
            {
                '-'
            } else {
                c
            }
        })
        .collect();
    let limpo: String = limpo
        .trim()
        .trim_matches('-')
        .chars()
        .take(crate::validation::LIMITE_NOME_PERFIL)
        .collect();
    let limpo = limpo.trim().to_string();
    if limpo.is_empty() || limpo == "." || limpo == ".." {
        "Perfil".to_string()
    } else {
        limpo
    }
}
fn nomes_vinculos_limpos(nomes: &[String]) -> Vec<String> {
    let mut resultado: Vec<String> = Vec::new();
    for nome in nomes {
        let nome = nome_limpo_exportacao(nome);
        if nome != "Perfil" || nomes.iter().any(|n| n.trim() == "Perfil") {
            if !resultado.contains(&nome) {
                resultado.push(nome);
            }
        }
        if resultado.len() >= LIMITE_VINCULOS_PERFIL {
            break;
        }
    }
    resultado
}
fn aplicativos_exportaveis(aplicativos: &[String]) -> Vec<String> {
    let conhecidos = aplicativos_conhecidos_perfil();
    let mut vistos: Vec<String> = Vec::new();
    for nome in aplicativos {
        let nome = nome.trim().to_lowercase();
        if conhecidos.contains(&nome) && !vistos.contains(&nome) { vistos.push(nome); }
    }
    vistos.sort();
    vistos.truncate(LIMITE_APLICATIVOS_PERFIL);
    vistos
}
fn vinculados_exportaveis(aplicativos: &[String]) -> Vec<String> {
    let mut vistos: Vec<String> = Vec::new();
    for nome in aplicativos {
        let nome = nome.trim().to_lowercase();
        if nome.len() > 4 && nome.ends_with(".exe") && !nome.contains('/') && !nome.contains('\\') && !nome.contains(':')
            && !nao_fecha(&nome) && !is_nao_oferecer(&nome) && !vistos.contains(&nome) {
            vistos.push(nome);
        }
    }
    vistos.sort();
    vistos.truncate(LIMITE_VINCULOS_PERFIL);
    vistos
}
pub fn montar_exportacao_foco(nome: &str, aplicativos: &[String], prioridades_vinculadas: &[String], aplicativos_vinculados: &[String]) -> Value {
    montar_exportacao_foco_completa(nome, aplicativos, prioridades_vinculadas, aplicativos_vinculados, None, None, None)
}
/// Perfil de foco com pasta (grupo) e perfis de CPU/configuração ligados.
pub fn montar_exportacao_foco_completa(nome: &str, aplicativos: &[String], prioridades_vinculadas: &[String], aplicativos_vinculados: &[String],
                                       pasta: Option<&str>, cpu_vinculada: Option<&str>, configuracao_vinculada: Option<&str>) -> Value {
    json!({"formato": FORMATO_PERFIL, "versao_formato": VERSAO_FORMATO_PERFIL, "tipo": "foco",
           "nome": nome_limpo_exportacao(nome), "aplicativos": aplicativos_exportaveis(aplicativos),
           "prioridades_vinculadas": nomes_vinculos_limpos(prioridades_vinculadas),
           "aplicativos_vinculados": vinculados_exportaveis(aplicativos_vinculados),
           "pasta": pasta.map(nome_limpo_exportacao),
           "cpu_vinculada": cpu_vinculada.map(nome_limpo_exportacao),
           "configuracao_vinculada": configuracao_vinculada.map(nome_limpo_exportacao)})
}
/// Ajustes que um perfil de CPU pode guardar (pacote fechado).
pub const AJUSTES_CPU: &[&str] = &["limitador_cpu_ligado","limitador_cpu_opcao","limitador_cpu_personalizado_percent",
    "limitador_cpu_gatilho_seg","afinidade_ligada","afinidade_nucleos_fundo","prioridade_disco_ligada",
    "valvula_escape_ligada","valvula_cpu_propria_percent"];
/// Ajustes que um perfil de configuração do app pode guardar.
pub const AJUSTES_CONFIGURACAO: &[&str] = &["reabrir_fechadas","restaurar_ao_fechar_jogo",
    "perguntar_atualizacao_aberto","intervalo_atualizacao_minutos","limitador_ram_mb",
    "ativar_ao_abrir_jogo","fechar_ocultos","minimizar_ocultos"];
/// Valor de ajuste dentro do tipo e da faixa aceitos, já
/// normalizado (float inteiro vira inteiro onde é contagem).
fn ajuste_valido(chave: &str, v: &Value) -> Option<Value> {
    let inteiro = |min: i64, max: i64| -> Option<Value> {
        v.as_i64()
            .or_else(|| {
                v.as_f64()
                    .filter(|n| n.is_finite() && n.fract() == 0.0)
                    .map(|n| n as i64)
            })
            .filter(|n| (min..=max).contains(n))
            .map(|n| json!(n))
    };
    match chave {
        "limitador_cpu_opcao" => v
            .as_str()
            .filter(|o| ["Meio núcleo", "Um núcleo", "Dois núcleos", "Personalizado"].contains(o))
            .map(|o| json!(o)),
        "limitador_cpu_personalizado_percent" => v
            .as_f64()
            .filter(|n| (0.1..=100.0).contains(n))
            .map(|n| json!(n)),
        "valvula_cpu_propria_percent" => v
            .as_f64()
            .filter(|n| (1.0..=50.0).contains(n))
            .map(|n| json!(n)),
        "limitador_cpu_gatilho_seg" => v
            .as_f64()
            .filter(|n| n.is_finite() && (0.0..=30.0).contains(n))
            .map(|n| json!(n)),
        "afinidade_nucleos_fundo" => inteiro(1, 64),
        "intervalo_atualizacao_minutos" => inteiro(1, 1440),
        "limitador_ram_mb" => v
            .as_f64()
            .filter(|n| (0.0..=65536.0).contains(n))
            .map(|n| json!(n)),
        _ => v.as_bool().map(|b| json!(b)),
    }
}
fn ajustes_limpos(permitidos: &[&str], ajustes: &Value) -> Map<String, Value> {
    let mut limpos = Map::new();
    if let Some(obj) = ajustes.as_object() {
        for chave in permitidos {
            if let Some(v) = obj.get(*chave).and_then(|v| ajuste_valido(chave, v)) {
                limpos.insert(chave.to_string(), v);
            }
        }
    }
    limpos
}
pub fn montar_exportacao_ajustes(tipo: &str, nome: &str, ajustes: &Value, perfis_foco_vinculados: &[String]) -> Value {
    let permitidos = if tipo == "cpu" { AJUSTES_CPU } else { AJUSTES_CONFIGURACAO };
    json!({"formato": FORMATO_PERFIL, "versao_formato": VERSAO_FORMATO_PERFIL, "tipo": tipo,
           "nome": nome_limpo_exportacao(nome),
           "ajustes": ajustes_limpos(permitidos, ajustes),
           "perfis_foco_vinculados": nomes_vinculos_limpos(perfis_foco_vinculados)})
}
/// Chave válida de perfil de prioridade (etapa 15): a Prioridade
/// lista os mesmos aplicativos do Foco, então nível pode ser de
/// conhecido, de identificado ao vivo (`acs.exe`) ou do grupo
/// WebView2 por dono (`webview2:discord.exe`). Prioridade não
/// fecha nada; protegido comum/renascente continua fora, mas
/// serviço de launcher entra (etapa 18). Perfil de
/// foco, que fecha, segue só com a lista conhecida.
fn chave_prioridade_valida(bruto: &str) -> bool {
    let bruto = bruto.trim().to_lowercase();
    if bruto.is_empty() || bruto.len() > LIMITE_NOME_APLICATIVO
        || bruto.contains('/') || bruto.contains('\\') {
        return false;
    }
    let (exe, webview) = if let Some(dono) = bruto.strip_prefix("webview2-orfa:") {
        (dono, true)
    } else if let Some(dono) = bruto.strip_prefix("webview2:") {
        (dono, true)
    } else {
        (bruto.as_str(), false)
    };
    if bruto.contains(':') && !webview {
        return false;
    }
    if webview && exe == "orfa" {
        return bruto.starts_with("webview2:");
    }
    exe.len() > 4
        && exe.ends_with(".exe")
        && !exe.contains(':')
        && !is_protected(exe)
        && !is_nao_oferecer(exe)
        // Dono WebView2 protegido/serviço de launcher não é dono
        // que aparece; prioridade dele não exporta nem importa.
        && !(webview && nao_fecha(exe))
}
pub fn montar_exportacao_prioridade(nome: &str, niveis: &BTreeMap<String, String>, perfis_foco_vinculados: &[String]) -> Value {
    let mut m = Map::new();
    for (k, v) in niveis {
        let k = k.trim().to_lowercase();
        if m.len() >= LIMITE_APLICATIVOS_PERFIL { break; }
        if chave_prioridade_valida(&k) && PRIORITY_LEVELS.iter().any(|(n, _)| n == v) { m.insert(k, json!(v)); }
    }
    json!({"formato": FORMATO_PERFIL, "versao_formato": VERSAO_FORMATO_PERFIL, "tipo": "prioridade",
           "nome": nome_limpo_exportacao(nome), "niveis": m,
           "perfis_foco_vinculados": nomes_vinculos_limpos(perfis_foco_vinculados)})
}
/// Backup de verdade: alem dos perfis, as configuracoes atuais,
/// todos os vinculos de processo (mesmo de perfil nao exportado
/// sozinho), selecoes, permissao do catalogo e ultima ativacao.
pub fn montar_exportacao_geral(ajustes: &Value, vinculos_processo: &BTreeMap<String, String>,
                               perfil_foco_selecionado: Option<&str>,
                               perfil_prioridade_selecionada: Option<&str>,
                               catalogo_permissao: Option<bool>,
                               ultima_ativacao: Option<&Value>) -> Value {
    let permitidos: Vec<&str> = AJUSTES_CPU
        .iter()
        .chain(AJUSTES_CONFIGURACAO.iter())
        .copied()
        .collect();
    // Vínculo, seleção e última ativação validados na exportação:
    // backup do próprio aplicativo sai importável.
    let mut vinculos_limpos: BTreeMap<String, String> = BTreeMap::new();
    for (exe, perfil) in vinculos_processo {
        if vinculos_limpos.len() >= LIMITE_VINCULOS_PERFIL {
            break;
        }
        let exe = exe.trim().to_lowercase();
        if exe.len() > 4
            && exe.len() <= LIMITE_NOME_APLICATIVO
            && exe.ends_with(".exe")
            && !exe.contains('/')
            && !exe.contains('\\')
            && !exe.contains(':')
            && !nao_fecha(&exe)
            && !is_nao_oferecer(&exe)
            && nome_perfil_valido(perfil)
        {
            vinculos_limpos.insert(exe, perfil.trim().to_string());
        }
    }
    let ultima_limpa = ultima_ativacao
        .and_then(|v| validar_ultima_ativacao(Some(v)).ok().flatten())
        .unwrap_or(Value::Null);
    json!({"formato": FORMATO_PERFIL, "versao_formato": VERSAO_FORMATO_PERFIL,
           "tipo": "geral", "nome": "Configurações e vínculos",
           "ajustes": ajustes_limpos(&permitidos, ajustes),
           "vinculos_processo": vinculos_limpos,
           "perfil_foco_selecionado": perfil_foco_selecionado.filter(|n| nome_perfil_valido(n)),
           "perfil_prioridade_selecionada": perfil_prioridade_selecionada.filter(|n| nome_perfil_valido(n)),
           "catalogo_permissao": catalogo_permissao,
           "ultima_ativacao": ultima_limpa})
}
/// Backup de tudo completo: além do geral básico, URL do
/// catálogo, versão do assistente apresentada e atualização
/// silenciada. Sem isso, restaurar o backup perdia essas escolhas.
#[allow(clippy::too_many_arguments)]
pub fn montar_exportacao_geral_completa(ajustes: &Value, vinculos_processo: &BTreeMap<String, String>,
                               perfil_foco_selecionado: Option<&str>,
                               perfil_prioridade_selecionada: Option<&str>,
                               catalogo_permissao: Option<bool>,
                               ultima_ativacao: Option<&Value>,
                               catalogo_url: Option<&str>,
                               assistente_versao_apresentada: Option<&str>,
                               atualizacao_silenciada_ate: Option<&str>) -> Value {
    let mut geral = montar_exportacao_geral(
        ajustes, vinculos_processo, perfil_foco_selecionado,
        perfil_prioridade_selecionada, catalogo_permissao, ultima_ativacao);
    if let Some(obj) = geral.as_object_mut() {
        obj.insert(
            "catalogo_url".into(),
            json!(catalogo_url.filter(|u| catalogo_url_oficial(u))),
        );
        obj.insert(
            "assistente_versao_apresentada".into(),
            json!(assistente_versao_apresentada.filter(|v| versao_importavel(v))),
        );
        obj.insert(
            "atualizacao_silenciada_ate".into(),
            json!(atualizacao_silenciada_ate.filter(|v| versao_importavel(v))),
        );
    }
    geral
}
pub fn montar_exportacao_perfis(exportacoes: Vec<Value>) -> Value {
    json!({"formato": FORMATO_PERFIS, "versao_formato": VERSAO_FORMATO_PERFIL, "perfis": exportacoes})
}

/// Exportar declarando o que ficou de fora: aplicativo fora da
/// lista conhecida, vínculo protegido e nível inválido não somem
/// em silêncio; quem chama mostra a lista para a pessoa.
pub fn montar_exportacao_foco_com_perdas(nome: &str, aplicativos: &[String],
        prioridades_vinculadas: &[String], aplicativos_vinculados: &[String])
    -> (Value, Vec<String>) {
    let mut perdas = Vec::new();
    let conhecidos = aplicativos_conhecidos_perfil();
    for app in aplicativos {
        let limpo = app.trim().to_lowercase();
        if !conhecidos.contains(&limpo) {
            perdas.push(format!("aplicativo '{limpo}' não foi exportado: fora da lista conhecida"));
        }
    }
    for vinculo in aplicativos_vinculados {
        let limpo = vinculo.trim().to_lowercase();
        if !vinculados_exportaveis(std::slice::from_ref(vinculo)).contains(&limpo) {
            perdas.push(format!("vínculo '{limpo}' não foi exportado: caminho, protegido ou nome que não parece aplicativo"));
        }
    }
    for vinculo in prioridades_vinculadas {
        if nome_limpo_exportacao(vinculo) != vinculo.trim() {
            perdas.push(format!(
                "vínculo com perfil de prioridade '{vinculo}' foi ajustado para '{}' na exportação",
                nome_limpo_exportacao(vinculo)
            ));
        }
    }
    if aplicativos_exportaveis(aplicativos).len() >= LIMITE_APLICATIVOS_PERFIL
        && aplicativos.len() > LIMITE_APLICATIVOS_PERFIL
    {
        perdas.push("aplicativos acima do limite do perfil não foram exportados".into());
    }
    if nome_limpo_exportacao(nome) != nome.trim() {
        perdas.push(format!(
            "nome do perfil foi ajustado para '{}' na exportação",
            nome_limpo_exportacao(nome)
        ));
    }
    (montar_exportacao_foco(nome, aplicativos, prioridades_vinculadas, aplicativos_vinculados), perdas)
}
pub fn montar_exportacao_prioridade_com_perdas(nome: &str,
        niveis: &BTreeMap<String, String>, perfis_foco_vinculados: &[String])
    -> (Value, Vec<String>) {
    let mut perdas = Vec::new();
    let mut vistos: BTreeSet<String> = BTreeSet::new();
    for (app, nivel) in niveis {
        if !vistos.insert(app.trim().to_lowercase()) {
            perdas.push(format!("prioridade de '{app}' não foi exportada: repetido com outra caixa"));
        } else if !chave_prioridade_valida(app) {
            perdas.push(format!("prioridade de '{app}' não foi exportada: protegido ou nome inválido"));
        } else if !PRIORITY_LEVELS.iter().any(|(n, _)| n == nivel) {
            perdas.push(format!("prioridade de '{app}' não foi exportada: nível '{nivel}' não existe"));
        }
    }
    for vinculo in perfis_foco_vinculados {
        if nome_limpo_exportacao(vinculo) != vinculo.trim() {
            perdas.push(format!("vínculo com perfil de foco '{vinculo}' foi ajustado na exportação"));
        }
    }
    (montar_exportacao_prioridade(nome, niveis, perfis_foco_vinculados), perdas)
}
pub fn montar_exportacao_ajustes_com_perdas(tipo: &str, nome: &str, ajustes: &Value,
        perfis_foco_vinculados: &[String]) -> (Value, Vec<String>) {
    let permitidos = if tipo == "cpu" { AJUSTES_CPU } else { AJUSTES_CONFIGURACAO };
    let mut perdas = Vec::new();
    if let Some(obj) = ajustes.as_object() {
        for (chave, valor) in obj {
            if !permitidos.contains(&chave.as_str()) {
                perdas.push(format!("ajuste '{chave}' não foi exportado: não faz parte deste perfil"));
            } else if ajuste_valido(chave, valor).is_none() {
                perdas.push(format!("ajuste '{chave}' não foi exportado: valor fora do aceito"));
            }
        }
    }
    for vinculo in perfis_foco_vinculados {
        if nome_limpo_exportacao(vinculo) != vinculo.trim() {
            perdas.push(format!("vínculo com perfil de foco '{vinculo}' foi ajustado na exportação"));
        }
    }
    (montar_exportacao_ajustes(tipo, nome, ajustes, perfis_foco_vinculados), perdas)
}

/// Backup geral declarando o que ficou de fora.
#[allow(clippy::too_many_arguments)]
pub fn montar_exportacao_geral_com_perdas(
    ajustes: &Value,
    vinculos_processo: &BTreeMap<String, String>,
    perfil_foco_selecionado: Option<&str>,
    perfil_prioridade_selecionada: Option<&str>,
    catalogo_permissao: Option<bool>,
    ultima_ativacao: Option<&Value>,
    catalogo_url: Option<&str>,
    assistente_versao_apresentada: Option<&str>,
    atualizacao_silenciada_ate: Option<&str>,
) -> (Value, Vec<String>) {
    let mut perdas = Vec::new();
    let permitidos: Vec<&str> = AJUSTES_CPU
        .iter()
        .chain(AJUSTES_CONFIGURACAO.iter())
        .copied()
        .collect();
    if let Some(obj) = ajustes.as_object() {
        for (chave, valor) in obj {
            if !permitidos.contains(&chave.as_str()) {
                perdas.push(format!("ajuste '{chave}' não foi exportado: não faz parte do backup"));
            } else if ajuste_valido(chave, valor).is_none() {
                perdas.push(format!("ajuste '{chave}' não foi exportado: valor fora do aceito"));
            }
        }
    }
    for (exe, perfil) in vinculos_processo {
        let limpo = exe.trim().to_lowercase();
        if limpo.len() <= 4
            || !limpo.ends_with(".exe")
            || limpo.contains('/')
            || limpo.contains('\\')
            || limpo.contains(':')
            || nao_fecha(&limpo)
            || is_nao_oferecer(&limpo)
            || !nome_perfil_valido(perfil)
        {
            perdas.push(format!("vínculo '{exe}' não foi exportado: nome ou perfil inválido"));
        }
    }
    if vinculos_processo.len() > LIMITE_VINCULOS_PERFIL {
        perdas.push("vínculos acima do limite não foram exportados".into());
    }
    if let Some(url) = catalogo_url {
        if !catalogo_url_oficial(url) {
            perdas.push("URL do catálogo fora do oficial não foi exportada".into());
        }
    }
    for (rotulo, versao) in [
        ("versão do assistente", assistente_versao_apresentada),
        ("atualização silenciada", atualizacao_silenciada_ate),
    ] {
        if let Some(v) = versao {
            if !versao_importavel(v) {
                perdas.push(format!("{rotulo} '{v}' não foi exportada: versão que não confere"));
            }
        }
    }
    if let Some(ultima) = ultima_ativacao {
        if !ultima.is_null() && validar_ultima_ativacao(Some(ultima)).is_err() {
            perdas.push("última ativação não foi exportada: registro fora do padrão".into());
        }
    }
    (
        montar_exportacao_geral_completa(
            ajustes,
            vinculos_processo,
            perfil_foco_selecionado,
            perfil_prioridade_selecionada,
            catalogo_permissao,
            ultima_ativacao,
            catalogo_url,
            assistente_versao_apresentada,
            atualizacao_silenciada_ate,
        ),
        perdas,
    )
}
fn validar_nome(nome: Option<&Value>) -> Result<String, String> {
    let nome = nome.and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if nome.is_empty() { return Err("O arquivo não diz o nome do perfil.".into()); }
    if !nome_perfil_valido(&nome) {
        return Err("O nome do perfil no arquivo é longo demais ou tem caractere que não pode entrar em nome de perfil.".into());
    }
    Ok(nome)
}
fn validar_aplicativo(nome: &Value) -> Result<String, String> {
    let bruto = nome.as_str().unwrap_or("").trim().to_lowercase();
    if bruto.is_empty() { return Err("O arquivo tem aplicativo sem nome.".into()); }
    if bruto.len() > LIMITE_NOME_APLICATIVO || bruto.contains('/') || bruto.contains('\\') || bruto.contains(':') {
        return Err(format!("O aplicativo '{}' no arquivo não parece nome de aplicativo.", &bruto.chars().take(60).collect::<String>()));
    }
    if !aplicativos_conhecidos_perfil().contains(&bruto) {
        return Err(format!("O aplicativo '{bruto}' não está na lista conhecida do Modo Foco, então o perfil não foi importado. Só entra aplicativo que o Modo Foco já conhece."));
    }
    Ok(bruto)
}
fn validar_vinculos(vinculos: Option<&Value>, existentes: &BTreeSet<String>, rotulo: &str) -> Result<Vec<String>, String> {
    let Some(v) = vinculos else { return Ok(vec![]) };
    let Some(lista) = v.as_array() else { return Err(format!("O arquivo tem {rotulo} em formato errado.")) };
    if lista.len() > LIMITE_VINCULOS_PERFIL {
        return Err("O arquivo traz vínculo demais para um perfil só. Nada foi importado.".into());
    }
    let mut resultado: Vec<String> = Vec::new();
    for item in lista {
        let nome = item.as_str().unwrap_or("").trim().to_string();
        if nome.is_empty() { return Err(format!("O arquivo tem {rotulo} sem nome.")); }
        if !nome_perfil_valido(&nome) { return Err(format!("O arquivo tem {rotulo} longo demais ou com caractere proibido.")); }
        if !existentes.contains(&nome) {
            return Err(format!("O perfil é ligado ao perfil '{nome}', que não existe neste computador nem veio no mesmo arquivo. Crie esse perfil antes, peça o arquivo com ele junto ou sem esse vínculo. Nada foi importado."));
        }
        if !resultado.contains(&nome) { resultado.push(nome); }
    }
    Ok(resultado)
}
fn validar_aplicativos_vinculados(valor: Option<&Value>) -> Result<Vec<String>, String> {
    let Some(v) = valor else { return Ok(vec![]) };
    let Some(lista) = v.as_array() else {
        return Err("O arquivo tem vínculo de aplicativo em formato errado. Nada foi importado.".into())
    };
    if lista.len() > LIMITE_VINCULOS_PERFIL {
        return Err("O arquivo traz vínculo de aplicativo demais para um perfil só. Nada foi importado.".into());
    }
    let mut resultado: Vec<String> = Vec::new();
    for bruto in lista {
        let nome = bruto.as_str().unwrap_or("").trim().to_lowercase();
        if nome.is_empty() { return Err("O arquivo tem vínculo de aplicativo sem nome. Nada foi importado.".into()); }
        if nome.len() <= 4 || nome.len() > LIMITE_NOME_APLICATIVO || !nome.ends_with(".exe")
            || nome.contains('/') || nome.contains('\\') || nome.contains(':') || !entrada_texto_valida(&nome)
            || nao_fecha(&nome) || is_nao_oferecer(&nome) {
            return Err(format!("O vínculo '{}' no arquivo não parece nome de aplicativo. Vínculo é só o nome, tipo bf4.exe, sem caminho. Nada foi importado.", nome.chars().take(60).collect::<String>()));
        }
        if !resultado.contains(&nome) { resultado.push(nome); }
    }
    resultado.sort();
    Ok(resultado)
}
fn validar_nome_opcional(valor: Option<&Value>, rotulo: &str) -> Result<Option<String>, String> {
    match valor {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let nome = v.as_str().unwrap_or("").trim().to_string();
            if nome.is_empty() || !nome_perfil_valido(&nome) {
                return Err(format!("O arquivo tem {rotulo} com nome que não pode entrar. Nada foi importado."));
            }
            Ok(Some(nome))
        }
    }
}
fn validar_ligacao_unica(valor: Option<&Value>, existentes: &BTreeSet<String>, rotulo: &str) -> Result<Option<String>, String> {
    let nome = validar_nome_opcional(valor, rotulo)?;
    if let Some(n) = &nome {
        if !existentes.contains(n) {
            return Err(format!("O perfil é ligado ao {rotulo} '{n}', que não existe neste computador nem veio no mesmo arquivo. Nada foi importado."));
        }
    }
    Ok(nome)
}
/// Pacote fechado de ajustes: só chave conhecida, tipo e faixa certos.
fn validar_ajustes(tipo: &str, valor: Option<&Value>) -> Result<Value, String> {
    let obj = valor.and_then(|v| v.as_object())
        .ok_or("O arquivo não traz os ajustes do perfil. Nada foi importado.")?;
    let permitidos: Vec<&str> = match tipo {
        "cpu" => AJUSTES_CPU.to_vec(),
        "geral" => AJUSTES_CPU.iter().chain(AJUSTES_CONFIGURACAO.iter()).copied().collect(),
        _ => AJUSTES_CONFIGURACAO.to_vec(),
    };
    let mut limpos = Map::new();
    for (chave, v) in obj {
        if !permitidos.contains(&chave.as_str()) {
            return Err(format!("O arquivo traz o ajuste '{chave}', que não faz parte de perfil de {}. Nada foi importado.",
                                 if tipo == "cpu" { "CPU" } else { "configuração" }));
        }
        let Some(limpo) = ajuste_valido(chave, v) else {
            return Err(format!("O ajuste '{chave}' no arquivo está fora do valor aceito. Nada foi importado."));
        };
        limpos.insert(chave.clone(), limpo);
    }
    Ok(Value::Object(limpos))
}
fn validar_texto_opcional(valor: Option<&Value>, rotulo: &str, limite: usize)
    -> Result<Option<String>, String> {
    match valor {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let texto = v.as_str().ok_or_else(|| {
                format!("O backup tem {rotulo} em formato errado. Nada foi importado.")
            })?;
            if texto.chars().count() > limite || !entrada_texto_valida(texto) {
                return Err(format!(
                    "O backup tem {rotulo} longo demais ou com caractere proibido. Nada foi importado."));
            }
            Ok(Some(texto.to_string()))
        }
    }
}
/// Última ativação do backup: só os campos que o registro tem,
/// sem caminho plantado nem ajuste fora do pacote.
fn validar_ultima_ativacao(valor: Option<&Value>) -> Result<Option<Value>, String> {
    let Some(v) = valor else { return Ok(None) };
    if v.is_null() { return Ok(None); }
    let obj = v.as_object()
        .ok_or("O backup tem última ativação em formato errado. Nada foi importado.")?;
    for chave in obj.keys() {
        if !["quando", "perfil", "fechados", "reabrir_sem_janela", "configuracoes"]
            .contains(&chave.as_str())
        {
            return Err("O backup tem última ativação com informação fora do padrão. Nada foi importado.".into());
        }
    }
    // Devolve objeto limpo, só com o que conferiu, nunca o
    // original plantado no arquivo.
    let mut limpo = Map::new();
    if let Some(quando) = obj.get("quando") {
        if !quando.is_null() {
            let agora = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            match quando.as_f64() {
                Some(n) if n.is_finite() && n >= 0.0 && n <= agora + 86400.0 => {
                    limpo.insert("quando".into(), json!(n));
                }
                _ => {
                    return Err("O backup tem última ativação com data errada. Nada foi importado.".into());
                }
            }
        }
    }
    if let Some(perfil) = obj.get("perfil") {
        if !perfil.is_null() {
            match perfil.as_str().map(|n| n.trim()) {
                Some(nome) if nome_perfil_valido(nome) => {
                    limpo.insert("perfil".into(), json!(nome));
                }
                _ => {
                    return Err("O backup tem última ativação com perfil errado. Nada foi importado.".into());
                }
            }
        }
    }
    for campo in ["fechados", "reabrir_sem_janela"] {
        if let Some(lista) = obj.get(campo) {
            if lista.is_null() {
                continue;
            }
            let lista = lista.as_array()
                .ok_or("O backup tem última ativação em formato errado. Nada foi importado.")?;
            if lista.len() > LIMITE_APLICATIVOS_PERFIL {
                return Err("O backup tem última ativação com aplicativo demais. Nada foi importado.".into());
            }
            let mut nomes: Vec<String> = Vec::new();
            for item in lista {
                let nome = item.as_str().unwrap_or("").trim().to_lowercase();
                // Nome de aplicativo de verdade ou chave WebView2
                // de dono válido: vazio, ".." e Explorer não entram.
                let valido = if nome.starts_with("webview2:") || nome.starts_with("webview2-orfa:") {
                    chave_prioridade_valida(&nome)
                } else {
                    nome.len() > 4
                        && nome.len() <= LIMITE_NOME_APLICATIVO
                        && nome.ends_with(".exe")
                        && !nome.contains('/')
                        && !nome.contains('\\')
                        && !nome.contains(':')
                        && entrada_texto_valida(&nome)
                        && !nao_fecha(&nome)
                        && !is_nao_oferecer(&nome)
                };
                if !valido {
                    return Err("O backup tem última ativação com caminho plantado. Nada foi importado.".into());
                }
                if !nomes.contains(&nome) {
                    nomes.push(nome);
                }
            }
            limpo.insert(campo.into(), json!(nomes));
        }
    }
    if let Some(configuracoes) = obj.get("configuracoes") {
        if !configuracoes.is_null() {
            let limpas = validar_ajustes("geral", Some(configuracoes))?;
            limpo.insert("configuracoes".into(), limpas);
        }
    }
    Ok(Some(Value::Object(limpo)))
}
fn validar_versao(dados: &Value) -> Result<(), String> {
    match dados.get("versao_formato").and_then(|v| v.as_u64()) {
        Some(v) if v >= 1 && v <= VERSAO_FORMATO_PERFIL => Ok(()),
        Some(_) => Err("Esse perfil foi exportado por uma versão mais nova do Modo Foco. Atualize o aplicativo para conseguir importar.".into()),
        None => Err("O arquivo não diz a versão do formato do perfil.".into()),
    }
}

pub fn validar_importacao(dados: &Value, foco_existentes: &BTreeSet<String>, prio_existentes: &BTreeSet<String>,
                          foco_no_arquivo: &BTreeSet<String>, prio_no_arquivo: &BTreeSet<String>) -> Result<Value, String> {
    validar_importacao_completa(dados, foco_existentes, prio_existentes, &BTreeSet::new(), &BTreeSet::new(),
                               foco_no_arquivo, prio_no_arquivo, &BTreeSet::new(), &BTreeSet::new())
}
#[allow(clippy::too_many_arguments)]
pub fn validar_importacao_completa(dados: &Value, foco_existentes: &BTreeSet<String>, prio_existentes: &BTreeSet<String>,
                          cpu_existentes: &BTreeSet<String>, config_existentes: &BTreeSet<String>,
                          foco_no_arquivo: &BTreeSet<String>, prio_no_arquivo: &BTreeSet<String>,
                          cpu_no_arquivo: &BTreeSet<String>, config_no_arquivo: &BTreeSet<String>) -> Result<Value, String> {
    if dados.get("formato").and_then(|v| v.as_str()) != Some(FORMATO_PERFIL) {
        return Err("Esse arquivo não é um perfil do Modo Foco. Peça para a pessoa exportar o perfil pelo botão Exportar perfil.".into());
    }
    validar_versao(dados)?;
    let tipo = dados.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
    if !["foco", "prioridade", "cpu", "configuracao", "geral"].contains(&tipo) {
        return Err("O arquivo não diz se o perfil é de foco, de prioridade, de CPU ou de configuração.".into());
    }
    let campos: BTreeSet<&str> = match tipo {
        "foco" => ["formato","versao_formato","tipo","nome","aplicativos","prioridades_vinculadas","aplicativos_vinculados","pasta","cpu_vinculada","configuracao_vinculada"].into_iter().collect(),
        "prioridade" => ["formato","versao_formato","tipo","nome","niveis","perfis_foco_vinculados"].into_iter().collect(),
        "geral" => ["formato","versao_formato","tipo","nome","ajustes","vinculos_processo","perfil_foco_selecionado","perfil_prioridade_selecionada","catalogo_permissao","ultima_ativacao","catalogo_url","assistente_versao_apresentada","atualizacao_silenciada_ate"].into_iter().collect(),
        _ => ["formato","versao_formato","tipo","nome","ajustes","perfis_foco_vinculados"].into_iter().collect(),
    };
    if let Some(obj) = dados.as_object() {
        if obj.keys().any(|k| !campos.contains(k.as_str())) {
            return Err("O arquivo traz informação fora do padrão de perfil do Modo Foco. Nada foi importado.".into());
        }
    }
    let nome = validar_nome(dados.get("nome"))?;
    if tipo == "foco" {
        let aplicativos = dados.get("aplicativos").and_then(|v| v.as_array())
            .ok_or("O arquivo não traz a lista de aplicativos do perfil.")?;
        if aplicativos.len() > LIMITE_APLICATIVOS_PERFIL {
            return Err("O arquivo traz aplicativo demais para um perfil só. Nada foi importado.".into());
        }
        let mut validados: Vec<String> = Vec::new();
        for bruto in aplicativos {
            let app = validar_aplicativo(bruto)?;
            if !validados.contains(&app) { validados.push(app); }
        }
        let existentes: BTreeSet<String> = prio_existentes.union(prio_no_arquivo).cloned().collect();
        let vinculos = validar_vinculos(dados.get("prioridades_vinculadas"), &existentes, "vínculo com perfil de prioridade")?;
        let vinculados = validar_aplicativos_vinculados(dados.get("aplicativos_vinculados"))?;
        let pasta = validar_nome_opcional(dados.get("pasta"), "pasta")?;
        let cpu_exist: BTreeSet<String> = cpu_existentes.union(cpu_no_arquivo).cloned().collect();
        let cpu = validar_ligacao_unica(dados.get("cpu_vinculada"), &cpu_exist, "perfil de CPU")?;
        let cfg_exist: BTreeSet<String> = config_existentes.union(config_no_arquivo).cloned().collect();
        let cfg = validar_ligacao_unica(dados.get("configuracao_vinculada"), &cfg_exist, "perfil de configuração")?;
        return Ok(montar_exportacao_foco_completa(&nome, &validados, &vinculos, &vinculados,
                                                 pasta.as_deref(), cpu.as_deref(), cfg.as_deref()));
    }
    if tipo == "geral" {
        let ajustes = validar_ajustes(tipo, dados.get("ajustes"))?;
        let foco_exist: BTreeSet<String> = foco_existentes.union(foco_no_arquivo).cloned().collect();
        let prio_exist: BTreeSet<String> = prio_existentes.union(prio_no_arquivo).cloned().collect();
        let mut vinculos: BTreeMap<String, String> = BTreeMap::new();
        if let Some(obj) = dados.get("vinculos_processo") {
            let obj = obj.as_object().ok_or("O backup tem vínculos em formato errado. Nada foi importado.")?;
            if obj.len() > LIMITE_VINCULOS_PERFIL {
                return Err("O backup traz vínculo demais. Nada foi importado.".into());
            }
            for (exe, perfil) in obj {
                let exe = exe.trim().to_lowercase();
                let perfil = perfil.as_str().unwrap_or("").trim().to_string();
                if exe.len() <= 4 || exe.len() > LIMITE_NOME_APLICATIVO || !exe.ends_with(".exe")
                    || exe.contains('/') || exe.contains('\\') || exe.contains(':')
                    || nao_fecha(&exe) || is_nao_oferecer(&exe) {
                    return Err(format!("O vínculo '{exe}' do backup não pode entrar. Nada foi importado."));
                }
                if !foco_exist.contains(&perfil) {
                    return Err(format!("O backup vincula '{exe}' ao perfil '{perfil}', que não existe aqui nem veio no arquivo. Nada foi importado."));
                }
                vinculos.insert(exe, perfil);
            }
        }
        let sel_foco = validar_ligacao_unica(dados.get("perfil_foco_selecionado"), &foco_exist, "perfil de foco selecionado")?;
        let sel_prio = validar_ligacao_unica(dados.get("perfil_prioridade_selecionada"), &prio_exist, "perfil de prioridade selecionada")?;
        let permissao = match dados.get("catalogo_permissao") {
            None | Some(Value::Null) => None,
            Some(v) => Some(v.as_bool().ok_or("O backup tem permissão do catálogo em formato errado. Nada foi importado.")?),
        };
        let ultima = validar_ultima_ativacao(dados.get("ultima_ativacao"))?;
        let catalogo_url = validar_texto_opcional(dados.get("catalogo_url"), "URL do catálogo", 500)?;
        if let Some(url) = &catalogo_url {
            if !catalogo_url_oficial(url) {
                return Err("A URL do catálogo no backup não é a do site oficial do Modo Foco. Nada foi importado.".into());
            }
        }
        let assistente = validar_texto_opcional(
            dados.get("assistente_versao_apresentada"), "versão do assistente", 32)?
            .filter(|v| !v.trim().is_empty());
        if let Some(v) = &assistente {
            if !versao_importavel(v) {
                return Err("A versão do assistente no backup não confere com este aplicativo. Nada foi importado.".into());
            }
        }
        let silenciada = validar_texto_opcional(
            dados.get("atualizacao_silenciada_ate"), "atualização silenciada", 32)?
            .filter(|v| !v.trim().is_empty());
        if let Some(v) = &silenciada {
            if !versao_importavel(v) {
                return Err("A versão silenciada no backup não confere com este aplicativo. Nada foi importado.".into());
            }
        }
        return Ok(montar_exportacao_geral_completa(&ajustes, &vinculos, sel_foco.as_deref(),
                                          sel_prio.as_deref(), permissao, ultima.as_ref(),
                                          catalogo_url.as_deref(), assistente.as_deref(),
                                          silenciada.as_deref()));
    }
    if tipo == "cpu" || tipo == "configuracao" {
        let ajustes = validar_ajustes(tipo, dados.get("ajustes"))?;
        let existentes: BTreeSet<String> = foco_existentes.union(foco_no_arquivo).cloned().collect();
        let vinculos = validar_vinculos(dados.get("perfis_foco_vinculados"), &existentes, "vínculo com perfil de foco")?;
        return Ok(montar_exportacao_ajustes(tipo, &nome, &ajustes, &vinculos));
    }
    let niveis = dados.get("niveis").and_then(|v| v.as_object())
        .ok_or("O arquivo não traz os níveis de prioridade do perfil.")?;
    if niveis.len() > LIMITE_APLICATIVOS_PERFIL {
        return Err("O arquivo traz aplicativo demais para um perfil só. Nada foi importado.".into());
    }
    let mut validados: BTreeMap<String, String> = BTreeMap::new();
    for (bruto, nivel) in niveis {
        let app = bruto.trim().to_lowercase();
        if !chave_prioridade_valida(&app) {
            return Err(format!("O aplicativo '{app}' no arquivo não pode receber prioridade (protegido, renascente ou nome que não parece aplicativo). Nada foi importado."));
        }
        if validados.contains_key(&app) {
            return Err(format!("O aplicativo '{app}' aparece mais de uma vez no arquivo, com nível repetido ou diferente. Nada foi importado."));
        }
        let nivel_txt = nivel.as_str().unwrap_or("");
        if !PRIORITY_LEVELS.iter().any(|(n, _)| *n == nivel_txt) {
            return Err(format!("O nível '{nivel_txt}' do aplicativo '{app}' não existe. Os níveis são: Tempo real, Alta, Acima do normal, Normal, Abaixo do normal e Baixa. Nada foi importado."));
        }
        validados.insert(app, nivel_txt.to_string());
    }
    let existentes: BTreeSet<String> = foco_existentes.union(foco_no_arquivo).cloned().collect();
    let vinculos = validar_vinculos(dados.get("perfis_foco_vinculados"), &existentes, "vínculo com perfil de foco")?;
    Ok(montar_exportacao_prioridade(&nome, &validados, &vinculos))
}

pub fn validar_importacoes(dados: &Value, foco_existentes: &BTreeSet<String>, prio_existentes: &BTreeSet<String>) -> Result<Vec<Value>, String> {
    validar_importacoes_completa(dados, foco_existentes, prio_existentes, &BTreeSet::new(), &BTreeSet::new())
}
pub fn validar_importacoes_completa(dados: &Value, foco_existentes: &BTreeSet<String>, prio_existentes: &BTreeSet<String>,
                                    cpu_existentes: &BTreeSet<String>, config_existentes: &BTreeSet<String>) -> Result<Vec<Value>, String> {
    if dados.get("formato").and_then(|v| v.as_str()) != Some(FORMATO_PERFIS) {
        return validar_importacao_completa(dados, foco_existentes, prio_existentes, cpu_existentes, config_existentes,
                                           &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new()).map(|e| vec![e]);
    }
    if let Some(obj) = dados.as_object() {
        if obj.keys().any(|k| !["formato","versao_formato","perfis"].contains(&k.as_str())) {
            return Err("O arquivo traz informação fora do padrão de perfis do Modo Foco. Nada foi importado.".into());
        }
    }
    validar_versao(dados)?;
    let perfis = dados.get("perfis").and_then(|v| v.as_array())
        .filter(|p| !p.is_empty())
        .ok_or("O arquivo não traz nenhum perfil para importar.")?;
    if perfis.len() > LIMITE_PERFIS_ARQUIVO {
        return Err("O arquivo traz perfil demais de uma vez. Nada foi importado.".into());
    }
    let mut foco_no_arquivo = BTreeSet::new();
    let mut prio_no_arquivo = BTreeSet::new();
    let mut cpu_no_arquivo = BTreeSet::new();
    let mut config_no_arquivo = BTreeSet::new();
    let mut vistos: BTreeSet<(String, String)> = BTreeSet::new();
    let mut gerais = 0usize;
    let mut entradas = 0usize;
    for (i, item) in perfis.iter().enumerate() {
        if !item.is_object() {
            return Err(format!("O perfil número {} do arquivo está fora do padrão. Nada foi importado.", i + 1));
        }
        let tipo = item.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
        if ["foco", "prioridade", "cpu", "configuracao", "geral"].contains(&tipo) {
            if tipo == "geral" {
                gerais += 1;
                if gerais > 1 {
                    return Err("O arquivo traz dois backups gerais. Nada foi importado.".into());
                }
            }
            if let Ok(nome) = validar_nome(item.get("nome")) {
                if !vistos.insert((tipo.to_string(), nome.to_lowercase())) {
                    let rotulo = match tipo { "foco" => "de foco", "prioridade" => "de prioridade", "cpu" => "de CPU", "geral" => "geral", _ => "de configuração" };
                    return Err(format!("O arquivo traz dois perfis {rotulo} com o mesmo nome, '{}'. Nada foi importado.", nome_exibicao(&nome, 60)));
                }
                match tipo {
                    "foco" => { foco_no_arquivo.insert(nome); }
                    "prioridade" => { prio_no_arquivo.insert(nome); }
                    "cpu" => { cpu_no_arquivo.insert(nome); }
                    "configuracao" => { config_no_arquivo.insert(nome); }
                    // Backup geral não é perfil de configuração:
                    // não entra em conjunto nenhum de nomes.
                    _ => {}
                }
            }
        }
        // Conta tudo que entra: aplicativos, níveis, ajustes e
        // vínculos de todos os tipos (500 perfis x 500 vínculos
        // não passa despercebido).
        if let Some(obj) = item.as_object() {
            for (chave, valor) in obj {
                if matches!(chave.as_str(), "formato" | "versao_formato" | "tipo" | "nome") {
                    continue;
                }
                entradas += valor
                    .as_array()
                    .map(|a| a.len())
                    .unwrap_or_else(|| valor.as_object().map(|o| o.len()).unwrap_or(1));
            }
        }
    }
    if entradas > LIMITE_ENTRADAS_ARQUIVO_PERFIS {
        return Err("O arquivo traz aplicativo demais de uma vez. Nada foi importado.".into());
    }
    let mut exportacoes = Vec::new();
    for (i, item) in perfis.iter().enumerate() {
        match validar_importacao_completa(item, foco_existentes, prio_existentes, cpu_existentes, config_existentes, &foco_no_arquivo, &prio_no_arquivo, &cpu_no_arquivo, &config_no_arquivo) {
            Ok(e) => exportacoes.push(e),
            Err(erro) => {
                let quem = match item.get("nome").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                    Some(nome) => format!("O perfil '{}' do arquivo não foi aceito: ", nome_exibicao(nome, 60)),
                    None => format!("O perfil número {} do arquivo não foi aceito: ", i + 1),
                };
                return Err(format!("{quem}{erro} Nada foi importado."));
            }
        }
    }
    Ok(exportacoes)
}

/// Validação com a prévia completa: exportações validadas +
/// alertas obrigatórios para a tela mostrar antes de aplicar.
/// É esta que a ponte deve usar; as versões sem alertas existem
/// por compatibilidade e descartam os alertas.
pub fn validar_importacoes_com_alertas(
    dados: &Value,
    foco_existentes: &BTreeSet<String>,
    prio_existentes: &BTreeSet<String>,
) -> Result<PreviaImportacao, String> {
    validar_importacoes_completa_com_alertas(
        dados, foco_existentes, prio_existentes, &BTreeSet::new(), &BTreeSet::new(),
    )
}
pub fn validar_importacoes_completa_com_alertas(
    dados: &Value,
    foco_existentes: &BTreeSet<String>,
    prio_existentes: &BTreeSet<String>,
    cpu_existentes: &BTreeSet<String>,
    config_existentes: &BTreeSet<String>,
) -> Result<PreviaImportacao, String> {
    let exportacoes = validar_importacoes_completa(
        dados, foco_existentes, prio_existentes, cpu_existentes, config_existentes,
    )?;
    let alertas = exportacoes.iter().flat_map(alertas_da_exportacao).collect();
    Ok(PreviaImportacao { exportacoes, alertas })
}
pub fn nome_disponivel(nome: &str, existentes: &BTreeSet<String>) -> String {
    // Unicidade sem diferenciar caixa e dentro do limite de nome
    // de perfil: nome gerado não pode ser recusado na importação.
    let limite = crate::validation::LIMITE_NOME_PERFIL;
    let ocupados: BTreeSet<String> =
        existentes.iter().map(|n| n.trim().to_lowercase()).collect();
    let base: String = nome.trim().chars().take(limite).collect();
    let base = base.trim().to_string();
    if !ocupados.contains(&base.to_lowercase()) {
        return base;
    }
    let mut n = 1usize;
    loop {
        let sufixo = format!(" ({n})");
        let corte = limite.saturating_sub(sufixo.chars().count());
        let inicio: String = base.chars().take(corte).collect();
        let candidato = format!("{}{}", inicio.trim_end(), sufixo);
        if !ocupados.contains(&candidato.to_lowercase()) {
            return candidato;
        }
        n += 1;
    }
}

pub fn nome_arquivo_perfil(tipo: &str, nome: &str) -> String {
    let mut slug = String::new();
    let mut ultimo_hifen = true;
    for c in nome.to_lowercase().chars() {
        // Acento vira a letra sem acento, não hífen:
        // "Configuração" -> "configuracao".
        if ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            outro => outro,
        };
        if c.is_ascii_alphanumeric() { slug.push(c); ultimo_hifen = false; }
        else if !ultimo_hifen { slug.push('-'); ultimo_hifen = true; }
    }
    let slug: String = slug.trim_matches('-').chars().take(60).collect();
    let slug = slug.trim_matches('-');
    format!("modo-foco-{tipo}-{}.json", if slug.is_empty() { "perfil" } else { slug })
}
pub fn nomes_arquivos_exportacao(exportacoes: &[Value], existentes: &[String], substituir_existentes: bool) -> Vec<String> {
    let mut usados: BTreeSet<String> = if substituir_existentes { BTreeSet::new() }
        else { existentes.iter().map(|n| n.to_lowercase()).collect() };
    let mut nomes = Vec::new();
    for e in exportacoes {
        let base = nome_arquivo_perfil(e["tipo"].as_str().unwrap_or(""), e["nome"].as_str().unwrap_or(""));
        let mut candidato = base.clone();
        let mut numero = 2;
        while usados.contains(&candidato.to_lowercase()) {
            candidato = format!("{} ({numero}).json", &base[..base.len() - 5]);
            numero += 1;
        }
        usados.insert(candidato.to_lowercase());
        nomes.push(candidato);
    }
    nomes
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn valido_e_invalido() {
        let ok = montar_exportacao_foco("Teste", &["chrome.exe".into()], &[], &["jogo.exe".into()]);
        assert!(validar_importacoes(&ok, &BTreeSet::new(), &BTreeSet::new()).is_ok());
        let ruim = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"foco","nome":"X","aplicativos":["qualquercoisa.exe"]});
        assert!(validar_importacoes(&ruim, &BTreeSet::new(), &BTreeSet::new()).is_err());
        let caminho = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"foco","nome":"X","aplicativos":["chrome.exe"],"aplicativos_vinculados":["C:/Windows/System32/cmd.exe"]});
        assert!(validar_importacoes(&caminho, &BTreeSet::new(), &BTreeSet::new()).is_err());
    }
    #[test] fn arquivo_antigo_v1() {
        let v1 = json!({"formato":FORMATO_PERFIL,"versao_formato":1,"tipo":"foco","nome":"Velho","aplicativos":["chrome.exe"]});
        assert!(validar_importacoes(&v1, &BTreeSet::new(), &BTreeSet::new()).is_ok());
    }
    #[test] fn cpu_config_e_nome_repetido_vira_um() {
        let cpu = montar_exportacao_ajustes("cpu", "Limitador 5%", &json!({"limitador_cpu_personalizado_percent":5.0,"limitador_cpu_gatilho_seg":1,"chave_estranha":true}), &["Assetto Corsa".into()]);
        assert!(cpu["ajustes"].get("chave_estranha").is_none());
        let foco = montar_exportacao_foco_completa("Assetto Corsa", &["chrome.exe".into()], &[], &[], Some("Jogos"), Some("Limitador 5%"), None);
        let arquivo = montar_exportacao_perfis(vec![foco, cpu]);
        let ok = validar_importacoes_completa(&arquivo, &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new()).unwrap();
        let (finais, _p, _d, _v, extras, _g) = aplicar_importacoes_completa(&ok, &json!({"Assetto Corsa":[]}), &json!({}),
            &[false, false], &BTreeMap::new(), &json!({"perfis_cpu":{"Limitador 5%":{}}}));
        assert_eq!(finais[0].1, "Assetto Corsa (1)");
        assert_eq!(finais[1].1, "Limitador 5% (1)");
        assert_eq!(extras["ligacoes_cpu"]["Assetto Corsa (1)"], "Limitador 5% (1)");
        assert_eq!(extras["grupos_perfis_foco"]["Jogos"][0], "Assetto Corsa (1)");
        // ajuste fora da faixa no arquivo recusa (exportar limpa
        // antes, então o arquivo ruim é montado à mão)
        let ruim = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"cpu","nome":"X",
            "ajustes":{"limitador_cpu_gatilho_seg":99},"perfis_foco_vinculados":[]});
        assert!(validar_importacoes_completa(&ruim, &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new()).is_err());
    }
    #[test] fn prioridade_de_identificado_exporta_e_importa() {
        // Etapa 15: nível salvo para o Assetto (identificado ao
        // vivo) e para WebView2 por dono não some na exportação
        // nem é recusado na importação. Protegido continua fora.
        let niveis: BTreeMap<String, String> = [
            ("acs.exe".to_string(), "Alta".to_string()),
            ("webview2:discord.exe".to_string(), "Baixa".to_string()),
            ("eabackgroundservice.exe".to_string(), "Baixa".to_string()),
            ("explorer.exe".to_string(), "Alta".to_string()),
            ("searchhost.exe".to_string(), "Alta".to_string()),
        ].into_iter().collect();
        let arquivo = montar_exportacao_prioridade("Kart", &niveis, &[]);
        assert_eq!(arquivo["niveis"]["acs.exe"], "Alta");
        assert_eq!(arquivo["niveis"]["webview2:discord.exe"], "Baixa");
        assert_eq!(arquivo["niveis"]["eabackgroundservice.exe"], "Baixa");
        assert!(arquivo["niveis"].get("explorer.exe").is_none());
        assert!(arquivo["niveis"].get("searchhost.exe").is_none());
        assert!(validar_importacoes(&arquivo, &BTreeSet::new(), &BTreeSet::new()).is_ok());
        let ruim = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"prioridade","nome":"Ruim","niveis":{"explorer.exe":"Alta"}});
        assert!(validar_importacoes(&ruim, &BTreeSet::new(), &BTreeSet::new()).is_err());
    }
    #[test] fn importar_com_dado_existente_torto_nao_da_panic() {
        let foco = montar_exportacao_foco_completa("Jogo", &["chrome.exe".into()],
            &["Prio".into()], &["jogo.exe".into()], Some("Pasta"), Some("Cpu"), None);
        let prio = montar_exportacao_prioridade("Prio", &BTreeMap::new(), &["Jogo".into()]);
        let cpu = montar_exportacao_ajustes("cpu", "Cpu", &json!({}), &["Jogo".into()]);
        let arquivo = montar_exportacao_perfis(vec![foco, prio, cpu]);
        let ok = validar_importacoes_completa(&arquivo, &BTreeSet::new(), &BTreeSet::new(),
            &BTreeSet::new(), &BTreeSet::new()).unwrap();
        // Existente torto em todo lugar: texto, lista, numero.
        let (finais, _p, dados, _v, extras, _g) = aplicar_importacoes_completa(&ok,
            &json!("torto"), &json!({"profiles": [], "links": {"Jogo": "torto"}}),
            &[false, false, false], &BTreeMap::new(),
            &json!({"perfis_cpu": 7, "grupos_perfis_foco": {"Pasta": "torto"},
                    "ligacoes_cpu": [], "ligacoes_configuracao": null,
                    "perfis_configuracao": "x"}));
        assert_eq!(finais.len(), 3);
        // CPU nao entra em links de prioridade.
        let links = dados["links"]["Jogo"].as_array().unwrap();
        assert!(links.iter().all(|v| v.as_str() != Some("Cpu")), "{links:?}");
        assert_eq!(extras["ligacoes_cpu"]["Jogo"], "Cpu");
    }
    #[test] fn backup_geral_valida_e_aplica() {
        let foco = montar_exportacao_foco("Jogo", &["chrome.exe".into()], &[], &[]);
        let mut vinculos = BTreeMap::new();
        vinculos.insert("acs.exe".to_string(), "Jogo".to_string());
        let geral = montar_exportacao_geral(&json!({"reabrir_fechadas": true,
            "limitador_cpu_ligado": false, "chave_estranha": 1}),
            &vinculos, Some("Jogo"), None, Some(true),
            Some(&json!({"perfil": "Jogo", "fechados": []})));
        assert!(geral["ajustes"].get("chave_estranha").is_none());
        let arquivo = montar_exportacao_perfis(vec![foco, geral]);
        let ok = validar_importacoes_completa(&arquivo, &BTreeSet::new(), &BTreeSet::new(),
            &BTreeSet::new(), &BTreeSet::new()).unwrap();
        let (_f, _p, _d, vinculos, _e, geral) = aplicar_importacoes_completa(&ok,
            &json!({}), &json!({}), &[false, false], &BTreeMap::new(), &json!({}));
        assert_eq!(vinculos["acs.exe"], "Jogo");
        assert_eq!(geral["ajustes"]["reabrir_fechadas"], true);
        assert_eq!(geral["perfil_foco_selecionado"], "Jogo");
        // Vinculo para perfil que nao existe recusa o arquivo todo.
        let mut ruim = BTreeMap::new();
        ruim.insert("acs.exe".to_string(), "NaoExiste".to_string());
        let geral_ruim = montar_exportacao_geral(&json!({}), &ruim, None, None, None, None);
        assert!(validar_importacoes_completa(&montar_exportacao_perfis(vec![geral_ruim]),
            &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new()).is_err());
    }
    #[test] fn vinculo_explorer_e_nome_torto_recusados() {
        let foco = montar_exportacao_foco("Teste", &["chrome.exe".into()], &[], &["explorer.exe".into()]);
        assert!(foco["aplicativos_vinculados"].as_array().unwrap().is_empty(),
            "exportar não leva vínculo Explorer");
        let ruim = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"foco","nome":"X",
            "aplicativos":["chrome.exe"],"aplicativos_vinculados":["explorer.exe"]});
        assert!(validar_importacoes(&ruim, &BTreeSet::new(), &BTreeSet::new()).is_err());
        let nome_longo = "a".repeat(200);
        let ruim = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"foco","nome":nome_longo,
            "aplicativos":["chrome.exe"]});
        assert!(validar_importacoes(&ruim, &BTreeSet::new(), &BTreeSet::new()).is_err());
        let ruim = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"foco","nome":"Estudo\u{202e}x",
            "aplicativos":["chrome.exe"]});
        assert!(validar_importacoes(&ruim, &BTreeSet::new(), &BTreeSet::new()).is_err());
    }
    #[test] fn backup_geral_nao_e_perfil_de_configuracao() {
        let geral = montar_exportacao_geral_completa(&json!({"reabrir_fechadas": true}),
            &BTreeMap::new(), None, None, Some(false), None,
            Some("https://developer-freitas.github.io/Modo-Foco/catalogo"),
            Some("2.1.0.0"), Some("2.1.0.0"));
        // Ligação de foco para "Configurações e vínculos" não pode
        // valer como se o backup fosse perfil de configuração.
        let foco = montar_exportacao_foco_completa("Jogo", &["chrome.exe".into()], &[], &[],
            None, None, Some("Configurações e vínculos"));
        let arquivo = montar_exportacao_perfis(vec![foco, geral.clone()]);
        assert!(validar_importacoes_completa(&arquivo, &BTreeSet::new(), &BTreeSet::new(),
            &BTreeSet::new(), &BTreeSet::new()).is_err());
        // Sozinho, o backup completo valida e leva os campos novos.
        let ok = validar_importacoes_completa(&montar_exportacao_perfis(vec![geral]),
            &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new()).unwrap();
        assert_eq!(ok[0]["catalogo_url"], "https://developer-freitas.github.io/Modo-Foco/catalogo");
        assert_eq!(ok[0]["assistente_versao_apresentada"], "2.1.0.0");
        // Última ativação com caminho plantado no arquivo recusa
        // (exportar limpa antes, arquivo ruim montado à mão).
        let mut ruim = montar_exportacao_geral(&json!({}), &BTreeMap::new(), None, None, None, None);
        ruim["ultima_ativacao"] = json!({"perfil": "Jogo", "fechados": ["C:\\Windows\\explorer.exe"]});
        assert!(validar_importacoes_completa(&montar_exportacao_perfis(vec![ruim]),
            &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new()).is_err());
    }
    #[test] fn exportar_declara_perdas() {
        let (_v, perdas) = montar_exportacao_foco_com_perdas("T",
            &["chrome.exe".into(), "desconhecido.exe".into()], &[], &["explorer.exe".into()]);
        assert_eq!(perdas.len(), 2, "{perdas:?}");
        let niveis: BTreeMap<String, String> = [("explorer.exe".into(), "Alta".into())].into_iter().collect();
        let (_v, perdas) = montar_exportacao_prioridade_com_perdas("P", &niveis, &[]);
        assert_eq!(perdas.len(), 1);
        let (_v, perdas) = montar_exportacao_ajustes_com_perdas("cpu", "C",
            &json!({"chave_estranha": 1}), &[]);
        assert_eq!(perdas.len(), 1);
    }
    #[test] fn ligacao_fantasma_e_residuo_nao_entram() {
        // Aplicar direto (prévia velha): ligação para perfil que
        // não existe não é criada.
        let foco = montar_exportacao_foco_completa("Jogo", &["chrome.exe".into()],
            &["PrioFantasma".into()], &["acs.exe".into()], None, Some("CpuFantasma"), None);
        let (_f, _p, dados, vinculos, extras, _g) = aplicar_importacoes_completa(
            &[foco], &json!({}), &json!({}), &[false], &BTreeMap::new(), &json!({}));
        assert!(dados["links"]["Jogo"].as_array().unwrap().is_empty(), "{dados}");
        assert!(extras["ligacoes_cpu"].get("Jogo").is_none(), "{extras}");
        assert_eq!(vinculos["acs.exe"], "Jogo");
        // Resíduo de perfil apagado com o mesmo nome não é herdado.
        let foco = montar_exportacao_foco("Jogo", &["chrome.exe".into()], &[], &[]);
        let mut vinculos_velhos = BTreeMap::new();
        vinculos_velhos.insert("velho.exe".to_string(), "Jogo".to_string());
        let (_f, _p, dados, vinculos, extras, _g) = aplicar_importacoes_completa(
            &[foco], &json!({}), &json!({"profiles": {"Prio": {}}, "links": {"Jogo": ["Prio"]}}),
            &[false], &vinculos_velhos,
            &json!({"perfis_cpu": {"Cpu": {}}, "ligacoes_cpu": {"Jogo": "Cpu"},
                    "grupos_perfis_foco": {"Pasta": ["Jogo"]}}));
        assert!(dados["links"]["Jogo"].as_array().unwrap().is_empty(), "resíduo de ligação: {dados}");
        assert!(extras["ligacoes_cpu"].get("Jogo").is_none());
        assert!(extras["grupos_perfis_foco"]["Pasta"].as_array().unwrap().is_empty());
        assert!(!vinculos.contains_key("velho.exe"), "resíduo de vínculo: {vinculos:?}");
    }
    #[test] fn revalidar_antes_de_aplicar() {
        let foco = montar_exportacao_foco_completa("Jogo", &["chrome.exe".into()],
            &["Prio".into()], &[], None, None, None);
        // Prio existia na prévia, sumiu antes de aplicar: recusa.
        let erro = aplicar_importacoes_revalidando(&[foco.clone()], &json!({}),
            &json!({"profiles": {}, "links": {}}), &[false], &BTreeMap::new(), &json!({}));
        assert!(erro.is_err());
        let ok = aplicar_importacoes_revalidando(&[foco], &json!({}),
            &json!({"profiles": {"Prio": {}}, "links": {}}), &[false],
            &BTreeMap::new(), &json!({})).unwrap();
        assert_eq!(ok.2["links"]["Jogo"][0], "Prio");
    }
    #[test] fn juntado_um_ruim_recusa_tudo() {
        let bom = montar_exportacao_foco("Bom", &["chrome.exe".into()], &[], &[]);
        let ruim = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"prioridade","nome":"Ruim","niveis":{"chrome.exe":"Turbo"}});
        let arquivo = montar_exportacao_perfis(vec![bom, ruim]);
        assert!(validar_importacoes(&arquivo, &BTreeSet::new(), &BTreeSet::new()).is_err());
    }
}

/// Aplica lote validado sem tocar nos originais. substituicoes na
/// mesma ordem: True substitui, False guarda os dois.
pub fn aplicar_importacoes(exportacoes: &[Value], perfis_foco: &Value, dados_prioridade: &Value,
                           substituicoes: &[bool], vinculos_processo: &BTreeMap<String, String>)
    -> (Vec<(String, String)>, Value, Value, BTreeMap<String, String>) {
    let (finais, perfis, dados, vinculos, _extras, _geral) = aplicar_importacoes_completa(
        exportacoes, perfis_foco, dados_prioridade, substituicoes, vinculos_processo, &json!({}));
    (finais, perfis, dados, vinculos)
}
/// Igual, levando também perfis de CPU/configuração, grupos (pastas)
/// e ligações foco↔CPU/configuração guardados em `extras`.
pub fn aplicar_importacoes_completa(exportacoes: &[Value], perfis_foco: &Value, dados_prioridade: &Value,
                           substituicoes: &[bool], vinculos_processo: &BTreeMap<String, String>, extras: &Value)
    -> (Vec<(String, String)>, Value, Value, BTreeMap<String, String>, Value, Value) {
    // Listas de tamanhos diferentes ou dois backups gerais:
    // nada é aplicado, em vez de ignorar o resto em silêncio ou
    // um geral sobrescrever o outro. Quem chama confere
    // `finais` vazio como recusa; a versão revalidando devolve
    // o motivo em texto.
    if exportacoes.len() != substituicoes.len()
        || exportacoes.iter().filter(|e| e["tipo"] == "geral").count() > 1
    {
        return (
            Vec::new(),
            perfis_foco.clone(),
            dados_prioridade.clone(),
            vinculos_processo.clone(),
            extras.clone(),
            json!({}),
        );
    }
    // Dado existente torto nao pode dar panic: estrutura fora do
    // formato vira vazia antes de qualquer indexacao.
    let mut perfis = perfis_foco.as_object().cloned().unwrap_or_default();
    let mut dados = if dados_prioridade.is_object() { dados_prioridade.clone() } else { json!({}) };
    if dados.get("profiles").and_then(|v| v.as_object()).is_none() { dados["profiles"] = json!({}); }
    if dados.get("links").and_then(|v| v.as_object()).is_none() { dados["links"] = json!({}); }
    let mut simulados_foco: BTreeSet<String> = perfis.keys().cloned().collect();
    let mut simulados_prio: BTreeSet<String> = dados["profiles"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let mut extras = if extras.is_object() { extras.clone() } else { json!({}) };
    for chave in ["perfis_cpu", "perfis_configuracao", "grupos_perfis_foco", "ligacoes_cpu", "ligacoes_configuracao"] {
        if extras.get(chave).and_then(|v| v.as_object()).is_none() { extras[chave] = json!({}); }
    }
    let mut simulados_cpu: BTreeSet<String> = extras["perfis_cpu"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let mut simulados_config: BTreeSet<String> = extras["perfis_configuracao"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let foco_originais: BTreeSet<String> = simulados_foco.clone();
    let prio_originais: BTreeSet<String> = simulados_prio.clone();
    let cpu_originais: BTreeSet<String> = simulados_cpu.clone();
    let config_originais: BTreeSet<String> = simulados_config.clone();
    let mut finais: Vec<(String, String)> = Vec::new();
    let mut mapa: BTreeMap<(String, String), String> = BTreeMap::new();
    for (e, substituir) in exportacoes.iter().zip(substituicoes) {
        let tipo = e["tipo"].as_str().unwrap_or("").to_string();
        let nome = e["nome"].as_str().unwrap_or("").to_string();
        let nome_final = if tipo == "geral" || *substituir {
            nome.clone()
        } else {
            let simulados = match tipo.as_str() {
                "foco" => &mut simulados_foco,
                "prioridade" => &mut simulados_prio,
                "cpu" => &mut simulados_cpu,
                _ => &mut simulados_config,
            };
            nome_disponivel(&nome, simulados)
        };
        if tipo != "geral" {
            let simulados = match tipo.as_str() {
                "foco" => &mut simulados_foco,
                "prioridade" => &mut simulados_prio,
                "cpu" => &mut simulados_cpu,
                _ => &mut simulados_config,
            };
            simulados.insert(nome_final.clone());
        }
        mapa.insert((tipo.clone(), nome), nome_final.clone());
        finais.push((tipo, nome_final));
    }
    for (e, (_, nome_final)) in exportacoes.iter().zip(&finais) {
        match e["tipo"].as_str().unwrap_or("") {
            "foco" => { perfis.insert(nome_final.clone(), e["aplicativos"].clone()); }
            "prioridade" => { dados["profiles"][nome_final] = e["niveis"].clone(); }
            "cpu" => { extras["perfis_cpu"][nome_final] = e["ajustes"].clone(); }
            "configuracao" => { extras["perfis_configuracao"][nome_final] = e["ajustes"].clone(); }
            _ => {} // geral entra no fim; tipo desconhecido nao grava nada
        }
    }
    for (e, substituir) in exportacoes.iter().zip(substituicoes) {
        if !substituir { continue; }
        let nome_final = &finais[exportacoes.iter().position(|x| std::ptr::eq(x, e)).unwrap()].1;
        if e["tipo"] == "foco" {
            dados["links"][nome_final] = json!([]);
            if let Some(m) = extras["ligacoes_cpu"].as_object_mut() { m.remove(nome_final); }
            if let Some(m) = extras["ligacoes_configuracao"].as_object_mut() { m.remove(nome_final); }
            if let Some(grupos) = extras["grupos_perfis_foco"].as_object_mut() {
                for membros in grupos.values_mut() {
                    if let Some(lista) = membros.as_array_mut() { lista.retain(|v| v.as_str() != Some(nome_final.as_str())); }
                }
            }
        } else if e["tipo"] == "cpu" || e["tipo"] == "configuracao" {
            let chave = if e["tipo"] == "cpu" { "ligacoes_cpu" } else { "ligacoes_configuracao" };
            if let Some(m) = extras[chave].as_object_mut() { m.retain(|_, v| v.as_str() != Some(nome_final.as_str())); }
        } else if let Some(links) = dados["links"].as_object_mut() {
            for ligados in links.values_mut() {
                if let Some(lista) = ligados.as_array_mut() {
                    lista.retain(|v| v.as_str() != Some(nome_final.as_str()));
                }
            }
        }
    }
    // Resíduo de perfil apagado com o mesmo nome: importado que
    // não substitui e não existia antes não herda ligação, grupo
    // nem vínculo velho apontando para esse nome.
    for ((e, substituir), (_, nome_final)) in exportacoes.iter().zip(substituicoes).zip(&finais) {
        if *substituir { continue; }
        let tipo = e["tipo"].as_str().unwrap_or("");
        let existia = match tipo {
            "foco" => foco_originais.contains(nome_final),
            "prioridade" => prio_originais.contains(nome_final),
            "cpu" => cpu_originais.contains(nome_final),
            "configuracao" => config_originais.contains(nome_final),
            _ => true,
        };
        if existia { continue; }
        match tipo {
            "foco" => {
                dados["links"][nome_final] = json!([]);
                if let Some(m) = extras["ligacoes_cpu"].as_object_mut() { m.remove(nome_final); }
                if let Some(m) = extras["ligacoes_configuracao"].as_object_mut() { m.remove(nome_final); }
                if let Some(grupos) = extras["grupos_perfis_foco"].as_object_mut() {
                    for membros in grupos.values_mut() {
                        if let Some(lista) = membros.as_array_mut() {
                            lista.retain(|v| v.as_str() != Some(nome_final.as_str()));
                        }
                    }
                }
            }
            "prioridade" => {
                if let Some(links) = dados["links"].as_object_mut() {
                    for ligados in links.values_mut() {
                        if let Some(lista) = ligados.as_array_mut() {
                            lista.retain(|v| v.as_str() != Some(nome_final.as_str()));
                        }
                    }
                }
            }
            "cpu" | "configuracao" => {
                let chave = if tipo == "cpu" { "ligacoes_cpu" } else { "ligacoes_configuracao" };
                if let Some(m) = extras[chave].as_object_mut() {
                    m.retain(|_, v| v.as_str() != Some(nome_final.as_str()));
                }
            }
            _ => {}
        }
    }
    for (e, (_, nome_final)) in exportacoes.iter().zip(&finais) {
        if e["tipo"] == "foco" {
            if dados["links"].get(nome_final).and_then(|v| v.as_array()).is_none() { dados["links"][nome_final] = json!([]); }
            if let Some(vinculos) = e["prioridades_vinculadas"].as_array() {
                for v in vinculos {
                    if let Some(v) = v.as_str() {
                        let alvo = mapa.get(&("prioridade".into(), v.to_string())).cloned().unwrap_or_else(|| v.to_string());
                        if !simulados_prio.contains(&alvo) { continue; }
                        let Some(lista) = dados["links"][nome_final].as_array_mut() else { continue };
                        if !lista.iter().any(|x| x.as_str() == Some(&alvo)) { lista.push(json!(alvo)); }
                    }
                }
            }
        } else if e["tipo"] == "prioridade" {
            if let Some(vinculos) = e["perfis_foco_vinculados"].as_array() {
            for v in vinculos {
                if let Some(v) = v.as_str() {
                    let origem = mapa.get(&("foco".into(), v.to_string())).cloned().unwrap_or_else(|| v.to_string());
                    if !simulados_foco.contains(&origem) { continue; }
                    if dados["links"].get(&origem).and_then(|v| v.as_array()).is_none() { dados["links"][&origem] = json!([]); }
                    let Some(lista) = dados["links"][&origem].as_array_mut() else { continue };
                    if !lista.iter().any(|x| x.as_str() == Some(nome_final.as_str())) { lista.push(json!(nome_final)); }
                }
            }
            }
        }
    }
    // pasta e ligacoes CPU/configuracao vindas no perfil de foco
    for (e, (_, nome_final)) in exportacoes.iter().zip(&finais) {
        if e["tipo"] != "foco" { continue; }
        if let Some(pasta) = e["pasta"].as_str().filter(|p| !p.trim().is_empty()) {
            if extras["grupos_perfis_foco"].get(pasta).and_then(|v| v.as_array()).is_none() {
                extras["grupos_perfis_foco"][pasta] = json!([]);
            }
            let Some(lista) = extras["grupos_perfis_foco"][pasta].as_array_mut() else { continue };
            if !lista.iter().any(|x| x.as_str() == Some(nome_final.as_str())) { lista.push(json!(nome_final)); }
        }
        for (campo, tipo_alvo, chave) in [("cpu_vinculada", "cpu", "ligacoes_cpu"),
                                          ("configuracao_vinculada", "configuracao", "ligacoes_configuracao")] {
            if let Some(alvo) = e[campo].as_str() {
                let alvo_final = mapa.get(&(tipo_alvo.into(), alvo.to_string())).cloned().unwrap_or_else(|| alvo.to_string());
                let existe = if tipo_alvo == "cpu" {
                    simulados_cpu.contains(&alvo_final)
                } else {
                    simulados_config.contains(&alvo_final)
                };
                if existe {
                    extras[chave][nome_final] = json!(alvo_final);
                }
            }
        }
    }
    // ligacoes declaradas no perfil de CPU/configuracao
    for (e, (_, nome_final)) in exportacoes.iter().zip(&finais) {
        let chave = match e["tipo"].as_str().unwrap_or("") {
            "cpu" => "ligacoes_cpu", "configuracao" => "ligacoes_configuracao", _ => continue,
        };
        if let Some(vinculos) = e["perfis_foco_vinculados"].as_array() {
            for v in vinculos {
                if let Some(v) = v.as_str() {
                    let origem = mapa.get(&("foco".into(), v.to_string())).cloned().unwrap_or_else(|| v.to_string());
                    if simulados_foco.contains(&origem) {
                        extras[chave][origem] = json!(nome_final);
                    }
                }
            }
        }
    }
    // vinculos de processo
    let mut vinculos: BTreeMap<String, String> = vinculos_processo.iter()
        .map(|(k, v)| (k.to_lowercase(), v.clone())).collect();
    for ((e, substituir), (_, nome_final)) in exportacoes.iter().zip(substituicoes).zip(&finais) {
        if e["tipo"] != "foco" { continue; }
        let aplicativos: Vec<String> = e["aplicativos_vinculados"].as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
        if *substituir {
            vinculos.retain(|_, perfil| perfil != nome_final);
            for exe in aplicativos { vinculos.insert(exe, nome_final.clone()); }
        } else {
            if !foco_originais.contains(nome_final) {
                vinculos.retain(|_, perfil| perfil != nome_final);
            }
            for exe in aplicativos { vinculos.entry(exe).or_insert_with(|| nome_final.clone()); }
        }
    }
    // Backup geral: ajustes/selecoes/permissao/ultima ativacao
    // voltam para quem chama aplicar no config; vinculos entram
    // sem sobrescrever vinculo existente diferente em silencio
    // (substituir=true sobrescreve, como o resto).
    let mut geral = json!({});
    for ((e, substituir), (_, _)) in exportacoes.iter().zip(substituicoes).zip(&finais) {
        if e["tipo"] != "geral" { continue; }
        geral = e.clone();
        if let Some(obj) = e["vinculos_processo"].as_object() {
            for (exe, perfil) in obj {
                if let Some(perfil) = perfil.as_str() {
                    let alvo = mapa.get(&("foco".into(), perfil.to_string()))
                        .cloned().unwrap_or_else(|| perfil.to_string());
                    if !simulados_foco.contains(&alvo) { continue; }
                    if *substituir {
                        vinculos.insert(exe.clone(), alvo);
                    } else {
                        vinculos.entry(exe.clone()).or_insert(alvo);
                    }
                }
            }
        }
        // Selecoes apontando para perfil renomeado no arquivo
        // acompanham o nome final.
        for (campo, tipo) in [("perfil_foco_selecionado", "foco"),
                              ("perfil_prioridade_selecionada", "prioridade")] {
            if let Some(nome) = geral[campo].as_str().map(|s| s.to_string()) {
                if let Some(final_nome) = mapa.get(&(tipo.into(), nome)) {
                    geral[campo] = json!(final_nome);
                }
            }
        }
    }
    (finais, Value::Object(perfis), dados, vinculos, extras, geral)
}

/// Aplica revalidando contra o estado atual: entre a prévia e o
/// aplicar, perfil pode ter sido apagado/criado; o lote é
/// conferido de novo inteiro e, se algo não fecha mais, nada é
/// aplicado e o motivo volta para a tela.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn aplicar_importacoes_revalidando(exportacoes: &[Value], perfis_foco: &Value,
        dados_prioridade: &Value, substituicoes: &[bool],
        vinculos_processo: &BTreeMap<String, String>, extras: &Value)
    -> Result<(Vec<(String, String)>, Value, Value, BTreeMap<String, String>, Value, Value), String> {
    let foco_existentes: BTreeSet<String> = perfis_foco.as_object()
        .map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let prio_existentes: BTreeSet<String> = dados_prioridade.get("profiles")
        .and_then(|v| v.as_object()).map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let cpu_existentes: BTreeSet<String> = extras.get("perfis_cpu")
        .and_then(|v| v.as_object()).map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let config_existentes: BTreeSet<String> = extras.get("perfis_configuracao")
        .and_then(|v| v.as_object()).map(|o| o.keys().cloned().collect()).unwrap_or_default();
    if exportacoes.len() != substituicoes.len() {
        return Err("A lista de perfis e a de substituições não têm o mesmo tamanho. Nada foi importado.".into());
    }
    let arquivo = montar_exportacao_perfis(exportacoes.to_vec());
    let revalidadas = validar_importacoes_completa(&arquivo, &foco_existentes,
        &prio_existentes, &cpu_existentes, &config_existentes)?;
    Ok(aplicar_importacoes_completa(&revalidadas, perfis_foco, dados_prioridade,
        substituicoes, vinculos_processo, extras))
}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn previa_alerta_valvula_e_tempo_real_url_e_versao_recusam() {
        let cpu = montar_exportacao_ajustes(
            "cpu",
            "Cpu",
            &json!({"valvula_escape_ligada": false, "valvula_cpu_propria_percent": 30.0}),
            &[],
        );
        let niveis: BTreeMap<String, String> =
            [("acs.exe".to_string(), "Tempo real".to_string())].into_iter().collect();
        let prio = montar_exportacao_prioridade("Prio", &niveis, &[]);
        let arquivo = montar_exportacao_perfis(vec![cpu, prio]);
        let previa =
            validar_importacoes_com_alertas(&arquivo, &BTreeSet::new(), &BTreeSet::new())
                .unwrap();
        assert_eq!(previa.alertas.len(), 3, "{:?}", previa.alertas);
        assert!(previa.alertas.iter().any(|a| a.contains("válvula de escape")));
        assert!(previa.alertas.iter().any(|a| a.contains("Tempo real")));
        // URL fora do oficial recusa; oficial e vazia passam.
        for url in ["https://exemplo.com/catalogo", "https://developer-freitas.github.io.exemplo.com/x"] {
            let geral = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"geral",
                "nome":"Configurações e vínculos","ajustes":{},"catalogo_url":url});
            assert!(
                validar_importacoes(&geral, &BTreeSet::new(), &BTreeSet::new()).is_err(),
                "{url}"
            );
        }
        // Versão "999" não silencia para sempre.
        let geral = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"geral",
            "nome":"Configurações e vínculos","ajustes":{},
            "atualizacao_silenciada_ate":"999"});
        assert!(validar_importacoes(&geral, &BTreeSet::new(), &BTreeSet::new()).is_err());
        let geral = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"geral",
            "nome":"Configurações e vínculos","ajustes":{},
            "assistente_versao_apresentada":"999"});
        assert!(validar_importacoes(&geral, &BTreeSet::new(), &BTreeSet::new()).is_err());
    }
    #[test]
    fn orfa_prioridade_ida_e_volta_e_perdas_completas() {
        let niveis: BTreeMap<String, String> = [
            ("webview2-orfa:discord.exe".to_string(), "Baixa".to_string()),
            ("webview2:explorer.exe".to_string(), "Alta".to_string()),
        ]
        .into_iter()
        .collect();
        let (arquivo, perdas) = montar_exportacao_prioridade_com_perdas("P", &niveis, &[]);
        assert_eq!(arquivo["niveis"]["webview2-orfa:discord.exe"], "Baixa");
        assert_eq!(perdas.len(), 1, "{perdas:?}");
        assert!(validar_importacoes(&arquivo, &BTreeSet::new(), &BTreeSet::new()).is_ok());
        // Vínculo com caminho/sem .exe e prioridade vinculada
        // torta aparecem nas perdas.
        let (_v, perdas) = montar_exportacao_foco_com_perdas(
            "T",
            &["chrome.exe".into()],
            &["Prio/Torta".into()],
            &["C:\\Jogos\\acs.exe".into(), "semexe".into()],
        );
        assert_eq!(perdas.len(), 3, "{perdas:?}");
        // Ajuste fora da faixa é perda declarada.
        let (_v, perdas) = montar_exportacao_ajustes_com_perdas(
            "cpu",
            "C",
            &json!({"limitador_cpu_gatilho_seg": 99}),
            &[],
        );
        assert_eq!(perdas.len(), 1);
        // Geral com perdas.
        let mut vinculos = BTreeMap::new();
        vinculos.insert("explorer.exe".to_string(), "Jogo".to_string());
        let (_v, perdas) = montar_exportacao_geral_com_perdas(
            &json!({"limitador_cpu_gatilho_seg": 99}),
            &vinculos,
            None,
            None,
            None,
            Some(&json!({"fechados": [".."]})),
            Some("https://exemplo.com/x"),
            Some("999"),
            None,
        );
        assert_eq!(perdas.len(), 5, "{perdas:?}");
    }
    #[test]
    fn aplicar_zip_truncado_dois_geral_e_nome_disponivel() {
        let foco = montar_exportacao_foco("Jogo", &["chrome.exe".into()], &[], &[]);
        let (finais, perfis, _d, _v) = aplicar_importacoes(
            std::slice::from_ref(&foco),
            &json!({}),
            &json!({}),
            &[],
            &BTreeMap::new(),
        );
        assert!(finais.is_empty(), "zip truncado não aplica pela metade");
        assert_eq!(perfis, json!({}));
        assert!(aplicar_importacoes_revalidando(
            std::slice::from_ref(&foco),
            &json!({}),
            &json!({}),
            &[],
            &BTreeMap::new(),
            &json!({})
        )
        .is_err());
        let geral = montar_exportacao_geral(&json!({}), &BTreeMap::new(), None, None, None, None);
        let arquivo = montar_exportacao_perfis(vec![geral.clone(), geral]);
        assert!(
            validar_importacoes(&arquivo, &BTreeSet::new(), &BTreeSet::new()).is_err(),
            "dois gerais recusam"
        );
        // Caixa não diferencia e o nome gerado cabe no limite.
        let existentes: BTreeSet<String> = ["estudo".to_string()].into_iter().collect();
        assert_eq!(nome_disponivel("Estudo", &existentes), "Estudo (1)");
        let longo = "a".repeat(80);
        let existentes: BTreeSet<String> = [longo.clone()].into_iter().collect();
        let gerado = nome_disponivel(&longo, &existentes);
        assert!(gerado.chars().count() <= 80, "{gerado}");
        assert!(nome_perfil_valido(&gerado));
    }
    #[test]
    fn ultima_ativacao_limpa_e_contagem_com_vinculos() {
        for fechados in [json!([""]), json!([".."]), json!(["explorer.exe"])] {
            let geral = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"geral",
                "nome":"Configurações e vínculos","ajustes":{},
                "ultima_ativacao":{"perfil":"Jogo","fechados":fechados}});
            assert!(
                validar_importacoes(&geral, &BTreeSet::new(), &BTreeSet::new()).is_err(),
                "{fechados}"
            );
        }
        // Data futura recusa; objeto devolvido é o limpo.
        let geral = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"geral",
            "nome":"Configurações e vínculos","ajustes":{},
            "ultima_ativacao":{"quando":99999999999.0,"perfil":"Jogo","fechados":[]}});
        assert!(validar_importacoes(&geral, &BTreeSet::new(), &BTreeSet::new()).is_err());
        let geral = json!({"formato":FORMATO_PERFIL,"versao_formato":2,"tipo":"geral",
            "nome":"Configurações e vínculos","ajustes":{},
            "ultima_ativacao":{"perfil":" Jogo ","fechados":["Discord.exe","discord.exe"],
                "configuracoes":{"reabrir_fechadas":true}}});
        let ok = validar_importacoes(&geral, &BTreeSet::new(), &BTreeSet::new()).unwrap();
        assert_eq!(ok[0]["ultima_ativacao"]["perfil"], "Jogo");
        assert_eq!(ok[0]["ultima_ativacao"]["fechados"], json!(["discord.exe"]));
        // Slug com acento e colisão numerada.
        assert_eq!(
            nome_arquivo_perfil("configuracao", "Configuração"),
            "modo-foco-configuracao-configuracao.json"
        );
        let a = montar_exportacao_foco("Configuração", &[], &[], &[]);
        let b = montar_exportacao_foco("Configuracao", &[], &[], &[]);
        let nomes = nomes_arquivos_exportacao(&[a, b], &[], false);
        assert_ne!(nomes[0], nomes[1]);
    }
    #[test]
    fn exportar_nome_torto_sai_importavel() {
        let arquivo = montar_exportacao_foco("Meu/Jogo: Teste", &["chrome.exe".into()], &[], &[]);
        assert!(validar_importacoes(&arquivo, &BTreeSet::new(), &BTreeSet::new()).is_ok());
    }
}
