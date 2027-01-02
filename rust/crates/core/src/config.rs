use serde_json::{json, Value};
/// Hospedagem do catalogo no site do projeto (GitHub Pages).
/// So passa a existir de verdade quando o workflow publicar
/// docs/catalogo/ junto do site, com comando do dono; ate la o
/// download falha, entra em espera crescente e o cache vale.
pub const CATALOGO_URL_PADRAO: &str =
    "https://developer-freitas.github.io/Modo-Foco/catalogo";
/// JSON objeto de texto, tolerando BOM UTF-8 no comeco.
///
/// PowerShell 5.1 e o Bloco de Notas gravam JSON com BOM
/// (`Set-Content -Encoding UTF8`). O serde rejeita BOM, e sem tirar
/// ele a leitura inteira caia no padrao em silencio: perfil e
/// configuracao reais eram ignorados (limitador, afinidade e disco
/// "ligados" no arquivo nunca ligavam). Provado no teste geral de
/// 2026-12-29: aplicativo permitido no perfil de teste fechou,
/// porque o perfil lido era o padrao, nao o do arquivo.
pub fn json_objeto_de_texto(texto: &str) -> Option<Value> {
    let texto = texto.strip_prefix('\u{feff}').unwrap_or(texto);
    let valor: Value = serde_json::from_str(texto).ok()?;
    valor.is_object().then_some(valor)
}
/// JSON qualquer de texto, tolerando BOM (importar perfil).
pub fn json_de_texto(texto: &str) -> Option<Value> {
    let texto = texto.strip_prefix('\u{feff}').unwrap_or(texto);
    serde_json::from_str(texto).ok()
}
pub fn comportamento_janela(config: &Value) -> (bool, bool) {
    // (minimizar_ocultos, fechar_ocultos), padrão único do config.
    (bool_config(config, "minimizar_ocultos"), bool_config(config, "fechar_ocultos"))
}
pub fn over_ram_limit(memory_mb: f64, limit_mb: f64) -> bool {
    limit_mb > 0.0 && memory_mb > limit_mb
}
/// Configuracao padrao de lancamento (decisao do Josue em
/// 2026-12-30, a que ele usa): quem instala abre assim; o que a
/// pessoa mudar fica salvo e vence o padrao nas proximas aberturas.
pub fn config_padrao() -> Value {
    json!({
        "afinidade_ligada": true,
        "afinidade_nucleos_fundo": 1,
        "ativar_ao_abrir_jogo": false,
        "limitador_cpu_gatilho_seg": 1,
        "limitador_cpu_ligado": true,
        "limitador_cpu_opcao": "Personalizado",
        // Só o percentual: gravar núcleos legados ao lado (0,08)
        // contava outra história em máquina de outro tamanho.
        "limitador_cpu_percent": 1.0,
        "limitador_cpu_personalizado_percent": 1.0,
        "limitador_ram_mb": 1.0,
        "minimizar_ocultos": false,
        "fechar_ocultos": true,
        "restaurar_ao_fechar_jogo": true,
        "perguntar_atualizacao_aberto": true,
        "intervalo_atualizacao_minutos": 30,
        "prioridade_disco_ligada": true,
        "reabrir_fechadas": false,
        "valvula_cpu_propria_percent": 10.0,
        "valvula_escape_ligada": true,
        "catalogo_url": CATALOGO_URL_PADRAO,
        "catalogo_ultima_checagem": 0,
        "catalogo_falhas": 0,
        "catalogo_proxima_tentativa": 0,
        "perfis_cpu": {},
        "perfis_configuracao": {},
        "grupos_perfis_foco": {},
        "ligacoes_cpu": {},
        "ligacoes_configuracao": {}
    })
}
/// Padrao de quem ja usava antes do padrao de lancamento: o que
/// falta numa config existente entra desligado/conservador, como
/// era na versao da pessoa. Padrao novo (agressivo) e so para
/// instalacao nova (sem config nenhuma); o salvo sempre vence.
fn config_existente_padrao() -> Value {
    let mut c = config_padrao();
    if let Some(obj) = c.as_object_mut() {
        obj.insert("afinidade_ligada".into(), json!(false));
        obj.insert("limitador_cpu_gatilho_seg".into(), json!(3));
        obj.insert("limitador_cpu_ligado".into(), json!(false));
        obj.insert("limitador_ram_mb".into(), json!(0.0));
        obj.insert("prioridade_disco_ligada".into(), json!(false));
        // Reabrir nascia ligado nas versoes antigas; quem ja tinha
        // config sem a chave mantem o comportamento que conhecia.
        obj.insert("reabrir_fechadas".into(), json!(true));
    }
    c
}

