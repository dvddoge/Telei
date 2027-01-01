# Desempenho e recuperação

## Pipeline Zero-Copy D3D11, encoder orientado a eventos e receptor NV12 — 01/01/2027

Esta atualização elimina o *round-trip* GPU → RAM → GPU na captura (`WGC → ID3D11VideoProcessor NV12 → MFT D3D11`), desacopla captura e codificação em threads separadas, troca o *polling* de 400 µs do encoder por espera bloqueante orientada a eventos (`GetEvent(0)`), eleva H.264 para **High Profile** com colorimetria **BT.709**, GOP longo de 30 s (IDRs sob demanda), VBV de 0,5 s (pico 1,25×) e ajuste dinâmico de bitrate via `ICodecAPI`. Na Constelação, o receptor passou a subir planos `Y (R8Unorm)` + `UV (Rg8Unorm)` direto ao shader `wgpu` BT.709 (62,5% menos dados que RGBA, sem `yuv_nv12_to_rgba` na CPU), a prévia do anfitrião é pausada durante a transmissão e o shader `Sky` pausa quando a janela perde foco, minimiza ou exibe vídeo em tela cheia. O transporte WebRTC em produção (`src/net/rtc/media.rs`) passou a usar `RtcBudget` + `Ladder` com troca por IDR para a camada leve.

Medições em release no Windows x64 com `NVIDIA H.264 Encoder MFT` (sem áudio, sem NAT/relay externo):

| Cenário | FPS observado | Latência / Tempo | Qualidade / Banda | CPU |
| --- | ---: | ---: | ---: | ---: |
| `viewer_capacity_and_latency` (1080p60 × 3, cena detalhada, 10 s) | 60,00 FPS mín. após 2 s (59,6 FPS sessão) | p50 10,9 ms · p95 13,4 ms *(encode p50 4,9 ms, p95 5,8 ms)* | 37,50 dB · 7,80 Mb/s por pessoa | 9,9% |
| `moving_window` (WGC real 1080p60 × 1, Zero-Copy D3D11) | 60,0 FPS distintos *(prévia 30,0 FPS)* | captura p50 0,85 ms / p95 1,20 ms · encode p50 2,87 ms / p95 3,26 ms | 0,2 Mb/s (cena sintética) | — |
| `gpu_nv12_zero_copy_encodes_and_decodes` (1080p → 720p, 30 quadros) | 30/30 quadros | 4,26 ms/quadro *(VP NV12 + NVENC + DXVA)* | Cor validada em BT.709 | — |
| `av1_and_h264_side_by_side` (720p30, alvo 2 Mb/s, camadas `false`) | 90/90 quadros | H.264 2,4 ms encode / 2,2 ms decode | H.264 35,82 dB (1,68 Mb/s) vs AV1 35,81 dB (1,96 Mb/s) | — |

Para reproduzir os ensaios Zero-Copy e 1080p60 em uma nova sessão do PowerShell na raiz:

```powershell
cargo test --release --locked --offline --lib capture::scaler::tests::gpu_nv12_zero_copy_encodes_and_decodes -- --exact --nocapture
$env:TELEI_VIEWERS='3'; $env:TELEI_CARGA_SEGUNDOS='10'; $env:TELEI_FOCO_60='1'; $env:TELEI_CENA='1'
cargo test --release --locked --offline --lib tests::load::viewer_capacity_and_latency -- --exact --nocapture
Remove-Item Env:TELEI_VIEWERS, Env:TELEI_CARGA_SEGUNDOS, Env:TELEI_FOCO_60, Env:TELEI_CENA
$env:TELEI_VIEWERS='1'
cargo test --release --locked --offline --features local-test --lib tests::motion::moving_window -- --ignored --exact --nocapture
Remove-Item Env:TELEI_VIEWERS
```

Falta ainda validar em dois computadores físicos (incluindo GPU AMD RX 580) e medir o consumo de GPU/VRAM em sessão longa com jogos em segundo plano.

## Transmissão em grupo — 29/12/2026

