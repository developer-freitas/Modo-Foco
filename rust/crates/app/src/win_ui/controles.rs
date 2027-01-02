//! Biblioteca de controles desenhados: abas, botões, caixinhas, combos,
//! setinhas, links, molduras e barra de rolagem. Mesmo estilo vetorial,
//! mesmo tamanho de setinha/caixinha, estados completos (normal, mouse
//! por cima, pressionado, selecionado, desativado, foco de teclado).

use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct EstadoVisual {
    pub(crate) hover: bool,
    pub(crate) pressionado: bool,
    pub(crate) foco: bool,
    pub(crate) habilitado: bool,
}

/// Medidas lógicas (96 dpi), multiplicadas pela escala de DPI.
pub(crate) const BOTAO_ALTURA: i32 = 30;
pub(crate) const BOTAO_PAD_X: i32 = 12;
pub(crate) const CAIXINHA: i32 = 16;
pub(crate) const SETINHA: i32 = 12;
pub(crate) const COMBO_ALTURA: i32 = 30;
pub(crate) const COMBO_SETA: i32 = 24;
pub(crate) const CAMPO_ALTURA: i32 = 30;
pub(crate) const RAIO: i32 = 6;

/// Fonte real com que cada estilo de botão desenha: medir com
/// outra fonte fazia o rótulo estourar o botão.
pub(crate) fn fonte_botao(estilo: EstiloBotao) -> Fonte {
    match estilo {
        EstiloBotao::Primario | EstiloBotao::Perigo | EstiloBotao::Grande(_) => {
            Fonte::OnzeNegrito
        }
        EstiloBotao::Secundario => Fonte::Dez,
    }
}

/// Largura mínima de um botão: texto medido na fonte do estilo +
/// respiro dos dois lados.
pub(crate) fn largura_botao_estilo(
    tela: &mut Tela,
    escala: f32,
    texto: &str,
    estilo: EstiloBotao,
) -> i32 {
    let m = tela.medir(fonte_botao(estilo), texto);
    m.cx + px(escala, BOTAO_PAD_X) * 2
}


pub(crate) fn largura_combo(tela: &mut Tela, escala: f32, texto: &str, largura_minima: i32) -> i32 {
    let m = tela.medir(Fonte::Dez, texto);
    (m.cx + px(escala, COMBO_SETA + 16)).max(px(escala, largura_minima))
}

/// Altura de um rótulo quebrado numa largura.
pub(crate) fn altura_rotulo(tela: &mut Tela, fonte: Fonte, texto: &str, largura: i32) -> i32 {
    if texto.is_empty() {
        return tela.altura_linha(fonte);
    }
    tela.altura_quebra(fonte, texto, largura)
}

pub(crate) fn cor_texto_de(estilo: EstiloTexto) -> u32 {
    match estilo {
        EstiloTexto::Titulo | EstiloTexto::Corpo | EstiloTexto::Ajuda | EstiloTexto::Estado => COR_TEXTO,
        EstiloTexto::Secao | EstiloTexto::TituloExplicacao | EstiloTexto::TituloVersao
        | EstiloTexto::AjudaTitulo => COR_TEXTO_2,
        EstiloTexto::Nota | EstiloTexto::Filho => COR_TEXTO_APAGADO,
        EstiloTexto::Link => COR_AZUL_CLARO,
        EstiloTexto::Registro | EstiloTexto::Mono => COR_TEXTO,
        EstiloTexto::Aviso => COR_AMARELO,
    }
}

pub(crate) fn fonte_de(estilo: EstiloTexto) -> Fonte {
    match estilo {
        EstiloTexto::Titulo => Fonte::Titulo,
        EstiloTexto::Secao | EstiloTexto::AjudaTitulo => Fonte::OnzeNegrito,
        EstiloTexto::Corpo => Fonte::Dez,
        EstiloTexto::Nota | EstiloTexto::Filho | EstiloTexto::Aviso => Fonte::Dez,
        EstiloTexto::TituloExplicacao => Fonte::DezNegrito,
        EstiloTexto::TituloVersao => Fonte::OnzeNegrito,
        EstiloTexto::Ajuda => Fonte::Onze,
        EstiloTexto::Link => Fonte::Dez,
        EstiloTexto::Estado => Fonte::Doze,
        EstiloTexto::Registro => Fonte::Mono9,
        EstiloTexto::Mono => Fonte::Mono10,
    }
}

