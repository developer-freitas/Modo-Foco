//! Textos de exibição que a janela Win32 usa, iguais aos do Python
//! v1.14.0.43, separados da interface para poderem ser testados em
//! qualquer sistema (sem Win32). Nenhuma regra mora aqui: só formato.

use modo_foco_core::limiter::{clamp_percent, percent_para_nucleos};
use serde_json::Value;

/// Opções de "Fechar quem voltar com mais de", na ordem do Python.
pub const OPCOES_RAM: &[(&str, f64)] = &[
    ("Desligado", 0.0),
    ("250 MB", 250.0),
    ("500 MB", 500.0),
    ("1 GB", 1024.0),
    ("2 GB", 2048.0),
];

/// Nome amigável dos arquivos de dados (NOMES_DADOS_AMIGAVEIS).
pub fn nome_dado_amigavel(nome: &str) -> &str {
    match nome {
        "perfis.json" => "perfis",
        "prioridades.json" => "perfis de prioridade",
        "configuracoes.json" => "configurações",
        "estado.json" => "estado do foco",
        "icone-oculto.log" => "registro do ícone oculto",
        outro => outro,
    }
}

/// Nome do aplicativo digitado para vínculo: sem caminho, minúsculas e
/// com `.exe` (igual a `_nome_vinculo_digitado` do Python).
pub fn nome_vinculo_digitado(texto: &str) -> String {
    let mut nome = texto.trim().to_lowercase().replace('\\', "/");
    nome = nome.rsplit('/').next().unwrap_or("").to_string();
    if !nome.is_empty() && !nome.ends_with(".exe") {
        nome.push_str(".exe");
    }
    nome
}

/// "1.5 -> 1,5; 3.0 -> 3" (formatar_nucleos do Python).
pub fn formatar_nucleos(valor: f64) -> String {
    let texto = format!("{valor:.2}");
    let texto = texto.trim_end_matches('0').trim_end_matches('.');
    texto.replace('.', ",")
}

/// Número com vírgula decimal e casas fixas.
pub fn formatar_numero(valor: f64, casas: usize) -> String {
    format!("{valor:.casas$}").replace('.', ",")
}

/// "123 MB" (arredondado, sem casas).
pub fn mb(valor: f64) -> String {
    format!("{} MB", valor.max(0.0).round() as i64)
}

/// Quanto o limite representa nesta máquina (texto_teto_percent do Python).
pub fn texto_teto_percent(percent: f64, fisicos: u32, logicos: u32) -> String {
    // Igual ao Python: base = fisicos or logicos or 1.
    let base = if fisicos > 0 { fisicos } else { logicos }.max(1) as f64;
    let percent = clamp_percent(percent, None);
    let percent_txt = formatar_numero(percent, 1);
    if fisicos > 0 {
        let nucleos_txt = formatar_nucleos(percent_para_nucleos(percent, base as u32));
        format!(
            "Isso é cerca de {percent_txt}% de todo o processador, mais ou menos {nucleos_txt} núcleo(s). \
             Esta máquina tem {fisicos} núcleos (partes do processador)."
        )
    } else {
        format!(
            "Isso é cerca de {percent_txt}% de todo o processador. Não deu para contar os núcleos \
             desta máquina, então a conta usa a capacidade detectada."
        )
    }
}

/// Registro da válvula em linguagem de usuário, mais novo primeiro
/// (linhas_registro_valvula do Python). Vazio diz a verdade.
pub fn linhas_registro_valvula(config: &Value) -> Vec<String> {
    let itens = config.get("valvula_registro").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if itens.is_empty() {
        return vec!["A válvula nunca precisou agir neste computador.".to_string()];
    }
    let mut linhas = Vec::new();
    for item in itens.iter().rev().take(50) {
        let hora = match item.get("quando").and_then(|v| v.as_f64()) {
            Some(epoch) => {
                // "DD/MM/AAAA HH:MM" -> "DD/MM HH:MM"
                let completo = crate::ponte::data_hora_local(epoch);
                let chars: Vec<char> = completo.chars().collect();
                if chars.len() >= 16 {
                    let mut s: String = chars[..5].iter().collect();
                    s.push(' ');
                    s.extend(chars[11..16].iter());
                    s
                } else {
                    completo
                }
            }
            None => "sem hora".to_string(),
        };
        let motivo = item.get("motivo").and_then(|v| v.as_str()).unwrap_or("");
        linhas.push(format!("{hora}  -  {motivo}"));
    }
    linhas
}