Em um PC com Radeon RX 580 2048SP, três espectadores simultâneos receberam a cena sintética detalhada em 1080p60 por conexões diretas locais. Em 10 segundos, o espectador mais lento recebeu 59,1 FPS. A latência p95 foi de 27,8 ms. O vídeo consumiu 16,51 Mb/s por pessoa, ou cerca de 49,5 Mb/s somados, sem contar áudio e protocolos. Em redes diferentes, esse volume sai pelo upload do transmissor. O ensaio não inclui NAT, relay, dispositivos de áudio ou controle físico.

Para reproduzir em uma nova sessão do PowerShell, use os comandos abaixo na raiz e feche a sessão depois do teste.

```powershell
$env:TELEI_VIEWERS='3'
$env:TELEI_CARGA_SEGUNDOS='10'
$env:TELEI_FOCO_60='1'
$env:TELEI_CENA='1'
cargo test --release --locked --offline --lib tests::load::viewer_capacity_and_latency -- --exact --nocapture
```

### Validação em redes diferentes

1. Use a mesma versão nos três PCs. Mantenha A como transmissor e entre primeiro com B, depois com C. Registre rota, RTT, fila, resolução e FPS de cada espectador após 30 segundos de movimento. Repita com C antes de B, sem mudar de rede. Observe se a rota acompanha o PC ou a ordem de entrada.
2. Teste voz antes e durante o compartilhamento. Alterne os falantes e depois fale simultaneamente. Confira os dois lados do fone e anote se o corte coincide com a subida do RTT.
3. Em uma janela de teste, conceda controle explicitamente. Durante um arraste remoto, mova o mouse local e depois digite. Verifique a liberação do botão remoto, a pausa durante a atividade e a retomada após dois segundos de inatividade, sem repetir cliques antigos. Revogue com F8 e confirme que o controle não retorna sem uma nova autorização.

## Prévia e envio em conexão limitada — 29/12/2026

Na Radeon RX 580 2048SP, o teste de janela sintética em 1080p60 com um espectador local mediu 9,2 FPS de prévia antes do ajuste e 29,8 FPS depois. O espectador recebeu 43,3 e 51,7 quadros distintos por segundo, respectivamente. Uma execução por versão, sem áudio. A prévia conta quadros produzidos para a interface. A variação no receptor também depende da carga da máquina. Na última execução, as medianas de captura e codificação foram 3,38 e 15,51 ms.

O teste sintético com limite de 400 kb/s usa o transmissor com duas qualidades. Antes da adaptação, o observador ficou sem novos quadros entre os segundos 4 e 12. A versão final sustentou 10 FPS em 320 × 180 nesse intervalo e voltou a 1080p no segundo 42,8, após liberar a banda no segundo 12. O simulador também foi corrigido para cancelar a fila de bytes de escritas interrompidas. O ensaio não reproduz o RTT de 2.000 ms observado via relay nem mede a banda real disponível entre os PCs.

Para repetir em uma sessão nova do PowerShell, execute na raiz e feche a sessão ao terminar. O primeiro teste captura somente sua própria janela de teste. O segundo usa imagens geradas em memória.

```powershell
$env:TELEI_VIEWERS = '1'
cargo test --release --locked --lib tests::motion::moving_window -- --ignored --exact --nocapture
$env:TELEI_TEST_RELAY_KBPS = '400'
$env:TELEI_TEST_RELAY_SECONDS = '12'
cargo test --release --locked --lib tests::recovery::constrained_relay_keeps_moving -- --ignored --exact --nocapture
```

Pendência na mesma máquina — o teste `gpu_scaling_matches_the_cpu_picture` mediu 26,6 dB ao ajustar 900 × 1300 para 1280 × 720, abaixo do mínimo de 28 dB. O compartilhamento de monitor 1920 × 1080 em resolução nativa dispensa esse redimensionamento.

## Como reproduzir

Na raiz, execute em Windows x64 com as ferramentas de compilação do projeto.

```powershell
cargo test --release --locked --lib -- --nocapture --test-threads=1
```

