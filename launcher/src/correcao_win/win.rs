// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O lado Windows: registro, SetupAPI/CfgMgr32, Vulkan e o processo elevado.

use std::io::Write;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Devices::DeviceAndDriverInstallation as cm;
use windows_sys::Win32::System::Registry as reg;

use super::*;

const CLASSE: &str = "{4d36e968-e325-11ce-bfc1-08002be10318}";
const CHAVE_CLASSE: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
const CHAVE_NOSSA: &str = r"SOFTWARE\AconteseAMDLegacy";

fn largo(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn texto_utf16(b: &[u8]) -> String {
    let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&u)
}

/// Uma chave aberta, fechada ao sair do escopo.
struct Chave(reg::HKEY);

impl Drop for Chave {
    fn drop(&mut self) {
        // SAFETY: a chave foi aberta por nós e não é usada depois.
        unsafe { reg::RegCloseKey(self.0) };
    }
}

impl Chave {
    fn abrir(raiz: reg::HKEY, caminho: &str, acesso: reg::REG_SAM_FLAGS) -> Result<Chave, u32> {
        let (c, mut h) = (largo(caminho), null_mut());
        // SAFETY: caminho terminado em zero; `h` recebe a chave.
        match unsafe { reg::RegOpenKeyExW(raiz, c.as_ptr(), 0, acesso, &mut h) } {
            0 => Ok(Chave(h)),
            e => Err(e),
        }
    }

    fn criar(raiz: reg::HKEY, caminho: &str, opcoes: reg::REG_OPEN_CREATE_OPTIONS) -> Result<Chave, String> {
        let (c, mut h) = (largo(caminho), null_mut());
        let acesso = reg::KEY_READ | reg::KEY_WRITE;
        // SAFETY: caminho terminado em zero; `h` recebe a chave; os ponteiros opcionais são nulos.
        let e = unsafe { reg::RegCreateKeyExW(raiz, c.as_ptr(), 0, null(), opcoes, acesso, null(), &mut h, null_mut()) };
        if e == 0 { Ok(Chave(h)) } else { Err(format!("Não deu para criar a chave {caminho} (erro {e}).")) }
    }

    fn ler(&self, nome: &str) -> Result<Valor, String> {
        let n = largo(nome);
        let (mut tipo, mut tam) = (0, 0);
        // SAFETY: primeira chamada só pede o tamanho.
        let e = unsafe { reg::RegQueryValueExW(self.0, n.as_ptr(), null(), &mut tipo, null_mut(), &mut tam) };
        if e == 2 {
            return Ok(None); // ERROR_FILE_NOT_FOUND
        }
        let mut b = vec![0u8; tam as usize];
        // SAFETY: `b` tem `tam` bytes.
        let e2 = unsafe { reg::RegQueryValueExW(self.0, n.as_ptr(), null(), &mut tipo, b.as_mut_ptr(), &mut tam) };
        if e != 0 || e2 != 0 {
            return Err(format!("Não deu para ler {nome} no registro (erro {}).", if e != 0 { e } else { e2 }));
        }
        b.truncate(tam as usize);
        Ok(Some((tipo, b)))
    }

    fn ler_texto(&self, nome: &str) -> Option<String> {
        self.ler(nome).ok()?.map(|(_, b)| texto_utf16(&b))
    }

    /// `None` apaga o valor.
    fn por(&self, nome: &str, valor: &Valor) -> Result<(), String> {
        let n = largo(nome);
        let e = match valor {
            // SAFETY: nome terminado em zero; `b` válido pelo tamanho passado.
            Some((tipo, b)) => unsafe { reg::RegSetValueExW(self.0, n.as_ptr(), 0, *tipo, b.as_ptr(), b.len() as u32) },
            // SAFETY: nome terminado em zero.
            None => match unsafe { reg::RegDeleteValueW(self.0, n.as_ptr()) } {
                2 => 0,
                e => e,
            },
        };
        if e == 0 { Ok(()) } else { Err(format!("Não deu para gravar {nome} no registro (erro {e}).")) }
    }

