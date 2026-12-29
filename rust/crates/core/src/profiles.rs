use crate::data::PRIORITY_LEVELS;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

fn nivel_valido(v: &Value) -> bool {
    v.as_str().map(|s| PRIORITY_LEVELS.iter().any(|(k, _)| *k == s)).unwrap_or(false)
}
/// Formato novo: perfis nomeados + vinculos. Antigo vira Padrao.
pub fn migrate_priority_data(data: &Value) -> Value {
    if let Some(profiles) = data.get("profiles").and_then(|v| v.as_object()) {
        let mut profs = Map::new();
        for (name, apps) in profiles {
            if let Some(apps) = apps.as_object() {
                let mut m = Map::new();
                for (k, v) in apps { if nivel_valido(v) { m.insert(k.to_lowercase(), v.clone()); } }
                profs.insert(name.clone(), Value::Object(m));
            }
        }
        let mut links = Map::new();
        if let Some(l) = data.get("links").and_then(|v| v.as_object()) {
            for (f, ps) in l {
                if let Some(ps) = ps.as_array() {
                    let v: Vec<Value> = ps.iter().filter(|x| x.as_str().map(|s| profs.contains_key(s)).unwrap_or(false)).cloned().collect();
                    links.insert(f.clone(), Value::Array(v));
                }
            }
        }
        let mut selected = data.get("selected").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if !profs.contains_key(&selected) {
            selected = profs.keys().next().cloned().unwrap_or_else(|| "Padrao".to_string());
        }
        profs.entry(selected.clone()).or_insert_with(|| json!({}));
        return json!({"profiles": profs, "links": links, "selected": selected});
    }
    let mut old = Map::new();
    if let Some(obj) = data.as_object() {
        for (k, v) in obj { if nivel_valido(v) { old.insert(k.to_lowercase(), v.clone()); } }
    }
    json!({"profiles": {"Padrao": old}, "links": {}, "selected": "Padrao"})
}
/// Niveis que valem agora: selecionado + vinculados ao foco.
pub fn linked_levels(data: &Value, focus_profile: &str) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    let selected = data.get("selected").and_then(|v| v.as_str()).unwrap_or("");
    let aplicar = |nome: &str, result: &mut BTreeMap<String, String>| {
        if let Some(apps) = data.pointer(&format!("/profiles/{}", nome.replace('~', "~0").replace('/', "~1"))).and_then(|v| v.as_object()) {
            for (k, v) in apps { if let Some(s) = v.as_str() { result.insert(k.clone(), s.to_string()); } }
        }
    };
    aplicar(selected, &mut result);
    if let Some(links) = data.get("links").and_then(|v| v.get(focus_profile)).and_then(|v| v.as_array()) {
        for n in links { if let Some(s) = n.as_str() { aplicar(s, &mut result); } }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn migra_antigo() {
        let d = migrate_priority_data(&json!({"chrome.exe":"Alta","x.exe":"Turbo"}));
        assert_eq!(d["selected"], "Padrao");
        assert_eq!(d["profiles"]["Padrao"]["chrome.exe"], "Alta");
        assert!(d["profiles"]["Padrao"].get("x.exe").is_none());
    }
    #[test] fn vinculados() {
        let d = json!({"profiles":{"A":{"chrome.exe":"Normal"},"B":{"chrome.exe":"Alta"}},"links":{"Estudo":["B"]},"selected":"A"});
        assert_eq!(linked_levels(&d, "Estudo")["chrome.exe"], "Alta");
    }
}
