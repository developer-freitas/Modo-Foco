//! Acessibilidade MSAA própria: a janela é desenhada à mão, então
//! o objeto acessível também é. Expõe os controles desenhados como
//! filhos simples do cliente, com nome, papel, estado
//! (marcado/desmarcado, desabilitado, focado), posição na tela e
//! navegação — em vez do objeto padrão, que só tinha o título.
//!
//! O que só Narrator/NVDA de verdade prova: a leitura em voz alta
//! de cada controle ao navegar com Tab e o anúncio da mudança de
//! foco/estado. Aqui fica a estrutura que eles consomem
//! (IAccessible via WM_GETOBJECT + NotifyWinEvent com child-id
//! distinto por controle).

use super::*;

// Constantes de papel/estado MSAA completas, nem todas usadas hoje.
#[allow(dead_code)]
const _MARCADOR: () = ();
use std::sync::atomic::{AtomicU32, Ordering};

pub(crate) const PAPEL_BOTAO: u32 = 0x2B; // ROLE_SYSTEM_PUSHBUTTON
pub(crate) const PAPEL_CAIXINHA: u32 = 0x2C; // ROLE_SYSTEM_CHECKBUTTON
pub(crate) const PAPEL_COMBO: u32 = 0x2E; // ROLE_SYSTEM_COMBOBOX
pub(crate) const PAPEL_ABA: u32 = 0x25; // ROLE_SYSTEM_PAGETAB
pub(crate) const PAPEL_LINK: u32 = 0x1E; // ROLE_SYSTEM_LINK
#[allow(dead_code)]
pub(crate) const PAPEL_TEXTO: u32 = 0x29; // ROLE_SYSTEM_STATICTEXT
const PAPEL_CLIENTE: u32 = 0x0A; // ROLE_SYSTEM_CLIENT

pub(crate) const ESTADO_MARCADO: u32 = 0x0000_0010; // STATE_SYSTEM_CHECKED
pub(crate) const ESTADO_DESABILITADO: u32 = 0x0000_0001; // STATE_SYSTEM_UNAVAILABLE
pub(crate) const ESTADO_FOCADO: u32 = 0x0000_0004; // STATE_SYSTEM_FOCUSED
pub(crate) const ESTADO_FOCAVEL: u32 = 0x0010_0000; // STATE_SYSTEM_FOCUSABLE
pub(crate) const ESTADO_SELECIONADO: u32 = 0x0000_0002; // STATE_SYSTEM_SELECTED
pub(crate) const ESTADO_EXPANDIDO: u32 = 0x0000_0200;
pub(crate) const ESTADO_RECOLHIDO: u32 = 0x0000_0400;

/// Um controle desenhado, como o leitor de tela o enxerga.
/// `ret` em coordenadas da tela.
#[derive(Clone, Debug)]
pub(crate) struct FilhoAcessivel {
    pub nome: String,
    pub papel: u32,
    pub estado: u32,
    pub ret: RECT,
    pub focado: bool,
}

/// Foto acessível da janela/diálogo num instante.
#[derive(Clone, Debug)]
pub(crate) struct FotoAcessivel {
    pub nome: String,
    pub filhos: Vec<FilhoAcessivel>,
}

const VT_EMPTY: u16 = 0;
const VT_I4: u16 = 3;
#[allow(dead_code)]
const VT_BSTR: u16 = 8;

#[repr(C)]
#[derive(Clone, Copy)]
struct Variante {
    vt: u16,
    reservado: [u16; 3],
    dados: [u64; 2],
}

impl Variante {
    fn vazia() -> Variante {
        Variante {
            vt: VT_EMPTY,
            reservado: [0; 3],
            dados: [0; 2],
        }
    }
    fn inteiro(valor: i32) -> Variante {
        let mut v = Variante::vazia();
        v.vt = VT_I4;
        v.dados[0] = valor as u32 as u64;
        v
    }
    #[allow(dead_code)]
    fn texto(texto: &str) -> Variante {
        let mut v = Variante::vazia();
        v.vt = VT_BSTR;
        v.dados[0] = alocar_bstr(texto) as usize as u64;
        v
    }
    /// Child-id de uma variante de entrada (0 = o próprio objeto).
    fn filho(&self) -> Option<i32> {
        if self.vt == VT_I4 {
            Some(self.dados[0] as u32 as i32)
        } else if self.vt == VT_EMPTY {
            Some(0)
        } else {
            None
        }
    }
}

