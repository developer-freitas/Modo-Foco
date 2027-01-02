//! Desenho da janela inteira: cabeçalho, abas, regiões e itens da página,
//! barras de rolagem, cartão por cima. Tudo no duplo buffer da `Tela`.

use super::*;
use windows::Win32::Graphics::Gdi::{RestoreDC, SaveDC, SelectClipRgn};
use windows::Win32::UI::WindowsAndMessaging::SWP_HIDEWINDOW;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;

impl Janela {
    pub(crate) fn desenhar(&mut self, hdc_tela: HDC) {
        // Pintura so pinta: layout e campos ja foram assentados fora
        // dela (despertar/relayout). Reentrar aqui nao redesenha.
        if self.em_desenho {
            return;
        }
        self.em_desenho = true;
        if self.ticks <= 2 {
            diagnostico("desenho", "inicio");
        }
        let Some(tela) = &mut self.tela else {
            self.em_desenho = false;
            return;
        };
        tela.limpar(COR_FUNDO);
        if self.ticks <= 2 { diagnostico("desenho", "limpou"); }
        let escala = tela.fontes.escala;
        self.escala = escala;
        let (largura, _) = (tela.largura, tela.altura);
        self.topo_pagina = px(escala, 68 + 34 + 8);
        desenhar_cabecalho(tela, escala, largura, &self.ponte, self.ram);
        if self.ticks <= 2 { diagnostico("desenho", "cabecalho"); }
        self.abas_ret = desenhar_abas(tela, escala, largura, self.aba, &self.ui);
        if self.ticks <= 2 { diagnostico("desenho", "abas"); }

        // Área da página.
        let topo = self.topo_pagina;
        let altura_pagina = tela.altura - topo - px(escala, 8);
        tela.recortar(retangulo(0, topo, largura, altura_pagina.max(0)));
        let estado_ui = EstadoDesenho {
            hover: self.ui.hover.clone(),
            pressionado: self.ui.pressionado.clone(),
            foco: self.ui.foco.clone(),
            combo_aberto: self.ui.combo_aberto.clone(),
            mouse: self.ui.mouse,
            topo_pagina: topo,
        };
        if let Some(layout) = &self.layout {
            desenhar_layout(tela, escala, layout, &estado_ui);
        }
        if self.ticks <= 2 { diagnostico("desenho", "layout"); }
        unsafe {
            SelectClipRgn(tela.hdc, None);
        }
        // Cartão (assistente/atalho) por cima de tudo.
        self.cartao_ret = None;
        self.cartao_botoes.clear();
        if let Some(cartao) = &self.cartao {
            super::cartao::desenhar_cartao(tela, escala, largura, tela.altura, cartao, &estado_ui, &mut self.cartao_ret, &mut self.cartao_botoes);
        }
        let apresentou = tela.apresentar(hdc_tela);
        if self.ticks <= 2 {
            diagnostico("apresentar", if apresentou { "BitBlt ok" } else { "BitBlt FALHOU" });
            diagnostico("desenho", "fim");
        }
        self.em_desenho = false;
    }

    /// Cor de fundo/texto das caixas de texto nativas (tema escuro).
    pub(crate) fn cor_campo(&mut self, hdc: HDC) -> LRESULT {
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::SetTextColor(hdc, COLORREF(COR_TEXTO));
            let _ = windows::Win32::Graphics::Gdi::SetBkColor(hdc, COLORREF(COR_SUPERFICIE));
        }
        static mut PINCEL_CAMPO: usize = 0;
        unsafe {
            if PINCEL_CAMPO == 0 {
                PINCEL_CAMPO = CreateSolidBrush(COLORREF(COR_SUPERFICIE)).0 as usize;
            }
            LRESULT(PINCEL_CAMPO as isize)
        }
    }
}

/// Snapshot do estado de interface usado só para desenhar.
pub(crate) struct EstadoDesenho {
    pub hover: Option<Id>,
    pub pressionado: Option<Id>,
    pub foco: Option<Id>,
    pub combo_aberto: Option<Id>,
    pub mouse: POINT,
    pub topo_pagina: i32,
}

impl EstadoDesenho {
    pub(crate) fn de(&self, id: &Id, habilitado: bool) -> EstadoVisual {
        EstadoVisual {
            hover: self.hover.as_ref() == Some(id),
            pressionado: self.pressionado.as_ref() == Some(id),
            foco: self.foco.as_ref() == Some(id),
            habilitado,
        }
    }
}

