# Histórico de alterações

## 1.20

Para Windows e Linux. Quase tudo foi testado só no Linux, numa RX 580 2048SP.

O número pulou da 0.5.0 para a 1.20 para o Acontese das placas AMD e o das Nvidia seguirem a mesma contagem.

### Carros e mods

- **Página Mods no lançador.** Tudo nela começa desligado, e cada coisa tem a sua chave.
- **Carros de mod**, trazidos do Acontese das placas Nvidia: Vectra, Jetta, Saveiro e a Trailblazer da PM de São Paulo. O lançador abre a página do autor, espera o arquivo chegar, confere se é o que já vimos e instala. Nenhum instalador de terceiros é aberto. Quem põe os carros no jogo é o Car Loader, de Lqpv, baixado da página dele. No Linux é preciso ter o `bsdtar` ou o 7-Zip para os pacotes `.rar`.
- **Outros mods.** Os `.dll` e `.asi` da pasta `mods` aparecem numa lista, e só entra no jogo o que você ligar. Antes, ligar o mod menu abria tudo o que estivesse na pasta: quem usava outros mods precisa ligá-los uma vez.

### Visual e menus

- **Visual próprio.** Os contadores do F9, o menu F10 e o aviso de shaders sendo preparados foram redesenhados do zero, com a marca nova do Acontese. O F9 tem dois tamanhos: o pequeno, uma faixa fina com o essencial, e o completo, com gráfico, 1% mais baixo, o que está segurando o FPS e a memória: a RAM do jogo, a do PC todo e a VRAM que o jogo usa. O aviso de shaders é uma faixa fina no topo e não cobre mais o jogo.
- **Modo Personalizado no F10.** Seco, Balanceado, Qualidade e Ultra agora são conjuntos completos: escolher um deles devolve todas as opções, não só o tamanho da imagem. Mudou qualquer uma, o modo passa a Personalizado, que fica guardado para você voltar a ele quando quiser.
- **F10 mais difícil de mexer sem querer.** As setas só mudam um valor depois do **A** (ou Enter) em cima dele, e o **B** desiste. A seta para a esquerda leva às páginas e aos botões Reiniciar e Sair.
- **Sair do jogo** no F10. Pede para apertar duas vezes, para não perder a partida sem querer.
- **FSR 4 e geração de quadros na tela de jogar.** Antes estavam só nos ajustes avançados. O FSR 4 leve deixa a imagem mais limpa que a do modo normal e tira uns 3 FPS; o FSR 4 completo é bem mais pesado. A geração de quadros continua desligada de fábrica.
- **O modo Desempenho agora se chama Seco.** É o mesmo modo, com um nome que diz o que ele faz: corta quase tudo.
- **O motor agora se chama `AconteseLegacy.exe`.** Os créditos dos projetos de que ele veio continuam no Sobre e no `PROVENANCE.md`.
- **Atualização pelo launcher.** Da 1.20 em diante, ele avisa quando sai uma versão nova e instala com um clique, sem mexer nos saves nem nas configurações. Só aceita instaladores assinados por nós. Quem está na 0.5.0 ou antes baixa esta à mão uma última vez.

### O que corrigimos

- **A chuva que não aparecia.** O jogo molhava o chão, mas não desenhava as gotas. Eram três defeitos somados. O primeiro é do próprio jogo, que no mapa livre pedia zero gotas; essa correção é da comunidade (KetcappDev, Enlil e kGierek), já vem ligada e pode ser desligada no F10, em Imagem ("Conserto da chuva"). Os outros dois eram nossos: o lançador desligava a passagem que cria as gotas, para economizar tempo, e a névoa que o motor calcula adiantada fazia a placa descartar as gotas logo depois de desenhá-las. A névoa continua adiantada, sem perder desempenho. A chuva pesa: se o FPS cair demais, desligue-a no F10.
- **Uma queda em que a imagem congelava e, 30 segundos depois, o jogo fechava.** A lista em que o jogo guarda pedaços de memória podia fechar em círculo. O motor agora evita isso e, se acontecer, refaz a lista. Nos testes que imitam a lista, a trava some; no jogo de verdade ela é rara, e só o uso vai confirmar.
- **Geração de quadros.** O quadro do jogo aparecia fora do meio do tempo, e o carro em velocidade deixava para-choque repetido, manchas na pista e uma sombra que travava. O ritmo ficou regular, e quase tudo isso sumiu, no FSR e no MVFG. Em alta velocidade ainda sobra um pouco de rastro atrás e ao lado do carro.
- **O rastro de luz atrás do carro**, que aparecia mesmo sem geração de quadros, ficou menor.
- **O pacote de logs do lançador.** Saía quase vazio. Agora leva os registros desta partida e da anterior, as quedas e as configurações, sem o nome de usuário nem o do computador. A cópia de memória das quedas fica de fora.

