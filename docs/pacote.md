# Pacotes

| Anexo da release | Conteúdo |
|---|---|
| `Instalar-AconteseAMDLegacy-X.Y.Z.exe` | Instalador para Windows: lançador, motor, dependências gráficas, RADV experimental, calibração e licenças |
| `Instalar-AconteseAMDLegacy-X.Y.Z-linux-x64` | Instalador para Linux: lançador, motor, dependências gráficas, calibração e licenças |
| `acontese-amd-legacy-vX.Y.Z-fontes.zip` | Código-fonte completo do lançador e do motor, com os shaders substitutos e os patches do RADV |
| `vkd3d-proton-3.2-rx580-vX.Y.Z-fontes-correspondentes.zip` | vkd3d-proton modificado, com submódulos |
| `indiano-mod-v1.0-acontese-X.Y.Z.zip` | Mod menu opcional. O lançador o baixa daqui e confere os arquivos |

O instalador é o próprio lançador com um ZIP colado no fim e um rodapé de 64 bytes com os tamanhos e a soma BLAKE3 do ZIP. Ele acrescenta à pasta do jogo o executável e a subpasta `AconteseAMDLegacy`, com a lista do que pôs em `instalado.txt`. A desinstalação só apaga o que está nessa lista, os shaders e os registros. Nenhum desses nomes coincide com um arquivo do jogo. O instalador não contém arquivos do jogo, saves, imagens, registros nem caches.

As DLLs e o motor compilado não entram no Git. O motor e os substitutos gráficos contêm dados específicos do título e ficam só nos anexos. O INDIANO MOD é distribuído à parte, pelo IBLGROUP, sem o código-fonte. [Configuração e migração](configuracao.md)