O teste `stalled_video_requires_new_approval_and_drops_control` usa duas pontas Iroh na mesma máquina, sem relay. Gera quadros sintéticos H.264, autoriza controle sem injetar eventos, interrompe o vídeo e verifica a liberação da permissão. O teste só passa se o novo espectador precisar de aceite, voltar a receber imagem sem controle e respeitar a remoção explícita.

O espectador reinicia a conexão após um timeout de QUIC, um reset de transporte ou dez segundos sem vídeo decodificado em uma sessão aprovada. Há até três tentativas adicionais por sessão, com esperas de um, dois e quatro segundos. Uma recusa, remoção ou sala encerrada termina a conexão. A nova entrada exige nova aprovação. O anfitrião confere a identidade completa da conexão para remover uma sessão anterior da mesma origem e descartar comandos antigos. A prévia e a transmissão do anfitrião continuam dependendo da fonte selecionada.

## Taxa de vídeo e áudio

A versão atual prioriza o codificador H.264 (High Profile com fallback para Main) por hardware do Windows com entrada D3D11 NV12 direta (Zero-Copy) quando o driver aceita `IMFDXGIDeviceManager`, baixa latência e um quadro inicial completo. A recepção tenta D3D11/DXVA e envia planos NV12 direto ao shader `wgpu` BT.709 na Constelação. Os dois lados têm alternativa por software. O Telei retira apenas o preenchimento final H.264 do tipo 12 e reaproveita os buffers de vídeo.

Cada espectador tem uma conexão própria. O codificador principal é compartilhado e a camada leve (`Ladder`) isola rotas congestionadas sem degradar o restante da sala. O Telei mede a fila, o tempo de envio e o RTT a cada meio segundo. Sob congestionamento reduz a taxa até o piso de 1 Mb/s (ajustando primeiro via `ICodecAPI` sem recriar a sessão da GPU). Após 20 intervalos estáveis tenta subir por etapas até o valor escolhido. Um quadro-chave inicia cada mudança ou recuperação sob demanda; sem pedidos, o intervalo máximo entre quadros-chave é de 30 segundos. Uma fonte estática continua enviando um quadro por segundo.

Em 1080p60 com o teto de 18 Mb/s e seis espectadores, o anfitrião pode precisar de 108 Mb/s de upload só para o vídeo, além de áudio e tráfego do protocolo. **Conexão** mostra a taxa de imagens decodificadas e o tráfego recebido, incluindo áudio. Compare com os FPS, o alvo e o codificador indicados no anfitrião. A banda disponível e o conteúdo limitam a nitidez em movimento.

A estatística de vídeo do anfitrião mede a carga codificada antes do envio. Para o áudio do mixer, 48.000 amostras/s × 2 canais × 16 bits equivalem a 1,536 Mb/s por espectador com áudio ativo. Os números excluem os cabeçalhos de rede e retransmissões.

## Carga local e metas de regressão

O [teste de carga](src/tests/load.rs) usa um codificador H.264, conexões Iroh sem relay e um decodificador por espectador. Sem variável de ambiente, ele admite seis espectadores, recusa o sétimo e exige que cada espectador autorizado receba vídeo sem controle. Para medir os seis cenários, escolha uma duração entre 1 e 3.600 segundos **por cenário**.

```powershell
$env:TELEI_CARGA_SEGUNDOS = '5'
try {
    cargo test --release --locked --lib viewer_capacity_and_latency -- --nocapture
} finally {
    Remove-Item Env:TELEI_CARGA_SEGUNDOS
}
```

Cada quadro leva um número em blocos de luminância. O cronômetro começa antes da conversão para NV12 e termina quando o teste lê o quadro decodificado. Os percentis incluem todos os quadros observados, agrupados entre clientes. A taxa mínima é a do cliente com menos quadros observados. A medição inclui a espera pela leitura e pode perder quadros substituídos antes dela. Não inclui captura do desktop, pintura na tela, áudio ou uma rede física. A CPU corresponde ao processo inteiro, incluindo todos os decodificadores, sobre 12 processadores lógicos.

### Teste de movimento em 1080p60 da versão 0.2.2

