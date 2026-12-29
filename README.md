# Acontese AMD Legacy

Lançador para **Windows e Linux** e motor adaptado à Radeon RX 580 2048SP (Polaris, 8 GB), uma GPU sem mesh shaders nem DXR.

[English below](#english)

> **O Acontese é gratuito, e sempre vai ser.** Tem gente se passando pela equipe do Acontese e vendendo o nosso port. Não compre: nós não vendemos nada. Se alguém cobrou de você, foi golpe. A página oficial é esta, e os arquivos saem só em [Releases](https://git.gtahub.st/baianoleek2/acontese-amd-legacy/releases).
>
> **Quer dar uma força?** O que mais pesa hoje são as assinaturas do Claude, a ferramenta que a gente usa para otimizar o jogo na RX 580. Se o port te divertiu e você quiser ajudar a manter isso, qualquer valor no Pix já faz diferença. Só se quiser e puder: quem não doa joga exatamente a mesma versão.
>
> Chave Pix (aleatória): `76a6cd3e-9710-4a90-989d-432c4d7490e7`

**Canais oficiais:** [página e downloads](https://git.gtahub.st/baianoleek2/acontese-amd-legacy) · [Discord, para acompanhar o projeto](https://discord.gg/nJYdTDy462)

## Baixar e jogar

1. Baixe o instalador do seu sistema em [Releases](https://git.gtahub.st/baianoleek2/acontese-amd-legacy/releases):
   - Linux: `Instalar-AconteseAMDLegacy-1.20.0-linux-x64`
   - Windows: `Instalar-AconteseAMDLegacy-1.20.0.exe`
2. Abra e siga as telas: idioma, pasta do jogo, modo de gráfico e o que instalar. O mod menu é opcional e pode ser posto ou tirado depois.
3. Abra o launcher e clique em **Jogar**.

Da 1.20 em diante, o próprio launcher avisa quando sai uma versão nova e a instala com um clique. Quem está na 0.5.0 ou antes baixa esta aqui.

O instalador acha o jogo sozinho e põe o Acontese **na pasta do jogo**, em arquivos próprios. Se o jogo estiver num disco do Windows aberto pelo Linux, ou numa pasta sem permissão de gravar, o Acontese fica numa pasta sua e só lê o jogo. Quem já tem uma versão anterior instala por cima: os saves e as configurações ficam. Quem joga em outra instalação traz os saves na página **Saves** ou no fim da instalação.

- **Windows:** o instalador não é assinado, então o SmartScreen pode avisar. Clique em **Mais informações** e em **Executar assim mesmo**.
- **Linux:** antes de abrir, marque o arquivo como executável nas propriedades dele, ou use `chmod +x`. A instalação baixa cerca de 600 MB para preparar o Proton. Se faltar o Mesa ou outro programa, o lançador instala, e o sistema pede a sua senha numa janela dele.

Nenhum arquivo do jogo é substituído, e o jogo não vem no instalador: é necessária uma instalação compatível própria. A primeira abertura é lenta, porque os shaders são preparados na sua placa.

> **Ainda há quedas no Windows com o driver da AMD.** A placa de referência tem travamentos intermitentes do driver, sem causa encontrada. Salve com frequência e deixe a geração de quadros desligada.

## Modos de gráfico

Os quatro são em 1920×1080, com o DittoSR de fábrica. Na tela de jogar dá para trocar por **FSR 4 leve** (imagem mais limpa, uns 3 FPS a menos), FSR 4 ou FSR 3.1, e ligar a **geração de quadros**. A correção da água e, desde a 0.4.1, as sombras completas valem em todos.

| Modo | Imagem interna | Correções de imagem |
|---|---|---|
| **Seco** | 976×544 | Água e sombras |
| **Balanceado** (recomendado) | 1120×624 | Todas |
| **Qualidade** | 1280×720 | Todas |
| **Ultra qualidade** (não recomendado) | 1488×832 | Todas. Existe só para desenvolvimento |

As correções: água sem espigões verdes e com a luz certa, pintura dos carros sem manchas, luz certa dentro das casas e à noite, e árvores nítidas de longe. As sombras têm duas áreas, nítida de perto e com as árvores de longe. Desligar a segunda, em Gráficos, rende de 1 a 2 FPS.

## Página Saves

- **Seus saves:** as suas partidas, com a data e quanto do jogo está feito.
- **Trazer de outra instalação:** o lançador procura no computador os saves das versões antigas do Acontese e de outras instalações do jogo. Também dá para escolher uma pasta ou um `.zip`.
- **Saves prontos:** um no começo da história, com o Jason em casa logo depois do prólogo, e um com 70% do jogo feito, que circula na comunidade.
- **Backups:** trazer um save troca os que estão ali. Os antigos vão para um backup, e dá para voltar a eles ali mesmo.

## Driver ajustado (Linux)

Desde a 0.4.1, o pacote para Linux traz o RADV, o driver Vulkan livre da AMD, com as nossas mudanças para a RX 580. Só o jogo usa: nada é instalado no sistema, e os outros programas seguem com o driver de sempre.

- Vem ligado na RX 580 2048SP (`6FDF`), a placa dos nossos testes. Nas outras RX 580 (`67DF`), ligue em **Compatibilidade**: ainda não testamos nelas.
- Antes de cada partida o lançador testa o driver na placa. Se algo falhar, o jogo abre com o driver do sistema.
- O código e o script para compilar estão em [`third_party/mesa`](third_party/mesa/LEIA-ME.md).

## Página Correções (Windows)

O lançador confere a sua placa e só oferece o que se aplica a ela. Nada é feito sem você ler os riscos e aceitar, e tudo tem botão de desfazer.

- **Memória da placa (8 GB).** Numa RX 580, o processador costuma enxergar só 256 MB da memória da placa. O driver da AMD já tem a função que libera os 8 GB, mas a deixa desligada nas placas antigas. A correção liga três valores do próprio driver no registro. Precisa de administrador, de reiniciar o PC e de uma placa-mãe com "Above 4G Decoding" e "Resizable BAR" ligados. O lançador diz se já está feito, se falta algo ou se não é para o seu PC.
- **Driver RADV (experimental).** O RADV é o driver Vulkan livre do Linux. O instalador traz uma cópia compilada para Windows, usada só pelo processo do jogo: nada é instalado, e o driver da AMD continua no lugar. É liberado apenas para a combinação que testamos (RX 580 2048SP de 8 GB com o driver `31.0.21923.11000`). O suporte à RX 580 nele é um porte nosso, não oficial.

## Desempenho de referência

RX 580 2048SP de 8 GB, 1080p, geração de quadros desligada:

- **Linux, 0.5.0** (27/12/2026): no modo Balanceado, de **28,5 a 30 FPS** com o personagem parado, conforme o lugar, e cerca de 28 girando a câmera sem parar, com quedas rápidas para perto de 20, às vezes menos. Na rua à noite, com trânsito, de 24 a 28.
- **Linux, 0.4.1:** nas mesmas condições, de 26,2 a 28,5 FPS parado e de 25 a 28 girando a câmera. No modo Seco, cerca de 29 na cidade, e no Qualidade, 24. Com o driver do sistema no lugar do ajustado, o Balanceado cai para cerca de 22.
- **Linux, 0.4.0** (modo Balanceado): cerca de 17 a 19 FPS na cidade.
- **Windows, driver da AMD** (0.3.0): cerca de **15 FPS** na cidade e na praia.
- **Windows, RADV** (versão de teste da 0.5.0): **18,4 FPS** na cidade com as contas de 16 bits, que agora vêm ligadas, contra 16,5 sem elas. Uma medida de cada.
- **Windows, RADV com os 8 GB liberados** (0.4.0): em jogo livre ficou de 17 a 19% acima do driver da AMD em cenas de peso parecido. É um indício, não uma medida controlada.

Esses números são de um PC com **Ryzen 5 5500**. O processador conta muito neste jogo: os de núcleos lentos, mesmo com muitos deles, como os Xeon E5 antigos, ficam bem abaixo. O Resizable BAR desligado na BIOS custa mais uns 2 FPS.

## O que há neste repositório

O código do lançador, os patches gráficos revisados do motor, os patches do vkd3d-proton e do RADV (Linux e Windows) e as ferramentas de medição. O código-fonte completo do motor acompanha cada release em `acontese-amd-legacy-vX.Y.Z-fontes.zip`, porque contém dados específicos do título.

O INDIANO MOD, um mod menu para jogar offline, é opcional e do IBLGROUP. O instalador o baixa só se você pedir, e dá para pôr, tirar ou desligar depois na página **Mods**. Na partida, **F4** ou **RB + esquerda** o abre. Ele é uma DLL própria, sem código do motor, e o fonte dele não é publicado.

[Histórico detalhado](CHANGELOG.md) · [Configuração](docs/configuracao.md) · [Patches gráficos](engine/patches/README.md)

## Compilar o lançador

~~~sh
cd launcher
cargo build --locked --release
cargo test --locked --release
~~~

No Windows, use o Rust do `rust-toolchain.toml` e o Visual Studio Build Tools com C++ e Windows SDK. No Linux, basta o Rust e um compilador C. O instalador é o próprio lançador com o pacote colado no fim. Como montar e as outras partes estão em `COMPILAR.md`, no ZIP de fontes.

## Créditos

- **Acontese AMD Legacy**, da **Equipe Acontese**: este lançador e os ajustes do motor e do driver para a RX 580.
- **AconteseNvidia 1.3.0**, de **baianoleek** e **badDevelopper**, é a base do lançador.
- **larp / LarpCity**, creditado no lançador a **gamingwithhomie** e contribuidores, fornece a base do motor, na linhagem do **larp de CNF** e do **VIctory de Marvisak**. Os créditos herdados atribuem melhorias de interface e compatibilidade ao **Darner de tyr0nsur**.
- **LMScenova-Larp** e **victory-rx580** são as referências para compatibilidade com Polaris. O trabalho local também consultou e adaptou componentes do **vodka**.
- **eufrost** achou os dois shaders da luz da água que o motor recusava na RX 580. Os nossos foram compilados do nosso próprio fonte. **bymsec** e a comunidade testaram e relataram problemas.
- **Mesa / RADV**: Bas Nieuwenhuizen, Valve, Red Hat, Collabora, AMD e contribuidores. O backend para Windows é de **Lukas Lipp**.
- **Proton** (Valve), **Wine**, **CachyOS** e **umu-launcher** (Open Wine Components) fazem o jogo abrir no Linux.
- **vkd3d-proton**, **DXVK**, **AMD FidelityFX / FSR**, **DittoSR** (Vancete), **AMD D3D12 Memory Allocator**, **NVIDIA Image Scaling** e **roxmltree** são creditados com suas licenças e notas de procedência. [Procedência e licenças por componente](PROVENANCE.md)

O lançador e os patches derivados do larp seguem GPL-3.0-or-later. Os patches do vkd3d-proton e do Mesa seguem a licença do componente de origem. Quem distribuir uma versão modificada deve manter o nosso crédito e avisar que não é a original: veja os [termos adicionais](PROVENANCE.md#termos-adicionais-gpl-30-seção-7). [Licença principal](LICENSE)

## English

Launcher for **Windows and Linux** plus an engine adapted to the Radeon RX 580 2048SP (Polaris, 8 GB).

> **Acontese is free, and always will be.** Some people are posing as the Acontese team and selling our port. Do not buy it: we do not sell anything. If someone charged you, it was a scam. This is the official page, and downloads are only in [Releases](https://git.gtahub.st/baianoleek2/acontese-amd-legacy/releases). Follow the project on [Discord](https://discord.gg/nJYdTDy462).

1. Get the installer for your system from [Releases](https://git.gtahub.st/baianoleek2/acontese-amd-legacy/releases): `Instalar-AconteseAMDLegacy-1.20.0-linux-x64` for Linux or `Instalar-AconteseAMDLegacy-1.20.0.exe` for Windows.
2. Open it and follow the screens: language, game folder, graphics mode and what to install. It finds the game and installs **in the game folder**. If the game is on a Windows disk opened from Linux, or in a folder you cannot write to, it goes in a folder of yours instead.
3. Open the launcher and press **Play**.

On Windows, SmartScreen may warn because the installer is not signed: choose **More info**, then **Run anyway**. On Linux, mark the file as executable first (file properties, or `chmod +x`); setup downloads about 600 MB to prepare Proton. If Mesa or another tool is missing, the launcher installs it and the system asks for your password in its own window. Installing over an older version keeps your saves and settings. On Linux, 0.4.1 also brings a Vulkan driver tuned for the RX 580 (Mesa RADV with our changes), used only by the game: on by default on the 2048SP card, optional on the others, in Compatibility. The **Saves** page brings saves from other ports (folder, `.zip` or a search of your computer), has two ready-made ones and keeps backups. On Windows, the optional mod menu only shows with the game in a window for now (Alt+Enter).

The game is not included and none of its files are replaced. The first start is slow because shaders are prepared on your card. The launcher speaks English, Spanish, French, Russian, Arabic, Turkish and Portuguese: pick yours at the bottom of the sidebar. On Windows with the AMD driver the reference card still has occasional driver crashes, so save often.