fn desenhar_cabecalho(tela: &mut Tela, escala: f32, largura: i32, ponte: &EstadoPonte, ram: Option<modo_foco_win::RamStatus>) {
    let _ = ponte;
    let x = px(escala, 14);
    let y = px(escala, 10);
    let altura_titulo = tela.altura_linha(Fonte::Display);
    // RAM à direita, presa à metade da largura: em janela
    // estreita/DPI alto ela recorta, nunca sobrepõe o título.
    let texto_ram = match ram {
        Some(ram) => format!(
            "RAM {:.1} de {:.1} GB  |  disponível {:.1} GB  ({}%)",
            ram.usado_gb, ram.total_gb, ram.livre_gb, ram.carga_percent
        ),
        None => "RAM: ...".to_string(),
    };
    let w_ram = tela
        .medir(Fonte::OnzeNegrito, &texto_ram)
        .cx
        .min((largura / 2).max(0));
    let r_ram = RECT {
        left: largura - px(escala, 14) - w_ram,
        top: y + px(escala, 4),
        right: largura - px(escala, 14),
        bottom: y + altura_titulo,
    };
    tela.texto_limitado(
        Fonte::Display,
        "MODO FOCO",
        RECT {
            left: x,
            top: y,
            right: (r_ram.left - px(escala, 8)).max(x),
            bottom: y + altura_titulo,
        },
        COR_AZUL_CLARO,
        false,
    );
    let altura_slogan = tela.altura_linha(Fonte::Dez);
    tela.texto_limitado(
        Fonte::Dez,
        "O máximo possível. O mínimo necessário.",
        RECT {
            left: x + px(escala, 2),
            top: y + altura_titulo - px(escala, 4),
            right: (largura - px(escala, 14)).max(x),
            bottom: y + altura_titulo + altura_slogan,
        },
        COR_TEXTO_APAGADO,
        false,
    );
    // Alinhada à direita: mede e ancora o fim no retângulo.
    let w_real = tela.medir(Fonte::OnzeNegrito, &texto_ram).cx;
    if w_real <= w_ram {
        tela.texto(
            Fonte::OnzeNegrito,
            &texto_ram,
            r_ram.right - w_real,
            r_ram.top + px(escala, 2),
            COR_VERDE,
        );
    } else {
        tela.texto_limitado(Fonte::OnzeNegrito, &texto_ram, r_ram, COR_VERDE, false);
    }
}

/// Barra das abas; devolve os retângulos para o clique.
fn desenhar_abas(tela: &mut Tela, escala: f32, largura: i32, ativa: usize, ui: &UiEstado) -> Vec<RECT> {
    let topo = px(escala, 68);
    let altura = px(escala, 34);
    let inicio = px(escala, 10);
    let naturais: Vec<i32> = ABAS
        .iter()
        .map(|nome| tela.medir(Fonte::NoveNegrito, nome).cx + px(escala, 8))
        .collect();
    // 9 abas em largura mínima/DPI alto: encolhem juntas e o
    // rótulo recorta dentro da aba, sem vazar da janela.
    let disponivel = (largura - inicio - px(escala, 10)).max(0);
    let larguras = modo_foco_win::puro_ui::larguras_cabendo(
        &naturais,
        disponivel,
        px(escala, 2),
    );
    let mut x = inicio;
    let mut rets = Vec::new();
    for (i, nome) in ABAS.iter().enumerate() {
        let w = larguras[i];
        let r = retangulo(x, topo, w, altura);
        desenhar_aba(
            tela,
            escala,
            r,
            nome,
            i == ativa,
            ui.hover == Some(Id::Aba(i)),
            ui.foco == Some(Id::Aba(i)),
        );
        rets.push(r);
        x += w + px(escala, 2);
    }
    let y = topo + altura - 1;
    tela.linha(0, y, largura, y, COR_BORDA);
    rets
}