    fn por_texto(&self, nome: &str, texto: &str) -> Result<(), String> {
        let b = largo(texto).iter().flat_map(|c| c.to_le_bytes()).collect();
        self.por(nome, &Some((reg::REG_SZ, b)))
    }

    fn subchaves(&self) -> Vec<String> {
        let mut nomes = Vec::new();
        for i in 0.. {
            let mut b = [0u16; 256];
            let mut n = b.len() as u32;
            // SAFETY: `b` tem `n` posições; os ponteiros opcionais são nulos.
            let e = unsafe { reg::RegEnumKeyExW(self.0, i, b.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) };
            if e != 0 {
                break;
            }
            nomes.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        nomes
    }

    fn nomes_de_valores(&self) -> Vec<String> {
        let mut nomes = Vec::new();
        for i in 0.. {
            let mut b = [0u16; 512];
            let mut n = b.len() as u32;
            // SAFETY: `b` tem `n` posições; os ponteiros opcionais são nulos.
            let e = unsafe { reg::RegEnumValueW(self.0, i, b.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) };
            if e != 0 {
                break;
            }
            nomes.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        nomes
    }

    fn valores(&self) -> Result<[Valor; 3], String> {
        Ok([self.ler(NOMES[0])?, self.ler(NOMES[1])?, self.ler(NOMES[2])?])
    }
}

fn memoria_mb(c: &Chave) -> u64 {
    for nome in ["HardwareInformation.qwMemorySize", "HardwareInformation.MemorySize"] {
        if let Ok(Some((_, b))) = c.ler(nome) {
            let mut n = [0u8; 8];
            let t = b.len().min(8);
            n[..t].copy_from_slice(&b[..t]);
            return u64::from_le_bytes(n) >> 20;
        }
    }
    0
}

fn placas() -> Vec<Placa> {
    let Ok(classe) = Chave::abrir(reg::HKEY_LOCAL_MACHINE, CHAVE_CLASSE, reg::KEY_READ) else { return Vec::new() };
    classe
        .subchaves()
        .into_iter()
        .filter(|s| s.len() == 4 && s.bytes().all(|c| c.is_ascii_digit()))
        .filter_map(|s| {
            let c = Chave::abrir(classe.0, &s, reg::KEY_QUERY_VALUE).ok()?;
            Some(Placa {
                matching: c.ler_texto("MatchingDeviceId")?,
                nome: c.ler_texto("DriverDesc").unwrap_or_default(),
                driver: c.ler_texto("DriverVersion").unwrap_or_default(),
                vram_mb: memoria_mb(&c),
                valores: c.valores().ok()?,
                subchave: s,
            })
        })
        .collect()
}

/// Os adaptadores de vídeo ligados agora, com a janela que o Windows reservou para cada um.
fn presentes() -> Vec<Presente> {
    let mut lista = Vec::new();
    // SAFETY: a lista é destruída no fim; `info` tem `cbSize` preenchido; os buffers vão com o tamanho real.
    unsafe {
        let set = cm::SetupDiGetClassDevsW(&cm::GUID_DEVCLASS_DISPLAY, null(), null_mut(), cm::DIGCF_PRESENT);
        if set as isize == -1 {
            return lista;
        }
        let mut info = cm::SP_DEVINFO_DATA { cbSize: size_of::<cm::SP_DEVINFO_DATA>() as u32, ..Default::default() };
        let mut i = 0;
        while cm::SetupDiEnumDeviceInfo(set, i, &mut info) != 0 {
            i += 1;
            let propriedade = |qual| {
                let mut b = [0u8; 1024];
                let ok = cm::SetupDiGetDeviceRegistryPropertyW(set, &info, qual, null_mut(), b.as_mut_ptr(), 1024, null_mut());
                (ok != 0).then(|| texto_utf16(&b))
            };
            let Some(driver) = propriedade(cm::SPDRP_DRIVER) else { continue };
            let Some((classe, subchave)) = driver.rsplit_once('\\') else { continue };
            if !classe.eq_ignore_ascii_case(CLASSE) {
                continue;
            }
            let pdo = propriedade(cm::SPDRP_PHYSICAL_DEVICE_OBJECT_NAME);
            lista.push(Presente {
                subchave: subchave.to_owned(),
                nome: propriedade(cm::SPDRP_DEVICEDESC).unwrap_or_default(),
                janela_mb: janela_crivel(janela_cfgmgr(info.DevInst), pdo.and_then(|p| janela_resourcemap(&p))),
            });
        }
        cm::SetupDiDestroyDeviceInfoList(set);
    }
    lista
}

/// O Wine não tem `CM_Get_First_Log_Conf`: chamar derruba o programa.
fn no_wine() -> bool {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    let ntdll = largo("ntdll.dll");
    // SAFETY: a ntdll está sempre carregada; os nomes são terminados em zero.
    unsafe { GetProcAddress(GetModuleHandleW(ntdll.as_ptr()), c"wine_get_version".as_ptr().cast()).is_some() }
}

/// A maior faixa de memória alocada ao dispositivo, pelo CfgMgr32.
fn janela_cfgmgr(devinst: u32) -> Option<u64> {
    if no_wine() {
        return None;
    }
    let mut maior = 0u64;
    // SAFETY: cada identificador obtido é liberado uma vez; o buffer vai com o tamanho real.
    unsafe {
        let mut conf = 0usize;
        if cm::CM_Get_First_Log_Conf(&mut conf, devinst, cm::ALLOC_LOG_CONF) != cm::CR_SUCCESS {
            return None;
        }
        let mut anterior = conf;
        loop {
            let (mut des, mut tipo) = (0usize, 0);
            if cm::CM_Get_Next_Res_Des(&mut des, anterior, cm::ResType_All, &mut tipo, 0) != cm::CR_SUCCESS {
                break;
            }
            if anterior != conf {
                cm::CM_Free_Res_Des_Handle(anterior);
            }
            anterior = des;
            // MEM_DES e MEM_LARGE_DES começam iguais: contagem, tipo, base (byte 8) e fim (byte 16).
            if tipo == cm::ResType_Mem || tipo == cm::ResType_MemLarge {
                let mut b = [0u8; 512];
                if cm::CM_Get_Res_Des_Data(des, b.as_mut_ptr().cast(), b.len() as u32, 0) == cm::CR_SUCCESS {
                    let u64_em = |o: usize| u64::from_le_bytes(std::array::from_fn(|i| b[o + i]));
                    let (base, fim) = (u64_em(8), u64_em(16));
                    if fim > base {
                        maior = maior.max((fim - base).saturating_add(1) >> 20);
                    }
                }
            }
        }
        if anterior != conf {
            cm::CM_Free_Res_Des_Handle(anterior);
        }
        cm::CM_Free_Log_Conf_Handle(conf);
    }
    Some(maior).filter(|&m| m > 0)
}

/// A mesma informação pelo `HKLM\HARDWARE\RESOURCEMAP`, para quando o CfgMgr32 não lista a faixa acima de 4 GB.
fn janela_resourcemap(pdo: &str) -> Option<u64> {
    let raiz = Chave::abrir(reg::HKEY_LOCAL_MACHINE, r"HARDWARE\RESOURCEMAP\PnP Manager", reg::KEY_READ).ok()?;
    let alvo = format!("{pdo}.Raw");
    let mut maior = None;
    for sub in raiz.subchaves() {
        let Ok(c) = Chave::abrir(raiz.0, &sub, reg::KEY_READ) else { continue };
        for nome in c.nomes_de_valores() {
            if nome.eq_ignore_ascii_case(&alvo)
                && let Ok(Some((_, b))) = c.ler(&nome)
            {
                maior = maior.max(maior_faixa_mb(&b));
            }
        }
    }
    maior
}

/// Quanto da memória da placa `device_id` o driver deixa a CPU ver, pelo Vulkan do sistema. Não cria dispositivo.
fn visivel_vulkan_mb(device_id: u32) -> Option<u64> {
    use std::ffi::c_void;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    #[repr(C)]
    struct Criar {
        tipo: u32,
        proximo: *const c_void,
        flags: u32,
        app: *const c_void,
        camadas: u32,
        nomes_camadas: *const *const u8,
        extensoes: u32,
        nomes_extensoes: *const *const u8,
    }
    type CriarFn = unsafe extern "system" fn(*const Criar, *const c_void, *mut *mut c_void) -> i32;
    type DestruirFn = unsafe extern "system" fn(*mut c_void, *const c_void);
    type ListarFn = unsafe extern "system" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32;
    type LerFn = unsafe extern "system" fn(*mut c_void, *mut u64);

    let dll = largo("vulkan-1.dll");
    // SAFETY: só a vulkan-1.dll de System32; as assinaturas acima são as da especificação do Vulkan 1.0; os buffers
    // de propriedades são maiores que as estruturas (824 e 520 bytes); a instância é destruída antes de sair.
    unsafe {
        let m = LoadLibraryExW(dll.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if m.is_null() {
            return None;
        }
        macro_rules! funcao {
            ($nome:literal, $tipo:ty) => {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, $tipo>(GetProcAddress(m, $nome.as_ptr().cast())?)
            };
        }
        let criar = funcao!(c"vkCreateInstance", CriarFn);
        let destruir = funcao!(c"vkDestroyInstance", DestruirFn);
        let listar = funcao!(c"vkEnumeratePhysicalDevices", ListarFn);
        let propriedades = funcao!(c"vkGetPhysicalDeviceProperties", LerFn);
        let memoria = funcao!(c"vkGetPhysicalDeviceMemoryProperties", LerFn);
        let info = Criar {
            tipo: 1, // VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO
            proximo: null(),
            flags: 0,
            app: null(),
            camadas: 0,
            nomes_camadas: null(),
            extensoes: 0,
            nomes_extensoes: null(),
        };
        let mut instancia = null_mut();
        if criar(&info, null(), &mut instancia) != 0 {
            return None;
        }
        let mut placas = [null_mut(); 16];
        let mut n = 16;
        let mut achadas = Vec::new();
        if listar(instancia, &mut n, placas.as_mut_ptr()) >= 0 {
            for &p in &placas[..n as usize] {
                let mut prop = [0u64; 256];
                propriedades(p, prop.as_mut_ptr());
                // vendorID no byte 8, deviceID no 12.
                if prop[1] != (u64::from(device_id) << 32 | 0x1002) {
                    continue;
                }
                let mut b = [0u64; 128];
                memoria(p, b.as_mut_ptr());
                let w: Vec<u32> = b.iter().flat_map(|&v| [v as u32, (v >> 32) as u32]).collect();
                // w[0] = nº de tipos; 32 pares a partir de w[1]; w[65] = nº de heaps; heaps de 16 bytes em w[66].
                let tipos: Vec<_> = (0..(w[0] as usize).min(32)).map(|i| (w[1 + 2 * i], w[2 + 2 * i])).collect();
                let heaps: Vec<_> = (0..(w[65] as usize).min(16))
                    .map(|i| (u64::from(w[66 + 4 * i]) | u64::from(w[67 + 4 * i]) << 32, w[68 + 4 * i]))
                    .collect();
                achadas.push(heap_visivel_mb(&tipos, &heaps));
            }
        }
        destruir(instancia, null());
        // Duas placas iguais: não dá para saber qual é qual.
        match achadas[..] {
            [uma] => uma,
            _ => None,
        }
    }
}

fn caminho_estado(subchave: &str) -> String {
    format!(r"{CHAVE_NOSSA}\CorrecaoJanela\{subchave}")
}

fn caminho_pendente() -> String {
    format!(r"{CHAVE_NOSSA}\CorrecaoPendente")
}

struct Estado {
    originais: [Valor; 3],
    copia: Option<PathBuf>,
}

/// O que guardamos para esta subchave, se estiver completo e for da mesma placa.
fn ler_estado(raiz: reg::HKEY, caminho: &str, matching: &str) -> Option<Estado> {
    let c = Chave::abrir(raiz, caminho, reg::KEY_READ).ok()?;
    if dword(&c.ler("Completo").ok()?) != Some(1) || !c.ler_texto("Placa")?.eq_ignore_ascii_case(matching) {
        return None;
    }
    let antes = |i: usize| c.ler(&format!("antes_{}", NOMES[i])).ok();
    Some(Estado { originais: [antes(0)?, antes(1)?, antes(2)?], copia: c.ler_texto("Copia").map(PathBuf::from) })
}

fn gravar_estado(raiz: reg::HKEY, caminho: &str, matching: &str, e: &Estado) -> Result<(), String> {
    let c = Chave::criar(raiz, caminho, reg::REG_OPTION_NON_VOLATILE)?;
    // `Completo` sai primeiro e volta por último: um estado pela metade não vale.
    c.por("Completo", &None)?;
    for (nome, v) in NOMES.iter().zip(&e.originais) {
        c.por(&format!("antes_{nome}"), v)?;
    }
    c.por_texto("Placa", matching)?;
    if let Some(copia) = &e.copia {
        c.por_texto("Copia", &copia.display().to_string())?;
    }
    c.por("Completo", &Some((DWORD, 1u32.to_le_bytes().to_vec())))?;
    // SAFETY: chave aberta; garante o estado no disco antes de mexer no driver.
    unsafe { reg::RegFlushKey(c.0) };
    Ok(())
}

fn apagar_chave(raiz: reg::HKEY, caminho: &str) {
    let c = largo(caminho);
    // SAFETY: caminho terminado em zero; apaga só a chave indicada (sem subchaves).
    unsafe { reg::RegDeleteKeyW(raiz, c.as_ptr()) };
}

fn pasta_do_sistema() -> Result<PathBuf, String> {
    let mut b = [0u16; 260];
    // SAFETY: o buffer tem o tamanho informado.
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(b.as_mut_ptr(), 260) } as usize;
    if n == 0 || n >= b.len() {
        return Err("Não achei a pasta do Windows.".into());
    }
    Ok(std::ffi::OsString::from_wide(&b[..n]).into())
}

/// Exporta a chave para um `.reg` e confere que o arquivo tem a chave dentro.
fn copiar_chave(nativo: &str, pasta: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(pasta).map_err(|e| format!("Não deu para criar a pasta da cópia: {e}"))?;
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let arquivo = pasta.join(format!("placa_antes_{agora}.reg"));
    let mut cmd = std::process::Command::new(pasta_do_sistema()?.join("reg.exe"));
    let ok = crate::sistema::sem_janela(&mut cmd)
        .arg("export")
        .arg(nativo)
        .arg(&arquivo)
        .arg("/y")
        .status()
        .is_ok_and(|s| s.success());
    let conteudo = std::fs::read(&arquivo).unwrap_or_default();
    let marca: Vec<u8> = "MatchingDeviceId".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let tem = conteudo.windows(marca.len()).any(|j| j == marca) || String::from_utf8_lossy(&conteudo).contains("MatchingDeviceId");
    if ok && tem { Ok(arquivo) } else { Err("A cópia de segurança do registro falhou; nada foi alterado.".into()) }
}

/// Onde as coisas ficam: o Windows de verdade ou, nos testes, uma árvore em HKCU.
struct Alvo {
    raiz: reg::HKEY,
    /// A subchave da placa, relativa a `raiz`.
    placa: String,
    /// O mesmo caminho como o `reg.exe` escreve.
    nativo: String,
    estado: String,
    pendente: String,
    copias: PathBuf,
}

#[cfg(test)]
thread_local!(static FALHAR_NA: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) });