#[link(name = "oleaut32")]
extern "system" {
    fn SysAllocString(psz: *const u16) -> *mut u16;
}

fn alocar_bstr(texto: &str) -> *mut u16 {
    let unidades = largo(texto);
    // SAFETY: unidades UTF-16 com terminador vivas na chamada; o
    // BSTR devolvido passa a ser de quem recebe (COM libera).
    unsafe { SysAllocString(unidades.as_ptr()) }
}

const S_OK: i32 = 0;
const S_FALSE: i32 = 1;
const E_NOTIMPL: i32 = 0x8000_4001u32 as i32;
const E_INVALIDARG: i32 = 0x8007_0057u32 as i32;
const E_NOINTERFACE: i32 = 0x8000_4002u32 as i32;
const DISP_E_MEMBERNOTFOUND: i32 = 0x8002_0003u32 as i32;

struct Objeto {
    #[allow(dead_code)]
    vtable: *const Vtable,
    referencias: AtomicU32,
    hwnd: HWND,
    foto: FotoAcessivel,
}

#[repr(C)]
struct Vtable {
    query_interface: unsafe extern "system" fn(*mut Objeto, *const windows::core::GUID, *mut *mut core::ffi::c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut Objeto) -> u32,
    release: unsafe extern "system" fn(*mut Objeto) -> u32,
    get_type_info_count: unsafe extern "system" fn(*mut Objeto, *mut u32) -> i32,
    get_type_info: unsafe extern "system" fn(*mut Objeto, u32, u32, *mut *mut core::ffi::c_void) -> i32,
    get_ids_of_names: unsafe extern "system" fn(*mut Objeto, *const windows::core::GUID, *mut *mut u16, u32, u32, *mut i32) -> i32,
    invoke: unsafe extern "system" fn(*mut Objeto, i32, *const windows::core::GUID, u32, u16, *mut core::ffi::c_void, *mut Variante, *mut core::ffi::c_void, *mut u32) -> i32,
    get_acc_parent: unsafe extern "system" fn(*mut Objeto, *mut *mut core::ffi::c_void) -> i32,
    get_acc_child_count: unsafe extern "system" fn(*mut Objeto, *mut i32) -> i32,
    get_acc_child: unsafe extern "system" fn(*mut Objeto, Variante, *mut *mut core::ffi::c_void) -> i32,
    get_acc_name: unsafe extern "system" fn(*mut Objeto, Variante, *mut *mut u16) -> i32,
    get_acc_value: unsafe extern "system" fn(*mut Objeto, Variante, *mut *mut u16) -> i32,
    get_acc_description: unsafe extern "system" fn(*mut Objeto, Variante, *mut *mut u16) -> i32,
    get_acc_role: unsafe extern "system" fn(*mut Objeto, Variante, *mut Variante) -> i32,
    get_acc_state: unsafe extern "system" fn(*mut Objeto, Variante, *mut Variante) -> i32,
    get_acc_help: unsafe extern "system" fn(*mut Objeto, Variante, *mut *mut u16) -> i32,
    get_acc_help_topic: unsafe extern "system" fn(*mut Objeto, *mut *mut u16, Variante, *mut i32) -> i32,
    get_acc_keyboard_shortcut: unsafe extern "system" fn(*mut Objeto, Variante, *mut *mut u16) -> i32,
    get_acc_focus: unsafe extern "system" fn(*mut Objeto, *mut Variante) -> i32,
    get_acc_selection: unsafe extern "system" fn(*mut Objeto, *mut Variante) -> i32,
    get_acc_default_action: unsafe extern "system" fn(*mut Objeto, Variante, *mut *mut u16) -> i32,
    acc_select: unsafe extern "system" fn(*mut Objeto, i32, Variante) -> i32,
    acc_location: unsafe extern "system" fn(*mut Objeto, *mut i32, *mut i32, *mut i32, *mut i32, Variante) -> i32,
    acc_navigate: unsafe extern "system" fn(*mut Objeto, i32, Variante, *mut Variante) -> i32,
    acc_hit_test: unsafe extern "system" fn(*mut Objeto, i32, i32, *mut Variante) -> i32,
    acc_do_default_action: unsafe extern "system" fn(*mut Objeto, Variante) -> i32,
    put_acc_name: unsafe extern "system" fn(*mut Objeto, Variante, *mut u16) -> i32,
    put_acc_value: unsafe extern "system" fn(*mut Objeto, Variante, *mut u16) -> i32,
}