/// Desenha todas as regiões na ordem (página primeiro, caixas internas
/// depois) com recorte e deslocamento próprios.
fn desenhar_layout(tela: &mut Tela, escala: f32, layout: &Layout, estado: &EstadoDesenho) {
    for (indice, regiao) in layout.regioes.iter().enumerate() {
        let deslocamento_pagina = if regiao.fixa || indice == 0 { 0 } else { layout.regioes[0].offset };
        let viewport = RECT {
            left: regiao.viewport.left,
            top: regiao.viewport.top - deslocamento_pagina + estado.topo_pagina,
            right: regiao.viewport.right,
            bottom: regiao.viewport.bottom - deslocamento_pagina + estado.topo_pagina,
        };
        let deslocar_por = (viewport.left, viewport.top - regiao.offset);
        unsafe {
            let _ = SaveDC(tela.hdc);
        }
        // O viewport da página é a própria área da página.
        if altura_ret(viewport) <= 0 || largura_ret(viewport) <= 0 {
            unsafe {
                let _ = RestoreDC(tela.hdc, -1);
            }
            continue;
        }
        tela.recortar(viewport);
        for item in layout.itens.iter().filter(|i| i.regiao == indice) {
            let r = deslocar(item.ret, deslocar_por.0, deslocar_por.1);
            // Fora do viewport nao desenha (lista grande rolada
            // nao paga pintura do que ninguem ve).
            if !modo_foco_win::puro_ui::retangulo_visivel(
                (r.left, r.top, r.right, r.bottom),
                (viewport.left, viewport.top, viewport.right, viewport.bottom),
            ) {
                continue;
            }
            desenhar_item(tela, escala, item, r, estado);
        }
        // Caixas de texto nativas: borda ao redor (o controle cobre o miolo).
        for (id_campo, ret, regiao_campo) in &layout.campos {
            if *regiao_campo != indice {
                continue;
            }
            let r = deslocar(*ret, deslocar_por.0, deslocar_por.1);
            if !modo_foco_win::puro_ui::retangulo_visivel(
                (r.left, r.top, r.right, r.bottom),
                (viewport.left, viewport.top, viewport.right, viewport.bottom),
            ) {
                continue;
            }
            let em_foco = foco_em_campo_id(*id_campo);
            tela.arredondado(r, COR_SUPERFICIE, px(escala, RAIO));
            tela.contorno(r, if em_foco { COR_AZUL_CLARO } else { COR_BORDA }, px(escala, RAIO));
        }
        unsafe {
            let _ = RestoreDC(tela.hdc, -1);
        }
        // RestoreDC volta a fonte antiga: o cache nao vale mais.
        tela.fonte_atual = None;
        // Barra de rolagem discreta da região.
        let mouse_dentro = contem(viewport, estado.mouse.x, estado.mouse.y - 0);
        desenhar_barra_rolagem(tela, escala, viewport, regiao.altura, regiao.offset, mouse_dentro);
    }
}

fn foco_em_campo_id(id: CampoId) -> bool {
    unsafe {
        let foco = GetFocus();
        janela().map(|j| j.edits.get(&id).map(|h| *h == foco).unwrap_or(false)).unwrap_or(false)
    }
}

fn desenhar_item(tela: &mut Tela, escala: f32, item: &Item, r: RECT, estado: &EstadoDesenho) {
    match &item.especie {
        Especie::Texto { texto, estilo } => {
            let fonte = fonte_de(*estilo);
            let cor = cor_texto_de(*estilo);
            if *estilo == EstiloTexto::Link {
                tela.texto(fonte, texto, r.left, r.top, cor);
                let w = tela.medir(fonte, texto).cx;
                tela.linha(r.left, r.top + r.bottom - r.top - 1, r.left + w - 1, r.top + r.bottom - r.top - 1, cor);
            } else {
                tela.texto_quebra(fonte, texto, r, cor);
            }
        }
        Especie::Seta { titulo, aberta, estilo_titulo, sem_titulo } => desenhar_cabecalho_seta(
            tela,
            escala,
            r,
            titulo,
            *aberta,
            *estilo_titulo,
            *sem_titulo,
            estado.de(&item.id, true),
        ),
        Especie::Botao { texto, estilo, habilitado } => {
            desenhar_botao(tela, escala, r, texto, *estilo, estado.de(&item.id, *habilitado))
        }
        Especie::Caixa { texto, marcado, travado, so_caixa } => {
            // Linha da lista: fundo discreto quando o mouse passa por cima.
            if estado.hover == Some(item.id.clone()) {
                tela.arredondado(r, COR_SUPERFICIE, px(escala, RAIO));
            }
            desenhar_caixa(tela, escala, r, texto, *marcado, *travado, *so_caixa, estado.de(&item.id, true));
        }
        Especie::PerfilLinha { texto, marcado } => {
            // Selecionado fica azul, sem mensagem subindo.
            if *marcado {
                tela.arredondado(r, COR_SELECAO, px(escala, RAIO));
            } else if estado.hover == Some(item.id.clone()) {
                tela.arredondado(r, COR_SUPERFICIE, px(escala, RAIO));
            }
            desenhar_caixa(tela, escala, r, texto, *marcado, false, false, estado.de(&item.id, true));
        }
        Especie::Combo { texto, habilitado } => desenhar_combo(
            tela,
            escala,
            r,
            texto,
            estado.de(&item.id, *habilitado),
            estado.combo_aberto == Some(item.id.clone()),
        ),
        Especie::Ligacao { texto, marcado } => desenhar_ligacao(tela, escala, r, texto, *marcado, estado.de(&item.id, true)),
        Especie::BotaoSpin { para_cima } => desenhar_spin(tela, escala, r, *para_cima, estado.de(&item.id, true)),
        Especie::Link { texto } => desenhar_link(tela, escala, r, texto, estado.de(&item.id, true)),
        Especie::Moldura => {
            tela.arredondado(r, COR_SUPERFICIE, px(escala, RAIO));
            tela.contorno(r, COR_BORDA, px(escala, RAIO));
        }
    }
}

