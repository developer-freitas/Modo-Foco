use crate::catalog::{is_nao_oferecer, nao_fecha};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
pub fn normalizar_vinculos_processo(dados: &Value, perfis_foco: &BTreeSet<String>) -> BTreeMap<String, String> {
    let mut resultado = BTreeMap::new();
    if let Some(obj) = dados.as_object() {
        for (nome, perfil) in obj {
            let lower = nome.trim().to_lowercase();
            if !lower.ends_with(".exe") || lower.contains('/') || lower.contains('\\')
                || lower.contains(':') || lower.len() <= 4 || lower.len() > 260
                || nao_fecha(&lower) || is_nao_oferecer(&lower) { continue; }
            if let Some(perfil) = perfil.as_str() {
                if perfis_foco.contains(perfil) { resultado.insert(lower, perfil.to_string()); }
            }
        }
    }
    resultado
}
/// Resolve o que a pessoa escreveu para o executavel do vinculo:
/// "Assetto Corsa" (nome identificado ao vivo) vira "acs.exe",
/// nunca "assetto corsa.exe". Caminho reduz ao nome; nome sem
/// .exe e sem identificacao ganha .exe, como sempre.
pub fn exe_de_nome_vinculo(texto: &str, identificados: &[(String, String)]) -> Option<String> {
    let base = texto.trim().rsplit(['\\', '/']).next().unwrap_or("").trim();
    if base.is_empty() { return None; }
    let lower = base.to_lowercase();
    for (nome, exe) in identificados {
        if nome.trim().to_lowercase() == lower {
            // Exe identificado também valida: sem caminho, com
            // .exe de verdade, nunca protegido/renascente.
            let exe = exe.trim().to_lowercase();
            if exe.len() <= 4 || !exe.ends_with(".exe")
                || exe.contains('/') || exe.contains('\\') || exe.contains(':')
                || nao_fecha(&exe) || is_nao_oferecer(&exe)
            {
                return None;
            }
            return Some(exe);
        }
    }
    if lower.contains(':')
        || lower.chars().any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
    {
        return None;
    }
    let exe = if lower.ends_with(".exe") {
        if lower.len() <= 4 { return None; }
        lower
    } else {
        format!("{lower}.exe")
    };
    // Vínculo com Explorer/protegido/serviço de launcher/renascente
    // nunca oferece perfil: ele nunca fecha nem é o jogo da pessoa.
    if nao_fecha(&exe) || is_nao_oferecer(&exe) {
        return None;
    }
    Some(exe)
}
pub fn aplicativos_para_desativar_ao_fechar(vinculos: &BTreeMap<String, String>, perfil_atual: &str, aplicativo_sessao: Option<&str>) -> BTreeSet<String> {
    let mut r: BTreeSet<String> = vinculos.iter().filter(|(_, p)| *p == perfil_atual).map(|(e, _)| e.clone()).collect();
    if let Some(app) = aplicativo_sessao {
        // Aplicativo da sessão também confere: Explorer/protegido
        // não prende o foco aberto para sempre.
        let app = app.trim().rsplit(['\\', '/']).next().unwrap_or("").trim().to_lowercase();
        if app.len() > 4 && app.ends_with(".exe") && !app.contains(':')
            && !nao_fecha(&app) && !is_nao_oferecer(&app)
        {
            r.insert(app);
        }
    }
    r
}
/// anteriores None = primeira foto: quem ja estava aberto nao gera oferta.
pub fn vinculos_que_abriram(anteriores: Option<&BTreeSet<String>>, atuais: &BTreeSet<String>, vinculos: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let Some(anteriores) = anteriores else { return vec![] };
    atuais.difference(anteriores)
        .filter_map(|nome| vinculos.get(nome).map(|p| (nome.clone(), p.clone())))
        .collect()
}
pub fn prioridades_ligadas_ao_perfil(dados_prioridade: &Value, perfil_foco: &str) -> Vec<String> {
    let existentes = dados_prioridade.get("profiles").and_then(|v| v.as_object());
    dados_prioridade.get("links").and_then(|v| v.get(perfil_foco)).and_then(|v| v.as_array())
        .map(|links| links.iter().filter_map(|n| n.as_str())
            .filter(|n| existentes.map(|e| e.contains_key(*n)).unwrap_or(false))
            .map(|n| n.to_string()).collect())
        .unwrap_or_default()
}
pub fn opcoes_nucleos_fundo(nucleos_fisicos: i64) -> Vec<i64> {
    // Teto de 64: máscara de afinidade cobre 64 lógicos, e
    // número absurdo de físicos não aloca lista gigante.
    if nucleos_fisicos <= 1 {
        vec![1]
    } else {
        (1..nucleos_fisicos.min(65)).collect()
    }
}
pub fn clamp_nucleos_fundo(valor: i64, nucleos_fisicos: i64) -> i64 {
    let opcoes = opcoes_nucleos_fundo(nucleos_fisicos);
    valor.clamp(opcoes[0], *opcoes.last().unwrap())
}
pub fn mascara_nucleos_fundo(nucleos_fundo: i64, nucleos_fisicos: i64, processadores_logicos: i64) -> u64 {
    let fisicos = nucleos_fisicos.max(1);
    // Máscara de afinidade de 64 bits cobre um grupo de até 64
    // processadores lógicos: acima disso, deslocar 64+ quebrava.
    // O fundo fica nos últimos lógicos do primeiro grupo, sempre
    // sobrando núcleo fora da máscara.
    // Um núcleo físico só: não sobra núcleo para o jogo, então
    // não prende o fundo em máscara nenhuma (0 = não aplicar),
    // em vez de chamar 15 de 16 lógicos de "1 núcleo".
    if fisicos <= 1 {
        return 0;
    }
    let logicos = processadores_logicos.clamp(1, 64);
    let escolhidos = clamp_nucleos_fundo(nucleos_fundo, fisicos);
    let por_nucleo = (processadores_logicos.max(1) / fisicos).max(1);
    let quantidade = (escolhidos * por_nucleo)
        .min(if logicos > 1 { logicos - 1 } else { 1 })
        .max(1);
    let mut mascara = 0u64;
    for indice in (logicos - quantidade)..logicos {
        mascara |= 1u64 << indice;
    }
    mascara
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn mascara_sobra_nucleo() {
        // 8 fisicos, 16 logicos, fundo em 2 nucleos = ultimos 4 logicos
        assert_eq!(mascara_nucleos_fundo(2, 8, 16), 0b1111 << 12);
        assert_eq!(opcoes_nucleos_fundo(8), vec![1,2,3,4,5,6,7]);
    }
    #[test] fn nome_identificado_vira_exe_filho() {
        let ids = vec![("Assetto Corsa".to_string(), "acs.exe".to_string())];
        assert_eq!(exe_de_nome_vinculo("Assetto Corsa", &ids).as_deref(), Some("acs.exe"));
        assert_eq!(exe_de_nome_vinculo("assetto corsa", &ids).as_deref(), Some("acs.exe"));
        assert_eq!(exe_de_nome_vinculo("BF4", &ids).as_deref(), Some("bf4.exe"));
        assert_eq!(exe_de_nome_vinculo(r"C:\Jogos\acs.exe", &ids).as_deref(), Some("acs.exe"));
        assert_eq!(exe_de_nome_vinculo("  ", &ids), None);
    }
    #[test] fn primeira_foto_sem_oferta() {
        let atuais: BTreeSet<String> = ["bf4.exe".into()].into_iter().collect();
        let vinculos: BTreeMap<String, String> = [("bf4.exe".into(), "Battlefield solo".into())].into_iter().collect();
        assert!(vinculos_que_abriram(None, &atuais, &vinculos).is_empty());
        assert_eq!(vinculos_que_abriram(Some(&BTreeSet::new()), &atuais, &vinculos).len(), 1);
    }
    #[test] fn mascara_acima_de_64_processadores() {
        let mascara = mascara_nucleos_fundo(32, 64, 128);
        assert_ne!(mascara, 0);
        assert_ne!(mascara, u64::MAX, "sobra núcleo fora do fundo");
        assert_eq!(mascara.count_ones(), 63);
        assert_eq!(mascara_nucleos_fundo(1, 128, 256).count_ones(), 2);
    }
    #[test] fn vinculo_nao_aceita_explorer_nem_protegido() {
        assert_eq!(exe_de_nome_vinculo("explorer.exe", &[]), None);
        assert_eq!(exe_de_nome_vinculo("explorer", &[]), None);
        assert_eq!(exe_de_nome_vinculo("searchhost.exe", &[]), None);
        assert_eq!(exe_de_nome_vinculo("eabackgroundservice.exe", &[]), None);
        let dados = serde_json::json!({"explorer.exe": "Estudo", "bf4.exe": "Estudo"});
        let perfis: BTreeSet<String> = ["Estudo".to_string()].into_iter().collect();
        let vinculos = normalizar_vinculos_processo(&dados, &perfis);
        assert_eq!(vinculos.len(), 1);
        assert!(vinculos.contains_key("bf4.exe"));
    }

}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn sessao_protegida_e_exe_identificado_torto() {
        let vinculos: BTreeMap<String, String> =
            [("bf4.exe".into(), "Jogo".into())].into_iter().collect();
        let r = aplicativos_para_desativar_ao_fechar(&vinculos, "Jogo", Some("explorer.exe"));
        assert!(!r.contains("explorer.exe"));
        let ids = vec![
            ("Jogo".to_string(), "C:\\Jogos\\jogo.exe".to_string()),
            ("Outro".to_string(), "semexe".to_string()),
            ("Terceiro".to_string(), "explorer".to_string()),
        ];
        assert_eq!(exe_de_nome_vinculo("Jogo", &ids), None);
        assert_eq!(exe_de_nome_vinculo("Outro", &ids), None);
        assert_eq!(exe_de_nome_vinculo("Terceiro", &ids), None);
    }
    #[test]
    fn nucleos_fundo_teto_e_um_fisico() {
        assert_eq!(opcoes_nucleos_fundo(i64::MAX).len(), 64);
        assert_eq!(mascara_nucleos_fundo(1, 1, 16), 0, "1 físico não prende fundo");
        assert_eq!(mascara_nucleos_fundo(2, 8, 16).count_ones(), 4);
    }
}