/// Desenha texto de uma linha alinhado dentro do retângulo (0 esq, 1 centro).
/// Preso ao retângulo: longo demais recorta com reticências.
pub(crate) fn texto_alinhado(
    tela: &mut Tela,
    fonte: Fonte,
    texto: &str,
    r: RECT,
    cor: u32,
    centro: bool,
    sublinhado: bool,
) {
    let m = tela.medir(fonte, texto);
    tela.texto_limitado(fonte, texto, r, cor, centro);
    if sublinhado {
        let largura = m.cx.min(largura_ret(r)).max(0);
        let x = if centro {
            r.left + (largura_ret(r) - largura) / 2
        } else {
            r.left
        };
        let y = r.top + (altura_ret(r) + m.cy) / 2 - 1;
        if largura > 1 {
            tela.linha(x, y, x + largura - 1, y, cor);
        }
    }
}

/// Botão: azul (principal), neutro (secundário), vermelho (perigo) ou
/// grande do ATIVAR/DESATIVAR. Estados completos e foco visível.
pub(crate) fn desenhar_botao(
    tela: &mut Tela,
    escala: f32,
    r: RECT,
    texto: &str,
    estilo: EstiloBotao,
    estado: EstadoVisual,
) {
    let raio = px(escala, RAIO);
    let fonte = fonte_botao(estilo);
    let (fundo, fundo_hover, fundo_pressionado, texto_cor) = match estilo {
        EstiloBotao::Primario => (COR_AZUL, COR_AZUL_HOVER, COR_AZUL_PRESSIONADO, COR_BRANCO),
        EstiloBotao::Secundario => (COR_BOTAO, COR_BOTAO_HOVER, COR_BOTAO_PRESSIONADO, COR_TEXTO),
        EstiloBotao::Perigo => (COR_VERMELHO, COR_VERMELHO_HOVER, COR_VERMELHO_PRESSIONADO, COR_BRANCO),
        EstiloBotao::Grande(_) => (
            if matches!(estilo, EstiloBotao::Grande(Grande::Desativar)) {
                COR_VERMELHO
            } else {
                COR_AZUL
            },
            if matches!(estilo, EstiloBotao::Grande(Grande::Desativar)) {
                COR_VERMELHO_HOVER
            } else {
                COR_AZUL_HOVER
            },
            if matches!(estilo, EstiloBotao::Grande(Grande::Desativar)) {
                COR_VERMELHO_PRESSIONADO
            } else {
                COR_AZUL_PRESSIONADO
            },
            COR_BRANCO,
        ),
    };
    let cor_fundo = if !estado.habilitado {
        COR_SUPERFICIE_2
    } else if estado.pressionado {
        fundo_pressionado
    } else if estado.hover {
        fundo_hover
    } else {
        fundo
    };
    let cor_texto = if estado.habilitado { texto_cor } else { COR_TEXTO_APAGADO };
    tela.arredondado(r, cor_fundo, raio);
    if matches!(estilo, EstiloBotao::Secundario) && estado.habilitado {
        tela.contorno(r, COR_BORDA, raio);
    }
    texto_alinhado(tela, fonte, texto, r, cor_texto, true, false);
    if estado.foco && estado.habilitado {
        tela.foco_teclado(r, raio);
    }
}

/// Caixinha de marcação (16 px, canto 4) com rótulo ao lado.
pub(crate) fn desenhar_caixa(
    tela: &mut Tela,
    escala: f32,
    r: RECT,
    texto: &str,
    marcado: bool,
    travado: bool,
    so_caixa: bool,
    estado: EstadoVisual,
) {
    let lado = px(escala, CAIXINHA);
    let caixa = RECT {
        left: r.left,
        top: r.top + (altura_ret(r).min(lado + px(escala, 4)) - lado) / 2,
        right: r.left + lado,
        bottom: r.top + (altura_ret(r).min(lado + px(escala, 4)) - lado) / 2 + lado,
    };
    // "Travado" (ajudante de aplicativo marcado) não é desabilitado:
    // a caixinha continua clicável para marcar, então desenha igual
    // às outras. O motivo vai escrito no rótulo da linha.
    let _ = travado;
    let habilitado = estado.habilitado;
    let (fundo, borda) = if marcado {
        (COR_AZUL, COR_AZUL)
    } else if habilitado {
        (COR_SUPERFICIE, COR_BORDA_FORTE)
    } else {
        (COR_SUPERFICIE_2, COR_BORDA)
    };
    tela.arredondado(caixa, fundo, px(escala, 4));
    tela.contorno(caixa, borda, px(escala, 4));
    if marcado {
        // Visto desenhado com linhas (mesmo estilo vetorial das setinhas).
        let d = px(escala, 1);
        let (x, y) = (caixa.left, caixa.top);
        let cor = if habilitado { COR_BRANCO } else { COR_TEXTO_APAGADO };
        desenhar_visto(tela, x, y, lado, d, cor);
    }
    if estado.foco && habilitado {
        let alvo = if so_caixa { caixa } else { r };
        tela.foco_teclado(alvo, px(escala, 4));
    }
    if !so_caixa && !texto.is_empty() {
        let x = caixa.right + px(escala, 8);
        let cor = if estado.habilitado {
            COR_TEXTO
        } else {
            COR_TEXTO_APAGADO
        };
        let r_rotulo = RECT {
            left: x,
            top: r.top,
            right: r.right,
            bottom: r.top + altura_ret(r),
        };
        desenhar_rotulo_vertical(tela, escala, r_rotulo, texto, cor, lado);
    }
}