/// Escreve os três valores e confere relendo.
fn escrever(c: &Chave, valores: &[Valor; 3]) -> Result<(), String> {
    for (i, (nome, v)) in NOMES.iter().zip(valores).enumerate() {
        #[cfg(test)]
        if FALHAR_NA.get() == Some(i) {
            FALHAR_NA.set(None);
            return Err("falha de teste".into());
        }
        let _ = i;
        c.por(nome, v)?;
    }
    if c.valores()? == *valores { Ok(()) } else { Err("O registro não ficou como foi escrito.".into()) }
}

/// Liga as três chaves. Se algo falhar no meio, volta ao que era.
fn aplicar_em(a: &Alvo) -> Result<(), String> {
    let c = Chave::abrir(a.raiz, &a.placa, reg::KEY_QUERY_VALUE | reg::KEY_SET_VALUE)
        .map_err(|e| format!("Não deu para abrir a chave da placa (erro {e}); nada foi alterado."))?;
    let matching = c.ler_texto("MatchingDeviceId").unwrap_or_default();
    let atuais = c.valores()?;
    let anterior = ler_estado(a.raiz, &a.estado, &matching);
    let copia = copiar_chave(&a.nativo, &a.copias)?;
    let novo = Estado {
        originais: originais(anterior.as_ref().map(|e| &e.originais), &atuais),
        copia: Some(copia),
    };
    gravar_estado(a.raiz, &a.estado, &matching, &novo)
        .map_err(|e| format!("{e} Os valores originais não puderam ser guardados; o driver não foi alterado."))?;

    let um: Valor = Some((DWORD, 1u32.to_le_bytes().to_vec()));
    let feito = escrever(&c, &[um.clone(), um.clone(), um]).and_then(|()| {
        // Volátil: o Windows apaga num reinício de verdade, e não no "Desligar" com Inicialização rápida.
        Chave::criar(a.raiz, &a.pendente, reg::REG_OPTION_VOLATILE).map(drop)
    });
    let Err(erro) = feito else { return Ok(()) };
    match escrever(&c, &atuais) {
        Ok(()) => {
            if anterior.is_none() {
                apagar_chave(a.raiz, &a.estado);
            }
            Err(format!("{erro} Voltei os valores que estavam antes."))
        }
        Err(volta) => Err(format!(
            "{erro} E não consegui voltar ao original ({volta}). Use Desfazer. Cópia: {}",
            novo.copia.map(|p| p.display().to_string()).unwrap_or_default()
        )),
    }
}

