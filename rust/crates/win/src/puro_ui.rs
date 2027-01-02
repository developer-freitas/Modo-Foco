//! Lógica pura da tela e da camada Windows, sem Win32: decisões de
//! layout, teclado, modal e limites que a interface (`win_ui`, só
//! compila no Windows) e esta crate compartilham. Mora aqui para
//! poder ser testada em Linux; a tela chama estas funções em vez de
//! repetir a conta inline sem teste.

/// Com diálogo modal aberto (ou saindo), evento de bandeja/atalho é
/// descartado por igual — nunca executado atrás do modal nem
/// guardado para executar depois que ele fechar.
pub fn evento_bandeja_descartar(modal_aberto: bool, saindo: bool) -> bool {
    modal_aberto || saindo
}

/// Eventos de bandeja/atalho que a interface executa neste tick:
/// todos, exceto com diálogo modal aberto ou saindo, quando são
/// descartados por igual. O filtro mora aqui (e não como `if`
/// solto na tela) porque a condição invertida na tela fazia o
/// menu inteiro da bandeja não funcionar sem modal — e executar
/// atrás do modal com ele aberto (defeito da etapa 23).
pub fn eventos_bandeja_para_executar<T>(
    eventos: Vec<T>,
    modal_aberto: bool,
    saindo: bool,
) -> Vec<T> {
    if evento_bandeja_descartar(modal_aberto, saindo) {
        Vec::new()
    } else {
        eventos
    }
}

/// Esconder para os ícones ocultos só com bandeja viva: sem ícone
/// não há caminho de volta, então X/minimizar viram o normal.
pub fn pode_esconder_para_bandeja(quer_ocultos: bool, bandeja_viva: bool) -> bool {
    quer_ocultos && bandeja_viva
}

/// Bit 30 do `lParam` do WM_KEYDOWN: tecla repetida por segurar.
pub fn tecla_repetida(lparam: isize) -> bool {
    lparam & (1 << 30) != 0
}

/// Ação de confirmação/alternância (Enter/Espaço) não aceita
/// repetição: segurar a tecla confirma uma vez só. Outras teclas
/// (setas, Tab, rolagem) repetem normalmente.
pub fn acao_tecla_aceita(codigo: usize, repetida: bool) -> bool {
    const VK_RETURN: usize = 0x0D;
    const VK_SPACE: usize = 0x20;
    const VK_ESCAPE: usize = 0x1B;
    !(repetida && matches!(codigo, VK_RETURN | VK_SPACE | VK_ESCAPE))
}