/// Rótulo centralizado verticalmente em relação à caixinha/setinha.
fn desenhar_rotulo_vertical(tela: &mut Tela, escala: f32, r: RECT, texto: &str, cor: u32, lado: i32) {
    let _ = escala;
    let altura = tela.altura_quebra(Fonte::Dez, texto, largura_ret(r).max(1));
    // Como no Python: rotulo de uma linha centra na caixinha; o de
    // varias linhas comeca no topo da linha e cresce para baixo,
    // nunca para cima por cima do item anterior.
    let y = if altura <= lado { r.top + (lado - altura) / 2 } else { r.top };
    let saida = RECT {
        top: y,
        bottom: y + altura,
        ..r
    };
    tela.texto_quebra(Fonte::Dez, texto, saida, cor);
}

/// Visto (✓) com três segmentos.
fn desenhar_visto(tela: &mut Tela, x: i32, y: i32, lado: i32, d: i32, cor: u32) {
    let m = lado / 4;
    let p0 = (x + m, y + lado / 2);
    let p1 = (x + lado / 2 - d, y + lado - m - d);
    let p2 = (x + lado - m, y + m);
    desenhar_segmento_espesso(tela, p0.0, p0.1, p1.0, p1.1, d, cor);
    desenhar_segmento_espesso(tela, p1.0, p1.1, p2.0, p2.1, d, cor);
}

/// Segmento com espessura 2 px (caneta fina deslocada).
fn desenhar_segmento_espesso(tela: &mut Tela, x1: i32, y1: i32, x2: i32, y2: i32, d: i32, cor: u32) {
    for i in 0..d {
        tela.linha(x1 + i, y1 + i, x2 + i, y2 + i, cor);
        tela.linha(x1 + i, y1 + i + 1, x2 + i, y2 + i + 1, cor);
    }
}

/// Caixa de escolha fechada (combobox): superfície, borda, seta para baixo.
pub(crate) fn desenhar_combo(
    tela: &mut Tela,
    escala: f32,
    r: RECT,
    texto: &str,
    estado: EstadoVisual,
    aberto: bool,
) {
    let raio = px(escala, RAIO);
    let borda = if aberto || estado.hover {
        COR_AZUL_CLARO
    } else {
        COR_BORDA
    };
    let fundo = if !estado.habilitado {
        COR_SUPERFICIE_2
    } else if estado.pressionado || aberto {
        COR_SUPERFICIE_2
    } else {
        COR_SUPERFICIE
    };
    tela.arredondado(r, fundo, raio);
    tela.contorno(r, borda, raio);
    let cor = if estado.habilitado { COR_TEXTO } else { COR_TEXTO_APAGADO };
    let r_texto = RECT {
        left: r.left + px(escala, 8),
        right: r.right - px(escala, COMBO_SETA + 4),
        ..r
    };
    if !texto.is_empty() {
        texto_alinhado(tela, Fonte::Dez, texto, r_texto, cor, false, false);
    }
    let cx = r.right - px(escala, COMBO_SETA / 2 + 4);
    let cy = r.top + altura_ret(r) / 2;
    desenhar_seta(tela, escala, cx, cy, false, cor, 1);
    if estado.foco && estado.habilitado {
        tela.foco_teclado(r, raio);
    }
}

/// Combo em linha (sem caixa): ligação de prioridade com caixinha.
pub(crate) fn desenhar_ligacao(tela: &mut Tela, escala: f32, r: RECT, texto: &str, marcado: bool, estado: EstadoVisual) {
    desenhar_caixa(tela, escala, r, texto, marcado, false, false, estado);
}

