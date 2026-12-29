use serde_json::Value;
/// 'v1.5.2.25' -> [1,5,2,25]
pub fn version_parts(version: &str) -> Vec<u64> {
    let mut parts = Vec::new();
    let mut atual = String::new();
    for c in version.chars() {
        if c.is_ascii_digit() { atual.push(c); }
        else if !atual.is_empty() { parts.push(atual.parse().unwrap_or(0)); atual.clear(); }
    }
    if !atual.is_empty() { parts.push(atual.parse().unwrap_or(0)); }
    parts.truncate(4);
    parts
}
pub fn update_silenced(config: &Value, latest: &str) -> bool {
    let silenced = config.get("atualizacao_silenciada_ate").and_then(|v| v.as_str()).unwrap_or("");
    !silenced.is_empty() && version_parts(silenced) >= version_parts(latest)
}
pub const UPDATE_INTERVALS: &[u64] = &[5, 10, 15, 30, 60, 120];
pub const UPDATE_CUSTOM_MAX_MINUTES: u64 = 1440;
pub fn update_interval_minutes(config: &Value) -> u64 {
    let m = config.get("intervalo_atualizacao_minutos").and_then(|v| v.as_u64()).unwrap_or(30);
    m.clamp(1, UPDATE_CUSTOM_MAX_MINUTES)
}
pub fn update_due(last_check: f64, now: f64, minutes: u64) -> bool {
    now - last_check >= (minutes * 60) as f64
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn partes() { assert_eq!(version_parts("v1.14.0.43"), vec![1,14,0,43]); }
}
