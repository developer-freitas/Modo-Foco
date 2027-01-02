use crate::data::*;
use crate::identidade::identidade_forte;
use crate::types::Processo;
use std::collections::{BTreeMap, BTreeSet};

pub fn is_protected(lower: &str) -> bool { PROTECTED.contains(&lower) }
/// Serviço de launcher: proteção só contra fechar. Limitador de
/// CPU e Prioridade tratam como aplicativo comum (etapa 18).
pub fn is_servico_launcher(lower: &str) -> bool {
    SERVICOS_LAUNCHER_NAO_FECHAR.iter().any(|(n, _)| *n == lower)
}
pub fn nome_servico_launcher(lower: &str) -> Option<&'static str> {
    SERVICOS_LAUNCHER_NAO_FECHAR.iter().find(|(n, _)| *n == lower).map(|(_, nome)| *nome)
}
/// Pasta do launcher dono de cada serviço: o caminho tem que
/// nomear o launcher certo, não qualquer pasta de instalação.
fn pastas_do_launcher(lower: &str) -> &'static [&'static str] {
    match lower {
        "eabackgroundservice.exe" => &["electronic arts", "ea desktop"],
        "originwebhelperservice.exe" => &["origin"],
        "steamservice.exe" => &["steam"],
        "epicgamesupdater.exe" | "epiconlineserviceshost.exe" => &["epic games"],
        "uplayservice.exe" | "upcelevationservice.exe" => &["ubisoft"],
        "galaxyclientservice.exe" | "galaxycommunication.exe" => {
            &["gog galaxy", "gog.com", "galaxy"]
        }
        "gamingservices.exe" | "gamingservicesnet.exe" => {
            &["gamingservices", "microsoft.gamingservices"]
        }
        "xboxappservices.exe" => &["xbox", "microsoft.xbox"],
        "gameinputsvc.exe" | "gameinputredistservice.exe" => {
            &["gameinput", "microsoft.gameinput"]
        }
        _ => &[],
    }
}
/// Serviço de launcher conferido de verdade, para limitar e
/// priorizar: sinais reais de serviço do Windows (serviço,
/// sessão 0, sistema, hora de criação) E caminho ancorado numa
/// raiz de instalação (Program Files/ProgramData na raiz da
/// unidade, Windows\SystemApps, ou a pasta do launcher na raiz,
/// tipo D:\Steam) com a pasta do launcher correspondente.
/// Nome + substring de caminho não basta: cópia em
/// `Users\x\Program Files\...`, outro usuário/sessão ou sem
/// criação não limita nem prioriza. Continua sem fechar pelo
/// nome, só não recebe o tratamento de serviço real.
pub fn servico_launcher_conferido(proc: &Processo) -> bool {
    if !is_servico_launcher(&proc.lower) || proc.path.is_empty() {
        return false;
    }
    if proc.servico != Some(true)
        || proc.session != Some(0)
        || proc.is_system != Some(true)
        || proc.criado_em.map(|t| t == 0).unwrap_or(true)
    {
        return false;
    }
    if crate::identidade::nome_do_caminho(&proc.path) != proc.lower {
        return false;
    }
    let caminho = proc.path.replace('/', "\\").to_lowercase();
    let caminho = caminho.strip_prefix("\\\\?\\").unwrap_or(&caminho);
    let componentes: Vec<&str> = caminho.split('\\').filter(|c| !c.is_empty()).collect();
    // Ancorado: unidade na frente, nada de caminho relativo/UNC.
    if componentes.len() < 3
        || componentes[0].len() != 2
        || !componentes[0].as_bytes()[0].is_ascii_alphabetic()
        || !componentes[0].ends_with(':')
    {
        return false;
    }
    let pastas = &componentes[1..componentes.len() - 1];
    let do_launcher = pastas
        .iter()
        .any(|c| pastas_do_launcher(&proc.lower).iter().any(|p| c.contains(p)));
    if !do_launcher {
        return false;
    }
    // Raiz de instalação reconhecida logo depois da unidade.
    match pastas[0] {
        "program files" | "program files (x86)" | "programdata" => true,
        // Gaming Services/Xbox/GameInput moram em SystemApps ou
        // WindowsApps de verdade.
        "windows" => pastas.get(1).map(|c| *c == "systemapps").unwrap_or(false),
        // Instalação fora do padrão com a pasta do launcher na
        // raiz da unidade (D:\Steam\bin\SteamService.exe).
        primeira => pastas_do_launcher(&proc.lower)
            .iter()
            .any(|p| primeira.contains(p)),
    }
}
/// Nunca fechar: protegido comum ou serviço de launcher. Quem
/// limita/prioriza não usa esta função para a segunda classe.
pub fn nao_fecha(lower: &str) -> bool { is_protected(lower) || is_servico_launcher(lower) }
/// Renascente: nem aparece para fechar (fechar não adianta).
pub fn is_nao_oferecer(lower: &str) -> bool { NAO_OFERECER.contains(&lower) }
/// Camada 2: pode fechar com aviso forte; devolve a linha de risco.
pub fn aviso_forte(lower: &str) -> Option<&'static str> {
    AVISO_FORTE.iter().find(|(n, _)| *n == lower).map(|(_, r)| *r)
}
pub fn is_closeable_name(lower: &str) -> bool {
    (CLOSEABLE.contains(&lower) || aviso_forte(lower).is_some())
        && !nao_fecha(lower)
        && !is_nao_oferecer(lower)
}
/// Regra de ouro: so fecha o que esta na lista conhecida.
pub fn is_closeable(lower: &str, pid: u32, meu_pid: u32, pai_pid: u32) -> bool {
    is_closeable_name(lower) && pid != meu_pid && pid != pai_pid
}
/// Conhecido fechável de verdade: nome na lista fechada/aviso
/// forte E identidade forte (caminho fora do Windows, sessão do
/// usuário, não-serviço, não-sistema). Nome genérico como serviço
/// ou na pasta do Windows não fecha como aplicativo de usuário.
pub fn pode_fechar_conhecido(proc: &Processo, meu_pid: u32, pai_pid: u32) -> bool {
    is_closeable(&proc.lower, proc.pid, meu_pid, pai_pid) && identidade_forte(proc)
}
/// O processo é mesmo quem abriu o Modo Foco? Com a identidade do
/// pai capturada na abertura, pid reusado por estranho não ganha
/// proteção; sem identidade capturada, só o pid confere (quem
/// chama deve passar a identidade quando tiver).
pub fn e_o_pai(
    proc: &Processo,
    pai_pid: u32,
    pai_identidade: Option<&crate::types::IdentidadeProcesso>,
) -> bool {
    if proc.pid != pai_pid || pai_pid == 0 {
        return false;
    }
    match pai_identidade {
        Some(esperada) => esperada.mesma(&proc.identidade()),
        None => true,
    }
}
pub fn pode_fechar_conhecido_com_pai(
    proc: &Processo,
    meu_pid: u32,
    pai_pid: u32,
    pai_identidade: Option<&crate::types::IdentidadeProcesso>,
) -> bool {
    is_closeable_name(&proc.lower)
        && proc.pid != meu_pid
        && !e_o_pai(proc, pai_pid, pai_identidade)
        && identidade_forte(proc)
}
pub fn dependencies_of(lower: &str) -> &'static [&'static str] {
    DEPENDENCIES.iter().find(|(k, _)| *k == lower).map(|(_, v)| *v).unwrap_or(&[])
}
/// Nomes mais tudo que eles precisam para rodar, em cadeia.
pub fn with_dependencies<'a>(names: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let mut result: BTreeSet<String> = names.into_iter().map(|n| n.to_lowercase()).collect();
    let mut fila: Vec<String> = result.iter().cloned().collect();
    while let Some(atual) = fila.pop() {
        for dep in dependencies_of(&atual) {
            if result.insert(dep.to_string()) { fila.push(dep.to_string()); }
        }
    }
    result
}
pub fn default_profiles() -> BTreeMap<String, Vec<String>> {
    DEFAULT_PROFILES.iter().map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect())).collect()
}
pub fn priority_level(nome: &str) -> Option<u32> {
    PRIORITY_LEVELS.iter().find(|(k, _)| *k == nome).map(|(_, v)| *v)
}
/// Aplicativo que pode entrar num perfil: lista fechada + dependencias.
pub fn aplicativos_conhecidos_perfil() -> BTreeSet<String> {
    let mut s: BTreeSet<String> = CLOSEABLE.iter().map(|x| x.to_string()).collect();
    for (nome, _) in AVISO_FORTE { s.insert(nome.to_string()); }
    for (k, deps) in DEPENDENCIES {
        s.insert(k.to_string());
        for d in *deps { s.insert(d.to_string()); }
    }
    s
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn contagens() {
        assert_eq!(CLOSEABLE.len(), 126);
        assert_eq!(PROTECTED.len(), 136);
        assert_eq!(SERVICOS_LAUNCHER_NAO_FECHAR.len(), 14);
        assert!(CLOSEABLE.iter().all(|c| !PROTECTED.contains(c)));
    }
    #[test] fn protegido_so_windows_antivirus_anticheat() {
        // Decisão de Josué (2026-12-31): o resto é do usuário.
        assert!(!PROTECTED.contains(&"jarvispalmas.exe"));
        assert!(CLOSEABLE.contains(&"jarvispalmas.exe"));
        // Snap (nome atual) e o nome antigo: conhecidos fechaveis,
        // nunca protegidos (decisao de Josue).
        assert!(CLOSEABLE.contains(&"snap.exe"));
        assert!(!PROTECTED.contains(&"snap.exe"));
        for nome in ["python.exe","radeonsoftware.exe"] {
            assert!(!PROTECTED.contains(&nome), "{nome}");
            assert!(CLOSEABLE.contains(&nome), "{nome}");
        }
        // Runtime de automação: fechável (decisão dele), camada 2.
        for nome in ["codesyscontrol.exe","modbusdrv.exe"] {
            assert!(!PROTECTED.contains(&nome), "{nome}");
            assert!(aviso_forte(nome).is_some(), "{nome}");
            assert!(is_closeable_name(nome), "{nome}");
        }
        for nome in ["wudfhost.exe","trustedinstaller.exe","tiworker.exe",
                     "searchindexer.exe","dllhost.exe","backgroundtaskhost.exe",
                     "smartscreen.exe","consent.exe","logonui.exe","userinit.exe",
                     "credentialuibroker.exe","mpdefendercoreservice.exe",
                     "pnkbstra.exe","pnkbstrb.exe","faceit.exe",
                     "faceitservice.exe","faceitclient.exe"] {
            assert!(PROTECTED.contains(&nome), "{nome}");
        }
        assert!(CLOSEABLE.iter().all(|c| !PROTECTED.contains(c)));
    }
    #[test] fn tres_camadas_etapa10() {
        // Nunca fechar: acessibilidade, licença, hardware, buracos.
        for nome in ["narrator.exe","nvda.exe","jaws.exe","magnify.exe","osk.exe",
                     "hasplms.exe","codemeter.exe","lmgrd.exe","nvcontainer.exe",
                     "nvdisplay.container.exe","igfxcuiservice.exe",
                     "intelcphdcpsvc.exe","textinputhost.exe","shellhost.exe",
                     "lockapp.exe","dataexchangehost.exe","useroobebroker.exe",
                     "chxsmartscreen.exe","systemsettings.exe","modofoco.exe"] {
            assert!(is_protected(nome), "{nome}");
            assert!(!is_closeable_name(nome), "{nome}");
        }
        // Aviso forte: fechável, com linha de risco.
        assert_eq!(AVISO_FORTE.len(), 42);
        for (nome, risco) in AVISO_FORTE {
            assert!(!risco.is_empty(), "{nome}");
            assert!(is_closeable_name(nome), "{nome}");
            assert!(!is_protected(nome), "{nome}");
        }
        // Renascentes nem aparecem.
        for nome in ["searchhost.exe","securityhealthsystray.exe"] {
            assert!(is_nao_oferecer(nome), "{nome}");
            assert!(!is_closeable_name(nome), "{nome}");
            assert!(!is_protected(nome), "{nome}");
        }
        assert!(!CLOSEABLE.contains(&"eabackgroundservice.exe"));
        assert!(!is_protected("eabackgroundservice.exe"));
        assert!(is_servico_launcher("eabackgroundservice.exe"));
        assert!(nao_fecha("eabackgroundservice.exe"));
        assert!(CLOSEABLE.iter().all(|c| !NAO_OFERECER.contains(c)));
        assert!(AVISO_FORTE.iter().all(|(n, _)| !PROTECTED.contains(n) && !NAO_OFERECER.contains(n)));
    }
    #[test] fn servico_de_launcher_nunca_fecha_janela_fecha() {
        // Etapas 17 e 18 (decisão de Josué, caso EA): serviço em
        // segundo plano de launcher é nunca fechar; fechar quebra
        // o launcher inteiro. Não é protegido comum, porque pode
        // ser limitado e priorizado. A janela continua fechável.
        for nome in ["eabackgroundservice.exe","originwebhelperservice.exe",
                     "steamservice.exe","epicgamesupdater.exe",
                     "epiconlineserviceshost.exe","uplayservice.exe",
                     "upcelevationservice.exe","galaxyclientservice.exe",
                     "galaxycommunication.exe","gamingservices.exe",
                     "gamingservicesnet.exe","xboxappservices.exe",
                     "gameinputsvc.exe","gameinputredistservice.exe"] {
            assert!(!is_protected(nome), "{nome} não é protegido comum");
            assert!(is_servico_launcher(nome), "{nome}");
            assert!(nao_fecha(nome), "{nome}");
            assert!(!is_closeable_name(nome), "{nome}");
            assert!(!CLOSEABLE.contains(&nome), "{nome}");
            assert!(nome_servico_launcher(nome).is_some(), "{nome}");
        }
        // Anticheat continua protegido comum, sem a exceção.
        for nome in ["vgc.exe","vgk.exe"] {
            assert!(is_protected(nome), "{nome}");
            assert!(!is_servico_launcher(nome), "{nome}");
            assert!(nao_fecha(nome), "{nome}");
        }
        for nome in ["eadesktop.exe","ea app.exe","steam.exe",
                     "steamwebhelper.exe","epicgameslauncher.exe",
                     "epicwebhelper.exe","riotclientservices.exe"] {
            assert!(is_closeable_name(nome), "{nome} janela continua fechável");
            assert!(!is_protected(nome), "{nome}");
        }
    }
    #[test] fn desconhecido_nunca_fecha() {
        assert!(!is_closeable("qualquercoisa.exe", 10, 1, 2));
        assert!(!is_closeable("explorer.exe", 10, 1, 2));
        assert!(is_closeable("chrome.exe", 10, 1, 2));
        assert!(!is_closeable("chrome.exe", 1, 1, 2));
    }
    #[test] fn listas_completas_sem_duplicar_nem_cruzar() {
        use std::collections::BTreeSet;
        // Acessibilidade, licença e antivírus: nunca fechar.
        for nome in ["utilman.exe","atbroker.exe","voiceaccess.exe",
                     "livecaptions.exe","zoomtext.exe","dragon.exe",
                     "natspeak.exe","sppsvc.exe","osppsvc.exe",
                     "adsklicensingservice.exe","avp.exe","bdagent.exe",
                     "ekrn.exe","mbamservice.exe","ccsvchst.exe",
                     "mcshield.exe","savservice.exe","cmdagent.exe"] {
            assert!(is_protected(nome), "{nome}");
            assert!(!is_closeable_name(nome), "{nome}");
        }
        // Aviso forte novo: fechável com risco, inclusive o IDE do
        // CODESYS (projeto não salvo), que saiu da lista comum.
        for nome in ["codesys.exe","obs32.exe","streamlabs obs.exe",
                     "dockerd.exe","mariadbd.exe","nextcloud.exe",
                     "syncthing.exe","tailscaled.exe","zerotier-one_x64.exe",
                     "dashlane.exe","keeperpasswordmanager.exe"] {
            assert!(aviso_forte(nome).is_some(), "{nome}");
            assert!(is_closeable_name(nome), "{nome}");
            assert!(!CLOSEABLE.contains(&nome), "{nome} só na camada 2");
        }
        // Sem duplicado dentro de cada lista e sem interseção
        // entre camadas.
        let protegido: BTreeSet<&str> = PROTECTED.iter().copied().collect();
        let fechavel: BTreeSet<&str> = CLOSEABLE.iter().copied().collect();
        let aviso: BTreeSet<&str> = AVISO_FORTE.iter().map(|(n, _)| *n).collect();
        let renascente: BTreeSet<&str> = NAO_OFERECER.iter().copied().collect();
        assert_eq!(protegido.len(), PROTECTED.len());
        assert_eq!(fechavel.len(), CLOSEABLE.len());
        assert_eq!(aviso.len(), AVISO_FORTE.len());
        assert_eq!(renascente.len(), NAO_OFERECER.len());
        assert!(protegido.is_disjoint(&fechavel));
        assert!(protegido.is_disjoint(&aviso));
        assert!(protegido.is_disjoint(&renascente));
        assert!(fechavel.is_disjoint(&aviso));
        assert!(fechavel.is_disjoint(&renascente));
        assert!(aviso.is_disjoint(&renascente));
        let servicos: BTreeSet<&str> = SERVICOS_LAUNCHER_NAO_FECHAR.iter().map(|(n, _)| *n).collect();
        assert_eq!(servicos.len(), SERVICOS_LAUNCHER_NAO_FECHAR.len());
        assert!(servicos.is_disjoint(&protegido));
        assert!(servicos.is_disjoint(&fechavel));
        assert!(servicos.is_disjoint(&aviso));
        assert!(servicos.is_disjoint(&renascente));
        // Fundo opcional é subconjunto do fechável comum.
        assert!(FUNDO_OPCIONAL.iter().all(|n| fechavel.contains(n)));
    }
    #[test] fn conhecido_como_servico_ou_sistema_nao_fecha() {
        let mut postgres = Processo::de_usuario(10, 0, "postgres.exe");
        assert!(pode_fechar_conhecido(&postgres, 1, 2), "banco do usuário fecha (aviso forte)");
        postgres.servico = Some(true);
        assert!(!pode_fechar_conhecido(&postgres, 1, 2), "banco como serviço não fecha");
        let mut code = Processo::de_usuario(11, 0, "code.exe");
        code.path = "C:\\Windows\\System32\\code.exe".into();
        assert!(!pode_fechar_conhecido(&code, 1, 2));
        code.path = "C:\\Apps\\code.exe".into();
        code.session = Some(0);
        assert!(!pode_fechar_conhecido(&code, 1, 2));
    }
    #[test] fn servico_de_launcher_exige_caminho_plausivel() {
        let mut real = Processo::de_usuario(10, 4, "eabackgroundservice.exe");
        real.path = "C:\\Program Files\\Electronic Arts\\EA Desktop\\EABackgroundService.exe".into();
        real.servico = Some(true); real.session = Some(0); real.is_system = Some(true);
        assert!(servico_launcher_conferido(&real), "serviço real continua limitável");
        let mut steam = Processo::de_usuario(11, 4, "steamservice.exe");
        steam.path = "D:\\Steam\\bin\\SteamService.exe".into();
        steam.servico = Some(true); steam.session = Some(0); steam.is_system = Some(true);
        assert!(servico_launcher_conferido(&steam), "instalação fora do padrão");
        let mut xbox = Processo::de_usuario(12, 4, "gamingservices.exe");
        xbox.path = "C:\\Program Files\\WindowsApps\\Microsoft.GamingServices_1\\GamingServices.exe".into();
        xbox.servico = Some(true); xbox.session = Some(0); xbox.is_system = Some(true);
        assert!(servico_launcher_conferido(&xbox));
        for caminho in [
            "C:\\Users\\x\\Downloads\\eabackgroundservice.exe",
            "C:\\Users\\x\\Desktop\\eabackgroundservice.exe",
            "C:\\Apps\\eabackgroundservice.exe",
            "C:\\Program Files\\Outra\\outracoisa.exe",
        ] {
            let mut falso = Processo::de_usuario(13, 4, "eabackgroundservice.exe");
            falso.path = caminho.into();
            assert!(!servico_launcher_conferido(&falso), "{caminho}");
            assert!(nao_fecha(&falso.lower), "nome da lista continua sem fechar");
        }
    }
    #[test] fn dependencias_em_cadeia() {
        let r = with_dependencies(["bf4.exe"]);
        assert!(r.contains("steamwebhelper.exe") && r.contains("ea app.exe"));
    }
    #[test] fn padrao_tem_steam_e_whatsapp() {
        let p = default_profiles();
        assert!(p["Battlefield solo"].contains(&"steamwebhelper.exe".to_string()));
        assert!(p["Battlefield + WhatsApp"].contains(&"whatsapp.root.exe".to_string()));
    }
}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    fn servico_real() -> Processo {
        let mut p = Processo::de_usuario(10, 4, "eabackgroundservice.exe");
        p.path = "C:\\Program Files\\Electronic Arts\\EA Desktop\\EABackgroundService.exe".into();
        p.servico = Some(true);
        p.session = Some(0);
        p.is_system = Some(true);
        p
    }
    #[test]
    fn servico_launcher_exige_sinais_e_ancora() {
        assert!(servico_launcher_conferido(&servico_real()));
        let mut falso = servico_real();
        falso.path =
            "C:\\Users\\x\\Program Files\\Electronic Arts\\EA Desktop\\EABackgroundService.exe"
                .into();
        assert!(!servico_launcher_conferido(&falso), "Program Files dentro de Users não ancora");
        let mut sessao = servico_real();
        sessao.session = Some(1);
        assert!(!servico_launcher_conferido(&sessao), "sessão do usuário não é serviço");
        let mut sem_criacao = servico_real();
        sem_criacao.criado_em = None;
        assert!(!servico_launcher_conferido(&sem_criacao));
        let mut pasta_errada = servico_real();
        pasta_errada.path = "C:\\Program Files\\Steam\\EABackgroundService.exe".into();
        assert!(!servico_launcher_conferido(&pasta_errada), "pasta de outro launcher");
        let mut nao_servico = servico_real();
        nao_servico.servico = Some(false);
        assert!(!servico_launcher_conferido(&nao_servico));
    }
    #[test]
    fn pai_reusado_nao_protege_estranho() {
        let pai = Processo::de_usuario(7, 0, "steam.exe");
        let identidade = pai.identidade();
        assert!(e_o_pai(&pai, 7, Some(&identidade)));
        let mut estranho = pai.clone();
        estranho.criado_em = Some(9_999_999);
        assert!(!e_o_pai(&estranho, 7, Some(&identidade)));
        assert!(pode_fechar_conhecido_com_pai(&estranho, 1, 7, Some(&identidade)));
    }
}
