// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! A página do que este PC precisa para o jogo. No Windows: a janela de 8 GB (mexe no registro) e o driver RADV
//! (experimental), os dois só com aceite dos riscos. No Linux: o Proton, o teste da placa e o driver ajustado para a RX 580.

use super::*;

/// O que a página mostra. Medido fora da tela, porque abre o Vulkan e lê o registro.
#[derive(Clone)]
pub struct Exame {
    #[cfg(windows)]
    pub janela: crate::correcao_win::Diagnostico,
    #[cfg(windows)]
    pub radv: Vec<crate::radv::Condicao>,
    #[cfg(not(windows))]
    pub proton: crate::proton::Estado,
    #[cfg(not(windows))]
    pub sistema: crate::proton::Sistema,
    #[cfg(not(windows))]
    pub placa: Result<crate::radv::Teste, String>,
}

/// `vendor` acha a pasta do motor, onde ficam os arquivos do RADV.
#[cfg(windows)]
pub fn examinar(cfg: &crate::config::Launcher, vendor: GpuVendor) -> Exame {
    let (placa, driver, vram) = crate::hardware::placa_e_driver();
    #[allow(unused_mut)]
    let mut e = Exame {
        janela: crate::correcao_win::diagnosticar(),
        radv: crate::radv::condicoes(&cfg.engine_dir_for(vendor), placa, &driver, vram),
    };
    // Só nas compilações de teste: mostra a página como ela fica num PC que precisa da correção. Não muda o que os
    // botões fazem: quem decide é o processo elevado, medindo de novo.
    #[cfg(debug_assertions)]
    if std::env::var_os("ACONTESE_SIMULAR_PAGINA").is_some() {
        e.janela.veredito = crate::correcao_win::Veredito::Precisa { testada: true };
        e.janela.janela_mb = Some(8192);
        for c in &mut e.radv {
            c.ok = true;
        }
    }
    e
}

#[cfg(not(windows))]
pub fn examinar(cfg: &crate::config::Launcher, _: GpuVendor) -> Exame {
    // Com o driver ajustado ligado, o teste é nele; se ele não servir, o jogo abre com o do sistema, e é esse que conta.
    let ajustado = if crate::radv::ligado(cfg) { crate::radv::preparar().ok() } else { None };
    Exame { proton: crate::proton::estado(), sistema: crate::proton::conferir_sistema(), placa: ajustado.map_or_else(crate::radv::testar, Ok) }
}

