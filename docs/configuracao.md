# Configuração e migração do lançador

O executável é `AconteseAMDLegacy.exe`. O motor, a calibração e os dados ficam na subpasta `AconteseAMDLegacy`, ao lado dele:

| Caminho | Conteúdo |
|---|---|
| `AconteseAMDLegacy.toml` | Configuração do lançador |
| `engine\amd` | Motor e dependências gráficas |
| `data` | Saves e configurações do jogo |
| `cache` | Shaders preparados na sua placa |
| `logs` | Registros da última partida |

Sem a subpasta, o lançador usa a própria pasta do executável, como até a 0.2.0. Com ela, aproveita o TOML antigo que estiver ao lado do executável (`AconteseAMDLegacy.toml` ou `AconteseNvidia.toml`), mantém os saves no lugar em que estavam e usa o motor novo, com cache e logs novos. O arquivo antigo não é alterado. O `rx580_env.txt`, o `controls.ini` e a pasta `fundos` da versão anterior não são herdados.

Se o executável estiver na pasta do jogo, o lançador a seleciona e dispensa o assistente. O primeiro carregamento aplica o perfil **RX 580 Qualidade (1080p)**. Os perfis `rx580` (0.1.0) e "Onda 2" (0.2.0) migram para ele. **RX 580 Desempenho (720p)** continua disponível na tela inicial. Um TOML marcado como **Personalizado** mantém os ajustes manuais.

Os atalhos novos usam **Acontese AMD Legacy** na Área de Trabalho e no Menu Iniciar. Os atalhos antigos continuam disponíveis até a remoção pelo usuário. Em Configurações > Atalhos, **Criar .exe…** grava um executável que abre o jogo direto. Ele aponta para o lançador: se a pasta mudar de lugar, crie de novo.

O lançador usa o arquivo `MicrosoftGame.Config` da instalação selecionada para identificar o executável e as configurações do título. A aba Gráficos e as configurações do F10 permanecem disponíveis. O gerenciador de mods e o carregamento automático de mods foram retirados desta edição.

`rx580_env.txt` é opcional. Use uma atribuição `CHAVE=valor` por linha, com `#` para comentários. O leitor aceita as famílias `LARP_`, `VKD3D_` e `DXVK_`, além de `DISABLE_VULKAN_OBS_CAPTURE` e `DISABLE_RTSS_LAYER`, que desligam as camadas do OBS e do RivaTuner no processo do jogo. O `rx580_env.txt` também limita o jogo a 30 FPS (`LARP_FRAME_CAP=30`). Para passar disso, mude essa linha além da taxa de quadros do lançador. Mantenha caminhos e valores da sua máquina nesse arquivo local.

O nome reservado a uma futura versão assinada é `acontese-amd-legacy-vX.Y.Z-win-x64.zip`. A consulta às Releases e a instalação pelo atualizador continuam desativadas.