/// Devolve os valores guardados (ou o padrão medido). `Ok(false)`: não havia o que desfazer.
fn desfazer_em(a: &Alvo) -> Result<bool, String> {
    let c = Chave::abrir(a.raiz, &a.placa, reg::KEY_QUERY_VALUE | reg::KEY_SET_VALUE)
        .map_err(|e| format!("Não deu para abrir a chave da placa (erro {e}); nada foi alterado."))?;
    let matching = c.ler_texto("MatchingDeviceId").unwrap_or_default();
    let atuais = c.valores()?;
    let estado = ler_estado(a.raiz, &a.estado, &matching);
    // Nada nosso lá (nunca ligado, ou o driver novo já apagou): não sobrescreve o que o driver pôs.
    if atuais.iter().all(|v| dword(v) != Some(1)) {
        apagar_chave(a.raiz, &a.estado);
        apagar_chave(a.raiz, &a.pendente);
        return Ok(false);
    }
    copiar_chave(&a.nativo, &a.copias)?;
    let volta = estado.map_or_else(padrao_de_fabrica, |e| e.originais);
    if let Err(erro) = escrever(&c, &volta) {
        let _ = escrever(&c, &atuais);
        return Err(format!("{erro} O ajuste continua como estava; tente de novo."));
    }
    apagar_chave(a.raiz, &a.estado);
    apagar_chave(a.raiz, &a.pendente);
    Ok(true)
}

