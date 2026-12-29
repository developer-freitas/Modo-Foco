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
                    (Id::CartaoPularEtapa, "Pular etapa", EstiloBotao::Secundario),
                    (Id::CartaoContinuar, if *indice == itens.len() - 1 { "Concluir" } else { "Continuar" }, EstiloBotao::Primario),
                ],
            )
        }
        Cartao::Atalho => (
            "Um atalho para abrir rapidinho?".to_string(),
            String::new(),
            String::new(),
            String::new(),
            "Quer criar um atalho do Modo Foco na Área de Trabalho?".to_string(),
            vec![
                (Id::CartaoSim, "Sim", EstiloBotao::Primario),
                (Id::CartaoNao, "Não", EstiloBotao::Secundario),
                (Id::CartaoNunca, "Não perguntar novamente", EstiloBotao::Secundario),
            ],
        ),
    };

    // Altura medida com a fonte real.
    let linha_pequena = tela.altura_linha(Fonte::NoveNegrito).max(tela.altura_linha(Fonte::Nove));
    let mut altura_conteudo = px(escala, 12) + linha_pequena + px(escala, 4);
    if !pontos.is_empty() {
        // (pontos e passo ficam na linha da saudação)
    }
    if !titulo.is_empty() {
        altura_conteudo += tela.altura_linha(Fonte::Titulo) + px(escala, 4);
    }
    let altura_texto = if titulo.is_empty() {
        tela.altura_quebra(Fonte::Doze, &texto, largura_texto)
    } else {
        tela.altura_quebra(Fonte::Dez, &texto, largura_texto)
    };
    altura_conteudo += altura_texto + px(escala, 3) + px(escala, 8) + px(escala, BOTAO_ALTURA) + px(escala, 14);
    let altura_cartao = altura_conteudo;
    let fundo = retangulo(x, altura - altura_cartao - px(escala, 6), largura_cartao, altura_cartao);
    desenhar_item_fundo(tela, escala, fundo);
    let mut y = fundo.top + px(escala, 12);
    // Saudação + pontos + passo.
    let w_saudacao = tela.texto(Fonte::NoveNegrito, &saudacao, fundo.left + respiro, y, COR_AZUL_CLARO);
    if !pontos.is_empty() {
        tela.texto(Fonte::Nove, &pontos, fundo.left + respiro + w_saudacao + px(escala, 12), y + 1, COR_AZUL_CLARO);
    }
    if !passo.is_empty() {
        let w = tela.medir(Fonte::Nove, &passo).cx;
        tela.texto(Fonte::Nove, &passo, fundo.right - respiro - w, y + 1, COR_TEXTO_APAGADO);
    }
    y += linha_pequena + px(escala, 4);
    if !titulo.is_empty() {
        tela.texto(Fonte::Titulo, &titulo, fundo.left + respiro, y, COR_TEXTO);
        y += tela.altura_linha(Fonte::Titulo) + px(escala, 4);
    }
    if titulo.is_empty() {
        tela.texto_quebra(Fonte::Doze, &texto, retangulo(fundo.left + respiro, y, largura_texto, altura_texto), COR_TEXTO);
    } else {
        tela.texto_quebra(Fonte::Dez, &texto, retangulo(fundo.left + respiro, y, largura_texto, altura_texto), COR_TEXTO_2);
    }
    y += altura_texto + px(escala, 3) + px(escala, 8);
    // Botões: os dois primeiros à esquerda, o último (destaque) à direita.
    let y_botao = y;
    let mut x_esq = fundo.left + respiro;
    botoes_out.clear();
    for (i, (id, texto, estilo)) in botoes.iter().enumerate() {
        let w = largura_botao(tela, escala, texto, false);
        let ultimo = i == botoes.len() - 1;
        let r = if ultimo {
            retangulo(fundo.right - respiro - w, y_botao, w, px(escala, BOTAO_ALTURA))
        } else {
            let r = retangulo(x_esq, y_botao, w, px(escala, BOTAO_ALTURA));
            x_esq += w + px(escala, 6);
            r
        };
        desenhar_botao(tela, escala, r, texto, *estilo, estado.de(id, true));
        botoes_out.push((id.clone(), r));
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