impl L<'_> {
    /// Um painel só de texto: um marcador colorido por item.
    fn lista(&mut self, icone: &str, titulo: &str, cor: Cor, itens: &[&str]) {
        let dw = self.w - 56.0;
        let alturas: Vec<f32> = itens.iter().map(|t| self.gfx.altura_paragrafo(t, Estilo::Pequeno, dw)).collect();
        let r = Ret::new(self.x, self.y, self.w, CAB_SECAO + alturas.iter().map(|a| a + 8.0).sum::<f32>() + 10.0);
        theme::painel(self.gfx, r, 16.0);
        theme::titulo_secao(self.gfx, r.x + 18.0, r.y + 16.0, r.w - 36.0, icone, titulo);
        let mut y = r.y + CAB_SECAO;
        for (t, a) in itens.iter().zip(alturas) {
            self.gfx.arredondado(Ret::new(r.x + 20.0, y + 6.0, 6.0, 6.0), 3.0, cor);
            self.gfx.paragrafo(t, Estilo::Pequeno, Ret::new(r.x + 38.0, y, dw, a + 2.0), theme::TEXTO_DIM);
            y += a + 8.0;
        }
        self.y += r.h + 16.0;
    }

    /// O resumo no topo: a etiqueta da situação, uma frase e os dados medidos.
    fn resumo(&mut self, etiqueta: &str, nivel: NivelSaude, frase: &str, dados: &[(&str, String)]) {
        let dw = self.w - 36.0;
        let af = self.gfx.altura_paragrafo(frase, Estilo::Corpo, dw);
        let r = Ret::new(self.x, self.y, self.w, 58.0 + af + dados.len() as f32 * 24.0 + 16.0);
        theme::painel(self.gfx, r, 16.0);
        self.gfx.contorno(r, 16.0, nivel.cor().a(0.45), 1.0);
        theme::pilula_cor(self.gfx, r.x + 18.0, r.y + 18.0, Alinha::Esq, etiqueta, nivel.cor(), true);
        self.gfx.paragrafo(frase, Estilo::Corpo, Ret::new(r.x + 18.0, r.y + 46.0, dw, af + 2.0), theme::TEXTO);
        let mut y = r.y + 56.0 + af;
        for (nome, valor) in dados {
            self.gfx.texto(nome, Estilo::Pequeno, Ret::new(r.x + 18.0, y, 260.0, 20.0), Alinha::Esq, theme::TEXTO_SUAVE);
            self.gfx.texto(valor, Estilo::FortePequeno, Ret::new(r.x + 286.0, y, dw - 268.0, 20.0), Alinha::Esq, theme::TEXTO_DIM);
            y += 24.0;
        }
        self.y += r.h + 16.0;
    }

    fn itens(&mut self, icone: &str, titulo: &str, itens: &[(NivelSaude, String)]) {
        let r = Ret::new(self.x, self.y, self.w, CAB_SECAO + itens.len() as f32 * 28.0 + 12.0);
        theme::painel(self.gfx, r, 16.0);
        theme::titulo_secao(self.gfx, r.x + 18.0, r.y + 16.0, r.w - 36.0, icone, titulo);
        for (i, (nivel, t)) in itens.iter().enumerate() {
            theme::item_check(self.gfx, r.x + 18.0, r.y + CAB_SECAO + i as f32 * 28.0, r.w - 36.0, *nivel, t);
        }
        self.y += r.h + 16.0;
    }

    /// O aceite, desligado a cada visita, e o botão que só ele libera.
    #[cfg(windows)]
    fn aceite(&mut self, descricao: &str, rotulo: &str, acao: Acao) {
        let (aceitou, ocupado) = (self.est.aceitou, self.est.ocupado());
        self.secao(ic::ESCUDO, "Você decide", 2);
        let r = self.linha("Li os riscos e quero continuar", "Sem marcar aqui, nada é feito", None, theme::LARGURA_CHAVE);
        theme::chave(self.gfx, r.direita() - 18.0, r.centro_y(), aceitou, self.est.hover_em(&r));
        self.alvos.push(Alvo { r, acao: Acao::AceitarRiscos, focavel: true });
        self.acao(rotulo, descricao, ic::OK, rotulo, EstiloBotao::Principal, acao, !aceitou || ocupado);
        self.fim_secao();
    }
}

#[cfg(windows)]
pub fn pagina(l: &mut L) {
    let Some(ex) = l.est.exame.clone() else {
        l.resumo("CONFERINDO", NivelSaude::Aviso, "Conferindo a sua placa…", &[]);
        return;
    };
    if l.est.subaba == 0 { janela_8gb(l, &ex.janela) } else { driver_radv(l, &ex.radv) }
}

#[cfg(windows)]
fn janela_8gb(l: &mut L, d: &crate::correcao_win::Diagnostico) {
    use crate::correcao_win::{Veredito, como_funciona, riscos};
    let (etiqueta, nivel, frase) = match &d.veredito {
        Veredito::Precisa { testada: true } => (
            "DÁ PARA CORRIGIR",
            NivelSaude::Aviso,
            "O driver só deixa o processador ver um pedaço de 256 MB da memória da sua placa por vez. O Windows já reservou espaço para mais, então a correção deve funcionar.".to_owned(),
        ),
        Veredito::Precisa { testada: false } => (
            "NÃO TESTADO NESTA PLACA",
            NivelSaude::Aviso,
            "A sua placa é da mesma família, mas não testamos a correção nela. Pode funcionar, não fazer diferença ou dar problema.".to_owned(),
        ),
        Veredito::JaFeita => ("JÁ ESTÁ FEITA", NivelSaude::Ok, "A correção já está ligada neste PC. Não precisa fazer nada.".to_owned()),
        Veredito::ReinicioPendente => (
            "FALTA REINICIAR",
            NivelSaude::Aviso,
            "O ajuste já está gravado. Use Reiniciar no menu do Windows; Desligar e ligar de novo não basta. Se você já reiniciou, ele não fez efeito neste PC: use Desfazer.".to_owned(),
        ),
        Veredito::NaoPrecisa(m) => ("NÃO PRECISA", NivelSaude::Ok, m.clone()),
        Veredito::NaoPode(m) => ("NÃO DÁ PARA FAZER", NivelSaude::Erro, m.clone()),
    };
    let mb = |v: Option<u64>| v.map_or_else(|| "Não foi possível medir".to_owned(), |v| format!("{v} MB"));
    l.resumo(
        etiqueta,
        nivel,
        &frase,
        &[
            ("Placa de vídeo", format!("{} ({:04X})", d.placa, d.device_id)),
            ("Driver da AMD", d.driver.clone()),
            ("Memória da placa", mb(Some(d.vram_mb).filter(|v| *v > 0))),
            ("Espaço que o Windows reservou", mb(d.janela_mb)),
        ],
    );
    l.lista(ic::INFO, "Como funciona", theme::CIANO, como_funciona());
    if matches!(d.veredito, Veredito::Precisa { .. }) {
        l.lista(ic::AVISO, "Riscos: leia antes", theme::AMARELO, riscos());
        l.aceite("O Windows vai pedir permissão de administrador", "Fazer a correção", Acao::CorrecaoLigar);
    }
    let ligada = d.feito_por_nos || d.valores.iter().all(|v| *v == Some(1));
    l.secao(ic::SYNC, "Conferir e desfazer", if ligada { 2 } else { 1 });
    let ocupado = l.est.ocupado();
    l.acao("Conferir de novo", "Mede outra vez a placa e o driver, sem mudar nada", ic::ATUALIZAR, "Conferir", EstiloBotao::Secundario, Acao::Examinar, ocupado);
    if ligada {
        let volta = if d.feito_por_nos {
            "Devolve os valores que existiam antes; vale depois de reiniciar"
        } else {
            "Não foi este launcher que ligou: volta ao padrão que medimos no driver; vale depois de reiniciar"
        };
        l.acao("Desfazer a correção", volta, ic::VOLTAR, "Desfazer", EstiloBotao::Aviso, Acao::CorrecaoDesligar, ocupado);
    }
    l.fim_secao();
}