/// Migra config antiga sem quebrar: limite_fechamentos sai e o que
/// falta entra do padrao da epoca da config (existente) ou do
/// padrao de lancamento (instalacao nova, config vazia/ausente),
/// sem tocar no que foi salvo.
pub fn migrar_config(config: &Value) -> Value {
    let Some(obj) = config.as_object() else { return config_padrao() };
    // Instalacao nova = nenhuma config salva. Conferir antes de
    // qualquer insercao da migracao (catalogo_url etc.).
    let instalacao_nova = obj.is_empty();
    let mut config = obj.clone();
    if let Some(limite) = config.remove("limite_fechamentos") {
        // Tipo torto não apaga a escolha salva: só migra número
        // válido (inteiro ou float). Negativo não vira RAM=1.
        let numero = limite.as_f64().or_else(|| {
            limite.as_str().and_then(|t| t.trim().replace(',', ".").parse::<f64>().ok())
        });
        if let Some(limite) = numero.filter(|n| n.is_finite() && *n >= 0.0) {
            if limite == 0.0 {
                config.insert("limitador_ram_mb".into(), json!(0));
            } else if config.get("limitador_ram_mb").and_then(|v| v.as_f64()).unwrap_or(0.0) == 0.0 {
                config.insert("limitador_ram_mb".into(), json!(1));
            }
        }
    }
    // URL do catálogo: ausente ganha a do site pelo padrão abaixo;
    // vazia salva é escolha da pessoa (não baixar) e fica vazia,
    // sem ser reposta a cada abertura. Tipo torto sai e o padrão
    // entra, em vez de quebrar a leitura depois.
    if config.get("catalogo_url").map(|v| !v.is_string()).unwrap_or(false) {
        config.remove("catalogo_url");
    }
    sanitizar_tipos(&mut config);
    let base = if instalacao_nova {
        config_padrao()
    } else {
        config_existente_padrao()
    };
    if let Some(padrao) = base.as_object() {
        for (chave, valor) in padrao {
            config.entry(chave.clone()).or_insert_with(|| valor.clone());
        }
    }
    Value::Object(config)
}
/// Chaves booleanas/numéricas com tipo torto (texto "true",
/// número como texto) são convertidas; o que não converte sai
/// para o padrão da época entrar, em vez de cada leitor usar um
/// padrão diferente para a mesma chave torta.
fn sanitizar_tipos(config: &mut serde_json::Map<String, Value>) {
    const BOOLEANAS: &[&str] = &[
        "afinidade_ligada", "ativar_ao_abrir_jogo", "limitador_cpu_ligado",
        "minimizar_ocultos", "fechar_ocultos", "prioridade_disco_ligada",
        "reabrir_fechadas", "restaurar_ao_fechar_jogo",
        "perguntar_atualizacao_aberto", "valvula_escape_ligada",
    ];
    const NUMERICAS: &[&str] = &[
        "afinidade_nucleos_fundo", "limitador_cpu_gatilho_seg",
        "limitador_cpu_nucleos", "limitador_cpu_percent",
        "limitador_cpu_personalizado", "limitador_cpu_personalizado_percent",
        "limitador_ram_mb", "valvula_cpu_propria_percent",
        "intervalo_atualizacao_minutos", "catalogo_ultima_checagem",
        "catalogo_falhas", "catalogo_proxima_tentativa",
    ];
    for chave in BOOLEANAS {
        if let Some(v) = config.get(*chave).cloned() {
            let convertido = match &v {
                Value::Bool(_) => Some(v.clone()),
                Value::String(t) => match t.trim().to_lowercase().as_str() {
                    "true" | "sim" | "1" => Some(json!(true)),
                    "false" | "nao" | "não" | "0" => Some(json!(false)),
                    _ => None,
                },
                // 0,5 não some para o padrão: número diferente
                // de zero é ligado, zero é desligado.
                Value::Number(n) => n.as_f64().map(|i| json!(i != 0.0)),
                _ => None,
            };
            match convertido {
                Some(v) => { config.insert(chave.to_string(), v); }
                None => { config.remove(*chave); }
            }
        }
    }
    for chave in NUMERICAS {
        if let Some(v) = config.get(*chave).cloned() {
            let convertido = match &v {
                Value::Number(_) => v.as_f64().filter(|n| n.is_finite()),
                Value::String(t) => t.trim().replace(',', ".").parse::<f64>().ok()
                    .filter(|n| n.is_finite()),
                _ => None,
            };
            match convertido {
                // Fora da faixa não fica: prende na faixa aceita,
                // igual para todo leitor.
                Some(n) => {
                    let (min, max) = match *chave {
                        "afinidade_nucleos_fundo" => (1.0, 64.0),
                        "limitador_cpu_gatilho_seg" => (0.0, 30.0),
                        "limitador_cpu_percent"
                        | "limitador_cpu_personalizado_percent" => (0.1, 100.0),
                        "limitador_cpu_nucleos"
                        | "limitador_cpu_personalizado" => (0.0, 64.0),
                        "limitador_ram_mb" => (0.0, 65536.0),
                        "valvula_cpu_propria_percent" => (1.0, 50.0),
                        "intervalo_atualizacao_minutos" => (1.0, 1440.0),
                        _ => (0.0, f64::MAX),
                    };
                    let preso = n.clamp(min, max);
                    // Inteiro continua inteiro no arquivo.
                    let valor = if preso.fract() == 0.0 && preso.abs() < 9.0e15 {
                        json!(preso as i64)
                    } else {
                        json!(preso)
                    };
                    config.insert(chave.to_string(), valor);
                }
                None => { config.remove(*chave); }
            }
        }
    }
}
/// Leitura única de chave booleana: o padrão vem do config padrão
/// (instalação nova) ou do conservador (config existente), nunca
/// de um `unwrap_or` diferente em cada leitor.
pub fn bool_config(config: &Value, chave: &str) -> bool {
    if let Some(v) = config.get(chave).and_then(|v| v.as_bool()) {
        return v;
    }
    migrar_config(config)
        .get(chave)
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}
pub fn estado_para_retomar(state: &Value) -> Option<std::collections::BTreeSet<String>> {
    let allowed = state.get("allowed")?.as_array()?;
    // Vazio não retoma: retomar com ninguém permitido fecharia
    // todo conhecido. Item torto também não retoma pela metade.
    if allowed.is_empty() {
        return None;
    }
    let mut resultado = std::collections::BTreeSet::new();
    for item in allowed {
        let nome = item.as_str()?.trim().to_lowercase();
        if nome.is_empty() {
            return None;
        }
        resultado.insert(nome);
    }
    (!resultado.is_empty()).then_some(resultado)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn json_com_bom_le_configuracao_de_teste() {
        // Regressao 2026-12-29: arquivo gravado pelo PowerShell com
        // BOM fazia limitador/afinidade/disco nunca ligarem.
        let texto = "\u{feff}{\"limitador_cpu_ligado\":true,\
            \"afinidade_ligada\":true,\"prioridade_disco_ligada\":true,\
            \"perfil_foco_selecionado\":\"Teste\"}";
        let c = json_objeto_de_texto(texto).expect("BOM nao pode derrubar a leitura");
        assert_eq!(c["limitador_cpu_ligado"], true);
        assert_eq!(c["afinidade_ligada"], true);
        assert_eq!(c["prioridade_disco_ligada"], true);
        assert_eq!(c["perfil_foco_selecionado"], "Teste");
        assert!(json_objeto_de_texto("\u{feff}[1,2]").is_none());
        assert!(json_de_texto("\u{feff}[1,2]").is_some());
    }
    #[test] fn padrao_de_lancamento_e_salvo_vence() {
        let c = migrar_config(&json!({}));
        assert_eq!(c["limitador_cpu_ligado"], true);
        assert_eq!(c["limitador_cpu_personalizado_percent"], 1.0);
        assert_eq!(c["limitador_cpu_gatilho_seg"], 1);
        assert_eq!(c["limitador_ram_mb"], 1.0);
        assert_eq!(c["afinidade_ligada"], true);
        assert_eq!(c["afinidade_nucleos_fundo"], 1);
        assert_eq!(c["prioridade_disco_ligada"], true);
        assert_eq!(c["reabrir_fechadas"], false);
        assert_eq!(c["ativar_ao_abrir_jogo"], false);
        assert_eq!(c["valvula_escape_ligada"], true);
        assert_eq!(c["catalogo_url"], CATALOGO_URL_PADRAO);
        // URL vazia salva é escolha (não baixar) e fica vazia;
        // ausente ganha a do site; escrita fica.
        let c = migrar_config(&json!({"catalogo_url": ""}));
        assert_eq!(c["catalogo_url"], "");
        let c = migrar_config(&json!({"perfil_foco_selecionado": "Estudo"}));
        assert_eq!(c["catalogo_url"], CATALOGO_URL_PADRAO);
        let c = migrar_config(&json!({"catalogo_url": "https://developer-freitas.github.io/Modo-Foco/outro"}));
        assert!(c["catalogo_url"].as_str().unwrap().ends_with("/outro"));
        // Config existente sem as chaves novas: entra o padrao
        // conservador da epoca, nao o agressivo de lancamento.
        let c = migrar_config(&json!({"perfil_foco_selecionado": "Estudo"}));
        assert_eq!(c["limitador_cpu_ligado"], false);
        assert_eq!(c["afinidade_ligada"], false);
        assert_eq!(c["prioridade_disco_ligada"], false);
        assert_eq!(c["limitador_ram_mb"], 0.0);
        assert_eq!(c["reabrir_fechadas"], true);
        assert_eq!(c["ativar_ao_abrir_jogo"], false);
        assert_eq!(c["minimizar_ocultos"], false);
        assert_eq!(c["valvula_escape_ligada"], true);
        assert_eq!(c["valvula_cpu_propria_percent"], 10.0);
        // O que a pessoa mudou fica, o padrao nao sobrescreve.
        let c = migrar_config(&json!({"limitador_cpu_ligado": false, "reabrir_fechadas": true}));
        assert_eq!(c["limitador_cpu_ligado"], false);
        assert_eq!(c["reabrir_fechadas"], true);
    }
    #[test] fn migra() {
        let c = migrar_config(&json!({"limite_fechamentos":0,"limitador_ram_mb":500}));
        assert_eq!(c["limitador_ram_mb"], 0);
        assert!(c.get("limite_fechamentos").is_none());
        let c = migrar_config(&json!({"limite_fechamentos":3}));
        assert_eq!(c["limitador_ram_mb"], 1);
    }
    #[test] fn tipo_torto_nao_apaga_escolha() {
        // limite_fechamentos torto não zera o limitador salvo.
        let c = migrar_config(&json!({"limite_fechamentos": "muito", "limitador_ram_mb": 500}));
        assert_eq!(c["limitador_ram_mb"], 500);
        // Booleano como texto converte; torto sem conversão cai no
        // padrão da época, igual para todo leitor.
        let c = migrar_config(&json!({"limitador_cpu_ligado": "true", "reabrir_fechadas": "sim"}));
        assert_eq!(c["limitador_cpu_ligado"], true);
        assert_eq!(c["reabrir_fechadas"], true);
        let c = migrar_config(&json!({"limitador_cpu_ligado": {"x": 1}}));
        assert_eq!(c["limitador_cpu_ligado"], false, "config existente: padrão conservador");
        assert!(!bool_config(&json!({"limitador_cpu_ligado": {"x": 1}}), "limitador_cpu_ligado"));
        let c = migrar_config(&json!({"limitador_ram_mb": "250,5"}));
        assert_eq!(c["limitador_ram_mb"], 250.5);
        // Padrão completo: toda chave de ajuste existe na instalação nova.
        let c = migrar_config(&json!({}));
        for chave in ["fechar_ocultos", "restaurar_ao_fechar_jogo",
                      "perguntar_atualizacao_aberto", "intervalo_atualizacao_minutos"] {
            assert!(c.get(chave).is_some(), "{chave}");
        }
        assert_eq!(comportamento_janela(&json!({})), (false, true));
    }

}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn estado_vazio_nao_retoma_e_fronteiras() {
        assert!(estado_para_retomar(&json!({"allowed": []})).is_none());
        assert!(estado_para_retomar(&json!({"allowed": [""]})).is_none());
        assert!(estado_para_retomar(&json!({"allowed": [7]})).is_none());
        assert_eq!(
            estado_para_retomar(&json!({"allowed": ["Steam.exe"]})).unwrap().len(),
            1
        );
        // limite_fechamentos negativo não vira RAM=1; 0.0 desliga.
        let c = migrar_config(&json!({"limite_fechamentos": -3, "limitador_ram_mb": 0}));
        assert_eq!(c["limitador_ram_mb"], 0);
        let c = migrar_config(&json!({"limite_fechamentos": 0.0, "limitador_ram_mb": 500}));
        assert_eq!(c["limitador_ram_mb"], 0);
        // Fora da faixa prende; booleano 0,5 é ligado.
        let c = migrar_config(&json!({
            "limitador_cpu_personalizado_percent": 500.0,
            "valvula_cpu_propria_percent": 0.0,
            "limitador_cpu_ligado": 0.5,
        }));
        assert_eq!(c["limitador_cpu_personalizado_percent"], 100);
        assert_eq!(c["valvula_cpu_propria_percent"], 1);
        assert_eq!(c["limitador_cpu_ligado"], true);
        // Padrão sem núcleos legados ao lado do percentual.
        let c = config_padrao();
        assert!(c.get("limitador_cpu_nucleos").is_none());
        assert!(c.get("limitador_cpu_personalizado").is_none());
        assert_eq!(c["limitador_cpu_personalizado_percent"], 1.0);
    }
}
