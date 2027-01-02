//! Camada Windows do Modo Foco (migracao do `modo_foco.pyw` para Rust).
//!
//! Tudo que fala com o Win32 mora aqui: listar processos e janelas, fechar
//! com educacao ou encerrar, teto de CPU via Job Object, afinidade,
//! prioridade de processo e de disco, RAM, nucleos fisicos, Lixeira,
//! instancia unica, barra de tarefas quieta, plano de energia, editora do
//! executavel, icone na bandeja e atalho global.
//!
//! Regras herdadas do Python:
//! - Erro vira `None`/`false`/vazio, nunca panic: uma leitura que falha
//!   (processo protegido, elevado, ja fechado) nao derruba o ciclo de quem
//!   chama, so marca aquele campo como incerto.
//! - Fora do Windows (Linux/CI) a crate compila com stubs que devolvem
//!   `None`/`false`/vazio, para a logica pura poder ser testada em qualquer
//!   maquina. A implementacao real usa a crate oficial `windows`.
//!
//! As unicas chamadas fora da crate `windows` sao `NtQueryInformationProcess`
//! e `NtSetInformationProcess` (ntdll): a crate nao expoe a segunda, e as
//! classes usadas (60 = linha de comando, 33 = prioridade de disco) sao as
//! mesmas do Python.

mod ajustes;
mod bandeja;
#[cfg(windows)]
mod comum;
mod identificacao;
mod janelas;
mod job;
mod processos;
pub mod puro_ui;
mod rede;
mod sistema;

pub use ajustes::{
    afinidade_atual, barra_tarefas_quieta, ler_barra_tarefas, definir_afinidade, definir_afinidade_identidade,
    definir_plano_energia, definir_prioridade_disco, definir_prioridade_disco_identidade,
    definir_prioridade_processo, definir_prioridade_processo_identidade, plano_energia_atual,
    prioridade_disco_atual, prioridade_processo_atual, restaurar_barra_tarefas,
    restaurar_barra_tarefas_estado,
};
pub use bandeja::{AtalhoGlobal, Bandeja, EventoBandeja};
pub use identificacao::{
    manifestos_ea_instalados, pids_servicos, pids_servicos_identidade, pids_servicos_validado,
    steam_app_rodando, titulos_janelas,
};
pub use janelas::{
    esconder_janelas_do_executavel, esconder_janelas_dos_pids, fechar_educado,
    fechar_educado_identidade, janelas_visiveis,
};
pub use job::{esperar_processo, esperar_processo_criado, limpar_teto_orfao, JobCpu};
pub use processos::{
    caminho_processo, conferir_identidade, cpu_segundos_processo, encerrar,
    encerrar_identidade, linha_comando_processo, listar_processos, listar_processos_validado,
    memoria_processo_mb, processo_e_sistema, sessao_processo,
};
pub use rede::{baixar_https, baixar_https_com_timeout};
pub use sistema::{
    abrir_caminho, abrir_caminho_modo, abrir_caminho_modo_com_pid, editora_de, enviar_para_lixeira,
    enviar_para_lixeira_detalhado, instancia_unica, nucleos_fisicos, nucleos_logicos,
    pasta_area_trabalho, pasta_atalhos_fixados, ram_status, InstanciaUnica, ResultadoLixeira,
};

/// GUID do plano de energia "Alto desempenho" (o mesmo `HIGH_PERFORMANCE`
/// do Python), aplicado ao ativar o foco.
pub const PLANO_ALTO_DESEMPENHO: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

/// Prioridade de disco (IO) muito baixa (classe 33 do NtSetInformationProcess).
pub const PRIORIDADE_DISCO_MUITO_BAIXA: i32 = 0;
/// Prioridade de disco baixa: o fundo espera na fila e o jogo passa na
/// frente. E o valor que o Modo Foco aplica durante o foco.
pub const PRIORIDADE_DISCO_BAIXA: i32 = 1;
/// Prioridade de disco normal (padrao do Windows).
pub const PRIORIDADE_DISCO_NORMAL: i32 = 2;