#[cfg(windows)]
fn driver_radv(l: &mut L, condicoes: &[crate::radv::Condicao]) {
    let pode = condicoes.iter().all(|c| c.ok);
    let ligado = l.est.cfg.radv;
    let (etiqueta, nivel, frase) = match (ligado, pode) {
        (true, true) => ("LIGADO", NivelSaude::Ok, "O jogo vai abrir com o driver RADV. O resto do Windows continua com o driver da AMD."),
        (true, false) => ("LIGADO, MAS NÃO DÁ PARA USAR", NivelSaude::Erro, "Algo mudou neste PC e o jogo não vai abrir com o RADV. Desligue para jogar com o driver da AMD."),
        (false, true) => ("EXPERIMENTAL", NivelSaude::Aviso, "O seu PC tem a combinação que testamos. Dá para jogar com o driver RADV, que no nosso PC rendeu mais FPS."),
        (false, false) => ("NÃO DISPONÍVEL NESTE PC", NivelSaude::Erro, "Este driver só funciona na combinação exata que testamos, e o seu PC é diferente. O jogo segue normal com o driver da AMD."),
    };
    l.resumo(etiqueta, nivel, frase, &[]);
    let itens: Vec<_> = condicoes.iter().map(|c| (if c.ok { NivelSaude::Ok } else { NivelSaude::Erro }, c.texto.clone())).collect();
    l.itens(ic::ESCUDO, "O que precisa ter", &itens);
    l.lista(ic::INFO, "Como funciona", theme::CIANO, crate::radv::como_funciona());
    if ligado {
        l.secao(ic::VOLTAR, "Voltar ao driver da AMD", 1);
        let ocupado = l.est.ocupado();
        l.acao("Desligar o RADV", "Vale na próxima vez que abrir o jogo, sem reiniciar", ic::VOLTAR, "Desligar", EstiloBotao::Aviso, Acao::RadvDesligar, ocupado);
        l.fim_secao();
    } else if pode {
        l.lista(ic::AVISO, "Riscos: leia antes", theme::AMARELO, crate::radv::riscos());
        l.aceite("Testa o driver na sua placa por alguns segundos antes de ligar", "Testar e ligar", Acao::RadvLigar);
    }
}