/// Seta (chevron) de 12 px: fechada aponta para a direita, aberta para baixo.
pub(crate) fn desenhar_seta(tela: &mut Tela, escala: f32, cx: i32, cy: i32, aberta: bool, cor: u32, _espessura: i32) {
    // Mesma setinha do Python: triangulo cheio, ▶ fechada e ▼ aberta.
    let meia = px(escala, 4);
    if aberta {
        tela.triangulo([(cx - meia, cy - meia / 2), (cx + meia, cy - meia / 2), (cx, cy + meia)], cor);
    } else {
        tela.triangulo([(cx - meia / 2, cy - meia), (cx - meia / 2, cy + meia), (cx + meia, cy)], cor);
    }
}

/// Cabeçalho de explicação: setinha + título, clicável (estado de mouse e foco).
pub(crate) fn desenhar_cabecalho_seta(
    tela: &mut Tela,
    escala: f32,
    r: RECT,
    titulo: &str,
    aberta: bool,
    estilo_titulo: EstiloTexto,
    sem_titulo: bool,
    estado: EstadoVisual,
) {
    let lado = px(escala, SETINHA);
    let cy = r.top + altura_ret(r) / 2;
    let cx = r.left + lado / 2;
    let cor = if estado.hover || estado.foco {
        COR_AZUL_CLARO
    } else {
        COR_TEXTO_2
    };
    // Alvo do clique: uma pílula discreta quando o mouse passa.
    if estado.hover || estado.pressionado {
        let pill = RECT {
            left: r.left - px(escala, 4),
            top: cy - lado / 2 - px(escala, 2),
            right: if sem_titulo { r.left + lado + px(escala, 4) } else { r.right },
            bottom: cy + lado / 2 + px(escala, 2),
        };
        tela.arredondado(pill, COR_SUPERFICIE_2, px(escala, RAIO));
    }
    desenhar_seta(tela, escala, cx, cy, aberta, cor, 2);
    if !sem_titulo && !titulo.is_empty() {
        let fonte = fonte_de(estilo_titulo);
        let x = r.left + lado + px(escala, 6);
        let cor_titulo = cor_texto_de(estilo_titulo);
        texto_alinhado(
            tela,
            fonte,
            titulo,
            RECT {
                left: x,
                top: r.top,
                right: r.right,
                bottom: r.bottom,
            },
            cor_titulo,
            false,
            false,
        );
    }
    if estado.foco {
        let alvo = RECT {
            left: r.left - px(escala, 4),
            top: cy - lado / 2 - px(escala, 2),
            right: if sem_titulo { r.left + lado + px(escala, 4) } else { r.right },
            bottom: cy + lado / 2 + px(escala, 2),
        };
        tela.foco_teclado(alvo, px(escala, RAIO));
    }
    // Setinha sem título desenhado guarda o nome dela no título:
    // mouse por cima (ou foco) mostra esse nome como dica.
    if sem_titulo && !titulo.is_empty() && (estado.hover || estado.foco) {
        desenhar_dica(tela, escala, r.left + lado + px(escala, 8), cy, titulo);
    }
}

/// Dica (tooltip) desenhada ao lado do controle, centrada na
/// altura dele: fundo de superfície, borda e texto curto.
pub(crate) fn desenhar_dica(tela: &mut Tela, escala: f32, x: i32, cy: i32, texto: &str) {
    let m = tela.medir(Fonte::Dez, texto);
    let altura = m.cy + px(escala, 8);
    let largura_caixa = (m.cx + px(escala, 16)).min(tela.largura.max(1));
    let esquerda = x.min((tela.largura - largura_caixa).max(0)).max(0);
    let caixa = RECT {
        left: esquerda,
        top: (cy - altura / 2).max(0),
        right: esquerda + largura_caixa,
        bottom: (cy - altura / 2).max(0) + altura,
    };
    tela.arredondado(caixa, COR_SUPERFICIE_2, px(escala, RAIO));
    tela.contorno(caixa, COR_BORDA_FORTE, px(escala, RAIO));
    tela.texto_limitado(
        Fonte::Dez,
        texto,
        RECT {
            left: caixa.left + px(escala, 8),
            right: caixa.right - px(escala, 4),
            ..caixa
        },
        COR_TEXTO,
        false,
    );
}