fn alvo_real(subchave: &str) -> Alvo {
    Alvo {
        raiz: reg::HKEY_LOCAL_MACHINE,
        placa: format!(r"{CHAVE_CLASSE}\{subchave}"),
        nativo: format!(r"HKLM\{CHAVE_CLASSE}\{subchave}"),
        estado: caminho_estado(subchave),
        pendente: caminho_pendente(),
        copias: crate::config::base_dir().join("copias_registro"),
    }
}

/// O diagnóstico, a subchave escolhida e quanto o driver mostra à CPU.
fn levantar() -> (Diagnostico, Option<String>, Option<u64>) {
    let (placas, presentes) = (placas(), presentes());
    let (p, janela_mb) = match escolher(&placas, &presentes) {
        Ok(achada) => achada,
        Err(motivo) => {
            // Mostra na tela a placa que está ligada, mesmo sem poder mexer nela.
            let p = presentes.first().and_then(|d| placas.iter().find(|p| p.subchave == d.subchave));
            let d = Diagnostico {
                placa: p.map_or_else(|| "não identificada".into(), |p| p.nome.clone()),
                device_id: p.and_then(|p| id_amd(&p.matching)).unwrap_or(0),
                driver: p.map(|p| p.driver.clone()).unwrap_or_default(),
                vram_mb: p.map_or(0, |p| p.vram_mb),
                janela_mb: presentes.first().and_then(|d| d.janela_mb),
                valores: [None; 3],
                veredito: Veredito::NaoPode(motivo),
                copia: None,
                feito_por_nos: false,
            };
            return (d, None, None);
        }
    };
    let device_id = id_amd(&p.matching).unwrap_or(0);
    let visivel = visivel_vulkan_mb(device_id);
    let estado = ler_estado(reg::HKEY_LOCAL_MACHINE, &caminho_estado(&p.subchave), &p.matching);
    let marcas = Marcas {
        guardado: estado.is_some(),
        pendente: Chave::abrir(reg::HKEY_LOCAL_MACHINE, &caminho_pendente(), reg::KEY_READ).is_ok(),
    };
    let d = Diagnostico {
        placa: p.nome.clone(),
        device_id,
        driver: p.driver.clone(),
        vram_mb: p.vram_mb,
        janela_mb,
        valores: std::array::from_fn(|i| dword(&p.valores[i])),
        veredito: decidir(p, janela_mb, visivel, marcas),
        feito_por_nos: marcas.guardado && p.valores.iter().any(|v| dword(v) == Some(1)),
        copia: estado.and_then(|e| e.copia),
    };
    (d, Some(p.subchave.clone()), visivel)
}

