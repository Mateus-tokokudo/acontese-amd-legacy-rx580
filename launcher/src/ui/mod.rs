// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Janela principal nativa Win32 + Direct2D com o visual "Leonida":
//! - imagens de fundo (as do launcher, as do usuário e a arte da cópia do jogo dele) e painéis de vidro
//! - barra lateral com a marca, a navegação e o horizonte de Leonida no pé + barra superior arrastável
//! - barra fixa no pé da janela com a placa de vídeo e os atalhos (pasta do jogo, logs, configurações)
//! - Assistente de Primeiros Passos em 5 etapas
//! - 7 abas + tarefas com progresso + mouse, teclado e controle Xbox
//! - a janela só é redesenhada quando algo muda (mouse, tarefa, telemetria, animação)

mod gfx;
#[cfg_attr(windows, path = "janela/win.rs")]
#[cfg_attr(not(windows), path = "janela/linux.rs")]
mod janela;
pub mod opcoes;
mod projeto;
mod telas;
mod theme;
mod wizard;
mod instalar;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use crate::carros::{self, Carro, Situacao};
use crate::config::{self, Launcher};
use crate::hardware::{GpuVendor, HardwareInfo, ShaderHeapStatus};
use crate::profiles::Perfil;
use crate::saves::{FonteSaves, Origem, Partida};
use crate::setup::CacheStatus;
use crate::telemetry::LiveTelemetry;
use crate::sistema::{self, abrir_externo};
use crate::{atualizar, dialog, icone, larp_cfg, launch, mods, nvidia, profiles, saves, setup};
use gfx::{Alinha, Cor, Enquadra, Estilo, Gfx, Ret};
use theme::{EstiloBotao, ic};

const TOPO: f32 = 46.0;
const SIDEBAR_W: f32 = 216.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pagina {
    Inicio,
    Graficos,
    Controles,
    Saves,
    Mods,
    Telemetria,
    /// No Windows, os ajustes opcionais; no Linux, o Proton.
    Correcoes,
    Sistema,
}