### Mod menu

- **Mod menu novo**, com fotos de carros, armas e personagens, prévia em 3D, carros especiais, troca de personagem, guarda-roupa, guarda-costas, animações, clima, locais do mapa, ESP, radar e o modo Caos. Só para jogar offline. **F4** ou **RB + esquerda** abre.
- **O menu agora é desenhado pelo próprio motor.** Antes ele abria uma janela por cima do jogo, e no Windows só aparecia com o jogo em janela. Outros mods também podem usar esse caminho (`acontese_mod_ligar`, em `engine/crates/larp-gpu/src/overlay/mods.rs`).

### O que ainda falta

- Sombra quadrada que segue o personagem em alguns lugares, árvores que se deformam de longe, quadradinhos pretos perto das barras de cinema e uma cutscene que pode sair preta à noite.
- O FSR 4, a geração de quadros e o mod menu novo ainda não foram testados no Windows.
- Os carros de mod já rodaram no motor das placas Nvidia; na RX 580 ainda não foram testados.

## 0.5.0

Para Windows e Linux.

### O que corrigimos na imagem

- **A noite voltou.** Das 19h30 às 5h o céu ficava preto, os postes e os faróis quase sumiam, e personagens, árvores e prédios apareciam chapados, todos da mesma cor alaranjada. Agora o céu tem cor, a cidade acende e o pôr do sol fica roxo, como no jogo. A causa era nossa: uma luz mínima fixa, feita para os cômodos escuros, era mais forte que toda a luz da noite. Agora, na rua, ela nunca passa da metade da luz média da cena, e dentro das casas há um mínimo próprio, para nada ficar no breu. De dia a imagem é a mesma (`LARP_AMBIENT_FLOOR` e `LARP_AMBIENT_FLOOR_ROOM`).
- **A TV dentro das casas não pisca mais.** Na 0.4.1 a tela apagava em vários quadros. O brilho das telas era calculado ao mesmo tempo em que outra parte da placa já o usava.
- **A luz dentro das casas não muda mais de repente.** O motor só contava a luz do que estava na tela: ao girar a câmera, o cômodo clareava e escurecia de uma hora para a outra. Agora ele lembra das partes claras do cômodo que saíram da tela.

### O que corrigimos no motor

- **Memória da placa.** Ao entrar no mundo, o motor zerava três áreas dele e passava do fim delas, escrevendo por cima de memória que não era dele. Pode ter causado quedas raras: não temos como provar. O teste na placa mostra que agora ele para no lugar certo.

### O que ganhamos em desempenho

No Balanceado, **de 3 a 9% mais FPS parado e até 12% girando a câmera**, com a mesma resolução e as sombras completas. FPS médio com o personagem parado:

| Lugar | 0.4.1 | 0.5.0 | Ganho |
|---|---|---|---|
| Varanda | 27,6 | **29,9** | +8% |
| Rua | 26,3 | **28,6** | +9% |
| Praia | 27,7 | **29,2** | +5% |
| Cidade | 27,4 | **28,5** | +4% |
| Praça | 28,9 | **29,8** | +3% |

RX 580 2048SP de 8 GB, Ryzen 5 5500, Linux, saída em 1080p, geração de quadros desligada, mesmo save nas duas versões. O limite de FPS foi posto em 60 só para medir: o que vem ligado é 30.

**Girar a câmera** era onde mais caía. Um minuto girando sem parar e virando para trás, com quanto desse minuto ficou abaixo de 25 FPS:

| Lugar | 0.4.1: média / tempo abaixo de 25 | 0.5.0: média / tempo abaixo de 25 |
|---|---|---|
| Varanda | 24,9 FPS / 30 s | **27,9 FPS / 7 s** |
| Rua | 28,1 FPS / 10 s | **28,5 FPS / 2 s** |