/// Só leitura, sem administrador.
pub fn diagnosticar() -> Diagnostico {
    levantar().0
}

pub fn gravar_diagnostico(arquivo: &Path) -> std::io::Result<()> {
    let (d, subchave, visivel) = levantar();
    let mb = |v: Option<u64>| v.map_or_else(|| "não medido".into(), |v| format!("{v} MB"));
    let mut t = format!(
        "placa: {}\r\ndevice_id: {:04X}\r\ndriver: {}\r\nsubchave: {}\r\nvram: {} MB\r\njanela reservada pelo Windows: {}\r\n\
         memória que o driver mostra à CPU (Vulkan): {}\r\n",
        d.placa,
        d.device_id,
        d.driver,
        subchave.as_deref().unwrap_or("-"),
        d.vram_mb,
        mb(d.janela_mb),
        mb(visivel),
    );
    for (nome, v) in NOMES.iter().zip(d.valores) {
        t += &format!("{nome}: {}\r\n", v.map_or_else(|| "não existe".into(), |v| v.to_string()));
    }
    t += &format!("feito pelo launcher: {}\r\nveredito: {:?}\r\n", d.feito_por_nos, d.veredito);
    if let Some(c) = &d.copia {
        t += &format!("cópia: {}\r\n", c.display());
    }
    std::fs::write(arquivo, t)
}