#[cfg(not(windows))]
pub fn pagina(l: &mut L) {
    use crate::proton::Estado as Proton;
    let Some(ex) = l.est.exame.clone() else {
        l.resumo("CONFERINDO", NivelSaude::Aviso, "Conferindo a sua placa…", &[]);
        return;
    };
    let ocupado = l.est.ocupado();
    let instalar = !ex.sistema.instalar.is_empty();
    let (etiqueta, nivel, frase) = match &ex.proton {
        _ if !ex.sistema.impede.is_empty() => ("FALTA ALGO NO SISTEMA", NivelSaude::Erro, "Resolva os itens abaixo e confira de novo."),
        _ if instalar => ("FALTA INSTALAR", NivelSaude::Aviso, "Falta algo no sistema, e o launcher instala para você: clique em Preparar. O sistema pede a sua senha de administrador numa janela dele."),
        Proton::Pronto => ("TUDO PRONTO", NivelSaude::Ok, "O Proton está instalado e consertado. É só jogar."),
        Proton::Falta(_) => ("FALTA PREPARAR", NivelSaude::Aviso, "O jogo é de Windows e roda no Linux pelo Proton. O launcher baixa, confere e prepara tudo numa pasta só dele, sem senha de administrador."),
    };
    let mut dados = vec![("Pasta do Proton", crate::proton::pasta().display().to_string())];
    match &ex.placa {
        Ok(t) => {
            dados.push(("Placa de vídeo", t.placa.clone()));
            dados.push(("Driver", t.driver.clone()));
            dados.push(("Memória da placa", format!("{} MB", t.memoria_mb)));
        }
        Err(e) => dados.push(("Teste da placa", e.clone())),
    }
    l.resumo(etiqueta, nivel, frase, &dados);
    let mut itens: Vec<_> = ex.sistema.impede.iter().map(|t| (NivelSaude::Erro, t.clone())).collect();
    itens.extend(ex.sistema.instalar.iter().map(|t| (NivelSaude::Aviso, t.clone())));
    if let Proton::Falta(f) = &ex.proton {
        itens.extend(f.iter().map(|t| (NivelSaude::Aviso, (*t).to_owned())));
    }
    match &ex.placa {
        Ok(t) if t.radv => itens.push((NivelSaude::Ok, "Driver RADV funcionando: 64 MB escritos e lidos na placa sem erro".to_owned())),
        Ok(_) => itens.push((NivelSaude::Aviso, "O driver não é o RADV (Mesa), o único que testamos".to_owned())),
        Err(_) => itens.push((NivelSaude::Erro, "O teste da placa falhou; instale ou atualize o Vulkan do Mesa".to_owned())),
    }
    l.itens(ic::ESCUDO, "O que o jogo precisa", &itens);
    driver_ajustado(l);
    l.secao(ic::SYNC, "Proton", 2);
    let falta = instalar || matches!(ex.proton, Proton::Falta(_));
    let pacotes = format!("Instala pelo sistema, que pede a sua senha: {}", ex.sistema.pacotes);
    l.acao(
        "Preparar o Proton",
        if instalar { &pacotes } else { "Baixa cerca de 600 MB dos endereços oficiais e confere cada arquivo; continua de onde parou" },
        ic::BAIXAR,
        "Preparar",
        if falta { EstiloBotao::Principal } else { EstiloBotao::Secundario },
        Acao::PrepararProton,
        ocupado || !falta || !ex.sistema.impede.is_empty(),
    );
    l.acao("Conferir de novo", "Olha outra vez o Proton, o sistema e a placa, sem mudar nada", ic::ATUALIZAR, "Conferir", EstiloBotao::Secundario, Acao::Examinar, ocupado);
    l.fim_secao();
}

/// A chave do driver que vem no pacote e o que ele é.
#[cfg(not(windows))]
fn driver_ajustado(l: &mut L) {
    use crate::radv;
    l.secao(ic::VELOCIDADE, "Driver da RX 580", 1);
    if let Some(motivo) = radv::impedimento() {
        l.linha("Driver ajustado", motivo, Some(("NÃO DISPONÍVEL NESTE PC", theme::AMARELO)), 0.0);
        l.fim_secao();
        return;
    }
    let etiqueta = if radv::placa_testada() { ("RECOMENDADO", theme::VERDE) } else { ("NÃO TESTADO NESTA PLACA", theme::AMARELO) };
    l.tog(
        "Driver ajustado",
        "O driver do Mesa com as nossas mudanças para a RX 580: mais FPS e menos memória da placa. Só o jogo usa",
        "driver_ajustado",
        radv::ligado(&l.est.cfg),
        Some(etiqueta),
    );
    l.fim_secao();
    if let Some(motivo) = radv::motivo_de_nao_usar(&l.est.cfg) {
        l.itens(ic::AVISO, "O jogo vai abrir com o driver do sistema", &[(NivelSaude::Aviso, motivo)]);
    }
    l.lista(ic::INFO, "Como funciona o driver ajustado", theme::CIANO, radv::como_funciona());
}
