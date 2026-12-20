# Acontese AMD Legacy

Lançador para Windows x64 e motor larp adaptado à Radeon RX 580 2048SP (Polaris, 8 GB), uma GPU que não oferece mesh shaders nem DXR. A instalação de referência usa vkd3d-proton e DittoSR.

## Baixar e jogar

1. Baixe `acontese-amd-legacy-v0.3.0-win-x64-completo.zip` em [Releases](https://git.gtahub.st/baianoleek2/acontese-amd-legacy/releases) e extraia **dentro da pasta do jogo**, a que tem `MicrosoftGame.Config`.
2. Abra `AconteseAMDLegacy.exe` e clique em **Jogar**.

Nenhum arquivo do jogo é substituído, e o jogo não vem no pacote: é necessária uma instalação compatível própria. A primeira abertura é lenta, porque os shaders são preparados na sua placa.

> **Ainda há quedas.** A placa de referência tem travamentos intermitentes do driver, sem causa encontrada. Salve com frequência e deixe a geração de quadros desligada.

Este repositório reúne o código do lançador, os patches gráficos revisados do motor, o patch do vkd3d-proton e as ferramentas de medição. O código-fonte completo do motor acompanha cada release em `acontese-amd-legacy-vX.Y.Z-fontes.zip`.

## O que mudou

- **Renderização em 720p.** Corrigimos o caso em que o cálculo deixava a largura interna exatamente na metade da saída, com a altura alinhada de forma diferente. Na rodada de referência em que 1280×720 resultou em 656×368 internos, não houve quadros brancos nas 344 amostras verificadas.
- **Compatibilidade Polaris.** O motor adapta operações wave32 em hardware wave64 e traduz mesh shaders por compute e vertex shaders. Os patches incluem componentes de vertex pull, viés de textura e composição de HUD. Alguns componentes exigem a integração completa do motor.
- **Lançador.** A edição oferece os perfis **RX 580 Qualidade (1080p)**, o padrão, e **RX 580 Desempenho (720p)**, com migração automática dos perfis anteriores. Extraído na pasta do jogo, acha o jogo e o motor sozinho. Mantém os ajustes gráficos do F10 e remove a integração com mod menus e treinadores. O lançador obtém a identidade do título a partir do manifesto local e migra a configuração de `AconteseNvidia.toml` para `AconteseAMDLegacy.toml` ao salvar.
- **Atualizações.** O atualizador permanece desativado enquanto a distribuição é preparada.

[Histórico detalhado](CHANGELOG.md) · [Patches gráficos](engine/patches/README.md)

## Desempenho de referência

- **v0.3.0 (19/12/2026):** RX 580 2048SP de 8 GB, perfil **RX 580 Qualidade (1080p)** (render 1120×624), geração de quadros desligada: cerca de **15 FPS** na cidade (65 a 66 ms por quadro) e na praia (67 ms). Em jogo livre, com o OBS aberto, chegou a cerca de 11 FPS.
- **v0.2.0 (14–15/12/2026):** Na RX 580 2048SP de 8 GB em 1280×720 (com OBS aberto na instalação de referência, sem `DEVICE_LOST`):
  - **Onda 3 RX 580 Desempenho** (DittoSR Ultra Desempenho): cerca de **17,7 FPS** na cidade (p95 59,9 ms, 0% > 66,7 ms) e **17,9 FPS** na praia (p95 60,2 ms, 0% > 66,7 ms); até **18,15 FPS** em ensaio isolado na cidade.
  - **Onda 2 RX 580 Qualidade** (DittoSR Desempenho): cerca de **16,1 FPS** na cidade e **16,9 FPS** na praia.
- **v0.1.0 (12/12/2026):** Cerca de **15–16 FPS renderizados** na cidade a 1280×720, com FSR em Desempenho e SplitCam fechado (10–11,5 FPS com SplitCam aberto). São medições da instalação de referência.

## Compilar o lançador

Use Windows x64, Rust com o toolchain indicado no projeto, Visual Studio Build Tools com C++ e Windows SDK com `rc.exe` no PATH. Compile de dentro da pasta `launcher`, onde fica a configuração da CRT estática:

~~~powershell
cd launcher
cargo build --locked --release
cargo test --locked --release
~~~

O binário se chama `AconteseAMDLegacy.exe`. Os patches do motor têm uma base LarpCity AMD 1.2.4 documentada separadamente. [Configuração](docs/configuracao.md) · [Como aplicar os patches](engine/patches/README.md)

## Créditos

- **AconteseNvidia 1.3.0**, de **baianoleek** e **badDevelopper**, é a base do lançador.
- **larp / LarpCity**, creditado no lançador a **gamingwithhomie** e contribuidores, fornece a base do motor, na linhagem do **larp de CNF** e do **VIctory de Marvisak**. Os créditos herdados atribuem melhorias de interface e compatibilidade ao **Darner de tyr0nsur**.
- **LMScenova-Larp** e **victory-rx580** são as referências para compatibilidade com Polaris. O trabalho local também consultou e adaptou componentes do **vodka**.
- **vkd3d-proton**, **DXVK**, **AMD FidelityFX / FSR**, **DittoSR** (Vancete), **AMD D3D12 Memory Allocator**, **NVIDIA Image Scaling** e **roxmltree** são creditados com suas licenças e notas de procedência. [Procedência e licenças por componente](PROVENANCE.md)

O lançador e os patches derivados do larp seguem GPL-3.0-or-later. O patch do vkd3d-proton segue a licença do componente de origem. [Licença principal](LICENSE)