/// O trabalho do processo elevado. Descobre a placa sozinho; do processo sem privilégio só vem a ação.
fn fazer(acao: &str) -> Result<String, String> {
    let (d, subchave, _) = levantar();
    let sem_placa = || match &d.veredito {
        Veredito::NaoPode(m) => m.clone(),
        _ => "Não achei a placa.".into(),
    };
    match acao {
        "ligar" => match &d.veredito {
            Veredito::Precisa { .. } => {
                aplicar_em(&alvo_real(&subchave.ok_or_else(sem_placa)?))?;
                Ok("Ajuste gravado. Agora use Reiniciar no Windows (Desligar não basta).".into())
            }
            Veredito::JaFeita => Ok("O ajuste já está ligado; nada foi alterado.".into()),
            Veredito::ReinicioPendente => Ok("O ajuste já está gravado. Falta usar Reiniciar no Windows.".into()),
            Veredito::NaoPrecisa(m) | Veredito::NaoPode(m) => Err(format!("{m} Nada foi alterado.")),
        },
        "desligar" => {
            if desfazer_em(&alvo_real(&subchave.ok_or_else(sem_placa)?))? {
                Ok("Ajuste desfeito. Vale depois de usar Reiniciar no Windows.".into())
            } else {
                Ok("Não havia ajuste para desfazer; nada foi alterado.".into())
            }
        }
        _ => Err("Ação desconhecida.".into()),
    }
}

