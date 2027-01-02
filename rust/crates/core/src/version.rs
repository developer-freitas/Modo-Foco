use serde_json::Value;
/// 'v1.5.2.25' -> [1,5,2,25]
pub fn version_parts(version: &str) -> Vec<u64> {
    let mut parts = Vec::new();
    let mut atual = String::new();
    for c in version.chars() {
        if c.is_ascii_digit() { atual.push(c); }
        else if !atual.is_empty() {
            // Parte gigante satura, não vira 0 (versão maior que
            // qualquer outra, não menor).
            parts.push(atual.parse().unwrap_or(u64::MAX));
            atual.clear();
        }
    }
    if !atual.is_empty() { parts.push(atual.parse().unwrap_or(u64::MAX)); }
    parts.truncate(4);
    parts
}
/// Versão plausível: 1 a 4 partes numéricas de tamanho sane.
/// "999" ou texto livre não é versão e não silencia para sempre.
pub fn versao_plausivel(version: &str) -> bool {
    let texto = version.trim().trim_start_matches(['v', 'V']);
    if texto.is_empty() {
        return false;
    }
    let partes: Vec<&str> = texto.split('.').collect();
    !partes.is_empty()
        && partes.len() <= 4
        && partes.iter().all(|p| {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && p.parse::<u64>().map(|n| n <= 9999).unwrap_or(false)
        })
        // Versão de um número só maior que qualquer versão real
        // ("999") não é silêncio legítimo.
        && !(partes.len() == 1 && partes[0].parse::<u64>().unwrap_or(0) > 99)
}
pub fn update_silenced(config: &Value, latest: &str) -> bool {
    let silenced = config.get("atualizacao_silenciada_ate").and_then(|v| v.as_str()).unwrap_or("");
    versao_plausivel(silenced)
        && versao_plausivel(latest)
        && version_parts(silenced) >= version_parts(latest)
}
pub const UPDATE_INTERVALS: &[u64] = &[5, 10, 15, 30, 60, 120];
pub const UPDATE_CUSTOM_MAX_MINUTES: u64 = 1440;
pub fn update_interval_minutes(config: &Value) -> u64 {
    let m = config
        .get("intervalo_atualizacao_minutos")
        .and_then(|v| {
            v.as_u64().or_else(|| {
                v.as_f64()
                    .filter(|n| n.is_finite() && *n >= 0.0)
                    .map(|n| n as u64)
            })
        })
        .unwrap_or(30);
    m.clamp(1, UPDATE_CUSTOM_MAX_MINUTES)
}
pub fn update_due(last_check: f64, now: f64, minutes: u64) -> bool {
    if !last_check.is_finite() || !now.is_finite() || last_check <= 0.0 {
        return true;
    }
    // Relógio para trás (última checagem no futuro) é vencido,
    // não espera eterna; minutos gigante não estoura.
    if now < last_check {
        return true;
    }
    now - last_check >= minutes.saturating_mul(60) as f64
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn partes() { assert_eq!(version_parts("v1.14.0.43"), vec![1,14,0,43]); }
}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn parte_gigante_e_relogio_e_silencio() {
        assert_eq!(version_parts("99999999999999999999999.0")[0], u64::MAX);
        assert!(update_due(1000.0, 500.0, 30), "relógio para trás é vencido");
        assert!(update_due(0.0, 500.0, u64::MAX));
        assert!(!update_due(1000.0, 1001.0, u64::MAX));
        let config = serde_json::json!({"atualizacao_silenciada_ate": "999"});
        assert!(!update_silenced(&config, "2.2.0.0"));
        let config = serde_json::json!({"atualizacao_silenciada_ate": "2.2.0.0"});
        assert!(update_silenced(&config, "2.2.0.0"));
        assert!(!versao_plausivel("abc"));
        assert!(versao_plausivel("2.1.0.0"));
    }
}
