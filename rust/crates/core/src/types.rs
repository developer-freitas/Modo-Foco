use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Processo {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    pub lower: String,
    pub path: String,
    pub session: Option<u32>,
    /// Sessão do usuário que está usando o Modo Foco. Processo de
    /// outra sessão é de outro usuário logado: identidade forte
    /// exige as duas iguais. `None` = não conferido, não age.
    #[serde(default)]
    pub sessao_do_usuario: Option<u32>,
    pub is_system: Option<bool>,
    /// `Some(true)` = processo de serviço do Windows;
    /// `None` = não deu para confirmar (desconhecido não é seguro).
    pub servico: Option<bool>,
    /// Hora de criação (FILETIME) quando o Windows permite ler:
    /// pid reusado por outro processo tem outra hora.
    pub criado_em: Option<u64>,
    pub command_line: String,
    /// Memoria em bytes, como no Python.
    pub memory: u64,
}
impl Processo {
    /// Processo sem sinais confirmados: identidade fraca de propósito.
    /// Quem monta foto de verdade preenche caminho/sessão/conta/
    /// serviço/criação; teste que quer processo de usuário válido
    /// usa `de_usuario`.
    pub fn novo(pid: u32, parent: u32, name: &str) -> Self {
        Self { pid, parent, name: name.to_string(), lower: name.to_lowercase(), ..Default::default() }
    }
    /// Processo de usuário com identidade completa, para teste e
    /// para quem já conferiu os sinais.
    pub fn de_usuario(pid: u32, parent: u32, name: &str) -> Self {
        let mut p = Self::novo(pid, parent, name);
        p.path = format!("C:\\Apps\\{}", p.lower);
        p.session = Some(1);
        p.sessao_do_usuario = Some(1);
        p.is_system = Some(false);
        p.servico = Some(false);
        p.criado_em = Some(1_000_000 + pid as u64);
        p
    }
    /// Pai de verdade: pid do pai presente na foto E criado antes
    /// (ou junto) do filho. Pai morto com pid reusado por processo
    /// mais novo não é pai; sem hora de criação dos dois lados,
    /// parentesco não está provado e não autoriza nada.
    pub fn pai_valido(pai: &Processo, filho: &Processo) -> bool {
        pai.pid != 0
            && pai.pid == filho.parent
            && pai.pid != filho.pid
            && match (pai.criado_em, filho.criado_em) {
                (Some(p), Some(f)) => p > 0 && f > 0 && p <= f,
                _ => false,
            }
    }
    pub fn identidade(&self) -> IdentidadeProcesso {
        IdentidadeProcesso {
            pid: self.pid,
            lower: self.lower.clone(),
            path: self.path.clone(),
            criado_em: self.criado_em,
        }
    }
}

/// Identidade de um processo no instante da foto, para revalidar
/// antes de agir: pid sozinho não basta (o Windows reusa pid).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IdentidadeProcesso {
    pub pid: u32,
    pub lower: String,
    pub path: String,
    pub criado_em: Option<u64>,
}
impl IdentidadeProcesso {
    /// Mesma identidade? Nome e caminho têm que conferir; hora de
    /// criação, quando os dois lados têm, também. Esperada com hora
    /// e atual sem hora não confere: não deu para provar que é o
    /// mesmo processo.
    pub fn mesma(&self, atual: &IdentidadeProcesso) -> bool {
        if self.pid != atual.pid || self.lower != atual.lower
            || self.lower.is_empty() || self.path.trim().is_empty()
            || atual.path.trim().is_empty()
        {
            return false;
        }
        let caminho = |p: &str| p.replace('/', "\\").to_lowercase();
        if caminho(&self.path) != caminho(&atual.path) {
            return false;
        }
        // Sem hora de criação dos dois lados não há prova de que
        // é o mesmo processo: pid reusado casaria em silêncio.
        match (self.criado_em, atual.criado_em) {
            (Some(esperada), Some(agora)) => esperada > 0 && esperada == agora,
            _ => false,
        }
    }
    /// Chave estável para mapa de originais (prioridade/afinidade).
    pub fn chave(&self) -> String {
        format!(
            "{}:{}:{}",
            self.pid,
            self.criado_em.unwrap_or(0),
            self.path.replace('/', "\\").to_lowercase()
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filho {
    pub name: String,
    pub lower: String,
    pub pids: Vec<u32>,
    pub memory: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Grupo {
    pub name: String,
    pub lower: String,
    /// Identidade do grupo quando há cópias do mesmo executável em
    /// pastas diferentes: `lower|pasta`. Marcação continua pelo
    /// `lower`; a chave separa as cópias na lista e no fechamento.
    pub chave: String,
    pub pids: Vec<u32>,
    /// Identidade de cada pid, na mesma ordem de `pids`, para
    /// revalidar nome/caminho/criação no instante de fechar.
    pub identidades: Vec<IdentidadeProcesso>,
    pub memory: u64,
    pub path: String,
    pub has_window: bool,
    pub parents: Vec<u32>,
    /// Hora de criação do pai de cada membro, na mesma ordem de
    /// `pids`/`parents` (`None` = pai fora da foto ou sem hora):
    /// sem isso, pid de pai reusado fingia família.
    pub parents_criados: Vec<Option<u64>>,
    pub filhos: Vec<Filho>,
    pub is_webview: bool,
    pub owner: String,
    pub orphan: bool,
}
