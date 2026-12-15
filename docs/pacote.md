# Pacotes Windows x64

O pacote portátil de revisão interna inclui `AconteseAMDLegacy.exe`, o motor em `engine/amd/larp.exe`, os substitutos gráficos compilados a partir das fontes do motor e os avisos de licença. O pacote de fontes interno inclui o workspace do motor, o lançador e os scripts necessários ao build local. Ambos usam o sufixo `-uso-interno.zip`.

Extraia o pacote portátil em uma pasta própria. Selecione a instalação que contém `MicrosoftGame.Config` no lançador e escolha **Onda 3 RX 580 Desempenho** ou **Onda 2 RX 580 Qualidade**. O ZIP usa o caminho padrão do motor AMD. Dependências externas, como vkd3d-proton, DXVK e os componentes necessários do FSR/DittoSR, devem vir da sua instalação licenciada e compatível. O pacote não contém essas DLLs no repositório nem arquivos do jogo, saves, imagens, logs, caches ou mod menus.

O motor e os substitutos gráficos da edição interna ainda contêm dados específicos do título. A versão para distribuição depende da separação desses dados e de uma auditoria do binário resultante. O atualizador do lançador não aceita os ZIPs internos. [Configuração e migração](configuracao.md)