Quedas rápidas para perto de 20 FPS, às vezes menos, ainda acontecem, principalmente dirigindo.

De onde veio o ganho:

- **Luz ambiente feita só pelo nosso motor** (`LARP_AMBIENT_ALONE`). Sem ray tracing, o jogo calculava uma luz que quase não aparecia na tela.
- **Reflexo dos materiais foscos feito pelo nosso motor** (`LARP_AMBIENT_ROUGH=1`), no lugar de um dos cálculos mais caros do jogo.
- **Sombras do sol ao longe em quadros alternados** (`LARP_PHASE_RATE`). Quando a câmera anda rápido, elas são refeitas em todos os quadros.
- **Mais geometria pelo caminho rápido:** personagens e outros modelos ainda iam pelo caminho lento.
- **Menos envios para a placa** em cada quadro.

Cada mudança tirou de 0,5 a 2,3 ms por quadro no lugar em que foi medida. Não dá para somar tudo: o ganho muda de lugar para lugar, e as correções de imagem usaram uma parte dele.

### Lançador

- As opções novas já vêm ligadas nos quatro modos: não é preciso mexer em nada.
- A gravação dos comandos usa 7 threads, e não 8, em processadores com 12 ou mais. O jogo precisa das que sobram.
- As novidades desta versão aparecem no lançador nos sete idiomas.
- O aviso da primeira abertura e a tela Sobre têm botão para o Discord do projeto, e o Acontese AMD Legacy entrou na lista de créditos.
- **Licença:** continua GPL-3.0. Desde esta versão, quem distribuir uma cópia modificada deve manter o nosso crédito e avisar que não é a original. Os termos estão em `PROVENANCE.md`.
- **Windows, com o driver RADV ligado em Correções:** o jogo usa as contas de 16 bits da placa. Na cidade foi de 16,5 para 18,4 FPS, numa medida só. Com o driver da AMD isso não muda.
- **Trabalho em paralelo na placa** continua desligado no Windows: rendeu mais FPS nos testes, mas com pausas que ainda não entendemos.

### Ao atualizar

- Rode o instalador novo por cima. Saves, configurações e mod menu ficam.
- A primeira partida prepara os shaders de novo, uma vez só.

### Limitações conhecidas

- **O processador conta muito.** Os números são de um Ryzen 5 5500. Processadores de núcleos lentos, mesmo com muitos deles, não chegam lá: num Xeon E5-2680 v4 com RX 580, uma pessoa relatou de 14 a 18 FPS na 0.4.1, e o registro mostra a placa parada, esperando o processador.
- **Resizable BAR desligado custa cerca de 3 ms por quadro**, uns 2 FPS. Se a sua placa-mãe tiver a opção, ligue "Above 4G Decoding" e "Resizable BAR" na BIOS.
- Testado em uma placa só, a RX 580 2048SP de 8 GB, no CachyOS e no Windows 11. O driver ajustado do Linux não foi testado na RX 580 de 2304SP.
- **No Windows,** foi jogada uma versão de teste de dois dias antes. As correções da noite, da TV e da luz das casas só foram vistas no Linux, e o FPS é menor: 18,4 na cidade com o driver RADV, numa medida só.
- Ao virar a câmera muito rápido podem aparecer quadradinhos claros por um instante, e o vidro do box do banheiro às vezes perde a textura por um quadro.
- Às vezes aparecem quadradinhos escuros no céu, de dia. Ainda não achamos a causa.
- Com o OBS gravando ou transmitindo, o jogo perde alguns FPS.
- Trocar o upscaling pelo F10 durante uma tela de carregamento pode derrubar o jogo. Troque com o jogo já aberto.
- O vidro da frente do aquário aparece rosado, e carros muito distantes usam modelos simples.

## 0.4.1

Por enquanto só para Linux. No Windows, continue na 0.4.0.

### Motor

