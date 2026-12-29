//! Exportar/importar perfil: importar e entrada nao confiavel,
//! tudo validado antes de tocar em perfil existente.
use crate::catalog::aplicativos_conhecidos_perfil;
use crate::data::PRIORITY_LEVELS;
use crate::display::nome_exibicao;
use crate::validation::entrada_texto_valida;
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

fn aplicativos_exportaveis(aplicativos: &[String]) -> Vec<String> {
    let conhecidos = aplicativos_conhecidos_perfil();
    let mut vistos: Vec<String> = Vec::new();
    for nome in aplicativos {
        let nome = nome.trim().to_lowercase();
        if conhecidos.contains(&nome) && !vistos.contains(&nome) { vistos.push(nome); }
    }
    vistos.sort();
    vistos
}
fn vinculados_exportaveis(aplicativos: &[String]) -> Vec<String> {
    let mut vistos: Vec<String> = Vec::new();
    for nome in aplicativos {
        let nome = nome.trim().to_lowercase();
        if nome.len() > 4 && nome.ends_with(".exe") && !nome.contains('/') && !nome.contains('\\') && !nome.contains(':') && !vistos.contains(&nome) {
            vistos.push(nome);
        }
    }
    vistos.sort();
    vistos
}
pub fn montar_exportacao_foco(nome: &str, aplicativos: &[String], prioridades_vinculadas: &[String], aplicativos_vinculados: &[String]) -> Value {
    json!({"formato": FORMATO_PERFIL, "versao_formato": VERSAO_FORMATO_PERFIL, "tipo": "foco",
           "nome": nome, "aplicativos": aplicativos_exportaveis(aplicativos),
           "prioridades_vinculadas": prioridades_vinculadas,
           "aplicativos_vinculados": vinculados_exportaveis(aplicativos_vinculados)})
}
pub fn montar_exportacao_prioridade(nome: &str, niveis: &BTreeMap<String, String>, perfis_foco_vinculados: &[String]) -> Value {
    let conhecidos = aplicativos_conhecidos_perfil();
    let mut m = Map::new();
    for (k, v) in niveis {
        let k = k.trim().to_lowercase();
        if conhecidos.contains(&k) && PRIORITY_LEVELS.iter().any(|(n, _)| n == v) { m.insert(k, json!(v)); }
    }
    json!({"formato": FORMATO_PERFIL, "versao_formato": VERSAO_FORMATO_PERFIL, "tipo": "prioridade",
           "nome": nome, "niveis": m, "perfis_foco_vinculados": perfis_foco_vinculados})
}
pub fn montar_exportacao_perfis(exportacoes: Vec<Value>) -> Value {
    json!({"formato": FORMATO_PERFIS, "versao_formato": VERSAO_FORMATO_PERFIL, "perfis": exportacoes})
}