O comando abaixo gera uma cena com textura e deslocamento horizontal contínuo. Usa 18 Mb/s como teto e mede um e seis clientes por 26 segundos em cada cenário. Os marcadores de quadro verificam a ordem. A amostra RGB de PSNR compara pixels conhecidos do primeiro cliente com a fonte a cada seis quadros, após dois segundos de aquecimento. Um valor maior indica menor erro nesta cena.

```powershell
$env:TELEI_CARGA_SEGUNDOS = '26'
$env:TELEI_FOCO_60 = '1'
$env:TELEI_CENA = '1'
try {
    cargo test --release --locked --lib viewer_capacity_and_latency -- --nocapture
    $env:TELEI_TEST_RELAY_KBPS = '6200'
    cargo test --release --locked --lib viewer_capacity_and_latency -- --nocapture
} finally {
    Remove-Item Env:TELEI_CARGA_SEGUNDOS, Env:TELEI_FOCO_60, Env:TELEI_CENA, Env:TELEI_TEST_RELAY_KBPS -ErrorAction SilentlyContinue
}
```

A segunda execução limita a banda de vídeo por conexão a 6,2 Mb/s e ativa a política de início de Relay apenas no teste. Os dados continuam na mesma máquina. Latência geográfica, perda de pacotes e limites de um serviço de Relay externo não são simulados. Os valores são médias do cliente mais lento na sessão inteira e após os dois primeiros segundos. A coluna p95 inclui a sessão inteira.

| Rota de teste | Espectadores | FPS na sessão | FPS após 2 s | p95 | PSNR RGB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Local sem limite artificial | 1 | 60,0 | 60,00 | 19,9 ms | 37,36 dB |
| Local sem limite artificial | 6 | 58,2 | 58,36 | 27,6 ms | 37,35 dB |
| Limite de 6,2 Mb/s | 1 | 59,3 | 59,33 | 75,3 ms | 34,66 dB |
| Limite de 6,2 Mb/s | 6 | 58,8 | 59,10 | 82,8 ms | 34,64 dB |

A rodada foi feita no Windows com Ryzen 5 5600G e GeForce RTX 4060. Cada combinação teve uma execução. A proximidade de PSNR entre um e seis clientes indica que o conteúdo decodificado nessa cena permaneceu semelhante na mesma condição de rede. O limite de 6,2 Mb/s aumentou a compressão e reduziu a fidelidade em relação ao teste sem limite artificial. Um computador executa todas as pontas do teste, portanto os resultados variam com a carga local.

O teste `cargo test --release --locked --lib moving_window -- --ignored --nocapture` inclui a captura real do Windows. Ele abre exclusivamente uma janela de teste de 1920 × 1080 com uma barra em movimento, confere identificadores de quadro no vídeo decodificado e encerra a janela. Por padrão usa seis clientes. Para testar um só, defina `TELEI_VIEWERS=1`. Não captura o monitor nem grava mídia.

## Referência anterior à versão 0.2.2

Uma rodada local de cinco segundos por cenário, com uma barra em movimento sobre fundo liso, produziu os resultados abaixo. Conteúdo detalhado pode exigir muito mais banda.

| Perfil | Pessoas | FPS enviados | FPS mínimo | Vídeo por pessoa | p50 | p95 | CPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 720p30 | 1 | 30,0 | 30,0 | 0,12 Mb/s | 8,9 ms | 16,1 ms | 4,3% |
| 720p30 | 3 | 30,0 | 30,0 | 0,12 Mb/s | 11,5 ms | 16,6 ms | 11,2% |
| 720p30 | 6 | 30,0 | 30,0 | 0,12 Mb/s | 17,8 ms | 23,1 ms | 22,9% |
| 1080p60 | 1 | 59,1 | 58,5 | 0,44 Mb/s | 22,9 ms | 63,6 ms | 20,2% |
| 1080p60 | 3 | 46,2 | 37,5 | 0,33 Mb/s | 219,7 ms | 352,1 ms | 43,7% |
| 1080p60 | 6 | 30,7 | 23,3 | 0,25 Mb/s | 111,7 ms | 789,0 ms | 48,0% |