static VTABLE: Vtable = Vtable {
    query_interface,
    add_ref,
    release,
    get_type_info_count,
    get_type_info,
    get_ids_of_names,
    invoke,
    get_acc_parent,
    get_acc_child_count,
    get_acc_child,
    get_acc_name,
    get_acc_value,
    get_acc_description,
    get_acc_role,
    get_acc_state,
    get_acc_help,
    get_acc_help_topic,
    get_acc_keyboard_shortcut,
    get_acc_focus,
    get_acc_selection,
    get_acc_default_action,
    acc_select,
    acc_location,
    acc_navigate,
    acc_hit_test,
    acc_do_default_action,
    put_acc_name,
    put_acc_value,
};

fn iid_acessivel() -> windows::core::GUID {
    windows::core::GUID::from_u128(0x618736e0_3c3d_11cf_810c_00aa00389b71)
}

unsafe fn foto_de<'a>(this: *mut Objeto) -> Option<&'a FotoAcessivel> {
    if this.is_null() {
        None
    } else {
        Some(&(*this).foto)
    }
}

/// Filho pelo child-id (1..=n); None para o próprio objeto (0)
/// ou id fora da foto.
fn filho_da_foto<'a>(foto: &'a FotoAcessivel, id: i32) -> Option<&'a FilhoAcessivel> {
    if id <= 0 {
        return None;
    }
    foto.filhos.get((id - 1) as usize)
}

unsafe extern "system" fn query_interface(
    this: *mut Objeto,
    iid: *const windows::core::GUID,
    saida: *mut *mut core::ffi::c_void,
) -> i32 {
    if this.is_null() || iid.is_null() || saida.is_null() {
        return E_INVALIDARG;
    }
    let pedido = *iid;
    let conhecido = pedido == windows::core::GUID::from_u128(0x00000000_0000_0000_c000_000000000046)
        || pedido == windows::core::GUID::from_u128(0x00020400_0000_0000_c000_000000000046)
        || pedido == iid_acessivel();
    if !conhecido {
        *saida = std::ptr::null_mut();
        return E_NOINTERFACE;
    }
    *saida = this.cast();
    add_ref(this);
    S_OK
}

