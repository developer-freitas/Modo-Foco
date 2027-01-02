//! Rede minima para a atualizacao: baixar um endereco https com o
//! WinHTTP do proprio Windows, sem crate de HTTP nem TLS embutido.
//! Equivale ao `urllib.request` do Python (User-Agent "ModoFoco").
//!
//! So https, seguindo redirecionamento (o padrao do WinHTTP), com teto
//! de tamanho para resposta absurda nao encher a memoria. Qualquer
//! falha vira `None`: conferir atualizacao nunca derruba o aplicativo.

/// Baixa `url` (https) e devolve os bytes, no maximo `limite` deles.
/// `None` fora do Windows, em endereco invalido, erro de rede, status
/// diferente de 200 ou resposta maior que o limite.
pub fn baixar_https(url: &str, limite: usize) -> Option<Vec<u8>> {
    baixar_https_com_timeout(url, limite, 30)
}

/// Igual, com timeout de recepcao em segundos (resolver/conectar/
/// enviar proporcionais, teto de 10s): rede pendurada nao segura
/// quem chamou para sempre.
pub fn baixar_https_com_timeout(url: &str, limite: usize, timeout_seg: u32) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        imp::baixar_https(url, limite, timeout_seg)
    }
    #[cfg(not(windows))]
    {
        let _ = (url, limite, timeout_seg);
        None
    }
}

/// Separa "https://servidor:porta/caminho?consulta" em
/// (servidor, porta, caminho). `None` para qualquer outra coisa: so
/// https entra, igual ao uso do Python (API e download do GitHub).
/// Fragmento (`#...`) nao vai para o servidor e sai; porta 0 nao
/// existe; IPv6 entre colchetes entra sem os colchetes; consulta
/// sem caminho (`https://host?x=1`) vira `/?x=1`.
#[cfg(any(windows, test))]
pub(crate) fn separar_url(url: &str) -> Option<(String, u16, String)> {
    let resto = url.strip_prefix("https://")?;
    let resto = resto.split('#').next().unwrap_or("");
    if resto.is_empty()
        || resto.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let fim_autoridade = resto
        .find(['/', '?'])
        .unwrap_or(resto.len());
    let (autoridade, caminho) = resto.split_at(fim_autoridade);
    let caminho = if caminho.is_empty() {
        "/".to_string()
    } else if let Some(consulta) = caminho.strip_prefix('?') {
        format!("/?{consulta}")
    } else {
        caminho.to_string()
    };
    if autoridade.is_empty() || autoridade.contains('@') {
        return None;
    }
    let (servidor, porta) = if let Some(resto_v6) = autoridade.strip_prefix('[') {
        let (host, depois) = resto_v6.split_once(']')?;
        if host.is_empty() || !host.contains(':') {
            return None;
        }
        let porta = if depois.is_empty() {
            443
        } else {
            depois.strip_prefix(':')?.parse::<u16>().ok()?
        };
        (host.to_string(), porta)
    } else {
        match autoridade.rsplit_once(':') {
            Some((nome, porta)) => (nome.to_string(), porta.parse::<u16>().ok()?),
            None => (autoridade.to_string(), 443),
        }
    };
    if servidor.is_empty() || porta == 0 {
        return None;
    }
    Some((servidor, porta, caminho))
}

#[cfg(windows)]
mod imp {
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpSetTimeouts,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    use super::separar_url;
    use crate::comum::{pcwstr, texto_largo};

    /// Dono de um handle do WinHTTP: fecha no Drop, em qualquer saida.
    struct HandleWinHttp(*mut std::ffi::c_void);

    impl Drop for HandleWinHttp {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: handle criado por uma das chamadas WinHttpOpen/
                // Connect/OpenRequest e dono unico deste guard.
                let _ = unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }

    pub(super) fn baixar_https(url: &str, limite: usize, timeout_seg: u32) -> Option<Vec<u8>> {
        // Prazo TOTAL da operacao, nao por leitura: servidor
        // pingando 1 byte por vez nao segura para sempre.
        let inicio = std::time::Instant::now();
        let total_ms = (timeout_seg.clamp(1, 600) as u64) * 1000;
        let restante_ms = |inicio: std::time::Instant| {
            crate::puro_ui::prazo_restante_ms(
                0,
                inicio.elapsed().as_millis() as u64,
                total_ms,
            )
        };
        let (servidor, porta, caminho) = separar_url(url)?;
        let agente = texto_largo("ModoFoco");
        // SAFETY: `agente` e UTF-16 com terminador vivo durante a
        // chamada; proxy automatico e o comportamento do navegador.
        let sessao = HandleWinHttp(unsafe {
            WinHttpOpen(
                pcwstr(&agente),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            )
        });
        if sessao.0.is_null() {
            return None;
        }
        // Timeouts de verdade: sem isto uma rede pendurada segura
        // a thread para sempre. Falha ao definir = nao baixa.
        let recepcao_ms = restante_ms(inicio)? as i32;
        let curto_ms = recepcao_ms.min(10_000);
        // SAFETY: sessao viva no guard; tempos em milissegundos.
        unsafe {
            WinHttpSetTimeouts(sessao.0, curto_ms, curto_ms, curto_ms, recepcao_ms)
        }
        .ok()?;
        let servidor_largo = texto_largo(&servidor);
        // SAFETY: sessao viva no guard; `servidor_largo` vivo durante a
        // chamada.
        let conexao = HandleWinHttp(unsafe {
            WinHttpConnect(sessao.0, pcwstr(&servidor_largo), porta, 0)
        });
        if conexao.0.is_null() {
            return None;
        }
        let metodo = texto_largo("GET");
        let caminho_largo = texto_largo(&caminho);
        // SAFETY: conexao viva no guard; metodo/caminho vivos durante a
        // chamada; WINHTTP_FLAG_SECURE porque so https entra aqui.
        let pedido = HandleWinHttp(unsafe {
            WinHttpOpenRequest(
                conexao.0,
                pcwstr(&metodo),
                pcwstr(&caminho_largo),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        });
        if pedido.0.is_null() {
            return None;
        }
        // SAFETY: pedido vivo no guard; sem cabecalho nem corpo extra.
        unsafe { WinHttpSendRequest(pedido.0, None, None, 0, 0, 0) }.ok()?;
        // SAFETY: pedido vivo; recebe a resposta (redirecionamento e o
        // padrao do WinHTTP, igual ao urllib do Python).
        unsafe { WinHttpReceiveResponse(pedido.0, std::ptr::null_mut()) }.ok()?;
        // Status precisa ser 200: erro do GitHub nao vira "atualizacao".
        let mut status: u32 = 0;
        let mut tamanho_status = std::mem::size_of::<u32>() as u32;
        // SAFETY: `status` e `tamanho_status` vivos; a consulta escreve
        // o codigo numerico neles.
        unsafe {
            WinHttpQueryHeaders(
                pedido.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut std::ffi::c_void),
                &mut tamanho_status,
                std::ptr::null_mut(),
            )
        }
        .ok()?;
        if status != 200 {
            return None;
        }
        let mut dados: Vec<u8> = Vec::new();
        let mut bloco = vec![0u8; 64 * 1024];
        loop {
            let restante = restante_ms(inicio)? as i32;
            // SAFETY: pedido vivo; timeout de recepcao = prazo
            // total que ainda resta.
            unsafe {
                WinHttpSetTimeouts(pedido.0, curto_ms, curto_ms, curto_ms, restante)
            }
            .ok()?;
            let mut lidos: u32 = 0;
            // SAFETY: pedido vivo; `bloco` tem 64 KiB e `lidos` recebe
            // quantos bytes entraram nele.
            unsafe {
                WinHttpReadData(
                    pedido.0,
                    bloco.as_mut_ptr().cast(),
                    bloco.len() as u32,
                    &mut lidos,
                )
            }
            .ok()?;
            if lidos == 0 {
                break;
            }
            dados.extend_from_slice(&bloco[..lidos as usize]);
            if dados.len() > limite {
                return None;
            }
        }
        Some(dados)
    }
}

#[cfg(test)]
mod testes {
    use super::separar_url;

    #[test]
    fn separa_https() {
        assert_eq!(
            separar_url("https://api.github.com/repos/x/releases?per_page=20"),
            Some((
                "api.github.com".to_string(),
                443,
                "/repos/x/releases?per_page=20".to_string()
            ))
        );
        assert_eq!(
            separar_url("https://exemplo.com:8443"),
            Some(("exemplo.com".to_string(), 8443, "/".to_string()))
        );
        assert!(separar_url("http://exemplo.com/").is_none());
        assert!(separar_url("https:///caminho").is_none());
        assert!(separar_url("https://user@exemplo.com/").is_none());
        assert!(separar_url("").is_none());
        assert_eq!(
            separar_url("https://exemplo.com/caminho#fragmento"),
            Some(("exemplo.com".to_string(), 443, "/caminho".to_string()))
        );
        assert_eq!(
            separar_url("https://exemplo.com?x=1"),
            Some(("exemplo.com".to_string(), 443, "/?x=1".to_string()))
        );
        assert_eq!(
            separar_url("https://[::1]:8443/a"),
            Some(("::1".to_string(), 8443, "/a".to_string()))
        );
        assert!(separar_url("https://exemplo.com:0/").is_none(), "porta 0");
        assert!(separar_url("https://exemplo.com:/").is_none());
        assert!(separar_url("https://exa mplo.com/").is_none());
    }
}