- **Mais FPS com a mesma imagem.** Os shaders usam as contas de 16 bits e o produto próprios da placa (`LARP_F16_NATIVE`, `LARP_LEGACY_NATIVE`, `LARP_GCN_FLOAT`), quando o driver os aceita. A geometria vai em lotes maiores (`LARP_MESH_IB=4x64`, `LARP_MESH_SOFT=1`), e a gravação dos comandos foi dividida entre mais núcleos do processador (`LARP_SUBRENDER_WORKERS`, `LARP_SUBRENDER_ASYNC`, `LARP_SUBRENDER_EARLY`).
- **Trabalho em paralelo na placa.** O céu, as sombras e a névoa são calculados na fila de computação, ao lado do resto do quadro (`LARP_ASYNC_COMPUTE`, `LARP_ASYNC_PASS`, `LARP_FOG_EARLY`).
- A água é desenhada depois do que a esconde (`LARP_LATE_WATER=1`).
- Trocar o modo de imagem no menu F10 não enche mais a memória da placa. Antes, o jogo podia cair depois de algumas trocas.
- Se o jogo congelar, o motor grava no registro onde cada parte parou (`LARP_STALL_S=8`).

### Lançador

- **Driver ajustado para a RX 580 no Linux.** É o RADV do Mesa 26.3.3 com as nossas mudanças, usado só no processo do jogo: nada é instalado no sistema. Vem ligado na RX 580 2048SP (`6FDF`), a placa em que foi testado. Nas outras RX 580 (`67DF`) dá para ligar em Compatibilidade. O lançador testa o driver na placa antes de cada partida e volta ao do sistema se ele falhar, se a placa cair ou se o PC parar com o jogo aberto. O código está em `third_party/mesa`.
- **O que faltar no sistema, o lançador instala (Linux):** o Mesa (o driver Vulkan da AMD), o Python, o `curl`, o `tar` e o `xz`. Ele usa o gerenciador de pacotes da distribuição, e a senha é pedida numa janela do próprio sistema: o lançador nunca a vê. Se nada faltar, nenhuma senha é pedida. Conferido em Ubuntu 22.04 e 24.04, Debian 12 e 13, Fedora, Arch e openSUSE. Nos sistemas que não deixam instalar assim, como Bazzite e SteamOS, ele diz o que falta.
- **Trabalho em paralelo na placa**, em Gráficos: ligado no Linux, desligado no Windows, onde ainda não foi testado.
- **Sombras completas** em todos os modos, com duas áreas: nítida de perto e com as árvores de longe. Dá para desligar em Gráficos. Quem vem da 0.4.0 passa a ter as duas.
- A lista de gráficos para **Preparar shaders** foi de 3.285 para 5.849 itens: menos travadinhas ao ver algo pela primeira vez.

### Ao atualizar da 0.4.0

- Rode o instalador novo por cima. Saves, configurações e mod menu ficam.
- A primeira partida prepara os shaders de novo, uma vez só.

### Limitações conhecidas

- O jogo foi testado em uma placa só, a RX 580 2048SP de 8 GB, no CachyOS. Nas outras distribuições conferimos a instalação e a abertura do driver na placa, não uma partida. O driver ajustado não foi testado na RX 580 de 2304SP.
- Com o OBS gravando ou transmitindo, o jogo perde alguns FPS.
- Trocar o upscaling pelo F10 durante uma tela de carregamento pode derrubar o jogo. Troque com o jogo já aberto.
- O vidro da frente do aquário aparece rosado, e carros muito distantes usam modelos simples.

## 0.4.0

### Lançador