/// Um processo rodando, com o que o Modo Foco precisa para decidir.
///
/// Campo incerto segue a regra do Python: caminho/linha de comando vazios,
/// sessao/cpu `None`, `sistema` `None` quando nao deu para saber a conta
/// (na duvida, quem decide nao mexe).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Processo {
    pub pid: u32,
    pub ppid: u32,
    /// Nome do executavel, ex.: `chrome.exe` (como o Windows devolve).
    pub nome: String,
    /// Caminho completo do executavel; vazio quando nao deu para ler.
    pub caminho: String,
    /// Sessao do Windows: 0 = servicos, 1+ = usuario logado.
    pub sessao: Option<u32>,
    /// `Some(true)` se roda como SYSTEM, `Some(false)` se e conta de
    /// usuario, `None` quando nao deu para saber.
    pub sistema: Option<bool>,
    /// Linha de comando. So e lida do `msedgewebview2.exe` (e dela que sai
    /// o dono do WebView2), igual ao Python; nos demais vem vazia. Para ler
    /// de qualquer processo, use [`linha_comando_processo`].
    pub linha_comando: String,
    /// Memoria privada residente em MiB (private working set, a
    /// coluna Memoria do Gerenciador de Tarefas); 0 sem leitura.
    pub memoria_mb: f64,
    /// Tempo de CPU acumulado (kernel + usuario) em segundos.
    pub cpu_segundos: Option<f64>,
    /// Hora de criacao (FILETIME bruto); pid reusado tem outra.
    pub criado_em: Option<u64>,
    /// `Some(true)` = processo de servico; `None` = nao deu para
    /// confirmar a lista de servicos (desconhecido nao e seguro).
    pub servico: Option<bool>,
}

impl Processo {
    /// Nome em minusculas, a chave usada nas listas do Modo Foco.
    pub fn nome_minusculo(&self) -> String {
        self.nome.to_lowercase()
    }
}

/// Uma janela visivel com titulo, dona de um processo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct JanelaVisivel {
    pub pid: u32,
    /// `HWND` como numero, para nao vazar tipo do Win32 na API.
    pub hwnd: usize,
}

/// Foto da RAM da maquina (o `ram_status` do Python).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RamStatus {
    pub total_gb: f64,
    pub usado_gb: f64,
    pub livre_gb: f64,
    /// Percentual de uso que o Windows reporta (0-100).
    pub carga_percent: u32,
}

/// Nivel de prioridade do processo, igual ao Gerenciador de Tarefas e aos
/// `PRIORITY_LEVELS` do Python.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrioridadeProcesso {
    TempoReal,
    Alta,
    AcimaDoNormal,
    Normal,
    AbaixoDoNormal,
    Baixa,
}

impl PrioridadeProcesso {
    /// Valor da classe de prioridade do Win32.
    pub fn valor(self) -> u32 {
        match self {
            PrioridadeProcesso::TempoReal => 0x0000_0100,
            PrioridadeProcesso::Alta => 0x0000_0080,
            PrioridadeProcesso::AcimaDoNormal => 0x0000_8000,
            PrioridadeProcesso::Normal => 0x0000_0020,
            PrioridadeProcesso::AbaixoDoNormal => 0x0000_4000,
            PrioridadeProcesso::Baixa => 0x0000_0040,
        }
    }

    /// Nivel a partir do valor do Win32; `None` para valor desconhecido.
    pub fn de_valor(valor: u32) -> Option<Self> {
        match valor {
            0x0000_0100 => Some(PrioridadeProcesso::TempoReal),
            0x0000_0080 => Some(PrioridadeProcesso::Alta),
            0x0000_8000 => Some(PrioridadeProcesso::AcimaDoNormal),
            0x0000_0020 => Some(PrioridadeProcesso::Normal),
            0x0000_4000 => Some(PrioridadeProcesso::AbaixoDoNormal),
            0x0000_0040 => Some(PrioridadeProcesso::Baixa),
            _ => None,
        }
    }
}