pub fn executar_elevado(acao: &str, resultado: &Path) -> i32 {
    // `create_new`: rodando como administrador, nunca sobrescreve um arquivo que já existe.
    let Ok(mut arquivo) = std::fs::OpenOptions::new().write(true).create_new(true).open(resultado) else { return 2 };
    let (cabeca, texto, codigo) = match fazer(acao) {
        Ok(t) => ("OK", t, 0),
        Err(t) => ("ERRO", t, 1),
    };
    if arquivo.write_all(format!("{cabeca}\n{texto}").as_bytes()).is_err() {
        return 2;
    }
    codigo
}

pub fn ligar() -> Result<String, String> {
    elevar("ligar")
}

pub fn desligar() -> Result<String, String> {
    elevar("desligar")
}

/// Relança este executável como administrador (UAC), espera e lê o que ele respondeu.
fn elevar(acao: &str) -> Result<String, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};

    let exe = std::env::current_exe().map_err(|e| format!("Não achei o próprio launcher: {e}"))?;
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let resultado = std::env::temp_dir().join(format!("acontese_correcao_{}_{agora}.txt", std::process::id()));
    let exe: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
    let verbo = largo("runas");
    let args = largo(&format!("--correcao-win {acao} \"{}\"", resultado.display()));
    crate::sistema::iniciar_thread();
    let mut codigo = u32::MAX;
    // SAFETY: estrutura zerada com `cbSize` e textos terminados em zero válidos durante a chamada; o processo
    // devolvido é esperado e fechado aqui.
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.lpVerb = verbo.as_ptr();
        info.lpFile = exe.as_ptr();
        info.lpParameters = args.as_ptr();
        if ShellExecuteExW(&mut info) == 0 {
            return Err(match GetLastError() {
                ERROR_CANCELLED => "Você não deu a permissão de administrador. Nada foi alterado.".into(),
                e => format!("Não deu para pedir a permissão de administrador (erro {e}). Nada foi alterado."),
            });
        }
        if !info.hProcess.is_null() {
            WaitForSingleObject(info.hProcess, INFINITE);
            GetExitCodeProcess(info.hProcess, &mut codigo);
            CloseHandle(info.hProcess);
        }
    }
    let resposta = std::fs::read_to_string(&resultado);
    let _ = std::fs::remove_file(&resultado);
    match resposta.as_deref().ok().and_then(|r| r.split_once('\n')) {
        Some(("OK", t)) => Ok(t.to_owned()),
        Some(("ERRO", t)) => Err(t.to_owned()),
        _ => Err(format!("O processo de administrador terminou sem resposta (código {codigo}). Rode o diagnóstico.")),
    }
}

#[cfg(test)]
mod tests;
