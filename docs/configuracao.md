# Configuração e migração do lançador

O executável é `AconteseAMDLegacy.exe`. Ele lê `AconteseAMDLegacy.toml` ao lado do binário. Se o arquivo novo estiver ausente, lê `AconteseNvidia.toml`. Ao salvar pela primeira vez, grava o TOML com o nome novo e preserva o antigo. O primeiro carregamento (ou migração do perfil `rx580` v0.1.0) aplica o perfil **Onda 3 RX 580 Desempenho**, podendo alternar na tela inicial para **Onda 2 RX 580 Qualidade**. Um TOML existente marcado como **Personalizado** mantém os ajustes manuais.

Os atalhos novos usam **Acontese AMD Legacy** na Área de Trabalho e no Menu Iniciar. Os atalhos antigos continuam disponíveis até a remoção pelo usuário.

O lançador usa o arquivo `MicrosoftGame.Config` da instalação selecionada para identificar o executável e as configurações do título. A aba Gráficos e as configurações do F10 permanecem disponíveis. O gerenciador de mods e o carregamento automático de mods foram retirados desta edição.

`rx580_env.txt` é opcional. Use uma atribuição `CHAVE=valor` por linha, com `#` para comentários. O leitor aceita as famílias `LARP_`, `VKD3D_` e `DXVK_`. Mantenha caminhos e valores da sua máquina nesse arquivo local.

O nome reservado a uma futura versão assinada é `acontese-amd-legacy-vX.Y.Z-win-x64.zip`. A consulta às Releases e a instalação pelo atualizador continuam desativadas.