impl Pagina {
    /// A navegação da barra lateral, nesta ordem (LB/RB e PgUp/PgDn também seguem ela).
    const ALL: [(Pagina, &str, &str); 8] = [
        (Pagina::Inicio, "Início", ic::CASA),
        (Pagina::Graficos, "Gráficos", ic::MONITOR),
        (Pagina::Controles, "Controles", ic::CONTROLE),
        (Pagina::Saves, "Saves", ic::SALVAR),
        (Pagina::Mods, "Mods", ic::PACOTE),
        (Pagina::Telemetria, "Desempenho", ic::PULSO),
        (Pagina::Correcoes, if cfg!(windows) { "Correções" } else { "Compatibilidade" }, ic::ESCUDO),
        (Pagina::Sistema, "Configurações", ic::ENGRENAGEM),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Campo {
    Dados,
    Cache,
    Logs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Acao {
    Aba(Pagina),
    SubAba(u8),
    /// Vai direto para uma sub-aba de outra página (ex.: "Ver changelog" leva a Configurações › Changelog).
    AbaSub(Pagina, u8),
    /// Abre um endereço no navegador (o repositório e a licença, no Sobre).
    AbrirLink(String),
    Jogar,
    Minimizar,
    Maximizar,
    Fechar,
    AbrirWizard(u8),
    WizardPasso(u8),
    WizardConcluir(bool),
    WizardPular,
    DetectarJogo,
    EscolherJogo,
    EscolherMotor,
    EscolherPasta(Campo),
    EscolherCapa,
    EscolherPluginNeural,
    AplicarPerfil(Perfil),
    /// Abre ou fecha a lista de idiomas do pé da barra lateral.
    MenuIdioma,
    DefinirIdioma(&'static str),
    CorrigirTudo,
    /// Mede de novo o que a página de correções mostra.
    Examinar,
    #[cfg(windows)]
    AceitarRiscos,
    #[cfg(windows)]
    CorrecaoLigar,
    #[cfg(windows)]
    CorrecaoDesligar,
    #[cfg(windows)]
    RadvLigar,
    #[cfg(windows)]
    RadvDesligar,
    #[cfg(not(windows))]
    PrepararProton,
    BaixarNvidia,
    BaixarAgility,
    AplicarNvProfile(u32),
    BaixarMotor,
    PreloadShaders,
    CancelarTarefa,
    MigrarSaves(usize),
    /// Escolhe a pasta de onde trazer os saves.
    ImportarSaves,
    ImportarZip,
    ProcurarSaves,
    /// Os três levam o `id` do carro.
    BaixarCarro(String),
    EscolherCarro(String),
    RemoverCarro(String),
    /// Para de esperar o arquivo chegar.
    CancelarCarro,
    /// Liga ou desliga um arquivo da pasta de mods, pelo nome.
    AlternarMod(String),
    RecarregarMods,
    /// Uma instalação achada pela busca ou um backup.
    ImportarDe(PathBuf),
    /// Um dos `saves::PRONTOS`.
    UsarPronto(usize),
    /// Fecha o aviso de que o port é gratuito.
    FecharAviso,
    CopiarPix,
    CiclarOpcao { chave: &'static str, passo: i32 },
    DefinirOpcao { chave: &'static str, valor: &'static str },
    ToggleBool { chave: &'static str },
    ResetarExtrasJogo,
    CriarControlsIni,
    AbrirControlsIni,
    AbrirPasta(String),
    CopiarMultiAi,
    ExportarZipLogs,
    AbrirPlayLog,
    ProcurarAtualizacao,
    InstalarAtualizacao,
    CriarAtalhos,
    CriarExeDireto,
    AbrirGuia,
    TrocarFundo,
    UsarFundoPadrao,
    VerificarDeNovo,
    ModInstalar,
    ModRemover,
    Desinstalar,
    // Só no instalador.
    InstPasso(u8),
    InstProcurar,
    InstDestino,
    InstMod,
    InstAtalhos,
    InstInstalar,
    InstAbrir,
}

pub struct Alvo {
    pub r: Ret,
    pub acao: Acao,
    pub focavel: bool,
}

#[derive(Clone)]
pub struct Foto {
    pub hw: HardwareInfo,
    pub pasta_ok: bool,
    pub pasta_msg: String,
    pub motor_ok: bool,
    pub motor_amd: bool,
    pub motor_atual: String,
    /// As bibliotecas do XeSS (à parte, da Intel) estão ao lado do motor.
    pub xess: bool,
    pub dlss_msg: Result<String, String>,
    pub agility_msg: Result<(), String>,
    pub cache: CacheStatus,
    pub saves_legados: Vec<FonteSaves>,
    /// As partidas desta instalação, da mais nova para a mais antiga.
    pub partidas: Vec<Partida>,
    /// Onde está cada backup, de quando é e a partida mais nova dele.
    pub backups: Vec<(PathBuf, u64, Option<Partida>)>,
    /// Na ordem de `carros::lista()`.
    pub carros: Vec<Situacao>,
    pub tem_carloader: bool,
    /// Os mods que a pessoa pôs na pasta.
    pub mods: Vec<String>,
    pub rodando: bool,
    /// As imagens de fundo, na ordem do rodízio (a imagem escolhida pelo usuário ou a pasta de fundos).
    pub fundos: Vec<String>,
    pub procurando_upd: bool,
    pub upd_conferida: bool,
    pub nova_versao: Option<atualizar::Versao>,
    pub erro_upd: Option<String>,
}

impl Default for Foto {
    fn default() -> Self {
        Self {
            hw: HardwareInfo {
                device_id: 0,
                sistema: String::new(),
                gpu_nome: "Detectando placa…".to_owned(),
                vendor: GpuVendor::Outro,
                driver_version: String::new(),
                gpu_temp_c: None,
                vram_mb: 0,
                ram_total_mb: 0,
                cpu_threads: 8,
                win_major: 10,
                win_build: 0,
                shader_heap: ShaderHeapStatus::Desconhecido,
                gpu_upload_suportado: false,
            },
            pasta_ok: false,
            pasta_msg: "Validando pasta…".to_owned(),
            motor_ok: false,
            motor_amd: false,
            motor_atual: String::new(),
            xess: false,
            dlss_msg: Err("verificando…".to_owned()),
            agility_msg: Err("verificando…".to_owned()),
            cache: CacheStatus::default(),
            saves_legados: Vec::new(),
            partidas: Vec::new(),
            backups: Vec::new(),
            carros: Vec::new(),
            tem_carloader: false,
            mods: Vec::new(),
            rodando: false,
            fundos: Vec::new(),
            procurando_upd: false,
            upd_conferida: false,
            nova_versao: None,
            erro_upd: None,
        }
    }
}

/// Uma instalação com saves que a busca encontrou.
pub struct Achado {
    pub origem: PathBuf,
    pub port: &'static str,
    pub ultima: Partida,
}

#[derive(Clone)]
struct Tarefa {
    titulo: String,
    texto: String,
    fracao: Option<f32>,
    cancelavel: bool,
}

struct Comum {
    cfg: Mutex<Launcher>,
    foto: Mutex<Foto>,
    tarefa: Mutex<Option<Tarefa>>,
    avisos: Mutex<Vec<(bool, String)>>,
    refresh_foto: AtomicBool,
    /// Sobe a cada `foto` nova: a tela só copia a foto quando ela muda.
    versao_foto: AtomicU64,
    cancelar: AtomicBool,
    /// O carro cujo download na página do autor está sendo esperado, e desde quando.
    esperando: Mutex<Option<(String, SystemTime)>>,
    exame: Mutex<Option<telas::Exame>>,
    /// O RADV acabou de passar no teste: a tela grava a escolha.
    radv_aprovado: AtomicBool,
    reiniciar: Mutex<Option<(PathBuf, String)>>,
    /// O instalador acabou de procurar o jogo.
    achado: Mutex<Option<Option<PathBuf>>>,
    /// O instalador terminou, com estes avisos.
    instalado: Mutex<Option<Vec<String>>>,
    /// O mod menu acabou de ser instalado (`true`) ou removido: a tela grava a escolha.
    mod_mudou: Mutex<Option<bool>>,
    /// A busca de saves terminou, com o que achou.
    saves_achados: Mutex<Option<Vec<Achado>>>,
}

fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Estado {
    pub cfg: Launcher,
    pub foto: Foto,
    pub tel: LiveTelemetry,
    pub pagina: Pagina,
    pub wizard_ativo: bool,
    pub wizard_etapa: u8,
    /// No instalador, as escolhas; `None` no launcher.
    pub inst: Option<instalar::Inst>,
    pub subaba: u8,
    pub scroll: f32,
    pub scroll_max: f32,
    pub mouse: Option<(f32, f32)>,
    pub foco_ret: Option<Ret>,
    tarefa: Option<Tarefa>,
    alvos: Vec<Alvo>,
    /// Quais alvos rolam com a página e a área em que ela aparece: fora dela não recebem clique, só o teclado.
    pub rolavel: Option<(std::ops::Range<usize>, Ret)>,
    foco: usize,
    /// A lista de idiomas está aberta.
    menu_idioma: bool,
    /// O que a página de correções mostra; `None` enquanto mede.
    exame: Option<telas::Exame>,
    /// A pessoa marcou que leu os riscos (vale só para esta visita à página).
    aceitou: bool,
    /// O que a última busca de saves achou; `None` antes de procurar.
    pub saves_achados: Option<Vec<Achado>>,
    /// O aviso de que o port é gratuito está na frente da tela.
    aviso_projeto: bool,
    teclado: bool,
    apertado: Option<Acao>,
    aviso: Option<(bool, String, Instant)>,
    escala: f32,
    /// A janela está maximizada (quem sabe é a janela do sistema).
    maximizada: bool,
    /// O que a janela do sistema tem de fazer depois da ação atual.
    pedidos: Vec<Pedido>,
    s: Arc<Comum>,
    last_tel_poll: Instant,
    /// Quando a aba atual abriu (o conteúdo aparece num fade curto).
    aba_desde: Instant,
    /// Até quando redesenhar sem parar (transições).
    animar_ate: Instant,
    foto_vista: u64,
    pub relogio: Instant,
    /// `--roteiro`: as teclas que ainda faltam apertar, e quando a próxima vale.
    roteiro: Vec<String>,
    roteiro_em: Instant,
}

impl Estado {
    pub fn ocupado(&self) -> bool {
        self.tarefa.is_some()
    }

    /// O `id` do carro cujo download está sendo esperado.
    pub fn carro_esperado(&self) -> Option<String> {
        trava(&self.s.esperando).as_ref().map(|e| e.0.clone())
    }

    pub fn hover_em(&self, r: &Ret) -> bool {
        self.mouse.is_some_and(|(mx, my)| r.contem(mx, my))
    }

    pub fn focado_em(&self, r: &Ret) -> bool {
        let perto = |f: Ret| [f.x - r.x, f.y - r.y, f.w - r.w, f.h - r.h].iter().all(|d| d.abs() < 0.5);
        self.teclado && self.foco_ret.is_some_and(perto)
    }

    /// O que está embaixo do ponto e recebe clique.
    fn alvo_em(&self, x: f32, y: f32) -> Option<&Alvo> {
        let escondido = |i: &usize| self.rolavel.as_ref().is_some_and(|(quais, area)| quais.contains(i) && !area.contem(x, y));
        self.alvos.iter().enumerate().rev().find(|(i, a)| a.r.contem(x, y) && !escondido(i)).map(|(_, a)| a)
    }

    /// Uma sobreposição cobre a tela: ficam só os botões da janela.
    fn so_da_janela(&mut self, n: usize) {
        self.alvos.truncate(n);
        self.rolavel = None;
    }

    /// Rola a página até o alvo focado aparecer inteiro.
    fn mostrar_foco(&mut self) {
        let Some(mut r) = self.alvos.get(self.foco).map(|a| a.r) else { return };
        if let Some((_, area)) = self.rolavel.as_ref().filter(|(quais, _)| quais.contains(&self.foco)) {
            const FOLGA: f32 = 24.0;
            let sobra = (r.baixo() + FOLGA - area.baixo()).max(0.0) - (area.y + FOLGA - r.y).max(0.0);
            let nova = (self.scroll + sobra).clamp(0.0, self.scroll_max);
            r.y -= nova - self.scroll;
            self.scroll = nova;
        }
        self.foco_ret = Some(r);
    }

    fn avisar(&mut self, ok: bool, msg: impl Into<String>) {
        self.aviso = Some((ok, msg.into(), Instant::now()));
    }

    fn animar(&mut self, ms: u64) {
        self.animar_ate = self.animar_ate.max(Instant::now() + Duration::from_millis(ms));
    }

    fn trocar_tela(&mut self) {
        self.scroll = 0.0;
        self.foco = 0;
        self.aceitou = false;
        self.aba_desde = Instant::now();
        self.animar(260);
    }

    fn salvar_cfg(&mut self) {
        profiles::conferir(&mut self.cfg);
        // O instalador só grava quando a pessoa manda instalar.
        if self.inst.is_none() {
            if let Err(e) = self.cfg.save() {
                self.avisar(false, e);
            }
            let _ = larp_cfg::sincronizar_para_larp(&self.cfg);
        }
        *trava(&self.s.cfg) = self.cfg.clone();
        self.s.refresh_foto.store(true, Ordering::Relaxed);
    }
}

/// O que só a janela do sistema sabe fazer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pedido {
    Minimizar,
    /// Maximiza ou volta ao tamanho de antes.
    Maximizar,
    Fechar,
}

enum Modal {
    Jogo,
    Saves,
    SavesZip,
    Motor,
    Pasta(Campo),
    Capa,
    PluginNeural,
    ExeDireto,
    Destino,
    /// O pacote de um carro que a pessoa já baixou (o `id` dele).
    Carro(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tecla {
    Cima,
    Baixo,
    Esquerda,
    Direita,
    Confirmar,
    Voltar,
    Proximo,
    Anterior,
    AbaAnterior,
    AbaSeguinte,
    JogarAtalho,
}

struct App {
    gfx: Gfx,
    est: Estado,
}

/// Abre a janela e fica nela até o usuário fechar.
pub fn run(cfg: Launcher, atualizado: Option<String>) {
    janela::run(cfg, atualizado);
}

/// As telas do instalador, até a pessoa fechar.
pub fn run_instalador() {
    // Até o jogo aparecer, uma pasta só nossa: nada é lido nem gravado na de downloads.
    config::usar_pasta(&crate::instalador::pasta_do_usuario());
    let mut cfg = Launcher::default();
    cfg.definir_idioma(crate::i18n::do_sistema());
    profiles::aplicar(&mut cfg, Perfil::Balanceado);
    janela::run(cfg, None);
}

/// O caminho escolhido para `m` nas janelas de escolha do sistema; `None` se o usuário cancelou.
fn perguntar(dono: isize, m: &Modal) -> Option<String> {
    match m {
        Modal::Jogo => dialog::pick_folder(dono, "Escolha a pasta da instalação do jogo"),
        Modal::Motor => dialog::pick_file(dono, "Escolha o executável do motor", "Executáveis", "*.exe"),
        Modal::Saves => dialog::pick_folder(dono, "Escolha a pasta da outra instalação ou a dos saves"),
        Modal::SavesZip => dialog::pick_file(dono, "Escolha o ZIP com os saves", "Saves", "*.zip"),
        Modal::Destino => dialog::pick_folder(dono, "Escolha onde instalar o Acontese"),
        Modal::Pasta(_) => dialog::pick_folder(dono, "Escolha a pasta"),
        Modal::Capa => dialog::pick_file(dono, "Escolha uma imagem PNG ou JPG para capa", "Imagens", "*.png;*.jpg;*.jpeg"),
        Modal::Carro(id) => {
            let titulo = format!("Escolha o arquivo que você baixou: {}", carros::carro(id)?.arquivo);
            dialog::pick_file(dono, &titulo, "Pacotes de carro", "*.rar;*.zip")
        }
        Modal::PluginNeural => dialog::pick_folder(dono, "Escolha a pasta do plugin neural (DittoSR / futuro ANR)"),
        Modal::ExeDireto => dialog::save_file(
            dono,
            "Salvar executável de início direto",
            "Jogar-Direto.exe",
            "exe",
            "Executável Windows",
            "*.exe",
        ),
    }
}

impl App {
    fn novo(mut cfg: Launcher, atualizado: Option<String>, tela: gfx::Tela, escala: f32) -> Self {
        // Sincroniza eventuais alterações feitas no menu F10 dentro do jogo
        larp_cfg::importar_de_settings(&mut cfg);
        profiles::conferir(&mut cfg);
        crate::i18n::definir(&cfg.idioma);

        let pasta_ok = setup::validar_pasta_jogo(&cfg.game_dir).ok();
        let wizard_ativo = !cfg.wizard_done || !pasta_ok;

        let foto_inicial = fotografar(&cfg, false, None);
        let comum = Arc::new(Comum {
            cfg: Mutex::new(cfg.clone()),
            foto: Mutex::new(foto_inicial.clone()),
            tarefa: Mutex::new(None),
            avisos: Mutex::new(Vec::new()),
            refresh_foto: AtomicBool::new(true),
            versao_foto: AtomicU64::new(0),
            cancelar: AtomicBool::new(false),
            esperando: Mutex::new(None),
            exame: Mutex::new(None),
            radv_aprovado: AtomicBool::new(false),
            reiniciar: Mutex::new(None),
            achado: Mutex::new(None),
            instalado: Mutex::new(None),
            mod_mudou: Mutex::new(None),
            saves_achados: Mutex::new(None),
        });

        if let Some(v) = atualizado {
            trava(&comum.avisos).push((true, format!("Atualizado para a versão {v}.")));
        }

        // O RADV do pacote sai sozinho se houve uma queda de vídeo na última vez que o jogo abriu com ele.
        if let Some(aviso) = launch::conferir_queda_radv(&mut cfg) {
            *trava(&comum.cfg) = cfg.clone();
            trava(&comum.avisos).push((false, aviso.to_owned()));
        }
        vigiar(comum.clone());
        examinar(comum.clone());
        if atualizar::configurada() {
            procurar_atualizacao_bg(comum.clone());
        }

        let now = Instant::now();
        let aviso_projeto = cfg.aviso_visto != atualizar::versao_atual();
        let mut app = App {
            gfx: Gfx::nova(tela),
            est: Estado {
                cfg,
                foto: foto_inicial,
                tel: LiveTelemetry::default(),
                pagina: Pagina::Inicio,
                wizard_ativo,
                wizard_etapa: 1,
                inst: None,
                subaba: 0,
                scroll: 0.0,
                scroll_max: 0.0,
                mouse: None,
                foco_ret: None,
                tarefa: None,
                alvos: Vec::new(),
                rolavel: None,
                foco: 0,
                menu_idioma: false,
                exame: None,
                aceitou: false,
                saves_achados: None,
                aviso_projeto,
                teclado: false,
                apertado: None,
                aviso: None,
                escala,
                maximizada: false,
                pedidos: Vec::new(),
                s: comum,
                last_tel_poll: now - Duration::from_secs(5),
                aba_desde: now,
                animar_ate: now + Duration::from_millis(400),
                foto_vista: 0,
                relogio: now,
                roteiro: Vec::new(),
                roteiro_em: now,
            },
        };
        if crate::instalador::pacote().is_some() {
            app.est.wizard_ativo = true;
            app.est.aviso_projeto = false;
            app.est.inst = Some(instalar::Inst::nova());
            app.procurar_jogo();
        }
        app.abrir_em(&std::env::args().collect::<Vec<_>>());
        // Já no primeiro quadro: sem a lista, ele sairia com o pôr do sol desenhado.
        app.gfx.definir_fundos(&app.est.foto.fundos);
        app
    }

    #[cfg(not(windows))]
    pub fn cancelar_tarefa(&self) {
        self.est.s.cancelar.store(true, Ordering::Relaxed);
    }

    fn procurar_jogo(&mut self) {
        let Some(i) = self.est.inst.as_mut().filter(|i| !i.procurando) else { return };
        i.procurando = true;
        let s = self.est.s.clone();
        std::thread::spawn(move || {
            sistema::iniciar_thread();
            let achado = setup::procurar_jogo(Duration::from_secs(25), &AtomicBool::new(false));
            *trava(&s.achado) = Some(achado);
        });
    }

    /// O instalador fica sabendo onde está o jogo: decide o destino e, se já houver um Acontese lá, parte das escolhas dele.
    fn jogo_do_instalador(&mut self, jogo: &Path) {
        let est = &mut self.est;
        let Some(i) = est.inst.as_mut() else { return };
        let valida = setup::validar_pasta_jogo(&jogo.to_string_lossy()).ok();
        if valida {
            i.jogo_escolhido(jogo);
        } else {
            i.definir_destino(None);
        }
        self.destino_mudou();
        self.est.cfg.game_dir = jogo.to_string_lossy().into_owned();
        self.est.foto.pasta_ok = valida;
        self.est.salvar_cfg();
    }

    fn destino_mudou(&mut self) {
        let est = &mut self.est;
        let Some(i) = est.inst.as_mut() else { return };
        let mut idioma = est.cfg.idioma.clone();
        let jogo = std::mem::take(&mut est.cfg.game_dir);
        if i.atualizar {
            est.cfg = Launcher::load();
            if !i.idioma_clicado {
                idioma.clone_from(&est.cfg.idioma);
                crate::i18n::definir(&idioma);
            }
            i.modo = None;
            i.mod_menu = est.cfg.mod_menu && crate::instalador::mod_instalado();
        } else {
            est.cfg = Launcher::default();
            profiles::aplicar(&mut est.cfg, Perfil::Balanceado);
            i.modo = Some(Perfil::Balanceado);
        }
        est.cfg.definir_idioma(&idioma);
        est.cfg.game_dir = jogo;
    }

    /// `--tela <página>.<sub-aba>[.<rolagem>]` (`w<etapa>` = assistente, `i` = lista de idiomas, `a` = aviso do projeto) e `--idioma <tag>`:
    /// abre direto numa tela, sem gravar nada. Serve para fotografar as telas nos testes.
    fn abrir_em(&mut self, args: &[String]) {
        let valor = |nome: &str| args.iter().position(|a| a == nome).and_then(|i| args.get(i + 1));
        if let Some(tag) = valor("--idioma") {
            crate::i18n::definir(tag);
            if let Some(i) = &mut self.est.inst {
                i.idioma_clicado = true;
            }
        }
        // `--roteiro cima,ok,4,...`: percorre as telas sozinho, para testar o instalador inteiro. Um número são segundos parado.
        if let Some(r) = valor("--roteiro") {
            self.est.roteiro = r.split(',').rev().map(str::to_owned).collect();
        }
        let Some(tela) = valor("--tela") else { return };
        let e = &mut self.est;
        e.wizard_ativo = tela.starts_with('w');
        e.menu_idioma = tela == "i";
        e.aviso_projeto = tela == "a";
        if let Some(i) = &mut e.inst {
            i.etapa = tela.trim_start_matches('w').parse().unwrap_or(1).clamp(1, instalar::ULTIMA);
            e.wizard_ativo = true;
            return;
        }
        let n: Vec<usize> = tela.trim_start_matches('w').split('.').map(|p| p.parse().unwrap_or(0)).collect();
        if e.wizard_ativo {
            e.wizard_etapa = n[0].clamp(1, 5) as u8;
        } else {
            e.pagina = Pagina::ALL[n[0].min(Pagina::ALL.len() - 1)].0;
            e.subaba = n.get(1).copied().unwrap_or(0) as u8;
            e.scroll = n.get(2).copied().unwrap_or(0) as f32;
            // Já com o conteúdo, para a rolagem pedida valer.
            if e.pagina == Pagina::Correcoes {
                e.exame = Some(telas::examinar(&e.cfg, e.foto.hw.vendor));
            }
        }
    }

    /// Aplica o caminho escolhido em `perguntar`.
    fn escolhido(&mut self, m: Modal, caminho: String) {
        let est = &mut self.est;
        match m {
            Modal::Jogo if est.inst.is_some() => {
                let pasta = setup::ajustar_pasta(Path::new(&caminho));
                self.jogo_do_instalador(&pasta);
            }
            Modal::Destino => {
                let jogo = PathBuf::from(&est.cfg.game_dir);
                if let Some(i) = est.inst.as_mut() {
                    i.definir_destino(Some(crate::instalador::destino_escolhido(Path::new(&caminho), &jogo)));
                }
                self.destino_mudou();
                self.est.salvar_cfg();
            }
            Modal::Jogo => {
                est.cfg.game_dir = caminho;
                est.salvar_cfg();
                let st = setup::validar_pasta_jogo(&est.cfg.game_dir);
                est.avisar(st.ok(), st.mensagem());
            }
            Modal::Saves => iniciar_importar_saves(est.s.clone(), Origem::Pasta(caminho.into()), est.cfg.clone()),
            Modal::SavesZip => iniciar_importar_saves(est.s.clone(), Origem::Zip(caminho.into()), est.cfg.clone()),
            Modal::Carro(id) => {
                if let Some(c) = carros::carro(&id) {
                    *trava(&est.s.esperando) = None;
                    iniciar_carro(est.s.clone(), &est.cfg, c, Some(caminho.into()));
                }
            }
            Modal::Motor => {
                est.cfg.engine = caminho;
                est.salvar_cfg();
                est.avisar(true, "Caminho do motor atualizado.");
            }
            Modal::Pasta(campo) => {
                match campo {
                    Campo::Dados => est.cfg.data_dir = caminho,
                    Campo::Cache => est.cfg.cache_dir = caminho,
                    Campo::Logs => est.cfg.logs_dir = caminho,
                }
                est.salvar_cfg();
                est.avisar(true, "Pasta salva.");
            }
            Modal::Capa => {
                est.cfg.capa = caminho;
                est.salvar_cfg();
                est.avisar(true, "Imagem de fundo atualizada.");
            }
            Modal::PluginNeural => {
                est.cfg.neural_plugin_path = caminho;
                est.salvar_cfg();
                est.avisar(true, "Slot de plugin neural atualizado.");
            }
            Modal::ExeDireto => {
                est.salvar_cfg();
                let exe = std::env::current_exe().unwrap_or_else(|_| config::exe_dir().join(config::NOME_EXE));
                match icone::criar_exe_direto(&exe, Path::new(&caminho)) {
                    Ok(salvo) => est.avisar(true, format!("Executável direto criado em {}", salvo.display())),
                    Err(e) => est.avisar(false, e),
                }
            }
        }
    }
}

impl App {
    /// Se a última partida com o RADV do pacote derrubou o vídeo, volta ao driver normal, avisa e devolve `true`.
    fn queda_do_radv(&mut self) -> bool {
        if let Some(aviso) = launch::conferir_queda_radv(&mut self.est.cfg) {
            *trava(&self.est.s.cfg) = self.est.cfg.clone();
            self.est.avisar(false, aviso);
            return true;
        }
        false
    }

    /// Uma volta do relógio (a cada 33 ms); `true` se a tela precisa ser redesenhada.
    fn tick(&mut self) -> bool {
        let mut sujo = false;
        // A foto de background só é copiada quando muda.
        if let Some(e) = self.est.s.exame.try_lock().ok().and_then(|mut g| g.take()) {
            self.est.exame = Some(e);
            sujo = true;
        }
        if !self.est.roteiro.is_empty() && Instant::now() >= self.est.roteiro_em && !self.est.ocupado() {
            let passo = self.est.roteiro.pop().unwrap_or_default();
            let pausa = passo.parse::<f32>().unwrap_or(0.4);
            self.est.roteiro_em = Instant::now() + Duration::from_secs_f32(pausa);
            let t = match passo.as_str() {
                "cima" => Some(Tecla::Cima),
                "ok" => Some(Tecla::Confirmar),
                _ => None,
            };
            // Num roteiro de teste, a janela de escolha pode segurar a tela.
            if let Some(m) = t.and_then(|t| self.navegar(t)).and_then(|a| self.executar(a))
                && let Some(caminho) = perguntar(0, &m)
            {
                self.escolhido(m, caminho);
            }
            sujo = true;
        }
        let achado = self.est.s.achado.try_lock().ok().and_then(|mut g| g.take());
        if let Some(achado) = achado {
            if let Some(i) = self.est.inst.as_mut() {
                i.procurando = false;
            }
            // Se a pessoa já escolheu uma pasta enquanto a busca corria, vale a dela.
            if let Some(jogo) = achado.filter(|_| !self.est.foto.pasta_ok) {
                self.jogo_do_instalador(&jogo);
            }
            sujo = true;
        }
        let instalado = self.est.s.instalado.try_lock().ok().and_then(|mut g| g.take());
        if let (Some(avisos), Some(i)) = (instalado, self.est.inst.as_mut()) {
            i.feito = Some(avisos);
            i.etapa = instalar::ULTIMA;
            // O que foi instalado pode usar outra pasta de saves (uma versão antiga que já estava ali).
            self.est.cfg = Launcher::load();
            *trava(&self.est.s.cfg) = self.est.cfg.clone();
            self.est.trocar_tela();
            sujo = true;
        }
        let mod_mudou = self.est.s.mod_mudou.try_lock().ok().and_then(|mut g| g.take());
        if let Some(tem) = mod_mudou {
            self.est.cfg.mod_menu = tem;
            self.est.salvar_cfg();
        }
        let achados = self.est.s.saves_achados.try_lock().ok().and_then(|mut g| g.take());
        if achados.is_some() {
            self.est.saves_achados = achados;
            sujo = true;
        }
        if self.est.s.radv_aprovado.swap(false, Ordering::Relaxed) {
            self.est.cfg.radv = true;
            self.est.salvar_cfg();
        }
        let versao = self.est.s.versao_foto.load(Ordering::Relaxed);
        let copia = if versao != self.est.foto_vista { self.est.s.foto.try_lock().ok().map(|g| g.clone()) } else { None };
        if let Some(foto) = copia {
            let acabou_de_fechar = self.est.foto.rodando && !foto.rodando;
            self.est.foto = foto;
            self.est.foto_vista = versao;

            if acabou_de_fechar {
                larp_cfg::importar_de_settings(&mut self.est.cfg);
                profiles::conferir(&mut self.est.cfg);
                let _ = self.est.cfg.save();
                *trava(&self.est.s.cfg) = self.est.cfg.clone();
                self.queda_do_radv();
            }
            sujo = true;
        }
        if let Ok(g) = self.est.s.tarefa.try_lock() {
            let nova = g.clone();
            drop(g);
            sujo |= nova.is_some() || self.est.tarefa.is_some();
            self.est.tarefa = nova;
        }
        let novo_aviso = self.est.s.avisos.try_lock().ok().and_then(|mut av| av.pop());
        if let Some((ok, msg)) = novo_aviso {
            self.est.avisar(ok, msg);
        }
        if let Ok(mut rei) = self.est.s.reiniciar.try_lock()
            && let Some((exe, tag)) = rei.take()
        {
            let _ = std::process::Command::new(exe).args(["--atualizado", &tag]).spawn();
            // Este launcher antigo fecha para o novo assumir.
            self.est.pedidos.push(Pedido::Fechar);
        }

        // Poll de telemetria a cada ~450 ms
        if self.est.last_tel_poll.elapsed() >= Duration::from_millis(450) {
            self.est.last_tel_poll = Instant::now();
            let antes = (self.est.tel.samples.len(), self.est.tel.latest().map(|s| s.uptime_ms), self.est.tel.log_alerts.len());
            let logs = self.est.cfg.logs_path();
            self.est.tel.poll(&logs.join("telemetry.jsonl"), &logs.join("play.log"));
            let depois = (self.est.tel.samples.len(), self.est.tel.latest().map(|s| s.uptime_ms), self.est.tel.log_alerts.len());
            sujo |= antes != depois;
            // Quem vai direto no Jogar também prepara: o motor segura o menu até terminar.
            // O registro pode ser de uma partida que terminou com o launcher fechado: a primeira linha diz se ainda vale.
            let driver = &launch::nome_do_driver(&self.est.cfg, &self.est.foto.hw);
            if self.est.tel.shaders_prontos && !self.est.foto.cache.prontos && self.est.tel.cabecalho == launch::cabecalho_do_registro(driver) {
                self.est.tel.shaders_prontos = false;
                let (s, cache, driver) = (self.est.s.clone(), self.est.cfg.cache_path(), driver.clone());
                std::thread::spawn(move || {
                    if setup::marcar_prontos_pela_partida(&cache, &driver) {
                        s.refresh_foto.store(true, Ordering::Relaxed);
                    }
                });
            }
        }

        // O aviso aparece e some com fade; expira após 5 s.
        if let Some((_, _, quando)) = &self.est.aviso {
            sujo = true;
            if quando.elapsed() >= Duration::from_secs(5) {
                self.est.aviso = None;
            }
        }

        self.gfx.definir_fundos(&self.est.foto.fundos);
        sujo |= self.gfx.tick_fundos();
        sujo |= Instant::now() < self.est.animar_ate;

        sujo
    }

    /// O ponto da janela (em pixels) nas medidas das telas, já espelhado em árabe.
    fn ponto(&self, px: f32, py: f32) -> (f32, f32) {
        (self.gfx.espelha_x(px / self.est.escala), py / self.est.escala)
    }

    fn mover(&mut self, px: f32, py: f32) -> bool {
        let fora = self.est.mouse.is_none();
        self.est.mouse = Some(self.ponto(px, py));
        self.est.teclado = false;
        fora
    }

    fn apertar(&mut self, px: f32, py: f32) {
        let (x, y) = self.ponto(px, py);
        self.est.mouse = Some((x, y));
        self.est.apertado = self.est.alvo_em(x, y).map(|a| a.acao.clone());
    }

    fn soltar_botao(&mut self, px: f32, py: f32) -> Option<Acao> {
        let (x, y) = self.ponto(px, py);
        let ap = self.est.apertado.take()?;
        let sobre = self.est.alvo_em(x, y).map(|a| &a.acao);
        (sobre == Some(&ap)).then_some(ap)
    }

    fn sobre_alvo(&self) -> bool {
        self.est.mouse.is_some_and(|(x, y)| self.est.alvo_em(x, y).is_some())
    }

    fn navegar(&mut self, t: Tecla) -> Option<Acao> {
        // Com o aviso do projeto na frente, só ele responde.
        let aviso = self.est.aviso_projeto && !self.est.ocupado();
        match t {
            Tecla::Voltar if aviso => return Some(Acao::FecharAviso),
            Tecla::JogarAtalho | Tecla::AbaAnterior | Tecla::AbaSeguinte if aviso => return None,
            Tecla::JogarAtalho => return Some(Acao::Jogar),
            _ => {}
        }
        self.est.teclado = true;
        let focaveis: Vec<usize> = self
            .est
            .alvos
            .iter()
            .enumerate()
            .filter(|(_, a)| a.focavel)
            .map(|(i, _)| i)
            .collect();
        match t {
            Tecla::AbaAnterior | Tecla::AbaSeguinte if !self.est.wizard_ativo => {
                let idx = Pagina::ALL.iter().position(|(p, _, _)| *p == self.est.pagina).unwrap_or(0);
                let next = if t == Tecla::AbaSeguinte {
                    (idx + 1) % Pagina::ALL.len()
                } else {
                    (idx + Pagina::ALL.len() - 1) % Pagina::ALL.len()
                };
                return Some(Acao::Aba(Pagina::ALL[next].0));
            }
            Tecla::Cima | Tecla::Anterior if !focaveis.is_empty() => {
                let pos = focaveis.iter().position(|&i| i == self.est.foco).unwrap_or(0);
                self.est.foco = focaveis[(pos + focaveis.len() - 1) % focaveis.len()];
            }
            Tecla::Baixo | Tecla::Proximo if !focaveis.is_empty() => {
                let pos = focaveis.iter().position(|&i| i == self.est.foco).unwrap_or(0);
                self.est.foco = focaveis[(pos + 1) % focaveis.len()];
            }
            Tecla::Esquerda | Tecla::Direita => {
                if let Some(a) = self.est.alvos.get(self.est.foco)
                    && let Acao::CiclarOpcao { chave, .. } = a.acao
                {
                    let passo = if (t == Tecla::Direita) != crate::i18n::rtl() { 1 } else { -1 };
                    return Some(Acao::CiclarOpcao { chave, passo });
                }
            }
            Tecla::Confirmar => {
                // O foco começa no botão de minimizar, que não é do teclado.
                if let Some(a) = self.est.alvos.get(self.est.foco).filter(|a| a.focavel) {
                    return Some(a.acao.clone());
                }
            }
            Tecla::Voltar if self.est.menu_idioma => return Some(Acao::MenuIdioma),
            Tecla::Voltar if self.est.inst.is_some() => {
                let etapa = self.est.inst.as_ref().map_or(1, |i| i.etapa);
                return (etapa > 1 && etapa < instalar::ULTIMA).then(|| Acao::InstPasso(etapa - 1));
            }
            Tecla::Voltar if self.est.wizard_ativo => {
                if self.est.wizard_etapa > 1 {
                    return Some(Acao::WizardPasso(self.est.wizard_etapa - 1));
                }
                return Some(Acao::WizardPular);
            }
            _ => {}
        }
        self.est.mostrar_foco();
        None
    }

    fn executar(&mut self, acao: Acao) -> Option<Modal> {
        match acao {
            Acao::Minimizar => self.est.pedidos.push(Pedido::Minimizar),
            Acao::Maximizar => self.est.pedidos.push(Pedido::Maximizar),
            Acao::Fechar => self.est.pedidos.push(Pedido::Fechar),
            Acao::Aba(p) => {
                if self.est.wizard_ativo || self.est.pagina != p {
                    self.est.subaba = 0;
                    self.est.trocar_tela();
                }
                self.est.wizard_ativo = false;
                self.est.pagina = p;
            }
            Acao::SubAba(n) => {
                if self.est.subaba != n {
                    self.est.subaba = n;
                    self.est.trocar_tela();
                }
            }
            Acao::AbaSub(p, n) => {
                if self.est.wizard_ativo || self.est.pagina != p || self.est.subaba != n {
                    self.est.trocar_tela();
                }
                self.est.wizard_ativo = false;
                self.est.pagina = p;
                self.est.subaba = n;
            }
            Acao::AbrirLink(url) => abrir_externo(&url),
            Acao::AbrirWizard(etapa) => {
                self.est.wizard_ativo = true;
                self.est.wizard_etapa = etapa.clamp(1, 5);
                self.est.trocar_tela();
            }
            Acao::WizardPasso(etapa) => {
                self.est.wizard_etapa = etapa.clamp(1, 5);
                self.est.trocar_tela();
            }
            Acao::WizardPular => {
                self.est.wizard_ativo = false;
                self.est.cfg.wizard_done = true;
                self.est.salvar_cfg();
                self.est.trocar_tela();
            }
            Acao::WizardConcluir(jogar_agora) => {
                self.est.trocar_tela();
                self.est.wizard_ativo = false;
                self.est.cfg.wizard_done = true;
                self.est.salvar_cfg();
                if jogar_agora {
                    return self.executar(Acao::Jogar);
                }
            }
            Acao::Jogar => {
                if self.est.ocupado() {
                    self.est.avisar(false, "Aguarde a tarefa atual terminar.");
                    return None;
                }
                // Na primeira vez no Linux, Jogar prepara o Proton (e instala o driver, se faltar) em vez de falhar.
                #[cfg(not(windows))]
                if crate::proton::estado() != crate::proton::Estado::Pronto || !crate::proton::tem_radv() {
                    iniciar_proton(self.est.s.clone());
                    return None;
                }
                if self.queda_do_radv() {
                    return None;
                }
                self.est.tel.reset();
                match launch::play(&self.est.cfg, &self.est.foto.hw) {
                    Ok(msg) => {
                        self.est.avisar(true, msg);
                        self.est.s.refresh_foto.store(true, Ordering::Relaxed);
                    }
                    Err(e) => self.est.avisar(false, e),
                }
            }
            Acao::DetectarJogo => {
                if let Some(pasta) = setup::descobrir_pasta_jogo() {
                    self.est.cfg.game_dir = pasta.to_string_lossy().into_owned();
                    self.est.salvar_cfg();
                    self.est.avisar(true, format!("Jogo detectado em {}", self.est.cfg.game_dir));
                } else {
                    self.est.avisar(false, "Não achei automaticamente. Clique em Escolher Pasta do Jogo.");
                }
            }
            Acao::EscolherJogo => return Some(Modal::Jogo),
            Acao::EscolherMotor => return Some(Modal::Motor),
            Acao::EscolherPasta(c) => return Some(Modal::Pasta(c)),
            Acao::EscolherCapa => return Some(Modal::Capa),
            Acao::EscolherPluginNeural => return Some(Modal::PluginNeural),
            Acao::CriarExeDireto => return Some(Modal::ExeDireto),
            Acao::AplicarPerfil(p) => {
                if self.est.inst.is_none() {
                    larp_cfg::guardar_personalizado(&self.est.cfg);
                }
                profiles::aplicar(&mut self.est.cfg, p);
                if let Some(i) = self.est.inst.as_mut() {
                    i.modo = Some(p);
                    if p.recomendado() {
                        self.est.salvar_cfg();
                        return None;
                    }
                }
                self.est.salvar_cfg();
                if p.recomendado() {
                    self.est.avisar(true, format!("Modo \"{}\" aplicado.", p.titulo()));
                } else {
                    self.est.avisar(false, "Ultra qualidade não é recomendado para jogar: é pesado demais para a RX 580 e existe só para desenvolvimento.");
                }
            }
            Acao::MenuIdioma => {
                self.est.menu_idioma = !self.est.menu_idioma;
                self.est.foco = 0;
            }
            Acao::DefinirIdioma(tag) => {
                self.est.menu_idioma = false;
                if let Some(i) = &mut self.est.inst {
                    i.idioma_clicado = true;
                }
                self.est.cfg.definir_idioma(tag);
                crate::i18n::definir(tag);
                self.est.salvar_cfg();
                self.est.trocar_tela();
            }
            Acao::CorrigirTudo => iniciar_corrigir_tudo(self.est.s.clone(), self.est.cfg.clone(), self.est.foto.hw.clone()),
            Acao::Examinar => {
                self.est.exame = None;
                examinar(self.est.s.clone());
            }
            #[cfg(windows)]
            Acao::AceitarRiscos => self.est.aceitou = !self.est.aceitou,
            #[cfg(windows)]
            Acao::CorrecaoLigar | Acao::CorrecaoDesligar => {
                // A segunda conferência do aceite: o botão pode ter sido acionado pelo teclado.
                if acao == Acao::CorrecaoLigar && !self.est.aceitou {
                    return None;
                }
                self.est.aceitou = false;
                iniciar_correcao(self.est.s.clone(), acao == Acao::CorrecaoLigar);
            }
            #[cfg(windows)]
            Acao::RadvLigar => {
                if self.est.aceitou {
                    self.est.aceitou = false;
                    iniciar_radv(self.est.s.clone(), self.est.cfg.clone(), self.est.foto.hw.vendor);
                }
            }
            #[cfg(windows)]
            Acao::RadvDesligar => {
                self.est.cfg.radv = false;
                self.est.salvar_cfg();
                self.est.avisar(true, "RADV desligado: o jogo volta a usar o driver da AMD.");
            }
            #[cfg(not(windows))]
            Acao::PrepararProton => iniciar_proton(self.est.s.clone()),
            Acao::BaixarNvidia => iniciar_baixar_nvidia(self.est.s.clone(), self.est.cfg.clone()),
            Acao::BaixarAgility => iniciar_baixar_agility(self.est.s.clone(), self.est.cfg.clone(), self.est.foto.hw.vendor),
            Acao::AplicarNvProfile(mb) => iniciar_nv_profile(self.est.s.clone(), self.est.cfg.clone(), mb),
            Acao::BaixarMotor => iniciar_instalar_atualizacao(self.est.s.clone(), None, self.est.cfg.game_dir.clone()),
            Acao::PreloadShaders => {
                if !self.queda_do_radv() {
                    iniciar_preload(self.est.s.clone(), self.est.cfg.clone(), self.est.foto.hw.clone());
                }
            }
            Acao::CancelarTarefa => {
                self.est.s.cancelar.store(true, Ordering::Relaxed);
            }
            Acao::MigrarSaves(idx) => {
                if let Some(src) = self.est.foto.saves_legados.get(idx).cloned() {
                    iniciar_importar_saves(self.est.s.clone(), Origem::Pasta(src.origem), self.est.cfg.clone());
                }
            }
            Acao::ImportarSaves => return Some(Modal::Saves),
            Acao::ImportarZip => return Some(Modal::SavesZip),
            Acao::BaixarCarro(id) => {
                if let Some(c) = carros::carro(&id) {
                    esperar_carro(self.est.s.clone(), self.est.cfg.clone(), c);
                }
            }
            Acao::EscolherCarro(id) => return Some(Modal::Carro(id)),
            Acao::RemoverCarro(id) => {
                if let Some(c) = carros::carro(&id) {
                    iniciar_carro(self.est.s.clone(), &self.est.cfg, c, None);
                }
            }
            Acao::CancelarCarro => *trava(&self.est.s.esperando) = None,
            Acao::AlternarMod(nome) => {
                mods::alternar(&mut self.est.cfg, &nome);
                self.est.salvar_cfg();
            }
            Acao::RecarregarMods => self.est.s.refresh_foto.store(true, Ordering::Relaxed),
            Acao::ProcurarSaves => iniciar_procurar_saves(self.est.s.clone(), self.est.cfg.clone()),
            Acao::ImportarDe(p) => iniciar_importar_saves(self.est.s.clone(), Origem::Pasta(p), self.est.cfg.clone()),
            Acao::UsarPronto(i) => iniciar_importar_saves(self.est.s.clone(), Origem::Pronto(i), self.est.cfg.clone()),
            Acao::FecharAviso => {
                self.est.aviso_projeto = false;
                self.est.foco = 0;
                self.est.cfg.aviso_visto = atualizar::versao_atual().to_owned();
                self.est.salvar_cfg();
                self.est.animar(260);
            }
            Acao::CopiarPix => {
                if sistema::copiar(projeto::PIX) {
                    self.est.avisar(true, "Chave Pix copiada. Valeu demais pela força!");
                } else {
                    self.est.avisar(false, "Não consegui copiar para a área de transferência.");
                }
            }
            Acao::CiclarOpcao { chave, passo } => {
                opcoes::ciclar(&mut self.est.cfg, chave, passo);
                self.est.salvar_cfg();
            }
            Acao::DefinirOpcao { chave, valor } => {
                if opcoes::atual(&self.est.cfg, chave) != valor {
                    opcoes::definir(&mut self.est.cfg, chave, valor);
                    self.est.salvar_cfg();
                }
            }
            Acao::ToggleBool { chave } => {
                toggle_bool(&mut self.est.cfg, chave);
                self.est.salvar_cfg();
                // O teste da placa na página é com o driver escolhido.
                if chave == "driver_ajustado" {
                    examinar(self.est.s.clone());
                }
            }
            Acao::ResetarExtrasJogo => {
                self.est.cfg.game_extras.clear();
                self.est.salvar_cfg();
                self.est.avisar(true, "Opções de qualidade do jogo restauradas para o padrão.");
            }
            Acao::CriarControlsIni => {
                match larp_cfg::gravar_controls_bind(&self.est.cfg, "sensitivity", &format!("{:.2}", self.est.cfg.mouse_sens)) {
                    Ok(()) => self.est.avisar(true, format!("controls.ini salvo em {}", larp_cfg::controls_ini_path(&self.est.cfg).display())),
                    Err(e) => self.est.avisar(false, e),
                }
            }
            Acao::AbrirControlsIni => {
                let p = larp_cfg::controls_ini_path(&self.est.cfg);
                if !p.is_file() {
                    let _ = larp_cfg::gravar_controls_bind(&self.est.cfg, "sensitivity", "1.0");
                }
                abrir_externo(&p.to_string_lossy());
            }
            Acao::TrocarFundo => {
                if !self.gfx.proximo_fundo() {
                    self.est.avisar(false, "Só há uma imagem de fundo. Coloque mais na pasta fundos\\ para alternar.");
                }
            }
            Acao::UsarFundoPadrao => {
                self.est.cfg.capa.clear();
                self.est.salvar_cfg();
                self.est.avisar(true, "Fundo personalizado removido.");
            }
            Acao::VerificarDeNovo => {
                self.est.s.refresh_foto.store(true, Ordering::Relaxed);
                self.est.avisar(true, "Verificando tudo de novo…");
            }
            Acao::AbrirPasta(p) => {
                let _ = std::fs::create_dir_all(&p);
                abrir_externo(&p);
            }
            Acao::CopiarMultiAi => {
                let txt = self.est.tel.resumo_multi_ia();
                if sistema::copiar(&txt) {
                    self.est.avisar(true, "Resumo Multi-IA copiado para a área de transferência!");
                } else {
                    self.est.avisar(false, "Não consegui copiar para a área de transferência.");
                }
            }
            Acao::ExportarZipLogs => iniciar_zip_logs(self.est.s.clone(), self.est.cfg.clone(), self.est.foto.hw.vendor),
            Acao::AbrirPlayLog => {
                let p = self.est.cfg.logs_path().join("play.log");
                if p.is_file() {
                    abrir_externo(&p.to_string_lossy());
                } else {
                    abrir_externo(&self.est.cfg.logs_path().to_string_lossy());
                }
            }
            Acao::ProcurarAtualizacao => {
                procurar_atualizacao_bg(self.est.s.clone());
                self.est.avisar(true, "Procurando uma versão nova…");
            }
            Acao::InstalarAtualizacao => {
                if let Some(v) = self.est.foto.nova_versao.clone() {
                    iniciar_instalar_atualizacao(self.est.s.clone(), Some(v), self.est.cfg.game_dir.clone());
                }
            }
            Acao::CriarAtalhos => {
                let exe = std::env::current_exe().unwrap_or_else(|_| config::exe_dir().join(config::NOME_EXE));

                match icone::criar_atalhos(&exe) {
                    Ok(_) if cfg!(windows) => self.est.avisar(true, "Atalhos criados na Área de Trabalho e Menu Iniciar!"),
                    Ok(_) => self.est.avisar(true, "Atalho criado no menu de aplicativos."),
                    Err(e) => self.est.avisar(false, e),
                }
            }
            Acao::ModInstalar => iniciar_mod(self.est.s.clone()),
            Acao::ModRemover => match crate::instalador::remover_mod() {
                Ok(()) => {
                    self.est.cfg.mod_menu = false;
                    self.est.salvar_cfg();
                    self.est.avisar(true, "Mod menu removido.");
                }
                Err(e) => self.est.avisar(false, e),
            },
            #[cfg(not(windows))]
            Acao::Desinstalar if !sistema::tem_dialogo() => self.est.avisar(false, crate::instalador::como_desinstalar()),
            Acao::Desinstalar => {
                // Outro processo pergunta e remove: este precisa fechar para o Windows deixar apagar o executável.
                let r = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--desinstalar").spawn());
                match r {
                    Ok(_) => self.est.pedidos.push(Pedido::Fechar),
                    Err(e) => self.est.avisar(false, format!("não deu para desinstalar: {e}")),
                }
            }
            Acao::InstPasso(n) => {
                if let Some(i) = self.est.inst.as_mut().filter(|i| i.feito.is_none()) {
                    i.etapa = n.clamp(1, instalar::ULTIMA - 1);
                    self.est.trocar_tela();
                }
            }
            Acao::InstProcurar => self.procurar_jogo(),
            Acao::InstDestino => return Some(Modal::Destino),
            Acao::InstMod => {
                if let Some(i) = self.est.inst.as_mut() {
                    i.mod_menu = !i.mod_menu;
                }
            }
            Acao::InstAtalhos => {
                if let Some(i) = self.est.inst.as_mut() {
                    i.atalhos = !i.atalhos;
                }
            }
            Acao::InstInstalar => {
                if let Some(i) = &self.est.inst
                    && let Some((destino, _)) = &i.destino
                {
                    let escolhas = crate::instalador::Escolhas {
                        jogo: PathBuf::from(&self.est.cfg.game_dir),
                        destino: destino.clone(),
                        idioma: Some(self.est.cfg.idioma.clone()),
                        modo: i.modo,
                        mod_menu: Some(i.mod_menu),
                        atalhos: i.atalhos,
                    };
                    iniciar_instalacao(self.est.s.clone(), escolhas);
                }
            }
            Acao::InstAbrir => {
                let destino = self.est.inst.as_ref().and_then(|i| i.destino.clone());
                if let Some((destino, _)) = destino {
                    match std::process::Command::new(destino.join(crate::instalador::NOME)).current_dir(&destino).spawn() {
                        Ok(_) => self.est.pedidos.push(Pedido::Fechar),
                        Err(e) => self.est.avisar(false, format!("não deu para abrir o launcher: {e}")),
                    }
                }
            }
            Acao::AbrirGuia => {
                let guia = config::base_dir().join("docs").join("configuracao.md");
                if guia.is_file() {
                    abrir_externo(&guia.to_string_lossy());
                } else {
                    self.est.wizard_ativo = true;
                    self.est.wizard_etapa = 1;
                }
            }
        }
        None
    }

    fn pintar(&mut self) {
        if !self.gfx.comecar(theme::FUNDO) {
            return;
        }
        let (w, h) = self.gfx.tamanho();
        let janela = Ret::new(0.0, 0.0, w, h);
        self.est.alvos.clear();
        self.est.rolavel = None;
        let heroi = self.est.inst.is_some() || (!self.est.wizard_ativo && self.est.pagina == Pagina::Inicio);
        let enq = if heroi { Enquadra::Heroi } else { Enquadra::Centro };

        // Fundo: a arte nítida na tela inicial e no instalador; desfocada e escurecida nas outras.
        if heroi {
            self.gfx.fundo(janela, janela, enq, false, 1.0);
            self.gfx.degrade(
                "veu_esquerda",
                &[(0.0, theme::FUNDO.a(0.97)), (0.3, theme::FUNDO.a(0.84)), (0.56, theme::FUNDO.a(0.3)), (0.78, theme::FUNDO.a(0.06)), (1.0, theme::FUNDO.a(0.0))],
                janela,
                0.0,
                (0.0, 0.0),
                (w, 0.0),
            );
            let baixo = Ret::new(0.0, h * 0.5, w, h * 0.5);
            self.gfx.degrade(
                "veu_baixo",
                &[(0.0, theme::FUNDO.a(0.0)), (0.45, theme::FUNDO.a(0.6)), (1.0, theme::FUNDO.a(0.97))],
                baixo,
                0.0,
                (0.0, baixo.y),
                (0.0, h),
            );
            // Uma sombra no alto, para os botões da janela aparecerem sobre a arte clara.
            let topo = Ret::new(SIDEBAR_W, 0.0, w - SIDEBAR_W, 84.0);
            self.gfx.degrade("veu_topo", &[(0.0, theme::FUNDO.a(0.62)), (1.0, theme::FUNDO.a(0.0))], topo, 0.0, (0.0, 0.0), (0.0, topo.baixo()));
        } else {
            self.gfx.fundo(janela, janela, enq, true, 1.0);
            self.gfx.degrade(
                "veu_paginas",
                &[(0.0, theme::FUNDO.a(0.5)), (1.0, theme::FUNDO.a(0.82))],
                janela,
                0.0,
                (0.0, 0.0),
                (0.0, h),
            );
        }

        // Botões da janela (os primeiros alvos: continuam valendo por cima de uma tarefa em andamento).
        let maxi = self.est.maximizada;
        let botoes = [
            (ic::MIN, Acao::Minimizar),
            (if maxi { ic::RESTAURAR } else { ic::MAX }, Acao::Maximizar),
            (ic::FECHAR, Acao::Fechar),
        ];
        let mut bx = w - 4.0 - 46.0 * 3.0;
        if heroi {
            // Na arte nítida os botões ganham uma base escura, para não sumirem em cima de partes claras.
            self.gfx.arredondado(Ret::new(bx - 6.0, -12.0, 46.0 * 3.0 + 10.0, 46.0), 12.0, theme::FUNDO.a(0.55));
        }
        for (icone, acao) in botoes {
            let r = Ret::new(bx, 0.0, 46.0, 34.0);
            let hover = self.est.hover_em(&r);
            let fechar = acao == Acao::Fechar;
            if hover {
                self.gfx.retangulo(r, if fechar { Cor::hex(0xE81123) } else { Cor(1.0, 1.0, 1.0, 0.09) });
            }
            self.gfx.texto_meio(icone, Estilo::IconeP, r, Alinha::Centro, if hover { theme::TEXTO } else { theme::TEXTO_DIM });
            self.est.alvos.push(Alvo { r, acao, focavel: false });
            bx += 46.0;
        }
        let n_janela = self.est.alvos.len();

        // Barra lateral de vidro.
        let sb = Ret::new(0.0, 0.0, SIDEBAR_W, h);
        if heroi {
            self.gfx.vidro(janela, sb, 0.0, enq);
        }
        self.gfx.retangulo(sb, theme::LATERAL);
        self.gfx.linha(SIDEBAR_W - 0.5, 0.0, SIDEBAR_W - 0.5, h, theme::BORDA, 1.0);

        self.gfx.logo_marca(Ret::new(14.0, 14.0, 50.0, 48.0));
        self.gfx.texto("ACONTESE", Estilo::Marca, Ret::new(70.0, 20.0, SIDEBAR_W - 80.0, 22.0), Alinha::Esq, theme::TEXTO);
        self.gfx.texto(
            &format!("AMD LEGACY · v{}", atualizar::versao_atual()),
            Estilo::Pequeno,
            Ret::new(70.0, 43.0, SIDEBAR_W - 80.0, 18.0),
            Alinha::Esq,
            theme::VERMELHO_AMD,
        );

        if let Some(i) = &self.est.inst {
            instalar::barra_lateral(&self.gfx, i);
        }
        let paginas = if self.est.inst.is_some() { &[][..] } else { &Pagina::ALL[..] };
        let mut ny = 88.0;
        // Numa janela baixa, os itens se apertam para não encostar no "Primeiros passos".
        let passo = ((h - 192.0 - ny) / Pagina::ALL.len() as f32).clamp(32.0, 46.0);
        for &(pag, nome, icone) in paginas {
            let r = Ret::new(14.0, ny, SIDEBAR_W - 28.0, passo - 4.0);
            let ativa = !self.est.wizard_ativo && self.est.pagina == pag;
            let hover = self.est.hover_em(&r);
            if ativa {
                self.gfx.degrade(
                    "nav_ativa",
                    &[(0.0, theme::ROSA.a(0.26)), (1.0, theme::LARANJA.a(0.05))],
                    r,
                    10.0,
                    (r.x, r.y),
                    (r.direita(), r.y),
                );
                let barra = Ret::new(r.x, r.y + 10.0, 3.0, r.h - 20.0);
                self.gfx.degrade("nav_barra", &[(0.0, theme::ROSA), (1.0, theme::LARANJA)], barra, 1.5, (0.0, barra.y), (0.0, barra.baixo()));
            } else if hover {
                self.gfx.arredondado(r, 10.0, theme::REALCE);
            }
            if self.est.focado_em(&r) {
                theme::foco(&self.gfx, r, 10.0);
            }
            let cor_ic = if ativa { theme::ROSA } else if hover { theme::TEXTO } else { theme::TEXTO_DIM };
            self.gfx.texto_meio(icone, Estilo::Icone, Ret::new(r.x + 12.0, r.y, 24.0, r.h), Alinha::Centro, cor_ic);
            self.gfx.texto_meio(
                nome,
                Estilo::Aba,
                Ret::new(r.x + 46.0, r.y, r.w - 52.0, r.h),
                Alinha::Esq,
                if ativa || hover { theme::TEXTO } else { theme::TEXTO_DIM },
            );
            self.est.alvos.push(Alvo { r, acao: Acao::Aba(pag), focavel: true });
            ny += passo;
        }

        // Pé da barra: o horizonte de Leonida (desenhado, não vem do jogo), o atalho para os
        // primeiros passos e a versão alinhada com a barra inferior. A placa foi para a barra inferior.
        let pe = Ret::new(0.0, h - 150.0, SIDEBAR_W - 1.0, 150.0);
        let r_wiz = Ret::new(14.0, pe.y - 42.0, SIDEBAR_W - 28.0, 34.0);
        if self.est.inst.is_none() {
        self.gfx.horizonte(pe, 0.6);
        theme::botao(
            &self.gfx,
            r_wiz,
            ic::AJUDA,
            "Primeiros passos",
            if self.est.wizard_ativo { EstiloBotao::Destaque } else { EstiloBotao::Fantasma },
            self.est.hover_em(&r_wiz),
            false,
        );
        if self.est.focado_em(&r_wiz) {
            theme::foco(&self.gfx, r_wiz, 8.0);
        }
        self.est.alvos.push(Alvo { r: r_wiz, acao: Acao::AbrirWizard(1), focavel: true });
        }

        // O idioma, logo acima da versão.
        let r_idi = Ret::new(14.0, h - 76.0, SIDEBAR_W - 28.0, 32.0);
        let (h_idi, aberto) = (self.est.hover_em(&r_idi), self.est.menu_idioma);
        self.gfx.arredondado(r_idi, 10.0, theme::FUNDO.a(0.6));
        self.gfx.contorno(r_idi, 10.0, if h_idi || aberto { theme::BORDA_FORTE } else { theme::BORDA }, 1.0);
        self.gfx.texto_meio(ic::GLOBO, Estilo::IconeP, Ret::new(r_idi.x + 12.0, r_idi.y, 18.0, r_idi.h), Alinha::Esq, theme::CIANO);
        let idioma = crate::i18n::nome(crate::i18n::atual()).unwrap_or("English");
        self.gfx.texto_meio(idioma, Estilo::FortePequeno, Ret::new(r_idi.x + 38.0, r_idi.y, r_idi.w - 64.0, r_idi.h), Alinha::Esq, if h_idi || aberto { theme::TEXTO } else { theme::TEXTO_DIM });
        self.gfx.texto_meio(ic::CIMA, Estilo::IconeP, Ret::new(r_idi.direita() - 26.0, r_idi.y, 16.0, r_idi.h), Alinha::Centro, theme::TEXTO_SUAVE);
        if self.est.focado_em(&r_idi) {
            theme::foco(&self.gfx, r_idi, 10.0);
        }
        self.est.alvos.push(Alvo { r: r_idi, acao: Acao::MenuIdioma, focavel: true });

        let ver = format!("v{}", atualizar::versao_atual());
        let (st_txt, st_cor) = if self.est.foto.nova_versao.is_some() {
            ("atualização disponível", theme::AMARELO)
        } else if self.est.foto.upd_conferida && self.est.foto.erro_upd.is_none() {
            ("atualizado", theme::VERDE)
        } else {
            ("", theme::TEXTO_SUAVE)
        };
        let linha_ver = Ret::new(18.0, h - 35.0, SIDEBAR_W - 36.0, 18.0);
        let (vw, _) = self.gfx.texto(&ver, Estilo::FortePequeno, linha_ver, Alinha::Esq, theme::TEXTO_DIM);
        if !st_txt.is_empty() {
            let pr = Ret::new(linha_ver.x + vw + 10.0, linha_ver.y + 6.0, 6.0, 6.0);
            self.gfx.arredondado(pr, 3.0, st_cor);
            self.gfx.texto(st_txt, Estilo::Pequeno, Ret::new(pr.direita() + 6.0, linha_ver.y + 1.0, linha_ver.direita() - pr.direita() - 6.0, 18.0), Alinha::Esq, st_cor);
        }

        // Conteúdo (com um fade curto ao trocar de tela). Fora do assistente, o pé da janela é da
        // barra inferior fixa: ela fica fora do fade e os alvos dela vêm depois dos da tela (foco).
        let main_area = Ret::new(SIDEBAR_W, 0.0, w - SIDEBAR_W, h);
        let barra_h = if self.est.wizard_ativo { 0.0 } else { telas::ALTURA_BARRA };
        let conteudo = Ret::new(main_area.x, 0.0, main_area.w, h - barra_h);
        let t = (self.est.aba_desde.elapsed().as_secs_f32() / 0.22).clamp(0.0, 1.0);
        let fade = 1.0 - (1.0 - t) * (1.0 - t);
        let em_camada = fade < 0.999 && self.gfx.camada(main_area, fade);
        let mut alvos_conteudo = Vec::new();
        if self.est.inst.is_some() {
            instalar::desenhar(&self.gfx, janela, main_area, &self.est, &mut alvos_conteudo);
        } else if self.est.wizard_ativo {
            wizard::desenhar(&self.gfx, janela, main_area, &self.est, &mut alvos_conteudo);
        } else {
            telas::desenhar(&self.gfx, janela, conteudo, &mut self.est, &mut alvos_conteudo);
        }
        if em_camada {
            self.gfx.fim_camada();
        }
        if !self.est.wizard_ativo {
            let barra = Ret::new(main_area.x, h - barra_h, main_area.w, barra_h);
            telas::barra_inferior(&self.gfx, janela, barra, &self.est, &mut alvos_conteudo, heroi);
        }
        if let Some((quais, _)) = &mut self.est.rolavel {
            let antes = self.est.alvos.len();
            *quais = quais.start + antes..quais.end + antes;
        }
        self.est.alvos.extend(alvos_conteudo);

        // A lista de idiomas, por cima da tela: clicar fora fecha.
        if self.est.menu_idioma {
            let idiomas: Vec<_> = crate::i18n::idiomas().collect();
            let lh = 34.0;
            let alt = idiomas.len() as f32 * lh + 12.0;
            let caixa = Ret::new(r_idi.x, r_idi.y - alt - 6.0, r_idi.w, alt);
            self.gfx.sombra(caixa, 12.0, Cor(0.0, 0.0, 0.0, 0.55), 18.0, 4.0);
            self.gfx.arredondado(caixa, 12.0, theme::FUNDO);
            self.gfx.contorno(caixa, 12.0, theme::BORDA_FORTE, 1.0);
            self.est.so_da_janela(n_janela);
            self.est.alvos.push(Alvo { r: janela, acao: Acao::MenuIdioma, focavel: false });
            for (i, (tag, nome)) in idiomas.into_iter().enumerate() {
                let r = Ret::new(caixa.x + 6.0, caixa.y + 6.0 + i as f32 * lh, caixa.w - 12.0, lh);
                let (hover, atual) = (self.est.hover_em(&r), tag == crate::i18n::atual());
                if hover || atual {
                    self.gfx.arredondado(r, 8.0, if atual { theme::ROSA.a(0.2) } else { theme::REALCE });
                }
                if self.est.focado_em(&r) {
                    theme::foco(&self.gfx, r, 8.0);
                }
                self.gfx.texto_meio(nome, Estilo::FortePequeno, Ret::new(r.x + 12.0, r.y, r.w - 40.0, r.h), Alinha::Esq, if hover || atual { theme::TEXTO } else { theme::TEXTO_DIM });
                if atual {
                    self.gfx.texto_meio(ic::OK, Estilo::IconeP, Ret::new(r.direita() - 26.0, r.y, 16.0, r.h), Alinha::Centro, theme::ROSA);
                }
                self.est.alvos.push(Alvo { r, acao: Acao::DefinirIdioma(tag), focavel: true });
            }
        }

        // O aviso de que o port é gratuito, na primeira abertura: a tela de trás não responde.
        if self.est.aviso_projeto {
            let mut alvos = Vec::new();
            projeto::sobreposto(&self.gfx, janela, &self.est, &mut alvos);
            self.est.so_da_janela(n_janela);
            self.est.alvos.extend(alvos);
            // O primeiro botão do aviso é o de fechar: o Enter já vale nele.
            if !self.est.alvos.get(self.est.foco).is_some_and(|a| a.focavel) {
                self.est.foco = n_janela;
            }
        }

        // Aviso no canto inferior direito (acima da barra inferior), com fade na entrada e na saída.
        if let Some((ok, ref msg, quando)) = self.est.aviso {
            let el = quando.elapsed().as_secs_f32();
            let alfa = (el / 0.18).min(1.0).min(((5.0 - el) / 0.45).max(0.0));
            let tw = (w - SIDEBAR_W - 48.0).clamp(240.0, 440.0);
            let th = (self.gfx.altura_paragrafo(msg, Estilo::FortePequeno, tw - 70.0) + 30.0).max(58.0);
            let r = Ret::new(w - 24.0 - tw, h - 24.0 - th - barra_h, tw, th);
            if self.gfx.camada(janela, alfa) {
                theme::aviso(&self.gfx, r, ok, msg);
                self.gfx.fim_camada();
            }
        }

        // Tarefa em andamento: o fundo desfocado por cima de tudo e o progresso no meio.
        if let Some(ref tar) = self.est.tarefa {
            self.gfx.fundo(janela, janela, Enquadra::Centro, true, 0.94);
            self.gfx.retangulo(janela, theme::FUNDO.a(0.6));
            let mw = 560.0f32.min(w - 40.0);
            let mh = 214.0;
            let mr = Ret::new((w - mw) * 0.5, (h - mh) * 0.5, mw, mh);
            theme::painel(&self.gfx, mr, 18.0);
            self.gfx.arredondado(mr, 18.0, theme::FUNDO.a(0.35));
            let ic_r = Ret::new(mr.x + 28.0, mr.y + 26.0, 40.0, 40.0);
            self.gfx.degrade("tarefa_icone", &theme::POR_DO_SOL, ic_r, 12.0, (ic_r.x, ic_r.y), (ic_r.direita(), ic_r.baixo()));
            self.gfx.texto_meio(ic::SYNC, Estilo::Icone, ic_r, Alinha::Centro, theme::ESCURO);
            self.gfx.texto(&tar.titulo, Estilo::Forte, Ret::new(mr.x + 84.0, mr.y + 26.0, mr.w - 112.0, 22.0), Alinha::Esq, theme::TEXTO);
            self.gfx.paragrafo(&tar.texto, Estilo::Corpo, Ret::new(mr.x + 84.0, mr.y + 50.0, mr.w - 112.0, 40.0), theme::TEXTO_DIM);
            let barra = Ret::new(mr.x + 28.0, mr.y + 116.0, mr.w - 56.0, 10.0);
            theme::barra_progresso(&self.gfx, barra, tar.fracao, self.est.relogio.elapsed().as_secs_f32());
            if let Some(f) = tar.fracao {
                self.gfx.texto(
                    &format!("{:.0}%", f.clamp(0.0, 1.0) * 100.0),
                    Estilo::FortePequeno,
                    Ret::new(barra.direita() - 60.0, barra.y - 22.0, 60.0, 18.0),
                    Alinha::Dir,
                    theme::TEXTO_DIM,
                );
            }
            self.est.alvos.truncate(n_janela);
            self.est.rolavel = None;
            if tar.cancelavel {
                let rc = Ret::new(mr.direita() - 160.0, mr.baixo() - 56.0, 132.0, 36.0);
                theme::botao(&self.gfx, rc, ic::CANCELAR, "Cancelar", EstiloBotao::Secundario, self.est.hover_em(&rc), false);
                if self.est.focado_em(&rc) {
                    theme::foco(&self.gfx, rc, 9.0);
                }
                self.est.alvos.push(Alvo { r: rc, acao: Acao::CancelarTarefa, focavel: true });
            } else {
                self.gfx.texto(
                    "Pode deixar a janela aberta: o launcher avisa quando terminar.",
                    Estilo::Pequeno,
                    Ret::new(mr.x + 28.0, mr.baixo() - 46.0, mr.w - 56.0, 18.0),
                    Alinha::Esq,
                    theme::TEXTO_SUAVE,
                );
            }
        }

        self.gfx.terminar();
    }
}

fn toggle_bool(cfg: &mut Launcher, chave: &str) {
    match chave {
        "stretch" => cfg.stretch = !cfg.stretch,
        "correcoes" => cfg.correcoes = !cfg.correcoes,
        "sombra_extra" => cfg.sombra_extra = !cfg.sombra_extra,
        "fila_paralela" => cfg.fila_paralela = !cfg.fila_paralela,
        #[cfg(not(windows))]
        "driver_ajustado" => {
            cfg.driver_ajustado = if crate::radv::ligado(cfg) { "off" } else { "on" }.to_owned();
            crate::radv::testar_de_novo();
        }
        "mod_menu" => cfg.mod_menu = !cfg.mod_menu,
        "carros" => cfg.carros = !cfg.carros,
        "fg_hudless" => cfg.fg_hudless = !cfg.fg_hudless,
        "nvapi_cvv" => cfg.nvapi_cvv = !cfg.nvapi_cvv,
        "hdr" => cfg.hdr = !cfg.hdr,
        "perf_overlay" => cfg.perf_overlay = !cfg.perf_overlay,
        "advisor" => cfg.advisor = !cfg.advisor,
        "mfg_unlocker" => cfg.mfg_unlocker = !cfg.mfg_unlocker,
        "mouse_invert_y" => cfg.mouse_invert_y = !cfg.mouse_invert_y,
        "wheel_invert" => cfg.wheel_invert = !cfg.wheel_invert,
        "map_mouse" => cfg.map_mouse = !cfg.map_mouse,
        "keyboard_driving" => cfg.keyboard_driving = !cfg.keyboard_driving,
        "first_person" => cfg.first_person = !cfg.first_person,
        "ds_triggers" => cfg.ds_triggers = !cfg.ds_triggers,
        "ds_trigger_rumble" => cfg.ds_trigger_rumble = !cfg.ds_trigger_rumble,
        "skip_intro" => cfg.skip_intro = !cfg.skip_intro,
        "dred_enabled" => cfg.dred_enabled = !cfg.dred_enabled,
        "disable_watchdog" => cfg.disable_watchdog = !cfg.disable_watchdog,
        "modo_avancado" => cfg.modo_avancado = !cfg.modo_avancado,
        _ => {}
    }
}

fn fotografar(cfg: &Launcher, com_hw: bool, hw_prev: Option<&HardwareInfo>) -> Foto {
    let logs = cfg.logs_path();
    let pasta_st = setup::validar_pasta_jogo(&cfg.game_dir);
    let mut hw = if com_hw || hw_prev.is_none() {
        crate::hardware::detectar(&cfg.engine_path(), &logs)
    } else {
        hw_prev.cloned().unwrap()
    };
    hw.driver_version = launch::nome_do_driver(cfg, &hw);
    let engine = cfg.engine_path_for(hw.vendor);
    let engine_dir = cfg.engine_dir_for(hw.vendor);
    let shared_dir = config::base_dir().join("engine");
    let dlss_dir = if engine_dir.join("dlss").is_dir() { engine_dir.join("dlss") } else { shared_dir.join("dlss") };
    let d3d12_dir = if engine_dir.join("D3D12").is_dir() { engine_dir.join("D3D12") } else { shared_dir.join("D3D12") };
    let fundos = listar_fundos(cfg);
    let (dados, titulo) = (cfg.data_path(), crate::instalacao::titulo(&cfg.game_dir, &cfg.data_path()));
    let backups = titulo.as_ref().map(|t| saves::backups(&dados, t)).unwrap_or_default();
    let driver = hw.driver_version.clone();
    Foto {
        pasta_ok: pasta_st.ok(),
        pasta_msg: pasta_st.mensagem(),
        motor_ok: engine.is_file(),
        motor_amd: cfg.usando_motor_amd(hw.vendor),
        motor_atual: engine.to_string_lossy().into_owned(),
        xess: opcoes::tem_xess(cfg),
        hw,
        dlss_msg: nvidia::check_dlss_any(&dlss_dir).map(str::to_owned),
        agility_msg: nvidia::check_d3d12(&d3d12_dir),
        cache: setup::status_cache_shaders(&cfg.cache_path(), &driver),
        saves_legados: saves::detectar_saves_legados(&cfg.data_path(), &cfg.game_dir),
        partidas: titulo.map(|t| saves::partidas(&dados.join(t))).unwrap_or_default(),
        carros: carros::lista().carros.iter().map(|c| c.situacao(&mods::pasta())).collect(),
        tem_carloader: carros::tem_carloader(&mods::pasta()),
        mods: mods::listar(&engine_dir),
        backups: backups.into_iter().map(|(f, quando)| (f.origem.clone(), quando, f.ultima())).collect(),
        rodando: launch::game_running(),
        fundos,
        procurando_upd: false,
        upd_conferida: false,
        nova_versao: None,
        erro_upd: None,
    }
}

/// A pasta onde o usuário pode colocar wallpapers e prints para o fundo do launcher.
pub fn pasta_fundos() -> PathBuf {
    config::base_dir().join("fundos")
}

/// A imagem fixa escolhida pelo usuário; sem ela, as que vêm no launcher, as da pasta de fundos e a arte da cópia do
/// jogo (`xbs_splash.png`), que é só lida de lá.
fn listar_fundos(cfg: &Launcher) -> Vec<String> {
    if !cfg.capa.is_empty() && Path::new(&cfg.capa).is_file() {
        return vec![cfg.capa.clone()];
    }
    let mut v: Vec<String> = std::fs::read_dir(pasta_fundos())
        .map(|it| {
            it.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.is_file()
                        && p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
                })
                .map(|p| p.to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.splice(0..0, gfx::EMBUTIDAS.iter().map(|(nome, _)| (*nome).to_owned()));
    let arte = Path::new(&cfg.game_dir).join("xbs_splash.png");
    if !cfg.game_dir.is_empty() && arte.is_file() {
        v.push(arte.to_string_lossy().into_owned());
    }
    v
}

fn vigiar(s: Arc<Comum>) {
    std::thread::spawn(move || {
        sistema::iniciar_thread();
        let mut last = Instant::now() - Duration::from_secs(10);
        let mut last_hw = Instant::now() - Duration::from_secs(60);
        loop {
            let force = s.refresh_foto.swap(false, Ordering::Relaxed);
            if force || last.elapsed() >= Duration::from_secs(3) {
                let cfg = trava(&s.cfg).clone();
                let (prev_hw, prev_upd) = {
                    let g = trava(&s.foto);
                    (
                        g.hw.clone(),
                        (g.procurando_upd, g.upd_conferida, g.nova_versao.clone(), g.erro_upd.clone()),
                    )
                };
                let refresh_hw = force || last_hw.elapsed() >= Duration::from_secs(12);
                let mut foto = fotografar(&cfg, refresh_hw, Some(&prev_hw));
                foto.procurando_upd = prev_upd.0;
                foto.upd_conferida = prev_upd.1;
                foto.nova_versao = prev_upd.2;
                foto.erro_upd = prev_upd.3;
                *trava(&s.foto) = foto;
                s.versao_foto.fetch_add(1, Ordering::Relaxed);
                last = Instant::now();
                if refresh_hw {
                    last_hw = last;
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}

fn set_tarefa(s: &Arc<Comum>, titulo: &str, texto: &str, fracao: Option<f32>, cancelavel: bool) {
    *trava(&s.tarefa) = Some(Tarefa {
        titulo: titulo.to_owned(),
        texto: texto.to_owned(),
        fracao,
        cancelavel,
    });
}

fn fim_tarefa(s: &Arc<Comum>, ok: bool, msg: String) {
    *trava(&s.tarefa) = None;
    trava(&s.avisos).push((ok, msg));
    s.refresh_foto.store(true, Ordering::Relaxed);
}

/// Mede em segundo plano o que a página de correções mostra.
fn examinar(s: Arc<Comum>) {
    std::thread::spawn(move || {
        sistema::iniciar_thread();
        let vendor = trava(&s.foto).hw.vendor;
        let cfg = trava(&s.cfg).clone();
        *trava(&s.exame) = Some(telas::examinar(&cfg, vendor));
    });
}

#[cfg(windows)]
fn iniciar_correcao(s: Arc<Comum>, ligar: bool) {
    use crate::correcao_win;
    if trava(&s.tarefa).is_some() {
        return;
    }
    let titulo = if ligar { "Fazendo a correção" } else { "Desfazendo a correção" };
    set_tarefa(&s, titulo, "Confirme a permissão que o Windows vai pedir…", None, false);
    std::thread::spawn(move || {
        match if ligar { correcao_win::ligar() } else { correcao_win::desligar() } {
            Ok(m) => fim_tarefa(&s, true, m),
            Err(m) => fim_tarefa(&s, false, m),
        }
        examinar(s);
    });
}

#[cfg(windows)]
fn iniciar_radv(s: Arc<Comum>, cfg: Launcher, vendor: GpuVendor) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "Testando o driver RADV", "Escrevendo e lendo na memória da placa…", None, false);
    std::thread::spawn(move || {
        match crate::radv::testar_na_placa(&cfg.engine_dir_for(vendor)) {
            Ok(t) => {
                s.radv_aprovado.store(true, Ordering::Relaxed);
                fim_tarefa(&s, true, format!("RADV ligado ({}). Prepare os shaders antes de jogar.", t.driver));
            }
            Err(e) => fim_tarefa(&s, false, format!("O RADV não passou no teste e continua desligado: {e}")),
        }
    });
}

#[cfg(not(windows))]
fn iniciar_proton(s: Arc<Comum>) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    s.cancelar.store(false, Ordering::Relaxed);
    set_tarefa(&s, "Preparando o Proton", "Conferindo o que falta…", None, true);
    std::thread::spawn(move || {
        let r = crate::proton::instalar(
            &mut |feito, total, texto| set_tarefa(&s, "Preparando o Proton", texto, (total > 0).then(|| feito as f32 / total as f32), true),
            &s.cancelar,
        );
        match r {
            Ok(m) => fim_tarefa(&s, true, m),
            Err(m) => fim_tarefa(&s, false, m),
        }
        examinar(s);
    });
}

fn iniciar_instalacao(s: Arc<Comum>, e: crate::instalador::Escolhas) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    s.cancelar.store(false, Ordering::Relaxed);
    set_tarefa(&s, "Instalando o Acontese", "conferindo o instalador…", None, true);
    std::thread::spawn(move || {
        sistema::iniciar_thread();
        let r = crate::instalador::instalar(
            &e,
            &mut |feito, total, texto| set_tarefa(&s, "Instalando o Acontese", texto, (total > 0).then(|| feito as f32 / total as f32), true),
            &s.cancelar,
        );
        match r {
            Ok(avisos) => {
                *trava(&s.instalado) = Some(avisos);
                *trava(&s.tarefa) = None;
            }
            Err(m) => fim_tarefa(&s, false, m),
        }
    });
}

/// Instala o carro se o arquivo dele já foi baixado; senão abre a página do autor e espera o arquivo chegar.
fn esperar_carro(s: Arc<Comum>, cfg: Launcher, c: &'static Carro) {
    const PACIENCIA: Duration = Duration::from_secs(30 * 60);
    let espera = Some((c.id.clone(), SystemTime::now()));
    trava(&s.esperando).clone_from(&espera);
    std::thread::spawn(move || {
        sistema::iniciar_thread();
        let mut pastas = vec![mods::pasta()];
        pastas.extend(icone::pasta_downloads());
        let desde = espera.as_ref().map_or(SystemTime::UNIX_EPOCH, |e| e.1);
        let (mut abriu, comecou) = (false, Instant::now());
        // Outro carro, ou o botão de cancelar, tiram este da espera.
        while *trava(&s.esperando) == espera {
            if let Some(p) = c.achar_baixado(&pastas) {
                *trava(&s.esperando) = None;
                iniciar_carro(s, &cfg, c, Some(p));
                return;
            }
            if !abriu {
                abriu = true;
                abrir_externo(&c.pagina);
            }
            let outra = c.outra_versao(&pastas, desde);
            if outra {
                trava(&s.avisos).push((false, format!("O autor do {} lançou outra versão, que ainda não conferimos. Ela não foi instalada.", c.nome)));
            }
            if outra || comecou.elapsed() > PACIENCIA {
                *trava(&s.esperando) = None;
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Instala o carro que veio em `arquivo`; sem arquivo, remove.
fn iniciar_carro(s: Arc<Comum>, cfg: &Launcher, c: &'static Carro, arquivo: Option<PathBuf>) {
    if trava(&s.tarefa).is_some() {
        trava(&s.avisos).push((false, "Aguarde a tarefa atual terminar.".to_owned()));
        return;
    }
    s.cancelar.store(false, Ordering::Relaxed);
    let titulo = if arquivo.is_some() { format!("Instalando o {}", c.nome) } else { format!("Removendo o {}", c.nome) };
    set_tarefa(&s, &titulo, "Conferindo os arquivos…", None, arquivo.is_some());
    let (jogo, ligados) = (cfg.game_dir.clone(), cfg.carros);
    std::thread::spawn(move || {
        sistema::iniciar_thread();
        let pasta = mods::pasta();
        let r = if launch::game_running() {
            Err("Feche o jogo antes de mexer nos carros.".to_owned())
        } else if let Some(arquivo) = &arquivo {
            std::fs::read(arquivo)
                .map_err(|e| format!("Não deu para ler {}: {e}", arquivo.display()))
                .and_then(|dados| carros::instalar(&pasta, Path::new(&jogo), c, &dados, &mut |t| set_tarefa(&s, &titulo, t, None, true), &s.cancelar))
        } else {
            carros::remover(&pasta, c)
        };
        match r {
            Err(e) => fim_tarefa(&s, false, e),
            Ok(()) if arquivo.is_none() => fim_tarefa(&s, true, format!("{} removido.", c.nome)),
            Ok(()) if ligados => fim_tarefa(&s, true, format!("{} instalado! No jogo: F4, VEÍCULOS, CARROS DE MOD.", c.nome)),
            Ok(()) => fim_tarefa(&s, true, format!("{} instalado! Ligue \"Usar os carros no jogo\" para ele aparecer.", c.nome)),
        }
    });
}

fn iniciar_mod(s: Arc<Comum>) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    s.cancelar.store(false, Ordering::Relaxed);
    set_tarefa(&s, "Instalando o mod menu", "baixando o mod menu…", None, true);
    std::thread::spawn(move || {
        sistema::iniciar_thread();
        match crate::instalador::instalar_mod(&mut |_, _, _| {}, &s.cancelar) {
            Ok(()) => {
                *trava(&s.mod_mudou) = Some(true);
                fim_tarefa(&s, true, "Mod menu instalado e ligado. No jogo, F4 ou RB + esquerda abre.".to_owned());
            }
            Err(e) => fim_tarefa(&s, false, format!("O mod menu não foi instalado: {e}")),
        }
    });
}

fn iniciar_corrigir_tudo(s: Arc<Comum>, cfg: Launcher, hw: HardwareInfo) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "Corrigindo Tudo Automaticamente…", "Iniciando verificações…", None, false);
    std::thread::spawn(move || {
        let engine = cfg.engine_path_for(hw.vendor);
        let engine_dir = cfg.engine_dir_for(hw.vendor);
        if !engine.is_file() {
            *trava(&s.tarefa) = None;
            return iniciar_instalar_atualizacao(s, None, cfg.game_dir);
        }

        if hw.vendor == GpuVendor::Nvidia && !matches!(hw.shader_heap, ShaderHeapStatus::Configurado(_)) {
            let mb = hw.heap_recomendado_mb();
            set_tarefa(&s, "Corrigindo Tudo (2/4)", &format!("Aplicando NVIDIA Shader Heap {mb} MiB (confirme o UAC)…"), Some(0.35), false);
            if let Err(e) = setup::aplicar_nv_profile_uac(&engine, mb) {
                fim_tarefa(&s, false, format!("NVIDIA Shader Heap: {e}"));
                return;
            }
        }

        if hw.vendor == GpuVendor::Nvidia {
            let dlss_dir = engine_dir.join("dlss");
            if nvidia::check_dlss_any(&dlss_dir).is_err() {
                set_tarefa(&s, "Corrigindo Tudo (3/4)", "Baixando NVIDIA Streamline/DLSS oficiais…", Some(0.55), false);
                if let Err(e) = setup::nvidia_download(&dlss_dir, &mut |done, tot, txt| {
                    set_tarefa(&s, "Corrigindo Tudo (3/4)", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
                }) {
                    fim_tarefa(&s, false, format!("DLSS oficial: {e}"));
                    return;
                }
            }
        }

        let shared_d3d12 = config::base_dir().join("engine").join("D3D12");
        let d3d12_dir = engine_dir.join("D3D12");
        if nvidia::check_d3d12(&d3d12_dir).is_err() && nvidia::check_d3d12(&shared_d3d12).is_err() {
            set_tarefa(&s, "Corrigindo Tudo (4/4)", "Baixando Microsoft D3D12 Agility SDK…", Some(0.8), false);
            if let Err(e) = setup::d3d12_download(&d3d12_dir, &mut |done, tot, txt| {
                set_tarefa(&s, "Corrigindo Tudo (4/4)", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
            }) {
                fim_tarefa(&s, false, format!("Agility SDK: {e}"));
                return;
            }
        }

        fim_tarefa(&s, true, "Tudo corrigido e verificado com sucesso!".to_owned());
    });
}

fn iniciar_baixar_nvidia(s: Arc<Comum>, cfg: Launcher) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "NVIDIA Streamline / DLSS", "Conectando ao GitHub oficial da NVIDIA…", None, false);
    std::thread::spawn(move || {
        let dest = cfg.engine_dir().join("dlss");
        match setup::nvidia_download(&dest, &mut |done, tot, txt| {
            set_tarefa(&s, "NVIDIA Streamline / DLSS", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
        }) {
            Ok(m) => fim_tarefa(&s, true, m),
            Err(e) => fim_tarefa(&s, false, format!("DLSS: {e}")),
        }
    });
}

fn iniciar_baixar_agility(s: Arc<Comum>, cfg: Launcher, vendor: GpuVendor) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "Microsoft D3D12 Agility SDK", "Conectando ao NuGet oficial da Microsoft…", None, false);
    std::thread::spawn(move || {
        let dest = cfg.engine_dir_for(vendor).join("D3D12");
        match setup::d3d12_download(&dest, &mut |done, tot, txt| {
            set_tarefa(&s, "Microsoft D3D12 Agility SDK", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
        }) {
            Ok(m) => fim_tarefa(&s, true, m),
            Err(e) => fim_tarefa(&s, false, format!("Agility SDK: {e}")),
        }
    });
}

fn iniciar_nv_profile(s: Arc<Comum>, cfg: Launcher, mb: u32) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "NVIDIA Shader Heap", &format!("Aplicando {mb} MiB (confirme a janela UAC do Windows)…"), Some(0.5), false);
    std::thread::spawn(move || {
        match setup::aplicar_nv_profile_uac(&cfg.engine_path(), mb) {
            Ok(()) => fim_tarefa(&s, true, format!("NVIDIA Shader Heap configurado para {mb} MiB!")),
            Err(e) => fim_tarefa(&s, false, e),
        }
    });
}

fn iniciar_preload(s: Arc<Comum>, cfg: Launcher, hw: HardwareInfo) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    s.cancelar.store(false, Ordering::Relaxed);
    let mostrar = |s: &Arc<Comum>, n: usize| {
        set_tarefa(s, "Preparando os shaders", &format!("O jogo abre, prepara os shaders e fecha sozinho. Prontos até agora: {n}"), None, true);
    };
    mostrar(&s, 0);
    std::thread::spawn(move || {
        match setup::executar_preload(&cfg, hw.vendor, &s.cancelar, &mut |n| mostrar(&s, n)) {
            Ok(()) => {
                setup::marcar_prontos(&cfg.cache_path(), &launch::nome_do_driver(&cfg, &hw));
                fim_tarefa(&s, true, "Shaders prontos! Na primeira vez que o mundo carregar, o jogo ainda prepara o resto.".to_owned());
            }
            Err(e) => fim_tarefa(&s, false, e),
        }
    });
}

/// Procura saves de outros ports nos discos; dá para cancelar, e o que já foi achado fica.
fn iniciar_procurar_saves(s: Arc<Comum>, cfg: Launcher) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    let dados = cfg.data_path();
    let Some(titulo) = crate::instalacao::titulo(&cfg.game_dir, &dados) else {
        fim_tarefa(&s, false, "Escolha a pasta do jogo antes de importar os saves.".to_owned());
        return;
    };
    s.cancelar.store(false, Ordering::Relaxed);
    set_tarefa(&s, "Procurar saves", "Olhando as pastas dos ports e os discos deste computador. Leva até um minuto.", None, true);
    std::thread::spawn(move || {
        sistema::iniciar_thread();
        // Os lugares prováveis vêm primeiro: o resto do tempo é para um disco grande.
        let fontes = saves::procurar_no_computador(&titulo, &dados.join(&titulo), Duration::from_secs(25), &s.cancelar);
        let mut achados: Vec<Achado> = Vec::new();
        for f in fontes {
            // Várias cópias da mesma partida contam como uma.
            if let Some(ultima) = f.ultima().filter(|u| achados.iter().all(|a| a.ultima != *u)) {
                achados.push(Achado { port: saves::port(&f.origem), ultima, origem: f.origem });
            }
        }
        achados.sort_by_key(|a| std::cmp::Reverse(a.ultima.quando));
        let (n, ok) = (achados.len(), !achados.is_empty());
        *trava(&s.saves_achados) = Some(achados);
        fim_tarefa(&s, ok, match n {
            0 => "Nenhum save encontrado neste computador.".to_owned(),
            1 => "Achei saves em 1 lugar.".to_owned(),
            n => format!("Achei saves em {n} lugares."),
        });
    });
}

/// Traz os saves de `origem`. Pergunta antes quando já há saves aqui ou quando achou mais de um lugar.
fn iniciar_importar_saves(s: Arc<Comum>, origem: Origem, cfg: Launcher) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    let dados = cfg.data_path();
    let Some(titulo) = crate::instalacao::titulo(&cfg.game_dir, &dados) else {
        fim_tarefa(&s, false, "Escolha a pasta do jogo antes de importar os saves.".to_owned());
        return;
    };
    set_tarefa(&s, "Importar saves", "Procurando os saves…", None, false);
    std::thread::spawn(move || {
        sistema::iniciar_thread();
        let jogo_aberto = || {
            let aberto = launch::game_running();
            if aberto {
                fim_tarefa(&s, false, "Feche o jogo antes de importar os saves.".to_owned());
            }
            aberto
        };
        if jogo_aberto() {
            return;
        }
        let aqui = dados.join(&titulo);
        // A pasta temporária do ZIP só pode sumir depois da cópia.
        let (achadas, _temporaria) = match saves::preparar(&origem, &dados, &titulo) {
            Ok(r) => r,
            Err(e) => return fim_tarefa(&s, false, e),
        };
        let Some(fonte) = achadas.first() else {
            fim_tarefa(&s, false, match origem {
                Origem::Pasta(_) => format!("Não achei saves do jogo nessa pasta. Escolha a pasta da outra instalação ou a pasta {titulo}, dentro dos dados dela."),
                Origem::Zip(_) => "Não achei saves do jogo nesse arquivo.".to_owned(),
                Origem::Pronto(_) => "Esse save não veio nesta instalação. Instale de novo para tê-lo aqui.".to_owned(),
            });
            return;
        };
        let (onde, ja_tem) = (saves::legivel(&fonte.origem), saves::tem_saves(&aqui));
        if ja_tem || achadas.len() > 1 {
            let achei = match (achadas.len(), &origem) {
                (_, Origem::Pronto(i)) => format!("Vai entrar o save \"{}\".", saves::PRONTOS[*i].1),
                (1, _) => format!("Achei saves em {onde}."),
                (n, _) => format!("Há saves em {n} lugares nessa pasta. Os mais novos estão em {onde}."),
            };
            let troca = if ja_tem { "Os que você tem aqui vão para uma pasta de backup, e esses entram no lugar. Importar?" } else { "Importar?" };
            if !sistema::confirmar(&format!("{}\n\n{}", crate::i18n::tr(&achei), crate::i18n::tr(troca))) {
                *trava(&s.tarefa) = None;
                return;
            }
            // A pergunta pode ter ficado aberta muito tempo.
            if jogo_aberto() {
                return;
            }
        }
        set_tarefa(&s, "Importar saves", "Copiando os saves…", None, false);
        match saves::importar(fonte, &dados, &titulo) {
            Ok((n, None)) => fim_tarefa(&s, true, format!("Saves importados: {n} arquivos.")),
            Ok((n, Some(b))) => fim_tarefa(&s, true, format!("Saves importados: {n} arquivos. Os que estavam aqui ficaram em {}", saves::legivel(&b))),
            Err(e) => fim_tarefa(&s, false, e),
        }
    });
}

fn iniciar_zip_logs(s: Arc<Comum>, cfg: Launcher, vendor: GpuVendor) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "Pacote de Suporte", "Juntando os registros, sem o seu nome…", Some(0.5), false);
    std::thread::spawn(move || {
        match crate::suporte::exportar(&cfg, vendor) {
            Ok(p) => {
                abrir_externo(&p.parent().unwrap_or_else(|| Path::new(".")).to_string_lossy());
                fim_tarefa(&s, true, format!("Pacote criado: {}", p.display()));
            }
            Err(e) => fim_tarefa(&s, false, e),
        }
    });
}

fn procurar_atualizacao_bg(s: Arc<Comum>) {
    {
        let mut f = trava(&s.foto);
        f.procurando_upd = true;
        f.erro_upd = None;
        s.versao_foto.fetch_add(1, Ordering::Relaxed);
    }
    std::thread::spawn(move || {
        let res = atualizar::procurar();
        let mut f = trava(&s.foto);
        f.procurando_upd = false;
        f.upd_conferida = true;
        match res {
            Ok(v) => f.nova_versao = v,
            Err(e) => f.erro_upd = Some(e),
        }
        s.versao_foto.fetch_add(1, Ordering::Relaxed);
    });
}

/// Baixa e instala a versão nova; sem `nova`, a última de novo, por cima desta (o motor sumiu ou estragou).
fn iniciar_instalar_atualizacao(s: Arc<Comum>, nova: Option<atualizar::Versao>, jogo: String) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    s.cancelar.store(false, Ordering::Relaxed);
    let titulo = nova.as_ref().map_or("Instalando de novo".to_owned(), |v| format!("Atualizando para {}", v.tag));
    set_tarefa(&s, &titulo, "Procurando uma versão nova…", None, true);
    std::thread::spawn(move || {
        let r = nova.map_or_else(atualizar::ultima, |v| Ok(Some(v))).and_then(|v| v.ok_or("Ainda não há versão para baixar na página do projeto.".to_owned())).and_then(|v| {
            let mut andamento = |feito: u64, total: u64, texto: &str| {
                // Só o download pode ser cancelado.
                set_tarefa(&s, &titulo, texto, (total > 0).then(|| feito as f32 / total as f32), total > 0);
            };
            atualizar::instalar(&v, &jogo, &mut andamento, &s.cancelar).map(|exe| (exe, v.tag))
        });
        match r {
            Ok(novo) => {
                *trava(&s.reiniciar) = Some(novo);
                *trava(&s.tarefa) = None;
            }
            Err(e) => fim_tarefa(&s, false, format!("Atualização: {e}")),
        }
    });
}
