//! Identidade forte de processo: a mesma régua para fechar,
//! limitar, priorizar e oferecer nas duas prateleiras.
//!
//! Nome sozinho não basta. Para agir sobre um processo é preciso
//! nome + caminho conferindo com o nome + fora da pasta do Windows
//! (exceção declarada: superfície opcional de fundo, que mora em
//! SystemApps) + sessão do usuário + não-sistema + não-serviço.
//! Sinal desconhecido (`None`, caminho vazio) não vira "seguro":
//! na dúvida, não oferece, não fecha, não limita, não prioriza.

use crate::data::FUNDO_OPCIONAL;
use crate::types::Processo;
use std::collections::HashSet;

/// Caminho dentro da pasta do Windows (`C:\Windows\...`, qualquer
/// unidade, com prefixo de caminho longo ou não).
pub fn caminho_dentro_windows(path: &str) -> bool {
    let n = path.replace('/', "\\").to_lowercase();
    let n = n.strip_prefix("\\\\?\\").unwrap_or(&n);
    let b = n.as_bytes();
    b.len() >= 10
        && b[0].is_ascii_alphabetic()
        && n.get(1..10) == Some(":\\windows")
        && (n.len() == 10 || n.as_bytes()[10] == b'\\')
}

/// `X:\\Windows\\SystemApps\\...` ancorado na raiz da unidade.
pub fn caminho_systemapps(path: &str) -> bool {
    let n = path.replace('/', "\\").to_lowercase();
    let n = n.strip_prefix("\\\\?\\").unwrap_or(&n);
    let b = n.as_bytes();
    b.len() > 21
        && b[0].is_ascii_alphabetic()
        && n.get(1..21) == Some(":\\windows\\systemapps")
        && n.as_bytes()[21] == b'\\'
}

/// Nome do arquivo no fim do caminho, minúsculo.
pub fn nome_do_caminho(path: &str) -> String {
    path.replace('/', "\\")
        .rsplit('\\')
        .next()
        .unwrap_or("")
        .to_lowercase()
}

/// Identidade completa e conferida para agir sobre o processo.
pub fn identidade_forte(proc: &Processo) -> bool {
    if proc.lower.is_empty() || proc.path.is_empty() {
        return false;
    }
    // O caminho tem que ser do executável que o nome diz ser:
    // `chrome.exe` rodando de `outra-coisa.exe` não é o conhecido.
    if nome_do_caminho(&proc.path) != proc.lower {
        return false;
    }
    // Sessão tem que ser a do usuário do Modo Foco: sessão de
    // outro usuário logado não é aplicativo desta pessoa.
    match (proc.session, proc.sessao_do_usuario) {
        (Some(sessao), Some(do_usuario)) if sessao > 0 && sessao == do_usuario => {}
        _ => return false,
    }
    // Sem hora de criação, pid reusado não se distingue do
    // original: não oferece, não fecha, não limita.
    if proc.criado_em.map(|t| t == 0).unwrap_or(true) {
        return false;
    }
    if proc.is_system != Some(false) {
        return false;
    }
    if proc.servico != Some(false) {
        return false;
    }
    if caminho_dentro_windows(&proc.path)
        && !(FUNDO_OPCIONAL.contains(&proc.lower.as_str())
            && caminho_systemapps(&proc.path))
    {
        // Fundo opcional só ganha identidade forte na superfície
        // do Windows onde ele mora de verdade (SystemApps).
        // ChatGPT/Claude/Codex em System32 não é superfície do
        // Windows: é nome conhecido em pasta do sistema, não fecha.
        return false;
    }
    true
}