/// Posiciona as caixas de texto nativas conforme o layout e a rolagem.
impl Janela {
    pub(crate) fn aposentar_campos(&mut self) {
        // Com cartão aberto, campo nativo some: ele é janela filha
        // e ficaria por cima do cartão desenhado, roubando clique.
        if self.cartao.is_some() {
            let todos: Vec<CampoId> = self.edits.keys().copied().collect();
            for id in todos {
                if self.campos_posicionados.get(&id).map(|(_, m)| *m).unwrap_or(false) {
                    self.campos_posicionados.insert(id, (RECT::default(), false));
                    if let Some(hwnd) = self.edits.get(&id) {
                        unsafe {
                            let _ = SetWindowPos(
                                *hwnd,
                                None,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW,
                            );
                        }
                    }
                }
            }
            return;
        }
        let Some(layout) = &self.layout else {
            return;
        };
        let mut visiveis: Vec<CampoId> = Vec::new();
        for (id, ret, indice) in &layout.campos {
            let Some(regiao) = layout.regioes.get(*indice) else {
                continue;
            };
            let viewport = self.viewport_tela(regiao);
            let deslocar_por = (viewport.left, viewport.top - regiao.offset);
            let r = deslocar(*ret, deslocar_por.0, deslocar_por.1);
            // Recorta ao viewport da região.
            let visivel = RECT {
                left: r.left.max(viewport.left),
                top: r.top.max(viewport.top),
                right: r.right.min(viewport.right),
                bottom: r.bottom.min(viewport.bottom),
            };
            let Some(hwnd) = self.edits.get(id) else {
                continue;
            };
            let mostrar = largura_ret(visivel) > 0 && altura_ret(visivel) > px(self.escala, 8);
            let alvo = if mostrar {
                // Recuado dos cantos (a borda arredondada aparece
                // inteira), centrado na vertical da caixa e
                // recortado à parte visível da região: campo rolado
                // não vaza sobre o cabeçalho nem rouba o clique dele.
                let recuo_y = ((altura_ret(r) - px(self.escala, 20)) / 2).max(2);
                let recortado = crate::exibicao::intersecao_retangulos(
                    (r.left + 3, r.top + recuo_y, r.right - 3, r.bottom - recuo_y),
                    (visivel.left, visivel.top, visivel.right, visivel.bottom),
                );
                match recortado {
                    Some((left, top, right, bottom)) => RECT {
                        left,
                        top,
                        right,
                        bottom,
                    },
                    None => RECT::default(),
                }
            } else {
                RECT::default()
            };
            let mostrar = mostrar && largura_ret(alvo) > 0 && altura_ret(alvo) > 0;
            // SetWindowPos despacha mensagens sincronas: so chamar
            // quando posicao/tamanho/visibilidade realmente mudam,
            // nunca a toa dentro da pintura.
            if self.campos_posicionados.get(id) != Some(&(alvo, mostrar)) {
                self.campos_posicionados.insert(*id, (alvo, mostrar));
                unsafe {
                    let _ = SetWindowPos(
                        *hwnd,
                        None,
                        alvo.left,
                        alvo.top,
                        largura_ret(alvo),
                        altura_ret(alvo),
                        SWP_NOZORDER | SWP_NOACTIVATE | if mostrar { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW },
                    );
                    if mostrar && !self.foco_em_campo_id(*id) {
                        // Raiz do numero cortado (2026-12-30): a caixa
                        // nasce 10x10 com o texto dentro e o Windows
                        // guarda a rolagem horizontal dessa fase; ao
                        // crescer para o tamanho real, o texto continua
                        // rolado para fora. Reposicionou, volta o texto
                        // para o comeco, sempre a vista, sem clique.
                        // (EM_SETRECT aqui somava com a margem interna
                        // e espremia a area do texto: saiu.)
                        let _ = SendMessageW(*hwnd, EM_SETSEL as u32, Some(WPARAM(0)), Some(LPARAM(0)));
                    }
                }
            }
            if mostrar {
                visiveis.push(*id);
            }
        }
        // Campo que nao esta no layout atual nao fica visivel por cima.
        let todos: Vec<CampoId> = self.edits.keys().copied().collect();
        for id in todos {
            if !visiveis.contains(&id)
                && self.campos_posicionados.get(&id).map(|(_, m)| *m).unwrap_or(false)
            {
                self.campos_posicionados.insert(id, (RECT::default(), false));
                if let Some(hwnd) = self.edits.get(&id) {
                    unsafe {
                        let _ = SetWindowPos(*hwnd, None, 0, 0, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW);
                    }
                }
            }
        }
    }
}