fn validar_nome(nome: Option<&Value>) -> Result<String, String> {
    let nome = nome.and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if nome.is_empty() { return Err("O arquivo não diz o nome do perfil.".into()); }
    if !entrada_texto_valida(&nome) {
        return Err("O nome do perfil no arquivo tem caractere que não pode entrar em nome de perfil.".into());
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
        if !entrada_texto_valida(&nome) { return Err(format!("O arquivo tem {rotulo} com caractere proibido.")); }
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
            || nome.contains('/') || nome.contains('\\') || nome.contains(':') || !entrada_texto_valida(&nome) {
            return Err(format!("O vínculo '{}' no arquivo não parece nome de aplicativo. Vínculo é só o nome, tipo bf4.exe, sem caminho. Nada foi importado.", nome.chars().take(60).collect::<String>()));
        }
        if !resultado.contains(&nome) { resultado.push(nome); }
    }
    resultado.sort();
    Ok(resultado)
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
    if dados.get("formato").and_then(|v| v.as_str()) != Some(FORMATO_PERFIL) {
        return Err("Esse arquivo não é um perfil do Modo Foco. Peça para a pessoa exportar o perfil pelo botão Exportar perfil.".into());
    }
    validar_versao(dados)?;
    let tipo = dados.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
    if tipo != "foco" && tipo != "prioridade" {
        return Err("O arquivo não diz se o perfil é de foco ou de prioridade.".into());
    }
    let campos: BTreeSet<&str> = if tipo == "foco" {
        ["formato","versao_formato","tipo","nome","aplicativos","prioridades_vinculadas","aplicativos_vinculados"].into_iter().collect()
    } else {
        ["formato","versao_formato","tipo","nome","niveis","perfis_foco_vinculados"].into_iter().collect()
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
        return Ok(montar_exportacao_foco(&nome, &validados, &vinculos, &vinculados));
    }
    let niveis = dados.get("niveis").and_then(|v| v.as_object())
        .ok_or("O arquivo não traz os níveis de prioridade do perfil.")?;
    if niveis.len() > LIMITE_APLICATIVOS_PERFIL {
        return Err("O arquivo traz aplicativo demais para um perfil só. Nada foi importado.".into());
    }
    let mut validados: BTreeMap<String, String> = BTreeMap::new();
    for (bruto, nivel) in niveis {
        let app = validar_aplicativo(&json!(bruto))?;
        if validados.contains_key(&app) {
            return Err(format!("O aplicativo '{app}' aparece mais de uma vez no arquivo, com nível repetido ou diferente. Nada foi importado."));
        }
        let nivel_txt = nivel.as_str().unwrap_or("");
        if !PRIORITY_LEVELS.iter().any(|(n, _)| *n == nivel_txt) {
            return Err(format!("O nivel '{nivel_txt}' do aplicativo '{app}' não existe. Os níveis são os mesmos do Gerenciador de Tarefas: Tempo real, Alta, Acima do normal, Normal, Abaixo do normal e Baixa."));
        }
        validados.insert(app, nivel_txt.to_string());
    }
    let existentes: BTreeSet<String> = foco_existentes.union(foco_no_arquivo).cloned().collect();
    let vinculos = validar_vinculos(dados.get("perfis_foco_vinculados"), &existentes, "vínculo com perfil de foco")?;
    Ok(montar_exportacao_prioridade(&nome, &validados, &vinculos))
}