/// Foto de processos que pode decidir alguma coisa: não vazia,
/// contém o próprio Modo Foco e não repete pid. Foto inválida
/// (leitura falhou, lista truncada) não decide nada: quem chama
/// mantém o estado anterior e tenta no próximo ciclo.
/// Mínimo plausível de processos numa foto do Windows de verdade.
/// Foto truncada que só traz o próprio Modo Foco (ou meia dúzia)
/// é leitura quebrada, não máquina vazia: não decide nada.
pub const FOTO_MIN_PROCESSOS: usize = 8;
pub fn foto_valida(processos: &[Processo], meu_pid: u32) -> bool {
    if processos.len() < FOTO_MIN_PROCESSOS
        || !processos.iter().any(|p| p.pid == meu_pid)
    {
        return false;
    }
    let mut vistos: HashSet<u32> = HashSet::with_capacity(processos.len());
    processos.iter().all(|p| p.pid != 0 && vistos.insert(p.pid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identidade_exige_todos_os_sinais() {
        let bom = Processo::de_usuario(10, 0, "chrome.exe");
        assert!(identidade_forte(&bom));

        let mut servico = bom.clone();
        servico.servico = Some(true);
        assert!(!identidade_forte(&servico), "serviço não fecha como aplicativo");

        let mut servico_incerto = bom.clone();
        servico_incerto.servico = None;
        assert!(!identidade_forte(&servico_incerto), "desconhecido não é seguro");

        let mut sessao_zero = bom.clone();
        sessao_zero.session = Some(0);
        assert!(!identidade_forte(&sessao_zero));

        let mut sem_sessao = bom.clone();
        sem_sessao.session = None;
        assert!(!identidade_forte(&sem_sessao));

        let mut outro_usuario = bom.clone();
        outro_usuario.session = Some(2);
        assert!(!identidade_forte(&outro_usuario), "sessão de outro usuário não age");

        let mut sessao_nao_conferida = bom.clone();
        sessao_nao_conferida.sessao_do_usuario = None;
        assert!(!identidade_forte(&sessao_nao_conferida));

        let mut sem_criacao = bom.clone();
        sem_criacao.criado_em = None;
        assert!(!identidade_forte(&sem_criacao), "sem hora de criação não prova identidade");

        let mut sistema = bom.clone();
        sistema.is_system = Some(true);
        assert!(!identidade_forte(&sistema));

        let mut conta_incerta = bom.clone();
        conta_incerta.is_system = None;
        assert!(!identidade_forte(&conta_incerta));

        let mut na_pasta_do_windows = bom.clone();
        na_pasta_do_windows.path = "C:\\Windows\\System32\\chrome.exe".into();
        assert!(!identidade_forte(&na_pasta_do_windows), "nome conhecido na pasta do Windows não basta");

        let mut caminho_de_outro = bom.clone();
        caminho_de_outro.path = "C:\\Apps\\outra-coisa.exe".into();
        assert!(!identidade_forte(&caminho_de_outro));

        let mut sem_caminho = bom.clone();
        sem_caminho.path = String::new();
        assert!(!identidade_forte(&sem_caminho));
    }

    #[test]
    fn fundo_opcional_do_windows_mantem_identidade() {
        // Widgets mora em SystemApps: superfície opcional declarada
        // continua fechável na limpeza de fundo, com os demais
        // sinais conferidos.
        let mut widgets = Processo::de_usuario(10, 0, "widgetboard.exe");
        widgets.path =
            "C:\\Windows\\SystemApps\\MicrosoftWindows.Client.WebExperience_x\\WidgetBoard.exe"
                .into();
        assert!(identidade_forte(&widgets));
        widgets.servico = Some(true);
        assert!(!identidade_forte(&widgets), "nem fundo opcional fecha como serviço");
    }

    #[test]
    fn foto_invalida_nao_decide() {
        assert!(!foto_valida(&[], 1));
        let sem_mim = vec![Processo::de_usuario(10, 0, "chrome.exe")];
        assert!(!foto_valida(&sem_mim, 1), "foto sem o próprio processo é leitura quebrada");
        let repetido = vec![
            Processo::de_usuario(1, 0, "modofoco.exe"),
            Processo::de_usuario(10, 0, "chrome.exe"),
            Processo::de_usuario(10, 0, "discord.exe"),
        ];
        assert!(!foto_valida(&repetido, 1));
        let mut boa = vec![
            Processo::de_usuario(1, 0, "modofoco.exe"),
            Processo::de_usuario(10, 0, "chrome.exe"),
        ];
        assert!(!foto_valida(&boa, 1), "foto truncada com o próprio pid não decide");
        for pid in 20..26 {
            boa.push(Processo::de_usuario(pid, 0, "chrome.exe"));
        }
        assert!(foto_valida(&boa, 1));
    }

    #[test]
    fn mesma_identidade_exige_criacao_quando_conhecida() {
        let p = Processo::de_usuario(10, 0, "chrome.exe");
        let id = p.identidade();
        assert!(id.mesma(&p.identidade()));
        let mut reusado = p.clone();
        reusado.criado_em = Some(9_999_999);
        assert!(!id.mesma(&reusado.identidade()), "pid reusado é outro processo");
        let mut sem_hora = p.clone();
        sem_hora.criado_em = None;
        assert!(!id.mesma(&sem_hora.identidade()), "sem hora não prova que é o mesmo");
        assert!(!sem_hora.identidade().mesma(&sem_hora.identidade()),
            "sem hora dos dois lados também não casa");
        let mut outro_caminho = p.clone();
        outro_caminho.path = "D:\\Outro\\chrome.exe".into();
        assert!(!id.mesma(&outro_caminho.identidade()));
    }
}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    #[test]
    fn pai_reusado_ou_sem_criacao_nao_e_familia() {
        let mut filho = Processo::de_usuario(10, 5, "discord.exe");
        filho.criado_em = Some(100);
        let mut pai = Processo::de_usuario(5, 0, "steam.exe");
        pai.criado_em = Some(50);
        assert!(Processo::pai_valido(&pai, &filho));
        pai.criado_em = Some(200); // pid reusado por processo mais novo
        assert!(!Processo::pai_valido(&pai, &filho));
        pai.criado_em = None;
        assert!(!Processo::pai_valido(&pai, &filho));
        filho.criado_em = None;
        pai.criado_em = Some(50);
        assert!(!Processo::pai_valido(&pai, &filho));
    }
    #[test]
    fn fundo_opcional_so_em_systemapps() {
        for nome in ["chatgpt.exe", "claude.exe", "codex.exe"] {
            let mut p = Processo::de_usuario(10, 0, nome);
            p.path = format!("C:\\Windows\\System32\\{nome}");
            assert!(!identidade_forte(&p), "{nome} em System32 não fecha");
        }
        let mut widgets = Processo::de_usuario(11, 0, "widgetboard.exe");
        widgets.path =
            "C:\\Windows\\SystemApps\\MicrosoftWindows.Client.WebExperience_x\\WidgetBoard.exe"
                .into();
        assert!(identidade_forte(&widgets));
        widgets.path = "C:\\Windows\\System32\\WidgetBoard.exe".into();
        assert!(!identidade_forte(&widgets));
    }
    #[test]
    fn caminho_windows_so_ancorado() {
        assert!(caminho_dentro_windows("C:\\Windows\\System32\\x.exe"));
        assert!(!caminho_dentro_windows("\\\\servidor\\share\\Windows\\x.exe"));
        assert!(!caminho_dentro_windows("Windows\\System32\\x.exe"));
        assert!(!caminho_dentro_windows("C:Windows\\System32\\x.exe"));
        assert!(!caminho_dentro_windows("\\Windows\\System32\\x.exe"));
        assert!(!caminho_dentro_windows("aééééééééé"));
        assert!(!caminho_systemapps("aéééééééééééé"));
    }
    #[test]
    fn identidade_caminho_vazio_nao_casa() {
        let mut p = Processo::de_usuario(10, 0, "chrome.exe");
        p.path = String::new();
        assert!(!p.identidade().mesma(&p.identidade()));
    }
}