/// Rótulo de uma linha da lista do Foco:
/// `nome  -  editora  -  N MB  -  tipo  (k parte(s) aberta(s))`.
pub fn rotulo_foco(nome: &str, editora: &str, memoria_mb: f64, webview: bool, orfa: bool, janela: bool, partes: usize) -> String {
    let tipo = if webview {
        if orfa {
            "sem aplicativo principal aberto, fecha sozinho"
        } else {
            "fecha junto com o aplicativo principal"
        }
    } else if janela {
        "janela aberta"
    } else {
        "segundo plano / ícone oculto"
    };
    let editora_txt = if editora.is_empty() { String::new() } else { format!("  -  {editora}") };
    format!("{nome}{editora_txt}  -  {}  -  {tipo}  ({partes} parte(s) aberta(s))", mb(memoria_mb))
}

/// Rodapé da lista: quantos podem fechar, soma e o que ativar libera.
pub fn texto_status(quantidade: usize, total_mb: f64, livre_mb: f64, _oculto_mb: f64) -> String {
    // Decisao do dono (29/12): nao esfregar na cara do usuario a memoria
    // da parte do Edge que o Windows usa e ninguem pode fechar. A
    // protecao continua; o anuncio, nao.
    format!("{quantidade} aplicativos que podem fechar  -  {} somados  -  ativar libera ~{}", mb(total_mb), mb(livre_mb))
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn vinculo_normaliza_como_python() {
        assert_eq!(nome_vinculo_digitado("BF4"), "bf4.exe");
        assert_eq!(nome_vinculo_digitado(r"C:\Jogos\BF4.exe"), "bf4.exe");
        assert_eq!(nome_vinculo_digitado("  Steam.EXE "), "steam.exe");
        assert_eq!(nome_vinculo_digitado(""), "");
    }

    #[test]
    fn nucleos_e_numeros_com_virgula() {
        assert_eq!(formatar_nucleos(1.5), "1,5");
        assert_eq!(formatar_nucleos(3.0), "3");
        assert_eq!(formatar_numero(12.5, 1), "12,5");
        assert_eq!(mb(1234.6), "1235 MB");
    }

    #[test]
    fn teto_em_percentual_igual_ao_python() {
        assert_eq!(
            texto_teto_percent(12.5, 8, 16),
            "Isso é cerca de 12,5% de todo o processador, mais ou menos 1 núcleo(s). Esta máquina tem 8 núcleos (partes do processador)."
        );
        assert!(texto_teto_percent(6.2, 0, 8).starts_with("Isso é cerca de 6,2% de todo o processador. Não deu para contar"));
    }

    #[test]
    fn registro_da_valvula_mais_novo_primeiro() {
        assert_eq!(linhas_registro_valvula(&json!({})), vec!["A válvula nunca precisou agir neste computador."]);
        let config = json!({ "valvula_registro": [
            { "quando": 0.0, "motivo": "primeiro" },
            { "motivo": "sem hora" },
            { "quando": 0.0, "motivo": "ultimo" }
        ]});
        let linhas = linhas_registro_valvula(&config);
        assert_eq!(linhas.len(), 3);
        assert!(linhas[0].ends_with("  -  ultimo"));
        assert!(linhas[1].starts_with("sem hora  -  sem hora"));
        assert!(linhas[2].ends_with("  -  primeiro"));
    }

    #[test]
    fn rotulo_da_lista_do_foco() {
        assert_eq!(
            rotulo_foco("Discord", "Discord Inc.", 512.4, false, false, true, 3),
            "Discord  -  Discord Inc.  -  512 MB  -  janela aberta  (3 parte(s) aberta(s))"
        );
        assert_eq!(
            rotulo_foco("WebView2 do Muse", "", 10.0, true, false, false, 1),
            "WebView2 do Muse  -  10 MB  -  fecha junto com o aplicativo principal  (1 parte(s) aberta(s))"
        );
        assert!(rotulo_foco("X", "", 0.0, true, true, false, 1).contains("sem aplicativo principal aberto, fecha sozinho"));
        assert!(rotulo_foco("X", "", 0.0, false, false, false, 1).contains("segundo plano / ícone oculto"));
    }

    #[test]
    fn rodape_da_lista() {
        assert_eq!(texto_status(3, 1500.0, 800.0, 0.0), "3 aplicativos que podem fechar  -  1500 MB somados  -  ativar libera ~800 MB");
        assert!(!texto_status(1, 1.0, 1.0, 1400.0).contains("Edge"));
    }

    #[test]
    fn nomes_amigaveis_dos_dados() {
        assert_eq!(nome_dado_amigavel("prioridades.json"), "perfis de prioridade");
        assert_eq!(nome_dado_amigavel("ouvido.txt"), "ouvido.txt");
    }
}