/// Botão de setinha do spin (mais/menos): pequeno, neutro.
pub(crate) fn desenhar_spin(tela: &mut Tela, escala: f32, r: RECT, para_cima: bool, estado: EstadoVisual) {
    let raio = px(escala, 4);
    let fundo = if estado.pressionado {
        COR_BOTAO_PRESSIONADO
    } else if estado.hover {
        COR_BOTAO_HOVER
    } else {
        COR_BOTAO
    };
    tela.arredondado(r, fundo, raio);
    let cx = r.left + largura_ret(r) / 2;
    let cy = r.top + altura_ret(r) / 2;
    if para_cima {
        desenhar_segmento_espesso(tela, cx - px(escala, 3), cy + 1, cx, cy - px(escala, 3), 1, COR_TEXTO);
        desenhar_segmento_espesso(tela, cx, cy - px(escala, 3), cx + px(escala, 3), cy + 1, 1, COR_TEXTO);
    } else {
        desenhar_segmento_espesso(tela, cx - px(escala, 3), cy - 1, cx, cy + px(escala,  3), 1, COR_TEXTO);
        desenhar_segmento_espesso(tela, cx, cy + px(escala, 3), cx + px(escala, 3), cy - 1, 1, COR_TEXTO);
    }
    if estado.foco {
        tela.foco_teclado(r, raio);
    }
    // Setinha do spin nomeada: dica no mouse por cima/foco.
    if estado.hover || estado.foco {
        desenhar_dica(
            tela,
            escala,
            r.right + px(escala, 6),
            r.top + altura_ret(r) / 2,
            if para_cima { "Aumentar a espera" } else { "Diminuir a espera" },
        );
    }
    let _ = raio;
}

/// Link azul sublinhado, muda de cor com o mouse.
pub(crate) fn desenhar_link(tela: &mut Tela, escala: f32, r: RECT, texto: &str, estado: EstadoVisual) {
    let _ = escala;
    let cor = if estado.hover { COR_AZUL } else { COR_AZUL_CLARO };
    let m = tela.medir(Fonte::Dez, texto);
    let largura = m.cx.min(largura_ret(r)).max(0);
    tela.texto_limitado(Fonte::Dez, texto, r, cor, false);
    let y = r.top + (altura_ret(r) + m.cy) / 2 - 1;
    if largura > 1 {
        tela.linha(r.left, y, r.left + largura - 1, y, cor);
    }
    if estado.foco {
        tela.foco_teclado(
            RECT {
                left: r.left,
                right: r.left + largura,
                top: r.top,
                bottom: r.bottom,
            },
            px(escala, 4),
        );
    }
}

/// Barra de rolagem discreta: trilho invisível, polegar arredondado.
pub(crate) fn desenhar_barra_rolagem(
    tela: &mut Tela,
    escala: f32,
    viewport: RECT,
    altura_conteudo: i32,
    offset: i32,
    hover: bool,
) -> Option<RECT> {
    let alt = altura_ret(viewport);
    if altura_conteudo <= alt || alt <= 0 {
        return None;
    }
    let largura = px(escala, 8);
    let x = viewport.right - largura - px(escala, 2);
    let minimo = px(escala, 32);
    let comprimento = ((alt as f64 * alt as f64 / altura_conteudo as f64).round() as i32).max(minimo).min(alt);
    let base = alt - comprimento;
    let faixa = (altura_conteudo - alt).max(1);
    let pos = (base as f64 * offset as f64 / faixa as f64).round() as i32;
    let polegar = RECT {
        left: x,
        top: viewport.top + pos,
        right: x + largura,
        bottom: viewport.top + pos + comprimento,
    };
    let cor = if hover {
        COR_BORDA_FORTE
    } else {
        COR_BORDA
    };
    tela.arredondado(polegar, cor, largura / 2);
    Some(polegar)
}

/// Aba da barra: texto 9 pt negrito; ativa em branco com sublinhado azul,
/// inativa apagada que clareia com o mouse.
pub(crate) fn desenhar_aba(
    tela: &mut Tela,
    escala: f32,
    r: RECT,
    texto: &str,
    ativa: bool,
    hover: bool,
    foco: bool,
) {
    let cor = if ativa {
        COR_BRANCO
    } else if hover {
        COR_TEXTO
    } else {
        COR_TEXTO_APAGADO
    };
    texto_alinhado(tela, Fonte::NoveNegrito, texto, r, cor, true, false);
    if ativa {
        let y = r.bottom - px(escala, 2);
        let x1 = r.left + px(escala, 6);
        let x2 = r.right - px(escala, 6);
        tela.retangulo(
            RECT {
                left: x1,
                top: y,
                right: x2,
                bottom: r.bottom,
            },
            COR_AZUL,
        );
    }
    if foco {
        tela.foco_teclado(RECT { top: r.top + px(escala, 4), ..r }, px(escala, RAIO));
    }
}