/// Valores antigos da barra de tarefas, guardados por
/// [`barra_tarefas_quieta`] para [`restaurar_barra_tarefas`] devolver
/// exatamente como estava. `None` = o valor nao existia no registro.
/// Leitura de um valor da barra distinguindo ausente de ilegive:
/// ausente restaura apagando; ilegive nao se mexe (nem apaga).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoValorBarra {
    Ausente,
    Valor(u32),
    Ilegivel,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeituraBarraTarefas {
    pub pesquisa: EstadoValorBarra,
    pub widgets: EstadoValorBarra,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ValoresBarraTarefas {
    /// `SearchboxTaskbarMode` (caixa de pesquisa).
    pub pesquisa: Option<u32>,
    /// `TaskbarDa` (Widgets).
    pub widgets: Option<u32>,
}

/// Logica pura, sem Win32: roda e e testada tambem em Linux. Fora do
/// Windows ela so e usada pelos testes, dai o `allow(dead_code)`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) mod puro {
    /// Etapa 19: escolhe a memoria honesta em MiB. Prefere o
    /// conjunto de trabalho privado (coluna Memoria do Gerenciador
    /// de Tarefas); sem ele, a memoria privada comprometida. Nunca
    /// o working set total, que soma pagina compartilhada.
    pub(crate) fn memoria_privada_mb(
        conjunto_privado: Option<usize>,
        privada_comprometida: Option<usize>,
    ) -> f64 {
        let bytes = match conjunto_privado {
            Some(v) if v > 0 => v,
            _ => privada_comprometida.unwrap_or(0),
        };
        bytes as f64 / (1024.0 * 1024.0)
    }

    /// `CpuRate` do Job Object: percentual x 100 (10000 = 100%), preso
    /// entre 1 e 10000. Mesmo `cpu_rate_value` do Python.
    pub(crate) fn cpu_rate_value(percent: f64) -> u32 {
        if !percent.is_finite() {
            return 1;
        }
        (percent * 100.0).round().clamp(1.0, 10_000.0) as u32
    }

    /// Conta entradas `RelationProcessorCore` (0) no buffer de
    /// `GetLogicalProcessorInformationEx`: cada entrada comeca com
    /// Relationship (u32) e Size (u32), de tamanho variavel. Buffer
    /// truncado ou tamanho invalido para a contagem, sem panic. Mesmo
    /// `contar_nucleos_fisicos_ex` do Python.
    pub(crate) fn contar_nucleos_fisicos_ex(buffer: &[u8]) -> u32 {
        let mut count: u32 = 0;
        let mut offset: usize = 0;
        while offset + 8 <= buffer.len() {
            let relationship = u32::from_le_bytes([
                buffer[offset],
                buffer[offset + 1],
                buffer[offset + 2],
                buffer[offset + 3],
            ]);
            let size = u32::from_le_bytes([
                buffer[offset + 4],
                buffer[offset + 5],
                buffer[offset + 6],
                buffer[offset + 7],
            ]) as usize;
            if size < 8 || offset + size > buffer.len() {
                break;
            }
            if relationship == 0 {
                count += 1;
            }
            offset += size;
        }
        count
    }

    /// `true` se os bytes sao o SID `S-1-5-18` (NT AUTHORITY\SYSTEM):
    /// revisao 1, autoridade 5, uma sub-autoridade 18. Evita converter o
    /// SID para texto so para comparar, como o Python fazia.
    pub(crate) fn sid_e_sistema(sid: &[u8]) -> bool {
        // SID: Revision(1) SubAuthorityCount(1) IdentifierAuthority(6 BE)
        // SubAuthority[count] (u32 LE cada).
        if sid.len() < 12 {
            return false;
        }
        let autoridade = u64::from_be_bytes([0, 0, sid[2], sid[3], sid[4], sid[5], sid[6], sid[7]]);
        let sub = u32::from_le_bytes([sid[8], sid[9], sid[10], sid[11]]);
        sid[0] == 1 && sid[1] == 1 && autoridade == 5 && sub == 18
    }

    /// GUID em texto (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`, com ou sem
    /// chaves) para os 16 bytes na ordem do `GUID` do Win32
    /// (Data1/Data2/Data3 little-endian, Data4 como esta). `None` para
    /// qualquer formato fora disso, sem panic.
    pub(crate) fn guid_de_texto(texto: &str) -> Option<[u8; 16]> {
        let limpo = texto.trim().trim_start_matches('{').trim_end_matches('}');
        let hex: String = limpo.chars().filter(|c| *c != '-').collect();
        if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let mut bruto = [0u8; 16];
        for i in 0..16 {
            bruto[i] = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
        }
        // Texto e big-endian por campo; o GUID em memoria guarda os tres
        // primeiros campos little-endian.
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&bruto[0..4].iter().rev().copied().collect::<Vec<_>>());
        bytes[4..6].copy_from_slice(&bruto[4..6].iter().rev().copied().collect::<Vec<_>>());
        bytes[6..8].copy_from_slice(&bruto[6..8].iter().rev().copied().collect::<Vec<_>>());
        bytes[8..16].copy_from_slice(&bruto[8..16]);
        Some(bytes)
    }

    /// Inverso de [`guid_de_texto`]: 16 bytes do `GUID` para o texto em
    /// minusculas, como o `powercfg` mostra e o Python guardava.
    pub(crate) fn guid_para_texto(bytes: &[u8; 16]) -> String {
        let data1 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let data2 = u16::from_le_bytes([bytes[4], bytes[5]]);
        let data3 = u16::from_le_bytes([bytes[6], bytes[7]]);
        format!(
            "{data1:08x}-{data2:04x}-{data3:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
        )
    }

    /// Identidade esperada confere com a atual? Nome e caminho
    /// iguais (sem caixa) e, quando a esperada tem hora de
    /// criacao, a atual tem que ter a mesma.
    pub(crate) fn identidade_confere(
        lower_esperado: &str,
        caminho_esperado: &str,
        criado_esperado: Option<u64>,
        caminho_atual: &str,
        criado_atual: Option<u64>,
    ) -> bool {
        if caminho_atual.is_empty() {
            return false;
        }
        let normalizar = |p: &str| p.replace('/', "\\").to_lowercase();
        let atual = normalizar(caminho_atual);
        if atual.rsplit('\\').next().unwrap_or("") != lower_esperado.to_lowercase() {
            return false;
        }
        if atual != normalizar(caminho_esperado) {
            return false;
        }
        match (criado_esperado, criado_atual) {
            (Some(esperado), Some(agora)) => esperado == agora,
            (Some(_), None) => false,
            _ => true,
        }
    }

    /// Sessao do processo aceita para agir nele: a propria ou a 0
    /// (servicos; servico de launcher nao fecha, mas limita e
    /// prioriza, decisao do dono). Sessao de outro usuario logado
    /// nunca: identidade forte nao atravessa usuario. Sessao
    /// desconhecida tambem nao.
    pub(crate) fn sessao_aceita(sessao_processo: Option<u32>, sessao_propria: Option<u32>) -> bool {
        match (sessao_processo, sessao_propria) {
            (Some(0), _) => true,
            (Some(s), Some(propria)) => s == propria,
            _ => false,
        }
    }

    /// Mascara de afinidade de um `usize` so alcanca um grupo de
    /// ate 64 processadores logicos. Acima disso, aplicar a mascara
    /// prenderia o processo no grupo errado: melhor nao aplicar
    /// afinidade nenhuma do que aplicar torto.
    pub(crate) fn mascara_afinidade_suportada(processadores_logicos: u32) -> bool {
        (1..=64).contains(&processadores_logicos)
    }

    /// A Lixeira recicla de verdade neste volume? Sem Lixeira no
    /// drive (rede, removivel sem reciclagem) ou com "apagar
    /// direto" ligado (`NukeOnDelete`), o `FOF_ALLOWUNDO` apaga
    /// permanente em silencio: recusar antes, sem apagar nada.
    pub(crate) fn lixeira_recicla(consulta_ok: bool, apagar_direto: bool) -> bool {
        consulta_ok && !apagar_direto
    }

    /// Enumeracao de servicos valida: tamanho pedido, itens
    /// devolvidos e nada sobrando para retomar. Qualquer desvio e
    /// falha de leitura, nunca "ninguem e servico".
    pub(crate) fn enum_servicos_valida(necessarios: u32, devolvidos: u32, retomar: u32) -> bool {
        necessarios > 0 && devolvidos > 0 && retomar == 0
    }

    /// O que fazer com um valor da barra de tarefas para ele ficar
    /// no estado desejado. Ja igual nao escreve nada: escrever 0
    /// sobre 0 foi o que prendeu a desativacao na maquina do dono
    /// (o Windows/antivirus recusou a escrita e o foco ficou
    /// ativo tentando de novo para sempre, com a barra ja certa).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum AcaoBarra {
        JaEsta,
        Escrever(u32),
        Apagar,
        NaoTocar,
    }

    pub(crate) fn acao_barra(
        atual: super::EstadoValorBarra,
        desejado: super::EstadoValorBarra,
    ) -> AcaoBarra {
        use super::EstadoValorBarra::*;
        match desejado {
            // Ilegivel guardado nunca se toca.
            Ilegivel => AcaoBarra::NaoTocar,
            Valor(_) | Ausente if atual == desejado => AcaoBarra::JaEsta,
            Valor(v) => AcaoBarra::Escrever(v),
            Ausente => AcaoBarra::Apagar,
        }
    }

    /// Formato antigo (None mistura ausente com ilegive): so apaga
    /// o 0 que a barra quieta escreveu; ausente ja esta, o resto
    /// nao se toca.
    pub(crate) fn acao_barra_antigo(
        atual: super::EstadoValorBarra,
        guardado: Option<u32>,
    ) -> AcaoBarra {
        use super::EstadoValorBarra::*;
        match guardado {
            Some(v) => acao_barra(atual, Valor(v)),
            None => match atual {
                Valor(0) => AcaoBarra::Apagar,
                Ausente => AcaoBarra::JaEsta,
                _ => AcaoBarra::NaoTocar,
            },
        }
    }


    #[cfg(test)]
    mod testes {
        use super::*;

        #[test]
        fn cpu_rate_igual_ao_python() {
            assert_eq!(cpu_rate_value(12.5), 1250);
            assert_eq!(cpu_rate_value(100.0), 10_000);
            assert_eq!(cpu_rate_value(0.001), 1);
            assert_eq!(cpu_rate_value(250.0), 10_000);
            assert_eq!(cpu_rate_value(f64::NAN), 1);
        }

        #[test]
        fn conta_nucleos_no_buffer() {
            // Duas entradas RelationProcessorCore (0) e uma outra (1).
            let mut buffer = Vec::new();
            for rel in [0u32, 1, 0] {
                buffer.extend_from_slice(&rel.to_le_bytes());
                buffer.extend_from_slice(&16u32.to_le_bytes());
                buffer.extend_from_slice(&[0u8; 8]);
            }
            assert_eq!(contar_nucleos_fisicos_ex(&buffer), 2);
            assert_eq!(contar_nucleos_fisicos_ex(&[]), 0);
            // Tamanho invalido para sem panic.
            let mut quebrado = Vec::new();
            quebrado.extend_from_slice(&0u32.to_le_bytes());
            quebrado.extend_from_slice(&4u32.to_le_bytes());
            assert_eq!(contar_nucleos_fisicos_ex(&quebrado), 0);
        }

        #[test]
        fn sid_do_system() {
            // S-1-5-18
            let sid = [1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0];
            assert!(sid_e_sistema(&sid));
            // S-1-5-19 (LocalService) nao e SYSTEM.
            let outro = [1, 1, 0, 0, 0, 0, 0, 5, 19, 0, 0, 0];
            assert!(!sid_e_sistema(&outro));
            assert!(!sid_e_sistema(&[]));
        }

        #[test]
        fn identidade_confere_nome_caminho_e_criacao() {
            assert!(identidade_confere(
                "chrome.exe", "C:\\Apps\\chrome.exe", Some(42),
                "c:\\apps\\CHROME.EXE", Some(42)
            ));
            assert!(!identidade_confere(
                "chrome.exe", "C:\\Apps\\chrome.exe", Some(42),
                "C:\\Apps\\chrome.exe", Some(43)
            ), "pid reusado");
            assert!(!identidade_confere(
                "chrome.exe", "C:\\Apps\\chrome.exe", Some(42),
                "C:\\Apps\\chrome.exe", None
            ));
            assert!(!identidade_confere(
                "chrome.exe", "C:\\Apps\\chrome.exe", None,
                "D:\\Outro\\chrome.exe", None
            ));
            assert!(!identidade_confere(
                "chrome.exe", "C:\\Apps\\chrome.exe", None, "", None
            ));
        }

        #[test]
        fn memoria_honesta_e_conjunto_privado() {
            // 18,1 MB privados com 80 MB de working set total: vale
            // o privado, igual ao Gerenciador de Tarefas.
            let privado = (18.1 * 1024.0 * 1024.0) as usize;
            assert!((memoria_privada_mb(Some(privado), Some(90 * 1024 * 1024)) - 18.1).abs() < 0.01);
            // Sem EX2, cai para a privada comprometida, nunca para
            // o total compartilhado.
            assert_eq!(memoria_privada_mb(None, Some(20 * 1024 * 1024)), 20.0);
            assert_eq!(memoria_privada_mb(Some(0), Some(20 * 1024 * 1024)), 20.0);
            assert_eq!(memoria_privada_mb(None, None), 0.0);
        }

        #[test]
        fn sessao_de_outro_usuario_nao_aceita() {
            assert!(sessao_aceita(Some(1), Some(1)));
            // Servico (sessao 0) limita/prioriza, nao fecha.
            assert!(sessao_aceita(Some(0), Some(1)));
            assert!(!sessao_aceita(Some(2), Some(1)), "outro usuario logado");
            assert!(!sessao_aceita(None, Some(1)));
            assert!(!sessao_aceita(Some(1), None));
        }

        #[test]
        fn mascara_so_ate_64_logicos() {
            assert!(mascara_afinidade_suportada(16));
            assert!(mascara_afinidade_suportada(64));
            assert!(!mascara_afinidade_suportada(65));
            assert!(!mascara_afinidade_suportada(128));
            assert!(!mascara_afinidade_suportada(0));
        }

        #[test]
        fn lixeira_sem_reciclagem_recusa() {
            assert!(lixeira_recicla(true, false));
            assert!(!lixeira_recicla(false, false), "drive sem Lixeira");
            assert!(!lixeira_recicla(true, true), "apagar direto ligado");
        }

        #[test]
        fn enum_de_servicos_falha_nao_vira_vazio() {
            assert!(enum_servicos_valida(4096, 120, 0));
            assert!(!enum_servicos_valida(0, 0, 0));
            assert!(!enum_servicos_valida(4096, 0, 0));
            assert!(!enum_servicos_valida(4096, 120, 7), "sobrou para retomar");
        }


        #[test]
        fn barra_ja_no_estado_nao_escreve() {
            use crate::EstadoValorBarra::*;
            // O caso da maquina do dono: antes 0, quieta 0,
            // restaurar 0 sobre 0 nao pode escrever nem falhar.
            assert_eq!(acao_barra(Valor(0), Valor(0)), AcaoBarra::JaEsta);
            assert_eq!(acao_barra(Ausente, Ausente), AcaoBarra::JaEsta);
            assert_eq!(acao_barra(Valor(0), Valor(2)), AcaoBarra::Escrever(2));
            assert_eq!(acao_barra(Ausente, Valor(1)), AcaoBarra::Escrever(1));
            assert_eq!(acao_barra(Valor(0), Ausente), AcaoBarra::Apagar);
            assert_eq!(acao_barra(Ilegivel, Ilegivel), AcaoBarra::NaoTocar);
            assert_eq!(acao_barra(Valor(1), Ilegivel), AcaoBarra::NaoTocar);
            // Atual ilegive com valor guardado legivel: escreve o
            // guardado de volta (a quieta, sem guardado, recusa
            // antes de chegar aqui).
            assert_eq!(acao_barra(Ilegivel, Valor(0)), AcaoBarra::Escrever(0));
            // Antigo: None so apaga o 0 da quieta.
            assert_eq!(acao_barra_antigo(Valor(0), None), AcaoBarra::Apagar);
            assert_eq!(acao_barra_antigo(Ausente, None), AcaoBarra::JaEsta);
            assert_eq!(acao_barra_antigo(Valor(2), None), AcaoBarra::NaoTocar);
            assert_eq!(acao_barra_antigo(Ilegivel, None), AcaoBarra::NaoTocar);
            assert_eq!(acao_barra_antigo(Valor(2), Some(2)), AcaoBarra::JaEsta);
        }

        #[test]
        fn guid_ida_e_volta() {
            let texto = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
            let bytes = guid_de_texto(texto).expect("guid valido");
            assert_eq!(guid_para_texto(&bytes), texto);
            assert_eq!(guid_de_texto(&format!("{{{texto}}}")), Some(bytes));
            assert_eq!(guid_de_texto("nao-e-guid"), None);
            assert_eq!(guid_de_texto(""), None);
        }
    }
}