Metas locais provisórias para a mesma cena e máquina, com margem para variação entre rodadas

- Em 720p30 com até seis espectadores, manter pelo menos 28 FPS por cliente e p95 de até 50 ms.
- Em 1080p60 com um espectador, manter pelo menos 55 FPS e p95 de até 100 ms. Com três ou seis, a rodada ficou abaixo dessa meta. Para testar em grupo, começar com 720p30.

## Avaliação externa de codecs

O teste `encoder_inventory` encontrou uma entrada NVIDIA, duas AMD para H.264 e nenhuma Opus no Media Foundation. Para testar a codificação e a decodificação fora do app, execute `.\constelacao\avaliar-codecs.ps1 -Segundos 5` com PowerShell 7 e FFmpeg no PATH. O [script](constelacao/avaliar-codecs.ps1) usa apenas fontes sintéticas, apaga os clipes temporários e grava `target/codecs.csv`. Um codec indisponível fica marcado como não verificado.

Na cena `testsrc2` em 1080p60, com alvo de 12 Mb/s, GOP de 60 quadros e sem quadros B, a rodada sem compilação simultânea registrou os seguintes valores. A velocidade inclui abertura do processo, geração, codificação e gravação do arquivo, e varia com a carga do PC. As taxas efetivas diferem entre codificadores.

| Codificador no FFmpeg | Velocidade relativa ao tempo real | Taxa com contêiner | PSNR médio |
| --- | ---: | ---: | ---: |
| Media Foundation sem exigir hardware | 2,54× | 13,23 Mb/s | 41,66 dB |
| AMD AMF | 2,39× | 11,59 Mb/s | 43,00 dB |
| NVIDIA NVENC | 2,67× | 13,13 Mb/s | 45,24 dB |
| Intel Quick Sync | Falha ao iniciar a sessão MFX | — | — |

O teste com libopus em estéreo a 48 kHz, pacotes de 20 ms e alvo constante de 96 kb/s gerou um arquivo de 97,3 kb/s com o contêiner Ogg. Uma segunda rodada com os mesmos tons sintéticos mediu 33,63 dB de relação sinal/distorção no primeiro canal. O PCM do mixer usa 1.536 kb/s antes dos cabeçalhos.

O aplicativo tenta o H.264 por hardware com MFT assíncrono e mantém o áudio PCM. O teste externo não mede o custo de integrar MFTs assíncronos nem testa a recuperação de perdas de voz e música. Adotar Opus exige negociar o formato com os clientes atuais. Eles esperam pacotes de 964 bytes no mixer.

## Matriz física pendente

Use o [roteiro de dois computadores](constelacao/TESTE-DOIS-PCS.txt) e o [registro CSV](constelacao/registrar-teste.ps1). Faça três rodadas por cenário a 720p30 e 1080p60, com um, três e seis espectadores. Registre CPU, memória, GPU quando disponível, FPS, banda, RTT e latência visual. Meça a latência filmando as duas telas com um cronômetro visível na fonte. Use uma janela sem dados pessoais. O RTT sozinho não inclui captura, codificação, decodificação e exibição.

1. Mantenha uma sessão por uma hora. Repita amostras de 30 segundos no início e a cada dez minutos. Compare memória, taxa de quadros e latência.
2. Interrompa a rede do espectador por 15 segundos após autorizar controle. Restaure a conexão. Confirme a nova aprovação antes do primeiro quadro e a ausência de controle até uma nova autorização. Remova esse espectador e verifique que não volta automaticamente.
3. Desconecte e reconecte a saída de som e o microfone de teste separadamente. Verifique se o vídeo permanece disponível e registre qualquer falha na saída ou necessidade de reativar a faixa. Confira que nenhuma fonte de áudio diferente foi habilitada.
4. Defina as metas por classe de hardware a partir dos resultados. Compare a mediana e o percentil 95 da latência e o consumo ao longo da sessão. Repita a matriz com a mesma versão em ambos os PCs após corrigir regressões.