pub fn validar_importacoes(dados: &Value, foco_existentes: &BTreeSet<String>, prio_existentes: &BTreeSet<String>) -> Result<Vec<Value>, String> {
    if dados.get("formato").and_then(|v| v.as_str()) != Some(FORMATO_PERFIS) {
        return validar_importacao(dados, foco_existentes, prio_existentes, &BTreeSet::new(), &BTreeSet::new()).map(|e| vec![e]);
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
    let mut vistos: BTreeSet<(String, String)> = BTreeSet::new();
    let mut entradas = 0usize;
    for (i, item) in perfis.iter().enumerate() {
        if !item.is_object() {
            return Err(format!("O perfil número {} do arquivo está fora do padrão. Nada foi importado.", i + 1));
        }
        let tipo = item.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
        if tipo == "foco" || tipo == "prioridade" {
            if let Ok(nome) = validar_nome(item.get("nome")) {
                if !vistos.insert((tipo.to_string(), nome.clone())) {
                    let rotulo = if tipo == "foco" { "de foco" } else { "de prioridade" };
                    return Err(format!("O arquivo traz dois perfis {rotulo} com o mesmo nome, '{}'. Nada foi importado.", nome_exibicao(&nome, 60)));
                }
                if tipo == "foco" { foco_no_arquivo.insert(nome); } else { prio_no_arquivo.insert(nome); }
            }
        }
        let conteudo = if tipo == "foco" { item.get("aplicativos") } else { item.get("niveis") };
        if let Some(c) = conteudo {
            entradas += c.as_array().map(|a| a.len()).unwrap_or_else(|| c.as_object().map(|o| o.len()).unwrap_or(0));
        }
    }
    if entradas > LIMITE_ENTRADAS_ARQUIVO_PERFIS {
        return Err("O arquivo traz aplicativo demais de uma vez. Nada foi importado.".into());
    }
    let mut exportacoes = Vec::new();
    for (i, item) in perfis.iter().enumerate() {
        match validar_importacao(item, foco_existentes, prio_existentes, &foco_no_arquivo, &prio_no_arquivo) {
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

pub fn nome_disponivel(nome: &str, existentes: &BTreeSet<String>) -> String {
    if !existentes.contains(nome) { return nome.to_string(); }
    let mut n = 2;
    loop {
        let candidato = format!("{nome} ({n})");
        if !existentes.contains(&candidato) { return candidato; }
        n += 1;
    }
}

pub fn nome_arquivo_perfil(tipo: &str, nome: &str) -> String {
    let mut slug = String::new();
    let mut ultimo_hifen = true;
    for c in nome.to_lowercase().chars() {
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
    let mut perfis = perfis_foco.as_object().cloned().unwrap_or_default();
    let mut dados = dados_prioridade.clone();
    if dados.get("profiles").is_none() { dados["profiles"] = json!({}); }
    if dados.get("links").is_none() { dados["links"] = json!({}); }
    let mut simulados_foco: BTreeSet<String> = perfis.keys().cloned().collect();
    let mut simulados_prio: BTreeSet<String> = dados["profiles"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let mut finais: Vec<(String, String)> = Vec::new();
    let mut mapa: BTreeMap<(String, String), String> = BTreeMap::new();
    for (e, substituir) in exportacoes.iter().zip(substituicoes) {
        let tipo = e["tipo"].as_str().unwrap_or("").to_string();
        let nome = e["nome"].as_str().unwrap_or("").to_string();
        let simulados = if tipo == "foco" { &mut simulados_foco } else { &mut simulados_prio };
        let nome_final = if *substituir { nome.clone() } else { nome_disponivel(&nome, simulados) };
        simulados.insert(nome_final.clone());
        mapa.insert((tipo.clone(), nome), nome_final.clone());
        finais.push((tipo, nome_final));
    }
    for (e, (_, nome_final)) in exportacoes.iter().zip(&finais) {
        if e["tipo"] == "foco" {
            perfis.insert(nome_final.clone(), e["aplicativos"].clone());
        } else {
            dados["profiles"][nome_final] = e["niveis"].clone();
        }
    }
    for (e, substituir) in exportacoes.iter().zip(substituicoes) {
        if !substituir { continue; }
        let nome_final = &finais[exportacoes.iter().position(|x| std::ptr::eq(x, e)).unwrap()].1;
        if e["tipo"] == "foco" {
            dados["links"][nome_final] = json!([]);
        } else if let Some(links) = dados["links"].as_object_mut() {
            for ligados in links.values_mut() {
                if let Some(lista) = ligados.as_array_mut() {
                    lista.retain(|v| v.as_str() != Some(nome_final.as_str()));
                }
            }
        }
    }
    for (e, (_, nome_final)) in exportacoes.iter().zip(&finais) {
        if e["tipo"] == "foco" {
            if dados["links"].get(nome_final).is_none() { dados["links"][nome_final] = json!([]); }
            if let Some(vinculos) = e["prioridades_vinculadas"].as_array() {
                for v in vinculos {
                    if let Some(v) = v.as_str() {
                        let alvo = mapa.get(&("prioridade".into(), v.to_string())).cloned().unwrap_or_else(|| v.to_string());
                        let lista = dados["links"][nome_final].as_array_mut().unwrap();
                        if !lista.iter().any(|x| x.as_str() == Some(&alvo)) { lista.push(json!(alvo)); }
                    }
                }
            }
        } else if let Some(vinculos) = e["perfis_foco_vinculados"].as_array() {
            for v in vinculos {
                if let Some(v) = v.as_str() {
                    let origem = mapa.get(&("foco".into(), v.to_string())).cloned().unwrap_or_else(|| v.to_string());
                    if dados["links"].get(&origem).is_none() { dados["links"][&origem] = json!([]); }
                    let lista = dados["links"][&origem].as_array_mut().unwrap();
                    if !lista.iter().any(|x| x.as_str() == Some(nome_final.as_str())) { lista.push(json!(nome_final)); }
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
            for exe in aplicativos { vinculos.entry(exe).or_insert_with(|| nome_final.clone()); }
        }
    }
    (finais, Value::Object(perfis), dados, vinculos)
}
