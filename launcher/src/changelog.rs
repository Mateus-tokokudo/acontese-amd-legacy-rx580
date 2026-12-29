// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Notas do launcher, da versão mais recente para a mais antiga.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagMudanca {
    Novo,
    Melhoria,
    Correcao,
}

impl TagMudanca {
    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Novo => "NOVO",
            Self::Melhoria => "MELHORIA",
            Self::Correcao => "CORREÇÃO",
        }
    }
}

#[derive(Debug)]
pub struct ItemMudanca {
    pub tag: TagMudanca,
    pub texto: &'static str,
}

#[derive(Debug)]
pub struct VersaoNotas {
    pub versao: &'static str,
    pub data: &'static str,
    pub titulo: &'static str,
    pub itens: &'static [ItemMudanca],
}

pub const HISTORICO: &[VersaoNotas] = &[
    VersaoNotas {
        versao: "v1.20.0",
        data: "28/12/2026",
        titulo: "Visual novo, FSR 4, carros de mod e atualização automática",
        itens: &[
            ItemMudanca { tag: TagMudanca::Novo, texto: "Visual próprio: os contadores do F9, o menu F10 e o aviso de shaders foram redesenhados com a cara do Acontese." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "FSR 4 e geração de quadros na tela de jogar. O FSR 4 leve deixa a imagem mais limpa e tira uns 3 FPS." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Atualização pelo launcher: daqui em diante ele avisa quando sai uma versão nova e instala com um clique." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Mod menu novo, com fotos, prévia em 3D, troca de personagem, guarda-roupa e modo Caos. Só para jogar offline." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Página Mods: carros de mod, mod menu e outros mods, cada um com a sua chave. Tudo começa desligado." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Modo Personalizado no F10: mudou uma opção, ele guarda o seu ajuste, e os modos prontos continuam como são." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Botão Sair do jogo no menu F10." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "A chuva voltou a ser desenhada. Antes, o chão molhava e as gotas não apareciam." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "Uma queda em que a imagem congelava e o jogo fechava 30 segundos depois." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "Geração de quadros com ritmo mais regular e menos rastro atrás do carro. Em alta velocidade ainda sobra um pouco." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "O pacote de logs agora leva os registros desta partida e da anterior, sem o seu nome de usuário." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "O modo Desempenho agora se chama Seco. É o mesmo modo." },
        ],
    },
    VersaoNotas {
        versao: "v0.5.0",
        data: "27/12/2026",
        titulo: "A noite de volta, TV sem piscar e mais FPS",
        itens: &[
            ItemMudanca { tag: TagMudanca::Correcao, texto: "A noite voltou: o céu, os postes, os faróis e as cores aparecem como no jogo. Antes, uma luz mínima fixa deixava tudo chapado e o céu preto." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "A TV dentro das casas não pisca mais. Antes, a tela apagava em vários quadros." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "A luz dentro das casas não muda mais de repente quando a câmera gira." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Mais FPS: a luz ambiente e os reflexos foscos agora são calculados pelo nosso motor, e as sombras de longe em quadros alternados." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "O motor não escreve mais fora do lugar na memória da placa ao carregar o mundo." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Quem vem de uma versão anterior: a primeira partida prepara os shaders de novo, uma vez só." },
        ],
    },
    VersaoNotas {
        versao: "v0.4.1",
        data: "24/12/2026",
        titulo: "Mais FPS na RX 580 e driver ajustado no Linux",
        itens: &[
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Motor novo: mais FPS na RX 580 com a mesma imagem." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Linux: driver ajustado para a RX 580, usado só pelo jogo. Já vem ligado na 2048SP; nas outras RX 580, ligue em Compatibilidade." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Trabalho em paralelo na placa: céu, sombras e névoa calculados ao lado do resto do quadro. Dá para desligar em Gráficos." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Sombras completas em todos os modos: nítidas de perto e com as árvores de longe." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "Trocar o modo de imagem no menu F10 não enche mais a memória da placa." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Se o jogo congelar, o registro agora mostra onde cada parte parou." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Quem vem da v0.4.0: a primeira partida prepara os shaders de novo, uma vez só." },
        ],
    },
    VersaoNotas {
        versao: "v0.4.0",
        data: "23/12/2026",
        titulo: "Linux, 4 modos de gráfico e 7 idiomas",
        itens: &[
            ItemMudanca { tag: TagMudanca::Novo, texto: "Instalador no lugar do ZIP: acha o jogo, põe tudo na pasta dele e pergunta o idioma, o modo de gráfico e se você quer o mod menu." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Launcher para Linux, que baixa e prepara o Proton sozinho." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Página Saves: traga as suas partidas de outro port, use um save pronto (casa do Jason ou 70% do jogo) e volte para um backup." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "4 modos de gráfico: Desempenho, Balanceado (recomendado), Qualidade e Ultra qualidade (só para desenvolvimento)." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Launcher e menu F10 em português, inglês, espanhol, francês, russo, árabe e turco." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Página Correções no Windows: libera os 8 GB da placa para o processador, com os riscos explicados, aceite e botão de desfazer." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Driver RADV experimental no Windows, só para a placa e o driver que testamos. Nada é instalado no sistema." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "Água sem os espigões verdes e com a luz certa, em todos os modos." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "Pintura dos carros sem manchas, luz certa dentro das casas e árvores nítidas de longe (Balanceado para cima)." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "Preparar os shaders agora prepara também os gráficos que o jogo usa: menos travadas no começo. O aviso some quando termina." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "O Performance Center agora mostra FPS, memória e uso da placa durante a partida." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Aviso na primeira abertura: o Acontese é gratuito. Quem vende não é da nossa equipe." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Imagens de fundo de volta no launcher, e agora também no instalador." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Quem vem da v0.3.0: a primeira partida prepara os shaders de novo, uma vez só." },
        ],
    },
    VersaoNotas {
        versao: "v0.3.0",
        data: "19/12/2026",
        titulo: "AMD Legacy: RX 580 em 1080p",
        itens: &[
            ItemMudanca { tag: TagMudanca::Novo, texto: "Perfil RX 580 Qualidade (1080p), agora o padrão: 1920x1080 com DittoSR Balanced." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Extraia o ZIP na pasta do jogo e abra: o lançador acha o jogo e o motor sozinho." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Executável de início direto, em Configurações > Atalhos." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Motor com shaders mais leves na RX 580 e preparo de shaders com o mesmo ambiente do jogo." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Saves, cache e logs numa pasta só do lançador (AconteseAMDLegacy)." },
        ],
    },
    VersaoNotas {
        versao: "v1.3.0",
        data: "08/12/2026",
        titulo: "Auto-detecção NVIDIA/AMD e motor v1.2.4",
        itens: &[
            ItemMudanca { tag: TagMudanca::Novo, texto: "Auto-detecção NVIDIA/AMD: usa engine (NVIDIA) ou engine\\amd (AMD Radeon WIP) no mesmo launcher." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Motor atualizado para v1.2.4 (e canal v1.2.4-amd WIP para testes AMD com Anti-Lag 2 e fsr_fg_version)." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Atualizando da v1.2.0 ou anterior: a 1ª partida recompila o cache de shaders/pipelines uma vez (Cache: FULL)." },
        ],
    },
    VersaoNotas {
        versao: "v1.2.0",
        data: "07/12/2026",
        titulo: "Motor v1.2.0",
        itens: &[
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Motor atualizado para o v1.2.0: correções de sombras, RT e shaders, e proteção de VRAM/RAM em placas de 8–10 GB." },
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "A 1ª partida depois da atualização recompila o cache de shaders uma vez (alguns minutos)." },
        ],
    },
    VersaoNotas {
        versao: "v1.1.1",
        data: "06/12/2026",
        titulo: "Visual Leonida e menu F10 completo",
        itens: &[
            ItemMudanca { tag: TagMudanca::Novo, texto: "Visual Leonida e logo AN na janela, na barra lateral e nos atalhos." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "Todas as opções do menu F10 estão desbloqueadas." },
        ],
    },
    VersaoNotas {
        versao: "v1.1.0",
        data: "06/12/2026",
        titulo: "Motor e telemetria ao vivo",
        itens: &[
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Motor atualizado para a base v1.1.6+, com migração das configurações da v1.0." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Assistente de primeiros passos e monitor de FPS, memória e gargalos em tempo real." },
        ],
    },
    VersaoNotas {
        versao: "v1.0.1",
        data: "01/12/2026",
        titulo: "Launcher em repositório próprio",
        itens: &[
            ItemMudanca { tag: TagMudanca::Novo, texto: "Pacote portátil com o motor e atualizações assinadas." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Simulação de orçamento de memória para PCs com 8 GB de VRAM e 16 GB de RAM." },
        ],
    },
];

pub fn novidades_recentes() -> &'static VersaoNotas {
    &HISTORICO[0]
}
