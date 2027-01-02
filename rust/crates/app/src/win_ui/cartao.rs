//! Cartão dentro da janela (assistente inicial ou pergunta do atalho):
//! sobre as abas, encostado embaixo, com respiro dos lados, borda azul e
//! aplicativo visível ao redor — um cartão por vez, como no Python.

use super::desenhar::EstadoDesenho;
use super::*;

/// Largura útil do cartão: 90% da janela (relwidth=0.9), 18 px de respiro.
pub(crate) fn desenhar_cartao(
    tela: &mut Tela,
    escala: f32,
    largura: i32,
    altura: i32,
    cartao: &Cartao,
    estado: &EstadoDesenho,
    ret_out: &mut Option<RECT>,
    botoes_out: &mut Vec<(Id, RECT)>,
) {
    let respiro = px(escala, 18);
    let largura_cartao = ((largura as f32 * 0.9) as i32).max(px(escala, 300)).min(largura - px(escala, 16));
    let x = (largura - largura_cartao) / 2;
    let largura_texto = largura_cartao - respiro * 2;

    // Conteúdo conforme o cartão.
    let (saudacao, passo, pontos, titulo, texto, botoes): (String, String, String, String, String, Vec<(Id, &str, EstiloBotao)>) = match cartao {
        Cartao::Assistente { itens, indice } => {
            let Some(etapa) = itens.get(*indice) else {
                return;
            };
            let (posicao, total) = posicao_na_aba_assistente(itens, *indice);
            let mut abas_da_volta: Vec<&str> = Vec::new();
            for item in itens {
                if !abas_da_volta.contains(&item.aba) {
                    abas_da_volta.push(item.aba);
                }
            }
            let atual = abas_da_volta.iter().position(|a| *a == etapa.aba).unwrap_or(0);
            let mut pontos = String::new();
            for i in 0..abas_da_volta.len() {
                pontos.push_str(if i <= atual { "● " } else { "○ " });
            }
            (
                if itens.first().map(|e| e.chave == "bem_vindo").unwrap_or(false) {
                    "Que bom te ver por aqui!".to_string()
                } else {
                    "Olha o que chegou de novo!".to_string()
                },
                format!("Aba {} · item {} de {} nesta aba", etapa.aba, posicao, total),
                pontos,
                etapa.titulo.to_string(),
                etapa.texto.to_string(),
                vec![
                    (Id::CartaoPularTudo, "Pular assistente", EstiloBotao::Secundario),
                    (Id::CartaoPularEtapa, "Pular esta aba", EstiloBotao::Secundario),
                    (Id::CartaoContinuar, if *indice == itens.len() - 1 { "Concluir" } else { "Continuar" }, EstiloBotao::Primario),
                ],
            )
        }
        Cartao::Atalho => (
            "Atalho na Área de Trabalho".to_string(),
            String::new(),
            String::new(),
            String::new(),
            "Criar um atalho do Modo Foco na Área de Trabalho?".to_string(),
            vec![
                (Id::CartaoSim, "Criar atalho", EstiloBotao::Primario),
                (Id::CartaoNao, "Agora não", EstiloBotao::Secundario),
                (Id::CartaoNunca, "Não perguntar novamente", EstiloBotao::Secundario),
            ],
        ),
    };

    // Botões medidos antes: em largura mínima quebram em
    // fileiras em vez de sobrepor (esquerda x direita).
    let larguras_botoes: Vec<i32> = botoes
        .iter()
        .map(|(_, texto, estilo)| {
            largura_botao_estilo(tela, escala, texto, *estilo).min(largura_texto.max(1))
        })
        .collect();
    let fileiras = modo_foco_win::puro_ui::quebrar_fileira(
        &larguras_botoes,
        largura_texto,
        px(escala, 6),
    );
    let altura_botoes = fileiras.len() as i32 * px(escala, BOTAO_ALTURA)
        + (fileiras.len().saturating_sub(1) as i32) * px(escala, 6);

    // Altura medida com a fonte real, com teto: cartão nunca
    // empurra o título/cabeçalho para fora; o texto encolhe
    // (recortado) e os botões ficam sempre visíveis.
    let linha_pequena = tela.altura_linha(Fonte::NoveNegrito).max(tela.altura_linha(Fonte::Nove));
    let mut altura_fixa = px(escala, 12) + linha_pequena + px(escala, 4);
    if !titulo.is_empty() {
        altura_fixa += tela.altura_linha(Fonte::Titulo) + px(escala, 4);
    }
    altura_fixa += px(escala, 3) + px(escala, 8) + altura_botoes + px(escala, 14);
    let altura_texto_natural = if titulo.is_empty() {
        tela.altura_quebra(Fonte::Doze, &texto, largura_texto)
    } else {
        tela.altura_quebra(Fonte::Dez, &texto, largura_texto)
    };
    let teto = modo_foco_win::puro_ui::altura_cartao_limitada(
        altura_fixa + altura_texto_natural,
        altura - px(escala, 6),
        px(escala, 68 + 34),
    );
    let altura_texto = altura_texto_natural.min((teto - altura_fixa).max(0));
    let altura_cartao = altura_fixa + altura_texto;
    let fundo = retangulo(x, altura - altura_cartao - px(escala, 6), largura_cartao, altura_cartao);
    desenhar_item_fundo(tela, escala, fundo);
    let mut y = fundo.top + px(escala, 12);
    // Saudação + pontos + passo, cada um preso ao seu pedaço.
    let w_passo = if passo.is_empty() {
        0
    } else {
        tela.medir(Fonte::Nove, &passo).cx.min(largura_texto / 2)
    };
    let r_saudacao = RECT {
        left: fundo.left + respiro,
        top: y,
        right: fundo.right - respiro - if w_passo > 0 { w_passo + px(escala, 8) } else { 0 },
        bottom: y + linha_pequena,
    };
    tela.texto_limitado(Fonte::NoveNegrito, &saudacao, r_saudacao, COR_AZUL_CLARO, false);
    if !passo.is_empty() {
        tela.texto_limitado(
            Fonte::Nove,
            &passo,
            RECT {
                left: fundo.right - respiro - w_passo,
                top: y,
                right: fundo.right - respiro,
                bottom: y + linha_pequena,
            },
            COR_TEXTO_APAGADO,
            false,
        );
    } else if !pontos.is_empty() {
        let w_saudacao = tela.medir(Fonte::NoveNegrito, &saudacao).cx;
        tela.texto_limitado(
            Fonte::Nove,
            &pontos,
            RECT {
                left: fundo.left + respiro + w_saudacao + px(escala, 12),
                top: y,
                right: fundo.right - respiro,
                bottom: y + linha_pequena,
            },
            COR_AZUL_CLARO,
            false,
        );
    }
    y += linha_pequena + px(escala, 4);
    if !titulo.is_empty() {
        let altura_titulo = tela.altura_linha(Fonte::Titulo);
        tela.texto_limitado(
            Fonte::Titulo,
            &titulo,
            RECT {
                left: fundo.left + respiro,
                top: y,
                right: fundo.right - respiro,
                bottom: y + altura_titulo,
            },
            COR_TEXTO,
            false,
        );
        y += altura_titulo + px(escala, 4);
    }
    if altura_texto > 0 {
        let fonte_texto = if titulo.is_empty() { Fonte::Doze } else { Fonte::Dez };
        let cor_texto = if titulo.is_empty() { COR_TEXTO } else { COR_TEXTO_2 };
        tela.recortar(retangulo(fundo.left + respiro, y, largura_texto, altura_texto));
        tela.texto_quebra(
            fonte_texto,
            &texto,
            retangulo(fundo.left + respiro, y, largura_texto, altura_texto_natural),
            cor_texto,
        );
        unsafe {
            windows::Win32::Graphics::Gdi::SelectClipRgn(tela.hdc, None);
        }
        tela.fonte_atual = None;
    }
    y += altura_texto + px(escala, 3) + px(escala, 8);
    botoes_out.clear();
    for (linha, fileira) in fileiras.iter().enumerate() {
        let y_botao = y + linha as i32 * (px(escala, BOTAO_ALTURA) + px(escala, 6));
        let mut x_esq = fundo.left + respiro;
        for &i in fileira {
            let (id, texto, estilo) = &botoes[i];
            let w = larguras_botoes[i];
            // Último da última fileira encosta à direita se couber
            // sem encostar nos vizinhos da fileira.
            let ultimo_geral = i == botoes.len() - 1;
            let r = if ultimo_geral && fileira.len() > 1 {
                let direita = fundo.right - respiro - w;
                if direita >= x_esq {
                    retangulo(direita, y_botao, w, px(escala, BOTAO_ALTURA))
                } else {
                    retangulo(x_esq, y_botao, w, px(escala, BOTAO_ALTURA))
                }
            } else {
                retangulo(x_esq, y_botao, w, px(escala, BOTAO_ALTURA))
            };
            x_esq = r.right + px(escala, 6);
            desenhar_botao(tela, escala, r, texto, *estilo, estado.de(id, true));
            botoes_out.push((id.clone(), r));
        }
    }
    *ret_out = Some(fundo);
}

fn desenhar_item_fundo(tela: &mut Tela, escala: f32, r: RECT) {
    desenhar_item_fundo_interno(tela, escala, r);
}

fn desenhar_item_fundo_interno(tela: &mut Tela, escala: f32, r: RECT) {
    tela.arredondado(r, COR_SUPERFICIE, px(escala, RAIO));
    // Borda azul de 2 px, como o highlightthickness=2 do Python.
    tela.contorno(r, COR_AZUL_CLARO, px(escala, RAIO));
    tela.contorno(
        RECT {
            left: r.left + 1,
            top: r.top + 1,
            right: r.right - 1,
            bottom: r.bottom - 1,
        },
        COR_AZUL_CLARO,
        px(escala, RAIO),
    );
}