unsafe extern "system" fn add_ref(this: *mut Objeto) -> u32 {
    if this.is_null() {
        return 0;
    }
    (*this).referencias.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release(this: *mut Objeto) -> u32 {
    if this.is_null() {
        return 0;
    }
    let restantes = (*this).referencias.fetch_sub(1, Ordering::Relaxed) - 1;
    if restantes == 0 {
        drop(Box::from_raw(this));
    }
    restantes
}

unsafe extern "system" fn get_type_info_count(_this: *mut Objeto, saida: *mut u32) -> i32 {
    if saida.is_null() {
        return E_INVALIDARG;
    }
    *saida = 0;
    S_OK
}

unsafe extern "system" fn get_type_info(
    _this: *mut Objeto,
    _indice: u32,
    _idioma: u32,
    _saida: *mut *mut core::ffi::c_void,
) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn get_ids_of_names(
    _this: *mut Objeto,
    _iid: *const windows::core::GUID,
    _nomes: *mut *mut u16,
    _n: u32,
    _idioma: u32,
    _saida: *mut i32,
) -> i32 {
    DISP_E_MEMBERNOTFOUND
}

unsafe extern "system" fn invoke(
    _this: *mut Objeto,
    _membro: i32,
    _iid: *const windows::core::GUID,
    _idioma: u32,
    _bandeiras: u16,
    _parametros: *mut core::ffi::c_void,
    _resultado: *mut Variante,
    _excecao: *mut core::ffi::c_void,
    _arg_erro: *mut u32,
) -> i32 {
    DISP_E_MEMBERNOTFOUND
}

unsafe extern "system" fn get_acc_parent(
    this: *mut Objeto,
    saida: *mut *mut core::ffi::c_void,
) -> i32 {
    if saida.is_null() || this.is_null() {
        return E_INVALIDARG;
    }
    *saida = std::ptr::null_mut();
    // Pai é o objeto padrão da janela (OBJID_WINDOW = 0).
    match criar_objeto_padrao((*this).hwnd, 0) {
        Some(pai) => {
            *saida = pai;
            S_OK
        }
        None => S_FALSE,
    }
}

unsafe extern "system" fn get_acc_child_count(this: *mut Objeto, saida: *mut i32) -> i32 {
    if saida.is_null() {
        return E_INVALIDARG;
    }
    let Some(foto) = foto_de(this) else {
        return E_INVALIDARG;
    };
    *saida = foto.filhos.len() as i32;
    S_OK
}

unsafe extern "system" fn get_acc_child(
    this: *mut Objeto,
    filho: Variante,
    saida: *mut *mut core::ffi::c_void,
) -> i32 {
    if saida.is_null() {
        return E_INVALIDARG;
    }
    *saida = std::ptr::null_mut();
    let (Some(foto), Some(id)) = (foto_de(this), filho.filho()) else {
        return E_INVALIDARG;
    };
    // Filho simples: S_FALSE com saída nula, como manda o MSAA.
    if filho_da_foto(foto, id).is_some() {
        S_FALSE
    } else {
        E_INVALIDARG
    }
}

unsafe fn nome_para(
    this: *mut Objeto,
    filho: Variante,
    saida: *mut *mut u16,
    valor: bool,
) -> i32 {
    if saida.is_null() {
        return E_INVALIDARG;
    }
    *saida = std::ptr::null_mut();
    let (Some(foto), Some(id)) = (foto_de(this), filho.filho()) else {
        return E_INVALIDARG;
    };
    if id == 0 {
        if !valor {
            *saida = alocar_bstr(&foto.nome);
        }
        return S_OK;
    }
    match filho_da_foto(foto, id) {
        Some(f) => {
            if !valor {
                *saida = alocar_bstr(&f.nome);
            }
            S_OK
        }
        None => E_INVALIDARG,
    }
}

unsafe extern "system" fn get_acc_name(
    this: *mut Objeto,
    filho: Variante,
    saida: *mut *mut u16,
) -> i32 {
    nome_para(this, filho, saida, false)
}

unsafe extern "system" fn get_acc_value(
    this: *mut Objeto,
    filho: Variante,
    saida: *mut *mut u16,
) -> i32 {
    nome_para(this, filho, saida, true)
}

unsafe extern "system" fn get_acc_description(
    this: *mut Objeto,
    filho: Variante,
    saida: *mut *mut u16,
) -> i32 {
    nome_para(this, filho, saida, true)
}

unsafe extern "system" fn get_acc_role(
    this: *mut Objeto,
    filho: Variante,
    saida: *mut Variante,
) -> i32 {
    if saida.is_null() {
        return E_INVALIDARG;
    }
    let (Some(foto), Some(id)) = (foto_de(this), filho.filho()) else {
        return E_INVALIDARG;
    };
    *saida = if id == 0 {
        Variante::inteiro(PAPEL_CLIENTE as i32)
    } else {
        match filho_da_foto(foto, id) {
            Some(f) => Variante::inteiro(f.papel as i32),
            None => return E_INVALIDARG,
        }
    };
    S_OK
}

unsafe extern "system" fn get_acc_state(
    this: *mut Objeto,
    filho: Variante,
    saida: *mut Variante,
) -> i32 {
    if saida.is_null() {
        return E_INVALIDARG;
    }
    let (Some(foto), Some(id)) = (foto_de(this), filho.filho()) else {
        return E_INVALIDARG;
    };
    *saida = if id == 0 {
        Variante::inteiro(0)
    } else {
        match filho_da_foto(foto, id) {
            Some(f) => {
                let mut estado = f.estado;
                if f.focado {
                    estado |= ESTADO_FOCADO;
                }
                Variante::inteiro(estado as i32)
            }
            None => return E_INVALIDARG,
        }
    };
    S_OK
}

unsafe extern "system" fn get_acc_help(
    this: *mut Objeto,
    filho: Variante,
    saida: *mut *mut u16,
) -> i32 {
    nome_para(this, filho, saida, true)
}

unsafe extern "system" fn get_acc_help_topic(
    _this: *mut Objeto,
    saida: *mut *mut u16,
    _filho: Variante,
    _topico: *mut i32,
) -> i32 {
    if !saida.is_null() {
        *saida = std::ptr::null_mut();
    }
    S_FALSE
}

unsafe extern "system" fn get_acc_keyboard_shortcut(
    this: *mut Objeto,
    filho: Variante,
    saida: *mut *mut u16,
) -> i32 {
    nome_para(this, filho, saida, true)
}

unsafe extern "system" fn get_acc_focus(this: *mut Objeto, saida: *mut Variante) -> i32 {
    if saida.is_null() {
        return E_INVALIDARG;
    }
    let Some(foto) = foto_de(this) else {
        return E_INVALIDARG;
    };
    *saida = match foto.filhos.iter().position(|f| f.focado) {
        Some(i) => Variante::inteiro(i as i32 + 1),
        None => Variante::vazia(),
    };
    S_OK
}

unsafe extern "system" fn get_acc_selection(_this: *mut Objeto, saida: *mut Variante) -> i32 {
    if saida.is_null() {
        return E_INVALIDARG;
    }
    *saida = Variante::vazia();
    S_OK
}

unsafe extern "system" fn get_acc_default_action(
    this: *mut Objeto,
    filho: Variante,
    saida: *mut *mut u16,
) -> i32 {
    if saida.is_null() {
        return E_INVALIDARG;
    }
    *saida = std::ptr::null_mut();
    let (Some(foto), Some(id)) = (foto_de(this), filho.filho()) else {
        return E_INVALIDARG;
    };
    match filho_da_foto(foto, id) {
        Some(f) => {
            *saida = alocar_bstr(match f.papel {
                PAPEL_CAIXINHA => {
                    if f.estado & ESTADO_MARCADO != 0 {
                        "Desmarcar"
                    } else {
                        "Marcar"
                    }
                }
                PAPEL_COMBO => "Abrir",
                _ => "Pressionar",
            });
            S_OK
        }
        None => E_INVALIDARG,
    }
}

unsafe extern "system" fn acc_select(_this: *mut Objeto, _bandeiras: i32, _filho: Variante) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn acc_location(
    this: *mut Objeto,
    esquerda: *mut i32,
    topo: *mut i32,
    largura: *mut i32,
    altura: *mut i32,
    filho: Variante,
) -> i32 {
    if esquerda.is_null() || topo.is_null() || largura.is_null() || altura.is_null() {
        return E_INVALIDARG;
    }
    let (Some(foto), Some(id)) = (foto_de(this), filho.filho()) else {
        return E_INVALIDARG;
    };
    let ret = if id == 0 {
        // Cliente inteiro: retângulo da janela na tela.
        let mut r = RECT::default();
        if this.is_null()
            || windows::Win32::UI::WindowsAndMessaging::GetWindowRect((*this).hwnd, &mut r).is_err()
        {
            return E_INVALIDARG;
        }
        r
    } else {
        match filho_da_foto(foto, id) {
            Some(f) => f.ret,
            None => return E_INVALIDARG,
        }
    };
    *esquerda = ret.left;
    *topo = ret.top;
    *largura = largura_ret(ret);
    *altura = altura_ret(ret);
    S_OK
}

unsafe extern "system" fn acc_navigate(
    this: *mut Objeto,
    direcao: i32,
    inicio: Variante,
    saida: *mut Variante,
) -> i32 {
    // NAVDIR_FIRSTCHILD 7, LASTCHILD 8, NEXT 5, PREVIOUS 6.
    if saida.is_null() {
        return E_INVALIDARG;
    }
    let Some(foto) = foto_de(this) else {
        return E_INVALIDARG;
    };
    let n = foto.filhos.len() as i32;
    let atual = inicio.filho().unwrap_or(0);
    let destino = match direcao {
        7 => (n > 0).then_some(1),
        8 => (n > 0).then_some(n),
        5 => (atual >= 1 && atual < n).then_some(atual + 1),
        6 => (atual > 1 && atual <= n).then_some(atual - 1),
        _ => None,
    };
    match destino {
        Some(id) => {
            *saida = Variante::inteiro(id);
            S_OK
        }
        None => {
            *saida = Variante::vazia();
            S_FALSE
        }
    }
}

unsafe extern "system" fn acc_hit_test(
    this: *mut Objeto,
    x: i32,
    y: i32,
    saida: *mut Variante,
) -> i32 {
    if saida.is_null() {
        return E_INVALIDARG;
    }
    let Some(foto) = foto_de(this) else {
        return E_INVALIDARG;
    };
    *saida = match foto.filhos.iter().position(|f| contem(f.ret, x, y)) {
        Some(i) => Variante::inteiro(i as i32 + 1),
        None => Variante::inteiro(0),
    };
    S_OK
}

unsafe extern "system" fn acc_do_default_action(
    _this: *mut Objeto,
    _filho: Variante,
) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn put_acc_name(
    _this: *mut Objeto,
    _filho: Variante,
    _nome: *mut u16,
) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn put_acc_value(
    _this: *mut Objeto,
    _filho: Variante,
    _valor: *mut u16,
) -> i32 {
    E_NOTIMPL
}

/// oleacc carregado uma vez e guardado: nada de LoadLibraryW a
/// cada WM_GETOBJECT sem FreeLibrary.
fn modulo_oleacc() -> Option<windows::Win32::Foundation::HMODULE> {
    static MODULO: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let valor = *MODULO.get_or_init(|| {
        // SAFETY: nome vivo na chamada; módulo fica carregado pelo
        // processo (é do sistema, custo único).
        unsafe {
            windows::Win32::System::LibraryLoader::LoadLibraryW(PCWSTR(
                largo("oleacc.dll").as_ptr(),
            ))
            .map(|m| m.0 as usize)
            .unwrap_or(0)
        }
    });
    (valor != 0).then(|| windows::Win32::Foundation::HMODULE(valor as *mut core::ffi::c_void))
}

fn criar_objeto_padrao(hwnd: HWND, objeto_id: i32) -> Option<*mut core::ffi::c_void> {
    use windows::core::PCSTR;
    type CreateStd = unsafe extern "system" fn(
        HWND,
        i32,
        *const windows::core::GUID,
        *mut *mut core::ffi::c_void,
    ) -> i32;
    let modulo = modulo_oleacc()?;
    // SAFETY: módulo oleacc vivo; nome do procedimento estático.
    let proc_ = unsafe {
        windows::Win32::System::LibraryLoader::GetProcAddress(
            modulo,
            PCSTR(b"CreateStdAccessibleObject\0".as_ptr()),
        )
    }?;
    // SAFETY: assinatura documentada do oleacc.
    let criar: CreateStd = unsafe { std::mem::transmute(proc_) };
    let iid = iid_acessivel();
    let mut objeto: *mut core::ffi::c_void = std::ptr::null_mut();
    // SAFETY: hwnd e iid vivos; saída recebe o objeto com refcount.
    if unsafe { criar(hwnd, objeto_id, &iid, &mut objeto) } == S_OK && !objeto.is_null() {
        Some(objeto)
    } else {
        None
    }
}

/// Responde ao WM_GETOBJECT (OBJID_CLIENT) com o objeto próprio.
pub(crate) fn responder_get_object(hwnd: HWND, wparam: WPARAM, foto: FotoAcessivel) -> LRESULT {
    use windows::core::PCSTR;
    type LresultFrom = unsafe extern "system" fn(
        *const windows::core::GUID,
        WPARAM,
        *mut core::ffi::c_void,
    ) -> LRESULT;
    let Some(modulo) = modulo_oleacc() else {
        return LRESULT(0);
    };
    // SAFETY: módulo oleacc vivo; nome estático.
    let Some(proc_) = (unsafe {
        windows::Win32::System::LibraryLoader::GetProcAddress(
            modulo,
            PCSTR(b"LresultFromObject\0".as_ptr()),
        )
    }) else {
        return LRESULT(0);
    };
    // SAFETY: assinatura documentada do oleacc.
    let lresult: LresultFrom = unsafe { std::mem::transmute(proc_) };
    let objeto = Box::into_raw(Box::new(Objeto {
        vtable: &VTABLE,
        referencias: AtomicU32::new(1),
        hwnd,
        foto,
    }));
    let iid = iid_acessivel();
    // SAFETY: objeto com refcount 1; LresultFromObject guarda a
    // referência dele para o chamador.
    let resultado = unsafe { lresult(&iid, wparam, objeto.cast()) };
    // SAFETY: solta a nossa referência; a do LRESULT continua.
    unsafe { release(objeto) };
    resultado
}

/// Avisa o leitor de tela que o foco mudou para este child-id
/// (distinto por controle; 0 = a janela).
pub(crate) fn avisar_foco(hwnd: HWND, filho_id: i32) {
    // EVENT_OBJECT_FOCUS, OBJID_CLIENT.
    unsafe {
        windows::Win32::UI::Accessibility::NotifyWinEvent(0x8005, hwnd, -4, filho_id);
    }
}

/// Avisa mudança de estado (marcado/desmarcado) de um child-id.
pub(crate) fn avisar_estado(hwnd: HWND, filho_id: i32) {
    // EVENT_OBJECT_STATECHANGE, OBJID_CLIENT.
    unsafe {
        windows::Win32::UI::Accessibility::NotifyWinEvent(0x800A, hwnd, -4, filho_id);
    }
}
