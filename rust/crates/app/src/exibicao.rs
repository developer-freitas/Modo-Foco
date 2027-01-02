//! Textos de exibição que a janela Win32 usa, iguais aos do Python
//! v1.14.0.43, separados da interface para poderem ser testados em
//! qualquer sistema (sem Win32). Nenhuma regra de produto mora aqui:
//! só formato e a geometria/teclado puros da janela (foco de diálogo,
//! rolagem, popup), para a revisão de tela ter teste fora do Windows.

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

/// "18,1 MB": uma casa decimal com vírgula, igual à coluna
/// Memória do Gerenciador de Tarefas (etapa 20). Arredondar para
/// inteiro mostrava 18 MB onde o Gerenciador mostra 18,1 MB.
pub fn mb(valor: f64) -> String {
    format!("{} MB", formatar_numero(valor.max(0.0), 1))
}

/// Quanto o limite representa nesta máquina. Etapa 20: a
/// porcentagem é da CPU inteira, igual à coluna CPU do
/// Gerenciador de Tarefas, e a equivalência é em processadores
/// lógicos (threads), que é o denominador dessa coluna: 12,5%
/// em 16 threads são 2 threads, não "1 núcleo" físico.
pub fn texto_teto_percent(percent: f64, fisicos: u32, logicos: u32) -> String {
    let percent = clamp_percent(percent, None);
    let percent_txt = formatar_numero(percent, 1);
    let _ = fisicos;
    if logicos > 0 {
        let threads = percent_para_nucleos(percent, logicos);
        let threads_txt = formatar_nucleos(threads);
        let unidade = if (threads - 1.0).abs() < 0.001 {
            "processador lógico"
        } else {
            "processadores lógicos"
        };
        format!("Isso é {percent_txt}% da CPU inteira, mais ou menos {threads_txt} {unidade}.")
    } else {
        format!("Isso é {percent_txt}% da CPU inteira.")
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
/// `nome  -  editora  -  N MB  (k partes abertas)`; WebView2 diz
/// junto de quem fecha. Janela/segundo plano não entra: não muda
/// a decisão de marcar.
pub fn rotulo_foco(nome: &str, editora: &str, memoria_mb: f64, webview: bool, orfa: bool, _janela: bool, partes: usize) -> String {
    let tipo = if webview {
        if orfa {
            "  -  sem aplicativo principal aberto, fecha sozinho"
        } else {
            "  -  ajudante: fica aberto junto (clique para marcar também)"
        }
    } else {
        ""
    };
    let editora_txt = if editora.is_empty() { String::new() } else { format!("  -  {editora}") };
    let partes_txt = if partes == 1 {
        "1 parte aberta".to_string()
    } else {
        format!("{partes} partes abertas")
    };
    format!("{nome}{editora_txt}  -  {}{tipo}  ({partes_txt})", mb(memoria_mb))
}

/// Rodapé da lista: quantos estão na lista, soma de todos eles e
/// o que ativar libera (parte do total, nunca maior que ele).
pub fn texto_status(quantidade: usize, total_mb: f64, livre_mb: f64, _oculto_mb: f64) -> String {
    // Decisao do dono (29/12): nao esfregar na cara do usuario a memoria
    // da parte do Edge que o Windows usa e ninguem pode fechar. A
    // protecao continua; o anuncio, nao.
    let livre_mb = livre_mb.min(total_mb).max(0.0);
    if quantidade == 1 {
        format!("1 aplicativo na lista  -  {}  -  ativar libera ~{}", mb(total_mb), mb(livre_mb))
    } else {
        format!("{quantidade} aplicativos na lista  -  {} somados  -  ativar libera ~{}", mb(total_mb), mb(livre_mb))
    }
}

/// Janela: abertura e mínimo. O mínimo nunca passa da abertura
/// (antes era 740 de mínimo para 720 de abertura: a janela nascia
/// menor que o próprio mínimo e saltava ao primeiro arrasto).
pub const JANELA_LARGURA: i32 = 640;
pub const JANELA_ALTURA: i32 = 720;
pub const JANELA_LARGURA_MINIMA: i32 = 600;
pub const JANELA_ALTURA_MINIMA: i32 = 640;

/// Foco inicial de um diálogo, na ordem de foco (campos, caixinhas e
/// combos na ordem das linhas, depois os botões). Caixinha
/// obrigatória primeiro; senão o campo de texto (digitar é a tarefa);
/// senão o botão de cancelar. Nunca o botão principal/destrutivo:
/// Enter logo ao abrir cancela ou marca a caixinha, não exclui.
/// `obrigatoria`/`campo` são posições na ordem de foco;
/// `cancelar`/`padrao` são índices de botão e `n_antes_botoes` é
/// quantos itens focáveis vêm antes dos botões.
pub fn foco_inicial_dialogo(
    obrigatoria: Option<usize>,
    campo: Option<usize>,
    cancelar: Option<usize>,
    padrao: usize,
    n_antes_botoes: usize,
) -> usize {
    if let Some(posicao) = obrigatoria {
        return posicao;
    }
    if let Some(posicao) = campo {
        return posicao;
    }
    if let Some(botao) = cancelar {
        return n_antes_botoes + botao;
    }
    n_antes_botoes + padrao
}

/// Esc/X de diálogo: o botão de cancelar, ou `None` para fechar sem
/// escolha nenhuma. Sem botão de cancelar, Esc nunca vira o botão
/// principal (era assim que Esc em "Novo perfil" criava o perfil).
pub fn botao_esc_dialogo(cancelar: Option<usize>) -> Option<usize> {
    cancelar
}

/// Altura do diálogo com teto na área útil do monitor (sem a barra
/// de tarefas), com margem dos dois lados. Diálogo maior que a tela
/// rola por dentro; caixinhas e botões ficam sempre visíveis.
pub fn altura_dialogo_limitada(desejada: i32, area_util: i32, margem: i32) -> i32 {
    let teto = (area_util - margem * 2).max(1);
    desejada.clamp(1, teto)
}

/// Posição (x ou y) presa dentro da área útil: o diálogo/popup
/// inteiro fica na tela, mesmo com o dono encostado na borda.
pub fn posicao_na_area_util(posicao: i32, tamanho: i32, area_inicio: i32, area_tamanho: i32) -> i32 {
    let maximo = area_inicio + (area_tamanho - tamanho).max(0);
    posicao.clamp(area_inicio, maximo)
}

/// Quanto dá para rolar: conteúdo menos o que cabe na tela.
pub fn rolagem_maxima(altura_conteudo: i32, altura_visivel: i32) -> i32 {
    (altura_conteudo - altura_visivel).max(0)
}

/// Deslocamento de rolagem preso entre 0 e o máximo.
pub fn limitar_rolagem(deslocamento: i32, altura_conteudo: i32, altura_visivel: i32) -> i32 {
    deslocamento.clamp(0, rolagem_maxima(altura_conteudo, altura_visivel))
}

/// Novo deslocamento ao arrastar o polegar da barra: só o quanto o
/// mouse andou desde o clique, na proporção conteúdo/trilho. Usar a
/// posição absoluta do mouse fazia a lista pular ao pegar o polegar
/// fora do centro dele.
pub fn offset_arrastar_rolagem(
    offset_inicio: i32,
    andou_mouse: i32,
    faixa_conteudo: i32,
    trilho_livre: i32,
    maximo: i32,
) -> i32 {
    if trilho_livre <= 0 || maximo <= 0 {
        return 0;
    }
    let delta = (andou_mouse as i64 * faixa_conteudo.max(0) as i64 / trilho_livre as i64) as i32;
    (offset_inicio + delta).clamp(0, maximo)
}

/// Roda do mouse de alta resolução manda frações de passo (delta
/// menor que 120): acumula o resto em vez de descartar, senão a
/// lista nunca rola nesses mouses. Devolve (passos, resto novo).
pub fn acumular_roda(resto: i32, delta: i32) -> (i32, i32) {
    let total = resto + delta;
    (total / 120, total % 120)
}

/// Deslocamento para o item focado aparecer inteiro na região
/// (Tab rola até o foco). Já visível: não mexe.
pub fn offset_para_mostrar(
    offset_atual: i32,
    item_topo: i32,
    item_base: i32,
    altura_visivel: i32,
    maximo: i32,
) -> i32 {
    let mut offset = offset_atual;
    if item_topo < offset {
        offset = item_topo;
    } else if item_base > offset + altura_visivel {
        offset = item_base - altura_visivel;
    }
    offset.clamp(0, maximo.max(0))
}

/// Interseção de dois retângulos (esquerda, topo, direita, base):
/// a caixa de texto nativa só ocupa a parte visível da região, sem
/// vazar sobre o cabeçalho nem roubar o clique dele.
pub fn intersecao_retangulos(
    a: (i32, i32, i32, i32),
    b: (i32, i32, i32, i32),
) -> Option<(i32, i32, i32, i32)> {
    let r = (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
    (r.2 > r.0 && r.3 > r.1).then_some(r)
}

/// Onde o popup do combo abre e quantas opções cabem: abaixo do
/// combo se couber, acima se couber, senão no lado com mais espaço
/// encolhendo a lista. Sempre dentro da área útil do monitor.
/// Devolve (x, y, opções visíveis).
#[allow(clippy::too_many_arguments)]
pub fn posicao_popup_combo(
    combo: (i32, i32, i32, i32),
    largura_popup: i32,
    altura_opcao: i32,
    respiro: i32,
    total_opcoes: usize,
    area: (i32, i32, i32, i32),
) -> (i32, i32, usize) {
    let altura_para = |visiveis: usize| visiveis as i32 * altura_opcao + respiro;
    let desejadas = total_opcoes.min(10).max(1);
    let espaco_abaixo = area.3 - combo.3;
    let espaco_acima = combo.1 - area.1;
    let (y, visiveis) = if altura_para(desejadas) <= espaco_abaixo {
        (combo.3, desejadas)
    } else if altura_para(desejadas) <= espaco_acima {
        (combo.1 - altura_para(desejadas), desejadas)
    } else if espaco_abaixo >= espaco_acima {
        let cabem = (((espaco_abaixo - respiro) / altura_opcao.max(1)).max(1) as usize)
            .min(desejadas);
        (combo.3, cabem)
    } else {
        let cabem = (((espaco_acima - respiro) / altura_opcao.max(1)).max(1) as usize)
            .min(desejadas);
        (combo.1 - altura_para(cabem), cabem)
    };
    let x = posicao_na_area_util(combo.0, largura_popup, area.0, area.2 - area.0);
    let y = posicao_na_area_util(y, altura_para(visiveis), area.1, area.3 - area.1);
    (x, y, visiveis)
}

/// Rolagem do popup para a opção ficar visível (a selecionada ao
/// abrir, a destacada ao andar com as setas). Sem isso a seleção
/// podia nascer fora da parte visível da lista.
pub fn rolagem_para_mostrar(
    indice: usize,
    rolagem_atual: usize,
    visiveis: usize,
    total: usize,
) -> usize {
    if visiveis == 0 || total == 0 {
        return 0;
    }
    let maximo = total.saturating_sub(visiveis);
    let mut rolagem = rolagem_atual.min(maximo);
    if indice < rolagem {
        rolagem = indice;
    } else if indice >= rolagem + visiveis {
        rolagem = indice + 1 - visiveis;
    }
    rolagem.min(maximo)
}

/// Assinatura fina dos números de RAM da lista: uma casa decimal,
/// a mesma precisão que a tela mostra. A faixa de 50 MB de antes
/// deixava o número até cerca de 49 MB defasado do Gerenciador.
pub fn assinatura_ram_fina(valores_mb: &[f64]) -> String {
    valores_mb
        .iter()
        .map(|v| format!("{}", (v.max(0.0) * 10.0).round() as i64))
        .collect::<Vec<_>>()
        .join(",")
}

/// Com o cartão do assistente/atalho aberto, o mouse só vale nos
/// botões do cartão: clicar atrás dele não aciona a página (o
/// teclado já ficava preso no cartão; o mouse, não).
pub fn clique_permitido_com_cartao(tem_cartao: bool, eh_botao_do_cartao: bool) -> bool {
    !tem_cartao || eh_botao_do_cartao
}

/// Nome acessível curto de um controle desenhado, para dica e para
/// quem lê a tela: tipo + rótulo visível (+ estado da caixinha).
pub fn nome_acessivel_controle(tipo: &str, rotulo: &str, marcado: Option<bool>) -> String {
    let rotulo = rotulo.trim();
    match (tipo, marcado) {
        ("caixinha", Some(true)) => format!("Caixinha {rotulo}, marcada"),
        ("caixinha", Some(false)) => format!("Caixinha {rotulo}, desmarcada"),
        ("caixinha", None) => format!("Caixinha {rotulo}"),
        ("botao", _) => format!("Botão {rotulo}"),
        ("combo", _) => format!("Lista de escolha {rotulo}"),
        ("aba", _) => format!("Aba {rotulo}"),
        ("link", _) => format!("Link {rotulo}"),
        _ => rotulo.to_string(),
    }
}

/// Teto de leitura da área de transferência, em caracteres: colar
/// texto maior que isso não cola nada (nem truncado em silêncio).
pub const COLAGEM_MAX_CARACTERES: usize = 16_384;

/// Quantos caracteres UTF-16 ler da área de transferência, sem
/// passar do tamanho real do bloco nem do teto. `None` = não colar
/// (bloco menor que um caractere, ou texto acima do teto sem fim
/// dentro dele). `fim` é a posição do zero final, se achado dentro
/// do bloco.
pub fn caracteres_colagem(tamanho_bytes: usize, fim: Option<usize>) -> Option<usize> {
    let cabem = tamanho_bytes / 2;
    match fim {
        Some(n) if n <= cabem && n <= COLAGEM_MAX_CARACTERES => Some(n),
        Some(_) => None,
        // Sem zero final dentro do bloco: só aceita se o bloco
        // inteiro couber no teto (texto sem terminador).
        None if cabem <= COLAGEM_MAX_CARACTERES => Some(cabem),
        None => None,
    }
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
        assert_eq!(mb(18.1), "18,1 MB");
        assert_eq!(mb(1234.6), "1234,6 MB");
    }

    #[test]
    fn teto_em_percentual_da_cpu_inteira() {
        // 12,5% em 16 threads = 2 processadores lógicos, na mesma
        // escala da coluna CPU do Gerenciador de Tarefas.
        assert_eq!(
            texto_teto_percent(12.5, 8, 16),
            "Isso é 12,5% da CPU inteira, mais ou menos 2 processadores lógicos."
        );
        // 2,5% (40% de um núcleo em 16 threads) = 0,4 thread.
        assert!(texto_teto_percent(2.5, 8, 16).contains("0,4 processadores lógicos"));
        assert!(texto_teto_percent(6.25, 8, 16).contains("mais ou menos 1 processador lógico."));
        assert!(texto_teto_percent(6.2, 0, 0).starts_with("Isso é 6,2% da CPU inteira"));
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
            "Discord  -  Discord Inc.  -  512,4 MB  (3 partes abertas)"
        );
        assert_eq!(
            rotulo_foco("WebView2 do Muse", "", 10.0, true, false, false, 1),
            "WebView2 do Muse  -  10,0 MB  -  ajudante: fica aberto junto (clique para marcar também)  (1 parte aberta)"
        );
        assert!(rotulo_foco("X", "", 0.0, true, true, false, 1).contains("sem aplicativo principal aberto, fecha sozinho"));
        assert_eq!(rotulo_foco("X", "", 0.0, false, false, false, 1), "X  -  0,0 MB  (1 parte aberta)");
    }

    #[test]
    fn rodape_da_lista() {
        assert_eq!(texto_status(3, 1500.0, 800.0, 0.0), "3 aplicativos na lista  -  1500,0 MB somados  -  ativar libera ~800,0 MB");
        // Livre nunca passa do total exibido.
        assert!(texto_status(2, 500.0, 900.0, 0.0).contains("ativar libera ~500,0 MB"));
        assert!(!texto_status(1, 1.0, 1.0, 1400.0).contains("Edge"));
    }

    #[test]
    fn nomes_amigaveis_dos_dados() {
        assert_eq!(nome_dado_amigavel("prioridades.json"), "perfis de prioridade");
        assert_eq!(nome_dado_amigavel("ouvido.txt"), "ouvido.txt");
    }

    #[test]
    fn minimo_da_janela_nao_passa_da_abertura() {
        assert!(JANELA_LARGURA_MINIMA <= JANELA_LARGURA);
        assert!(JANELA_ALTURA_MINIMA <= JANELA_ALTURA);
    }

    #[test]
    fn enter_no_dialogo_destrutivo_cancela() {
        // Excluir perfil: sem campo/caixinha, botões [Excluir, Cancelar],
        // padrão Cancelar. Foco inicial é o Cancelar (posição 1).
        assert_eq!(foco_inicial_dialogo(None, None, Some(1), 1, 0), 1);
        // Mesmo se o padrão fosse o destrutivo, o foco nasce no cancelar.
        assert_eq!(foco_inicial_dialogo(None, None, Some(1), 0, 0), 1);
        // Confirmação de ativação: caixinha obrigatória na posição 0
        // ganha do cancelar; Enter nela só marca.
        assert_eq!(foco_inicial_dialogo(Some(0), None, Some(1), 0, 1), 0);
        // Sem caixinha obrigatória, foco no Cancelar, não no Ativar.
        assert_eq!(foco_inicial_dialogo(None, None, Some(1), 0, 0), 1);
        // Pedir nome: foco no campo (posição 0), botões depois.
        assert_eq!(foco_inicial_dialogo(None, Some(0), Some(1), 0, 1), 0);
    }

    #[test]
    fn esc_sem_cancelar_fecha_sem_escolha() {
        assert_eq!(botao_esc_dialogo(Some(1)), Some(1));
        assert_eq!(botao_esc_dialogo(None), None);
    }

    #[test]
    fn dialogo_maior_que_a_tela_tem_teto_e_rola() {
        // 78 linhas, cerca de 1.500 px, numa área útil de 700 px.
        assert_eq!(altura_dialogo_limitada(1500, 700, 16), 668);
        assert_eq!(altura_dialogo_limitada(300, 700, 16), 300);
        assert_eq!(rolagem_maxima(1500, 500), 1000);
        assert_eq!(limitar_rolagem(2000, 1500, 500), 1000);
        assert_eq!(limitar_rolagem(-5, 1500, 500), 0);
        assert_eq!(limitar_rolagem(10, 300, 500), 0);
        // Posição presa na área útil dos dois lados.
        assert_eq!(posicao_na_area_util(-50, 400, 0, 800), 0);
        assert_eq!(posicao_na_area_util(700, 400, 0, 800), 400);
        assert_eq!(posicao_na_area_util(100, 400, 0, 800), 100);
    }

    #[test]
    fn arrastar_polegar_nao_pula_e_roda_fina_acumula() {
        // Pegou o polegar e andou 10 px: anda só o proporcional,
        // sem saltar para onde o mouse está.
        assert_eq!(offset_arrastar_rolagem(100, 10, 1000, 500, 1000), 120);
        assert_eq!(offset_arrastar_rolagem(100, 0, 1000, 500, 1000), 100);
        assert_eq!(offset_arrastar_rolagem(0, -10, 1000, 500, 1000), 0);
        // Roda de alta resolução: 4 frações de 30 viram um passo.
        let (mut resto, mut passos) = (0, 0);
        for _ in 0..4 {
            let (p, r) = acumular_roda(resto, 30);
            passos += p;
            resto = r;
        }
        assert_eq!((passos, resto), (1, 0));
        assert_eq!(acumular_roda(0, -120), (-1, 0));
        assert_eq!(acumular_roda(60, -30), (0, 30));
    }

    #[test]
    fn tab_rola_ate_o_foco() {
        // Item abaixo da parte visível: rola até a base dele.
        assert_eq!(offset_para_mostrar(0, 600, 640, 500, 1000), 140);
        // Item acima: rola até o topo dele.
        assert_eq!(offset_para_mostrar(300, 100, 140, 500, 1000), 100);
        // Já visível: não mexe.
        assert_eq!(offset_para_mostrar(100, 200, 240, 500, 1000), 100);
        // Preso no máximo.
        assert_eq!(offset_para_mostrar(0, 1900, 1940, 500, 1000), 1000);
    }

    #[test]
    fn campo_rolado_fica_dentro_da_regiao() {
        // Campo de y=90..120, região visível de y=110..600: só a
        // parte de 110..120 aparece, nada sobre o cabeçalho.
        assert_eq!(
            intersecao_retangulos((10, 90, 200, 120), (0, 110, 640, 600)),
            Some((10, 110, 200, 120))
        );
        assert_eq!(intersecao_retangulos((10, 10, 200, 40), (0, 110, 640, 600)), None);
    }

    #[test]
    fn popup_do_combo_fica_na_tela_com_selecao_visivel() {
        let area = (0, 0, 1280, 700);
        // Combo perto da base: popup abre acima.
        let (x, y, visiveis) = posicao_popup_combo((100, 640, 300, 670), 220, 30, 8, 12, area);
        assert_eq!((x, visiveis), (100, 10));
        assert_eq!(y, 640 - 308);
        // Combo encostado na direita: x preso na área útil.
        let (x, _, _) = posicao_popup_combo((1200, 100, 1280, 130), 300, 30, 8, 3, area);
        assert_eq!(x, 980);
        // Sem espaço dos dois lados: encolhe no lado maior.
        let (_, y, visiveis) =
            posicao_popup_combo((100, 285, 300, 315), 220, 30, 8, 20, (0, 0, 1280, 600));
        assert!(visiveis < 10 && y >= 315 && y + visiveis as i32 * 30 + 8 <= 600);
        // Seleção no fim da lista nasce visível.
        assert_eq!(rolagem_para_mostrar(11, 0, 10, 12), 2);
        assert_eq!(rolagem_para_mostrar(0, 2, 10, 12), 0);
        assert_eq!(rolagem_para_mostrar(5, 2, 10, 12), 2);
    }

    #[test]
    fn assinatura_de_ram_na_precisao_da_tela() {
        // 100,0 e 149,0 caíam na mesma faixa de 50 MB; agora diferem.
        assert_ne!(assinatura_ram_fina(&[100.0]), assinatura_ram_fina(&[149.0]));
        assert_ne!(assinatura_ram_fina(&[18.1]), assinatura_ram_fina(&[18.2]));
        assert_eq!(assinatura_ram_fina(&[18.14]), assinatura_ram_fina(&[18.1]));
    }

    #[test]
    fn cartao_bloqueia_o_mouse_atras() {
        assert!(clique_permitido_com_cartao(false, false));
        assert!(clique_permitido_com_cartao(true, true));
        assert!(!clique_permitido_com_cartao(true, false));
    }

    #[test]
    fn nome_acessivel_curto_e_com_estado() {
        assert_eq!(
            nome_acessivel_controle("caixinha", "Fechar o Discord", Some(true)),
            "Caixinha Fechar o Discord, marcada"
        );
        assert_eq!(nome_acessivel_controle("botao", "Ativar foco", None), "Botão Ativar foco");
        assert_eq!(
            nome_acessivel_controle("combo", "Perfil de foco", None),
            "Lista de escolha Perfil de foco"
        );
    }

    #[test]
    fn colagem_tem_teto_e_nao_le_fora_do_bloco() {
        assert_eq!(caracteres_colagem(10, Some(4)), Some(4));
        // Zero final além do bloco: não lê.
        assert_eq!(caracteres_colagem(10, Some(50)), None);
        // Acima do teto: não cola truncado.
        assert_eq!(caracteres_colagem(80_000, Some(30_000)), None);
        assert_eq!(caracteres_colagem(80_000, None), None);
        assert_eq!(caracteres_colagem(10, None), Some(5));
        assert_eq!(caracteres_colagem(0, None), Some(0));
    }
}
