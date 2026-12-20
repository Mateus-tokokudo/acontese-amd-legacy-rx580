# Procedência e licenças

| Componente | Base conferida | Licença e alterações |
|---|---|---|
| larp / LarpCity | Canal AMD v1.2.4, commit `1c9c236d3119fd7aef3443554e457739243f0692` | GPL-3.0-or-later no manifesto do workspace e texto GPLv3. A linhagem inclui o VIctory de Marvisak e o larp de CNF, conforme os créditos do LMScenova. |
| LMScenova-Larp | Pacote 1.2.0, aviso `licencas/TERCEIROS.txt` e patch sobre a base acima | GPL-3.0-or-later para o patch do motor. O lançador C# do pacote é um componente separado. |
| victory-rx580 | Snapshot v0.3.5 em `533901a4` | GPL-3.0-or-later. A adaptação local usa a lógica de wave32 em host wave64 e técnicas de emulação na RX 580. O snapshot de referência fica na engenharia local. |
| Motor Acontese AMD Legacy | Linhagem local `rx580-124`, revisão `d704f8f`, com alterações de 12–19/12/2026 | GPL-3.0-or-later. Corrige alinhamento da resolução de render, adapta substitutos para wave64 e GPU sem DXR, aprimora reuso do manifesto de pipelines (`warm-manifest-v1.bin`) e evolui a compilação em segundo plano e os diagnósticos. A 0.3.0 acrescenta a forma de tradução `LARP_LEGACY_FORM=4`, a malha por vertex shader com buffer de índices e o controle de passes por fase. |
| vodka | Snapshot local identificado como `9ce1d887` | GPL-3.0-or-later no manifesto e GPLv3 no LICENSE. Há alterações derivadas no otimizador de DXIL. A revisão da correspondência de trechos segue registrada localmente. |
| AconteseNvidia, de baianoleek e badDevelopper | Pacote-fonte AMD 1.3.0 | GPL-3.0-or-later no workspace e GPLv3 no pacote. Acontese AMD Legacy adapta o perfil, o diagnóstico da instalação e o ambiente local de execução. |
| vkd3d-proton | v3.2, commit `16ff748bd71a8662ac993fdf66f79370357608c4` | LGPL-2.1-or-later no COPYING. O patch RX 580 tem essa base e, desde a 0.3.0, inclui a leitura opcional de estatísticas de shader (`VK_AMD_shader_info`). [Avisos do upstream](https://github.com/HansKristian-Work/vkd3d-proton/blob/v3.2/COPYING) |
| DXVK | 2.6.2 indicado no pacote LMScenova | zlib no texto de licença fornecido. Dependência externa. [Licença do DXVK 2.6.2](https://github.com/doitsujin/dxvk/blob/v2.6.2/LICENSE) |
| AMD FidelityFX / FSR | DLLs 2.3.0 (loader), 4.1.2 (upscaler) e 4.0.2 (geração de quadros), sem alteração | A cópia do LMScenova atribui MIT ao SDK, mas a licença atual da AMD permite redistribuir as DLLs assinadas só em forma binária e com o aviso, que acompanha o pacote. [Licença do FidelityFX SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/blob/main/docs/license.md) |
| Microsoft DirectX 12 Agility SDK | 1.620.2, sem alteração | Termos da Microsoft para o pacote `Microsoft.Direct3D.D3D12`, que acompanham o pacote. [Licença](https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2/License) |
| Runtime Microsoft Visual C++ x64 | 14.44.35211, sem alteração | Redistribuível do Visual Studio. [Termos](https://learn.microsoft.com/visualstudio/releases/2022/redistribution) |
| DittoSR, de Vancete | 0.7.1, conforme o `dittosr.ini` da instalação | MIT. Binário de terceiro, sem alteração, com os avisos que o acompanham (Snapdragon GSR 2, CACAO, CORTAO). [DittoSR](https://github.com/Vancete/DittoSR) |
| roxmltree | 0.21.3, registrado em `launcher/Cargo.lock` | MIT ou Apache-2.0. Leitura do manifesto local da instalação. |
| AMD D3D12 Memory Allocator e NVIDIA Image Scaling | Arquivos vendorizados pelo larp | Licença MIT conforme os arquivos de licença e avisos das respectivas pastas. |

O larp-amd é a origem indicada para o material examinado do Larp-Fall. A auditoria local das tags comparou as árvores públicas e não encontrou mudança de código entre as versões examinadas. Nenhum código novo do Larp-Fall foi adotado. A equivalência dos executáveis distribuídos segue sem verificação.

A preparação preserva os avisos de copyright nos arquivos de origem. A oferta de um executável GPL deve incluir acesso ao Código-Fonte Correspondente nos termos da licença. [GNU GPL v3, seções 1 e 6](https://www.gnu.org/licenses/gpl-3.0-standalone.html)