- **Instalador** para Windows e Linux, no lugar do ZIP. Acha o jogo, pergunta o idioma, o modo de gráfico e se você quer o mod menu, e põe tudo na pasta do jogo. Se o jogo estiver num disco do Windows aberto pelo Linux, ou numa pasta sem permissão de gravar, instala numa pasta do usuário e só lê o jogo. Atualiza por cima da 0.3.0 sem mexer em saves nem configurações.
- **Desinstalar** em Configurações > Mods e avançado, e em Aplicativos instalados no Windows. O jogo, os saves e as configurações ficam.
- **Linux.** O mesmo lançador, com janela própria em Wayland e X11. Prepara o jogo com um clique: baixa o Proton, o umu-launcher e o compilador de shaders da Microsoft dos endereços oficiais, confere o SHA-256 de cada um e guarda tudo em `~/.local/share/AconteseAMDLegacy`. O jogo entra no contêiner só para leitura. Não pede senha de administrador.
- **Página Saves**, na barra lateral. Mostra as suas partidas, com a data e quanto do jogo está feito, e traz as de outro port: procura no computador (larp, VIctory, vodka, Darner, LMScenova e versões antigas do Acontese), numa pasta ou num `.zip`. Os saves que já estavam no lugar vão para um backup, e dá para voltar a eles na mesma página. As datas são mantidas. Um save sozinho entra com os ajustes do jogo que já estavam ali.
- **Saves prontos:** um no começo da história, com o Jason em casa logo depois do prólogo, e um com 70% do jogo feito, que circula na comunidade.
- **Aviso na primeira abertura** de cada versão: o Acontese é gratuito, e quem vende não é da nossa equipe. Fica também em Configurações > Sobre.
- **Migrar os saves** agora troca a pasta inteira. Antes, copiava por cima, e o motor apagava o save trazido quando o que já estava ali tinha um número de versão maior.
- **Preparar shaders** agora prepara também os gráficos que o jogo desenha. O jogo cria mais de 80 mil pipelines e não diz quais usa, então uma instalação nova só preparava os de cálculo e travava ao desenhar cada coisa pela primeira vez. O pacote traz a lista dos que vimos em uso (`pipelines_do_jogo.txt`, só identificadores). O aviso "Shaders não compilados" some quando a preparação termina e volta se o driver mudar.
- **Performance Center:** FPS, memória e uso da placa saem do registro do motor. Antes, ele esperava um arquivo que o motor não grava.
- **Imagens de fundo** de volta no lançador, e agora também no instalador. A arte do jogo entra no rodízio, lida da cópia de quem joga.
- **Quatro modos de gráfico:** Desempenho, Balanceado (o padrão), Qualidade e Ultra qualidade, este marcado como não recomendado. Os perfis da 0.3.0 migram sozinhos. Trocar de modo não refaz o cache de shaders.
- **Sete idiomas:** português, inglês, espanhol, francês, russo, árabe (com a tela espelhada) e turco. O idioma escolhido vale também para o menu F10.
- **Página Correções, no Windows.** Verifica se o processador enxerga os 8 GB da placa e, se for o caso, oferece a correção com os riscos explicados, aceite e botão de desfazer. Só para as placas `6FDF` (testada) e `67DF` (não testada).
- **Driver RADV experimental no Windows**, usado só pelo processo do jogo. Liberado apenas para a placa e a versão de driver testadas. Depois de uma queda do sistema, o lançador volta sozinho ao driver da AMD.
- **Página Compatibilidade, no Linux:** mostra o que falta no sistema, com o comando da sua distribuição.
- **Mod menu:** desligado por padrão. O INDIANO MOD pode ser posto na instalação ou depois, em Configurações > Mods e avançado, e tirado ali mesmo. O motor não confunde mais a janela de um mod com a do jogo, que ficava toda branca.
- As opções que só servem para NVIDIA não aparecem mais em outras placas.

### Motor

- Água sem os espigões verdes (`LARP_COHERENT_VIEWS=0`).
- Os dois shaders da luz da água voltaram a funcionar na RX 580: eles exigiam ondas de 32 e a placa só tem de 64.
- Reflexo da pintura dos carros sem manchas claras (`LARP_OPAQUE_STATS=1`).
- Luz ambiente própria dentro de cômodos (`LARP_AMBIENT_ROOM`).
- Árvores e palmeiras nítidas de mais longe (`LARP_LOD_SCALE=0.28`).
- Segunda área de sombra opcional.
- Árabe no menu F10, com letras ligadas e texto da direita para a esquerda.

### Ao atualizar da 0.3.0

- A primeira partida prepara os shaders de novo, uma vez só, por causa da correção da água.

### Limitações conhecidas

- Travamentos intermitentes do driver da AMD no Windows, sem causa encontrada.
- Com o RADV no Windows, a memória compartilhada cresce ao longo da sessão. A causa está em estudo.
- No Windows, o mod menu só aparece com o jogo em janela, não em tela cheia (Alt+Enter alterna).
- O vidro da frente do aquário aparece rosado.
- Carros muito distantes usam modelos simples.

## 0.3.0

### Motor