/// Clique só completa com pressionar e soltar no mesmo alvo.
pub fn clique_completa<T: PartialEq>(pressionado: Option<&T>, solto: Option<&T>) -> bool {
    match (pressionado, solto) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Quebra uma fileira de peças (botões) em linhas que cabem no
/// limite: peça maior que o limite ocupa a linha sozinha (quem
/// desenha recorta o rótulo). Devolve os índices por linha.
pub fn quebrar_fileira(larguras: &[i32], limite: i32, respiro: i32) -> Vec<Vec<usize>> {
    let mut linhas: Vec<Vec<usize>> = Vec::new();
    let mut atual: Vec<usize> = Vec::new();
    let mut x = 0i32;
    for (i, largura) in larguras.iter().enumerate() {
        let largura = (*largura).max(0);
        if !atual.is_empty() && x + largura > limite {
            linhas.push(std::mem::take(&mut atual));
            x = 0;
        }
        atual.push(i);
        x += largura + respiro;
    }
    if !atual.is_empty() {
        linhas.push(atual);
    }
    linhas
}

/// Altura total de uma fileira quebrada: linhas de `altura` com
/// `respiro` entre elas.
pub fn altura_fileira(linhas: usize, altura: i32, respiro: i32) -> i32 {
    if linhas == 0 {
        0
    } else {
        linhas as i32 * altura + (linhas as i32 - 1) * respiro
    }
}

/// Retângulos das opções do popup de escolha, calculados ao abrir
/// e ao rolar (não só na pintura): opção fora da parte visível
/// ganha retângulo vazio fora da tela, que nunca casa com clique.
/// Devolve (left, top, right, bottom) por opção.
pub fn retangulos_opcoes_combo(
    total: usize,
    rolagem: usize,
    visiveis: usize,
    largura: i32,
    altura_opcao: i32,
    respiro: i32,
) -> Vec<(i32, i32, i32, i32)> {
    (0..total)
        .map(|i| {
            if i < rolagem || i >= rolagem + visiveis {
                (-10_000, -10_000, -10_000, -10_000)
            } else {
                let topo = respiro + (i - rolagem) as i32 * altura_opcao;
                (
                    respiro,
                    topo,
                    (largura - respiro).max(respiro),
                    topo + altura_opcao,
                )
            }
        })
        .collect()
}

/// Prazo total de uma operação de rede: quanto resta (ms) ou
/// `None` se o prazo já estourou. Timeout por operação deixava
/// servidor pingando 1 byte por vez segurar para sempre.
pub fn prazo_restante_ms(inicio_ms: u64, agora_ms: u64, total_ms: u64) -> Option<u64> {
    let passado = agora_ms.saturating_sub(inicio_ms);
    total_ms.checked_sub(passado).filter(|resta| *resta > 0)
}

/// Prioridade de disco aceita ao definir: 0 muito baixa, 1 baixa,
/// 2 normal, 3 alta, 4 crítica. Aplicar usa 1; restaurar precisa
/// aceitar o original lido (3/4 inclusive), senão o original
/// alta/crítica voltava normal em silêncio.
pub fn prioridade_disco_valida(valor: i32) -> bool {
    (0..=4).contains(&valor)
}

/// Foto de processos completa? `Process32NextW` falhando com
/// ERROR_NO_MORE_FILES (18) é o fim normal; qualquer outro erro é
/// foto truncada, que não pode passar por válida.
pub fn foto_processos_completa(primeiro_ok: bool, erro_final: Option<u32>, total: usize) -> bool {
    primeiro_ok && total > 0 && matches!(erro_final, Some(18))
}

/// Serviço confirmado é pid + hora de criação: pid reusado dentro
/// da janela do cache não herda o rótulo de serviço. Sem hora de
/// criação conhecida, não confirma (desconhecido não é seguro).
pub fn servico_confere(
    cache: &std::collections::HashSet<(u32, u64)>,
    pid: u32,
    criado_em: Option<u64>,
) -> Option<bool> {
    match criado_em {
        Some(criado) => Some(cache.contains(&(pid, criado))),
        None => {
            if cache.iter().any(|(p, _)| *p == pid) {
                None
            } else {
                Some(false)
            }
        }
    }
}

/// Próximo tamanho de buffer ao enumerar serviços cuja lista
/// cresceu entre perguntar e ler: dobra o pedido, com teto.
pub fn proximo_buffer_servicos(necessarios: u32, atual: usize) -> Option<usize> {
    const TETO: usize = 16 * 1024 * 1024;
    let pedido = (necessarios as usize).saturating_mul(2).max(atual.saturating_mul(2));
    (pedido > atual && pedido <= TETO).then_some(pedido.max(4096))
}

/// Nome do job de teto: pid + sequência + aleatório da encarnação.
/// Pid reusado com a mesma sequência não reabre job velho com
/// membros dentro (quem cria ainda confere ERROR_ALREADY_EXISTS
/// e tenta outro nome).
pub fn nome_job_cpu_unico(pid: u32, sequencia: u64, aleatorio: u64) -> String {
    format!("Local\\ModoFocoLimiteCpu-{pid}-{sequencia}-{aleatorio:016x}")
}

/// Deduplica caminhos de manifesto (WOW64 e 64 bits apontam para
/// a mesma pasta): chave sem caixa e com barra normalizada.
pub fn chave_caminho(caminho: &str) -> String {
    caminho.replace('/', "\\").to_lowercase()
}

/// Cache da editora: chave é caminho + tamanho + modificação, para
/// arquivo trocado no mesmo caminho não herdar a editora antiga.
pub fn chave_editora(caminho: &str, tamanho: u64, modificado: u64) -> String {
    format!("{}|{tamanho}|{modificado}", chave_caminho(caminho))
}

/// Teto do cache da editora: cheio, sai o mais antigo.
pub fn cache_editora_cabe(atual: usize, teto: usize) -> bool {
    atual < teto
}

/// Log de diagnóstico com teto: passou do tamanho, rotaciona.
pub fn log_deve_rotacionar(tamanho: u64, teto: u64) -> bool {
    tamanho >= teto
}

/// Assinatura da RAM como aparece na tela (1 casa decimal): só
/// redesenha/relayout quando o número visível muda, não a cada
/// variação de bytes.
pub fn assinatura_ram(usado_gb: f64, total_gb: f64, livre_gb: f64, carga: u32) -> String {
    format!("{usado_gb:.1}|{total_gb:.1}|{livre_gb:.1}|{carga}")
}

/// Item fora do viewport não se desenha (pintura não varre a
/// lista inteira a cada quadro).
pub fn retangulo_visivel(
    ret: (i32, i32, i32, i32),
    viewport: (i32, i32, i32, i32),
) -> bool {
    ret.2 > viewport.0 && ret.0 < viewport.2 && ret.3 > viewport.1 && ret.1 < viewport.3
}

/// Larguras das abas cabendo no limite: se a soma passa, encolhe
/// proporcionalmente (rótulo recorta com reticências ao desenhar),
/// nunca vaza nem sobrepõe.
pub fn larguras_cabendo(larguras: &[i32], limite: i32, respiro: i32) -> Vec<i32> {
    let total: i32 = larguras.iter().sum::<i32>() + respiro * larguras.len().saturating_sub(1) as i32;
    if total <= limite || larguras.is_empty() {
        return larguras.to_vec();
    }
    let disponivel = (limite - respiro * larguras.len().saturating_sub(1) as i32).max(0);
    let soma: i32 = larguras.iter().sum::<i32>().max(1);
    larguras
        .iter()
        .map(|l| ((*l as i64 * disponivel as i64) / soma as i64) as i32)
        .collect()
}

/// Topo da aba Foco em janela baixa: o topo rola por dentro e a
/// lista guarda uma altura mínima; o rodapé (ATIVAR) nunca é
/// coberto pelo topo.
pub fn altura_topo_foco_visivel(natural: i32, resto: i32, lista_minima: i32) -> i32 {
    natural.min((resto - lista_minima).max(0)).max(0)
}

/// Altura do cartão com teto: nunca passa da janela menos o
/// respiro (texto rola/recorta por dentro, botões ficam visíveis).
pub fn altura_cartao_limitada(conteudo: i32, janela: i32, respiro: i32) -> i32 {
    conteudo.min((janela - respiro).max(0)).max(0)
}

/// Distribui a altura do diálogo: botões (já quebrados em linhas)
/// e erro (com teto) sempre visíveis; o resto é a faixa rolável
/// de todo o conteúdo, caixinhas incluídas.
pub fn faixa_rolavel_dialogo(
    altura_janela: i32,
    respiro: i32,
    altura_botoes: i32,
    altura_erro: i32,
) -> i32 {
    (altura_janela - respiro * 2 - altura_botoes - altura_erro).max(0)
}

/// Erro do diálogo com teto de linhas: erro longo não empurra os
/// botões para fora; o texto recorta na faixa do erro.
pub fn altura_erro_limitada(altura_texto: i32, altura_linha: i32, max_linhas: i32) -> i32 {
    altura_texto.min(altura_linha.max(1) * max_linhas.max(1))
}

/// Largura de botão com teto: rótulo longo recorta com
/// reticências dentro do botão, sem vazar nem sobrepor o vizinho.
pub fn largura_botao_limitada(medida: i32, limite: i32) -> i32 {
    medida.min(limite.max(1)).max(1)
}

/// Seleção inicial em unidades UTF-16 (o EDIT conta assim), não
/// em bytes: nome com acento/emoji seleciona inteiro.
pub fn unidades_utf16(texto: &str) -> usize {
    texto.encode_utf16().count()
}

/// Nome inicial do seletor de arquivo truncado sem partir par
/// substituto e cabendo no buffer (com o terminador).
pub fn truncar_nome_arquivo(nome: &str, capacidade: usize) -> String {
    let mut saida = String::new();
    let mut unidades = 0usize;
    for c in nome.chars() {
        let u = c.len_utf16();
        if unidades + u >= capacidade {
            break;
        }
        saida.push(c);
        unidades += u;
    }
    saida
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn modal_descarta_todo_evento_de_bandeja() {
        assert!(evento_bandeja_descartar(true, false));
        assert!(evento_bandeja_descartar(false, true));
        assert!(!evento_bandeja_descartar(false, false));
    }

    #[test]
    fn menu_da_bandeja_executa_sem_modal_e_descarta_com_modal() {
        // Caminho do comando do menu (abrir/configurações/
        // alternar/sair): sem modal, tudo executa na ordem.
        let menu = vec!["abrir", "configuracoes", "alternar", "sair"];
        assert_eq!(
            eventos_bandeja_para_executar(menu.clone(), false, false),
            menu,
            "sem modal o menu inteiro funciona"
        );
        assert!(
            eventos_bandeja_para_executar(menu.clone(), true, false).is_empty(),
            "com modal descarta, nao executa atras nem depois"
        );
        assert!(
            eventos_bandeja_para_executar(menu, false, true).is_empty(),
            "saindo descarta o resto do lote"
        );
    }

    #[test]
    fn sem_bandeja_nao_esconde() {
        assert!(pode_esconder_para_bandeja(true, true));
        assert!(!pode_esconder_para_bandeja(true, false));
        assert!(!pode_esconder_para_bandeja(false, true));
    }

    #[test]
    fn repeticao_nao_confirma_nem_alterna() {
        assert!(tecla_repetida(1 << 30));
        assert!(!tecla_repetida(0));
        assert!(!acao_tecla_aceita(0x0D, true));
        assert!(!acao_tecla_aceita(0x20, true));
        assert!(acao_tecla_aceita(0x0D, false));
        assert!(acao_tecla_aceita(0x28, true), "seta repete");
    }

    #[test]
    fn clique_exige_pressionar_e_soltar_no_mesmo() {
        assert!(clique_completa(Some(&1), Some(&1)));
        assert!(!clique_completa(Some(&1), Some(&2)));
        assert!(!clique_completa::<i32>(None, Some(&1)));
        assert!(!clique_completa(Some(&1), None));
    }

    #[test]
    fn fileira_de_botoes_quebra_sem_vazar() {
        assert_eq!(quebrar_fileira(&[100, 100, 100], 250, 8), vec![vec![0, 1], vec![2]]);
        assert_eq!(quebrar_fileira(&[500], 250, 8), vec![vec![0]]);
        assert_eq!(quebrar_fileira(&[], 250, 8), Vec::<Vec<usize>>::new());
        assert_eq!(altura_fileira(2, 30, 8), 68);
        assert_eq!(altura_fileira(0, 30, 8), 0);
    }

    #[test]
    fn opcoes_do_combo_tem_retangulo_antes_da_pintura() {
        let rets = retangulos_opcoes_combo(5, 2, 2, 200, 30, 4);
        assert_eq!(rets[0].2, -10_000, "fora da vista nao clica");
        assert_eq!(rets[2], (4, 4, 196, 34));
        assert_eq!(rets[3], (4, 34, 196, 64));
        assert_eq!(rets[4].2, -10_000);
    }

    #[test]
    fn prazo_total_de_rede_estoura() {
        assert_eq!(prazo_restante_ms(0, 500, 1000), Some(500));
        assert_eq!(prazo_restante_ms(0, 1000, 1000), None);
        assert_eq!(prazo_restante_ms(0, 60_000, 1000), None);
    }

    #[test]
    fn disco_original_alta_e_critica_restaura() {
        assert!(prioridade_disco_valida(3));
        assert!(prioridade_disco_valida(4));
        assert!(!prioridade_disco_valida(5));
        assert!(!prioridade_disco_valida(-1));
    }

    #[test]
    fn foto_truncada_nao_e_valida() {
        assert!(foto_processos_completa(true, Some(18), 120));
        assert!(!foto_processos_completa(true, Some(5), 120), "erro no meio");
        assert!(!foto_processos_completa(false, Some(18), 0));
        assert!(!foto_processos_completa(true, None, 120));
    }

    #[test]
    fn servico_e_pid_mais_criacao() {
        let cache: std::collections::HashSet<(u32, u64)> = [(42, 100)].into_iter().collect();
        assert_eq!(servico_confere(&cache, 42, Some(100)), Some(true));
        assert_eq!(servico_confere(&cache, 42, Some(200)), Some(false), "pid reusado");
        assert_eq!(servico_confere(&cache, 42, None), None, "sem criacao nao confirma");
        assert_eq!(servico_confere(&cache, 7, None), Some(false));
    }

    #[test]
    fn buffer_de_servicos_cresce_com_teto() {
        assert_eq!(proximo_buffer_servicos(8192, 4096), Some(16384));
        assert_eq!(proximo_buffer_servicos(0, 4096), Some(8192));
        assert_eq!(proximo_buffer_servicos(u32::MAX, 4096), None);
    }

    #[test]
    fn nome_do_job_muda_por_encarnacao() {
        assert_ne!(
            nome_job_cpu_unico(1234, 0, 111),
            nome_job_cpu_unico(1234, 0, 222),
            "pid reusado nao reabre job velho"
        );
    }

    #[test]
    fn manifesto_e_editora_deduplicam_e_invalidam() {
        assert_eq!(
            chave_caminho(r"C:\Jogos\EA\__Installer\installerdata.xml"),
            chave_caminho("c:/jogos/ea/__installer/installerdata.xml")
        );
        assert_ne!(
            chave_editora(r"C:\app.exe", 10, 1),
            chave_editora(r"C:\app.exe", 10, 2),
            "arquivo trocado"
        );
        assert!(cache_editora_cabe(255, 256));
        assert!(!cache_editora_cabe(256, 256));
    }

    #[test]
    fn log_e_ram_tem_teto_e_assinatura() {
        assert!(log_deve_rotacionar(1024, 1024));
        assert!(!log_deve_rotacionar(10, 1024));
        assert_eq!(assinatura_ram(8.04, 16.0, 7.96, 50), assinatura_ram(8.01, 16.0, 7.99, 50));
        assert_ne!(assinatura_ram(8.1, 16.0, 7.9, 50), assinatura_ram(8.2, 16.0, 7.8, 50));
    }

    #[test]
    fn viewport_descarta_fora_e_abas_cabem() {
        assert!(retangulo_visivel((0, 90, 10, 110), (0, 0, 100, 100)));
        assert!(!retangulo_visivel((0, 100, 10, 120), (0, 0, 100, 100)));
        let larguras = larguras_cabendo(&[100, 100, 100], 200, 2);
        assert!(larguras.iter().sum::<i32>() + 4 <= 200);
        assert_eq!(larguras_cabendo(&[50, 50], 200, 2), vec![50, 50]);
    }

    #[test]
    fn topo_foco_e_cartao_tem_teto() {
        assert_eq!(altura_topo_foco_visivel(300, 400, 80), 300);
        assert_eq!(altura_topo_foco_visivel(300, 200, 80), 120, "lista guarda minimo");
        assert_eq!(altura_cartao_limitada(500, 300, 12), 288);
        assert_eq!(faixa_rolavel_dialogo(400, 18, 38, 20), 306);
        assert_eq!(altura_erro_limitada(200, 16, 3), 48);
        assert_eq!(largura_botao_limitada(500, 300), 300);
    }

    #[test]
    fn utf16_e_nome_de_arquivo_sem_partir_emoji() {
        assert_eq!(unidades_utf16("a😀"), 3);
        assert_eq!(truncar_nome_arquivo("ab😀cd", 4), "ab");
        assert_eq!(truncar_nome_arquivo("abc", 1024), "abc");
    }
}
