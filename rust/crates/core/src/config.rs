use serde_json::{json, Value};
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
    // (minimizar_ocultos, fechar_ocultos)
    (config.get("minimizar_ocultos").and_then(|v| v.as_bool()).unwrap_or(false),
     config.get("fechar_ocultos").and_then(|v| v.as_bool()).unwrap_or(true))
}
pub fn over_ram_limit(memory_mb: f64, limit_mb: f64) -> bool {
    limit_mb > 0.0 && memory_mb > limit_mb
}
/// Migra config antiga sem quebrar: limite_fechamentos sai.
pub fn migrar_config(config: &Value) -> Value {
    let Some(obj) = config.as_object() else { return json!({}) };
    let mut config = obj.clone();
    if let Some(limite) = config.remove("limite_fechamentos") {
        let limite = limite.as_i64().unwrap_or(0);
        if limite == 0 {
            config.insert("limitador_ram_mb".into(), json!(0));
        } else if config.get("limitador_ram_mb").and_then(|v| v.as_f64()).unwrap_or(0.0) == 0.0 {
            config.insert("limitador_ram_mb".into(), json!(1));
        }
    }
    Value::Object(config)
}
pub fn estado_para_retomar(state: &Value) -> Option<std::collections::BTreeSet<String>> {
    let allowed = state.get("allowed")?.as_array()?;
    Some(allowed.iter().filter_map(|v| v.as_str()).map(|s| s.to_lowercase()).collect())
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
    #[test] fn migra() {
        let c = migrar_config(&json!({"limite_fechamentos":0,"limitador_ram_mb":500}));
        assert_eq!(c["limitador_ram_mb"], 0);
        assert!(c.get("limite_fechamentos").is_none());
        let c = migrar_config(&json!({"limite_fechamentos":3}));
        assert_eq!(c["limitador_ram_mb"], 1);
    }
}