- Shaders mais leves na RX 580: nova forma de tradução (`LARP_LEGACY_FORM=4`) que tira proteções desnecessárias de multiplicação. Medida na cidade em 1080p, baixou o quadro em cerca de 3,4 ms. Os shaders de água mantêm a proteção completa.
- Malha por vertex shader com buffer de índices (`LARP_MESH_VS=2`, `LARP_MESH_IB`, `LARP_MESH_BATCH`) no lugar de parte do trabalho em compute.
- Controle de passes por fase (`LARP_PHASE_RATE`), nível 6 de reflexos (`LARP_RT_SKIP_DEAD=6`) e preparo de pipelines a frio com limite de espera.
- vkd3d-proton recompilado com leitura opcional de estatísticas de shader da AMD, desligada por padrão.

### Lançador

- Perfil **RX 580 Qualidade (1080p)**, agora o padrão: 1920×1080, DittoSR Balanced, streaming de 3000 MB. Substitui o "Onda 2" de 720p, que migra sozinho. O "Onda 3" passa a se chamar **RX 580 Desempenho (720p)**.
- O ZIP pode ser extraído na pasta do jogo: o lançador acha o jogo e o motor e dispensa o assistente.
- Motor, saves, cache e logs ficam na subpasta `AconteseAMDLegacy`, sem se misturar com a pasta `data` do jogo. A pasta pode mudar de lugar depois do primeiro uso.
- Ao atualizar da 0.2.0, os saves continuam onde estavam e o cache de shaders recomeça, para não reaproveitar shaders do motor anterior.
- Aviso ao abrir quando a pasta não permite gravação.
- Executável de início direto em Configurações > Atalhos.
- "Preparar shaders" usa o mesmo ambiente e as mesmas opções do botão Jogar. Antes, o cache feito ali podia não servir para o jogo.
- O lançador não depende mais das DLLs do Visual C++.

### Limitações conhecidas

- Travamentos intermitentes do driver na placa de referência, sem causa encontrada.
- Em algumas sessões aparecem defeitos na superfície da água.
- O perfil de 720p não foi remedido com este motor.

## 0.2.0

### Motor e estabilidade

- Chaves de ambiente estritamente de log (`VKD3D_LOG_FILE`, `VKD3D_DEBUG`) passaram a ser ignoradas na identidade do manifesto de pipelines aquecidos (`warm-manifest-v1.bin`), evitando recompilação fria ao alternar pastas de log entre sessões.
- Melhorias de estabilidade sob captura de tela (OBS) e ajuste de barreiras opcionais para reduzir picos de quadro e quedas de driver na RX 580.

### Lançador

- Dois perfis RX 580 destravados e selecionáveis na tela inicial e no assistente:
  - **Onda 3 RX 580 Desempenho** (`rx580_o3_desempenho`): 1280×720, DittoSR em Ultra Desempenho e barreira otimizada, priorizando estabilidade e maior FPS (~17,7–18,2 FPS na cidade e na praia na instalação de referência).
  - **Onda 2 RX 580 Qualidade** (`rx580_o2_qualidade`): 1280×720, DittoSR em Desempenho, priorizando nitidez e detalhes visuais (~16,1–16,9 FPS na instalação de referência).
- Migração automática de configurações novas ou marcadas com o perfil `rx580` anterior para **Onda 3 RX 580 Desempenho**.

## 0.1.0

### Compatibilidade gráfica

- Ajuste no cálculo da resolução interna que corrige a tela branca observada no caso de largura em meia escala e altura alinhada de forma diferente.
- Compatibilidade de operações wave32 em hosts wave64 e componentes para converter mesh shaders em compute e vertex shaders.
- RCAS para nitidez do FSR, com tratamento da faixa HDR e de valores não finitos.
- Componentes de viés de textura e composição do HUD no MVFG. Ajustes experimentais ainda dependem de validação separada.

### Lançador

- Perfil RX 580 com 1280×720, FSR em Desempenho e geração de quadros desligada.
- Gráficos e configurações F10 preservados. Retirados o gerenciador de mods, o carregamento automático de mods e a ponte de controle de treinadores.
- Executável e atalhos com o nome Acontese AMD Legacy. A configuração antiga continua disponível após salvar no novo TOML.
- Identificação da instalação do título pelo manifesto local. Os arquivos de arte e o ícone herdado não são necessários ao build.
- Atualizador automático e instalação de pacotes pelo aplicativo permanecem desativados.
