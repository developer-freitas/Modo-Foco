use serde_json::{json, Value};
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
    #[test] fn migra() {
        let c = migrar_config(&json!({"limite_fechamentos":0,"limitador_ram_mb":500}));
        assert_eq!(c["limitador_ram_mb"], 0);
        assert!(c.get("limite_fechamentos").is_none());
        let c = migrar_config(&json!({"limite_fechamentos":3}));
        assert_eq!(c["limitador_ram_mb"], 1);
    }
}
