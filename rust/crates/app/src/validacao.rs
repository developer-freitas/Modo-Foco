//! Validação de caixas editáveis: regra pura, sem Win32, testável no Linux.
//!
//! Regra do produto: toda caixa editável valida na digitação. Valor fora
//! do padrão não entra — a interface volta para o último valor válido
//! (ver EN_CHANGE em win_ui.rs). Aqui mora só o "o que é válido".

/// O que cada caixa aceita.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TipoCaixa {
    /// Porcentagem do processador, com vírgula ou ponto: "6,2". Faixa fechada.
    Percentual { min: f64, max: f64 },
    /// Segundos inteiros numa faixa (esperar antes de limitar: 0 a 30).
    Segundos { min: u32, max: u32 },
    /// Megabytes inteiros, mínimo dado (fechar quem voltar).
    Megabytes { min: u32 },
    /// Nome livre sem limite de tamanho (perfil): só não pode ser vazio
    /// nem só espaços. O corte é só de exibição, nunca na digitação.
    #[allow(dead_code)] // caixa de nome de perfil, quando o diálogo entrar
    NomeLivre,
    /// Nome de aplicativo para vínculo (ex.: "bf4.exe"): sem espaços nas
    /// pontas importa menos que não ser vazio; não aceita quebra de linha.
    NomeAplicativo,
}

/// Texto ainda sendo digitado pode estar incompleto ("", "6,", "-") sem
/// ser inválido: nesses casos a caixa mantém o texto e espera, em vez de
/// reverter na cara da pessoa. Devolve true se dá para continuar digitando.
pub fn aceita_digitando(tipo: TipoCaixa, texto: &str) -> bool {
    let t = texto.trim();
    match tipo {
        TipoCaixa::NomeLivre | TipoCaixa::NomeAplicativo => {
            // Sem controle nem caractere de direção que disfarça
            // o nome (bidi) na tela.
            !texto.chars().any(|c| {
                c.is_control()
                    || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}')
            })
        }
        TipoCaixa::Percentual { .. } => {
            // Dígitos e no máximo um separador decimal (vírgula ou ponto).
            let mut separadores = 0;
            t.chars().all(|c| {
                if c == ',' || c == '.' {
                    separadores += 1;
                    separadores == 1
                } else {
                    c.is_ascii_digit()
                }
            })
        }
        TipoCaixa::Segundos { .. }
        | TipoCaixa::Megabytes { .. } => t.chars().all(|c| c.is_ascii_digit()),
    }
}

/// Valor final válido (ao sair da caixa / usar o valor).
#[cfg(test)]
pub fn valor_valido(tipo: TipoCaixa, texto: &str) -> bool {
    let t = texto.trim();
    match tipo {
        TipoCaixa::Percentual { min, max } => parse_percentual(t)
            .map(|v| v >= min && v <= max)
            .unwrap_or(false),
        TipoCaixa::Segundos { min, max } => t
            .parse::<u32>()
            .map(|v| v >= min && v <= max)
            .unwrap_or(false),
        TipoCaixa::Megabytes { min } => {
            t.parse::<u32>().map(|v| v >= min).unwrap_or(false)
        }
        TipoCaixa::NomeLivre | TipoCaixa::NomeAplicativo => {
            !t.is_empty() && aceita_digitando(tipo, texto)
        }
    }
}

/// "6,2" e "6.2" viram 6.2. Vazio ou só separador não é número.
#[cfg(test)]
pub fn parse_percentual(texto: &str) -> Option<f64> {
    let t = texto.trim().replace(',', ".");
    if t.is_empty() || t == "." {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn percentual_com_virgula() {
        let tipo = TipoCaixa::Percentual { min: 1.0, max: 50.0 };
        assert!(valor_valido(tipo, "6,2"));
        assert!(valor_valido(tipo, "10"));
        assert!(!valor_valido(tipo, "0,5"));
        assert!(!valor_valido(tipo, "51"));
        assert!(!valor_valido(tipo, "abc"));
        assert!(aceita_digitando(tipo, "6,"));
        assert!(aceita_digitando(tipo, ""));
        assert!(!aceita_digitando(tipo, "6,2,1"));
        assert!(!aceita_digitando(tipo, "-3"));
    }

    #[test]
    fn segundos_zero_a_trinta() {
        let tipo = TipoCaixa::Segundos { min: 0, max: 30 };
        assert!(valor_valido(tipo, "0"));
        assert!(valor_valido(tipo, "30"));
        assert!(!valor_valido(tipo, "31"));
        assert!(!aceita_digitando(tipo, "1,5"));
    }

    #[test]
    fn nome_de_perfil_sem_limite() {
        let longo = "Discord + Battlefield + ".repeat(20);
        assert!(aceita_digitando(TipoCaixa::NomeLivre, &longo));
        assert!(valor_valido(TipoCaixa::NomeLivre, &longo));
        assert!(!valor_valido(TipoCaixa::NomeLivre, "   "));
    }
    #[test]
    fn nome_com_controle_de_direcao_nao_entra() {
        assert!(!aceita_digitando(TipoCaixa::NomeLivre, "Jogo\u{202e}exe"));
        assert!(!valor_valido(TipoCaixa::NomeLivre, "Jogo\u{2066}"));
        assert!(!valor_valido(TipoCaixa::NomeAplicativo, "bf4.exe\n"));
        assert!(valor_valido(TipoCaixa::NomeLivre, "Jogo bom"));
    }

}
