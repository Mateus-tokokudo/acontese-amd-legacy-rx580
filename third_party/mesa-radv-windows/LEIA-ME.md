# RADV para Windows na RX 580

O driver Vulkan livre do Mesa, compilado para Windows, que o lançador pode usar só no processo do jogo. É experimental, não oficial e sem conformidade testada.

1. Parta do Mesa no commit `67b790a` do ramo principal.
2. Aplique `0001-radv-wddm2-mr47299.patch`: o backend WDDM2 de Lukas Lipp, do merge request 47299 do Mesa, sem mudança nossa (commit `953152b99d`).
3. Aplique `0002-rx580-gfx8.patch`: o nosso porte para a RX 580 (Polaris, GFX8), a apresentação pelo DXGI e o rebaixamento de memória.
4. Compile com MSVC 2022, Meson e Ninja:

~~~bat
meson setup build --buildtype=release -Db_vscrt=mt -Db_ndebug=true -Dplatforms=windows -Dgallium-drivers= -Dvulkan-drivers=amd -Dllvm=disabled -Dopengl=false -Degl=disabled -Dzstd=disabled -Dzlib=enabled -Dzlib:default_library=static "-Dc_args=/arch:AVX2" "-Dcpp_args=/arch:AVX2"
ninja -C build src/amd/vulkan/vulkan_radeon.dll
~~~

O lançador só libera essa DLL na placa e na versão de driver em que ela foi testada, porque o backend conversa direto com o driver de kernel da AMD, sem interface estável. A licença é a do Mesa (MIT). Os avisos dos componentes estão em `pacote/licencas/Mesa-RADV-LICENSES.txt`.
