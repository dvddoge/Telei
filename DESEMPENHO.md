# Desempenho e recuperação

## Como reproduzir

Na raiz, execute em Windows x64 com as ferramentas de compilação do projeto.

```powershell
cargo test --release --locked --lib -- --nocapture --test-threads=1
```

O teste `stalled_video_requires_new_approval_and_drops_control` usa duas pontas Iroh na mesma máquina, sem relay. Gera quadros sintéticos H.264, autoriza controle sem injetar eventos, interrompe o vídeo e verifica a liberação da permissão. O teste só passa se o novo espectador precisar de aceite, voltar a receber imagem sem controle e respeitar a remoção explícita.

O espectador reinicia a conexão após um timeout de QUIC, um reset de transporte ou dez segundos sem vídeo decodificado em uma sessão aprovada. Há até três tentativas adicionais por sessão, com esperas de um, dois e quatro segundos. Uma recusa, remoção ou sala encerrada termina a conexão. A nova entrada exige nova aprovação. O anfitrião confere a identidade completa da conexão para remover uma sessão anterior da mesma origem e descartar comandos antigos. A prévia e a transmissão do anfitrião continuam dependendo da fonte selecionada.

## Taxa de vídeo e áudio

O valor escolhido é o teto de vídeo por espectador. A sala usa um único codificador, por isso uma rota congestionada afeta a qualidade de todos. Atrasos na fila de quadros ou envios bloqueados por 300 ms em dois intervalos consecutivos de um segundo reduzem o alvo em 25%, arredondado para baixo, com piso de 1 Mb/s. Após oito intervalos estáveis, o alvo sobe um décimo do teto, arredondado para baixo, ou pelo menos 1 Mb/s. Uma troca de codificador começa com um quadro-chave. O teste de estabilidade do algoritmo simula 86.400 intervalos estáveis por configuração.

A estatística de vídeo do anfitrião mede a carga codificada antes do envio. Para o áudio do mixer, 48.000 amostras/s × 2 canais × 16 bits equivalem a 1,536 Mb/s por espectador com áudio ativo. Os números excluem os cabeçalhos de rede e retransmissões.

## Avaliação de codecs

O teste `encoder_inventory` enumera os codificadores H.264 por hardware e Opus anunciados pelo Media Foundation. Execute o mesmo teste em PCs com GPUs diferentes. A presença de um componente no inventário precisa ser confirmada com uma sessão real de codificação. O Telei segue usando o transformador H.264 síncrono do Windows e PCM estéreo.

Na máquina de desenvolvimento, a enumeração retornou duas entradas com o nome `AMDh264Encoder` e nenhuma entrada para Opus. O número de entradas não indica a quantidade de GPUs físicas disponíveis. A medição não cobriu a velocidade ou a qualidade desses codificadores.

- Para avaliar NVENC, AMF e Quick Sync, use a mesma cena em movimento a 1080p60 em cada máquina. Compare o codificador atual com um MFT de hardware, incluindo a cópia de superfícies, a conversão para NV12 e o custo de forçar um quadro-chave. A integração requer um caminho que aceite MFTs assíncronos, com retorno ao atual se a inicialização falhar.
- Para avaliar Opus, use voz e música em amostras sintéticas de 20 ms. Um alvo de 96 kb/s reduziria a carga de áudio em 93,75% em comparação com PCM, antes de cabeçalhos. Meça qualidade, latência adicional e falhas com perdas. Os clientes atuais recebem pacotes PCM de 964 bytes. Mudar o formato requer negociação de codec ou nova versão do protocolo.

## Matriz física pendente

Use o [roteiro de dois computadores](constelacao/TESTE-DOIS-PCS.txt) e o [registro CSV](constelacao/registrar-teste.ps1). Faça três rodadas por cenário a 720p30 e 1080p60, com um, três e seis espectadores. Registre CPU, memória, GPU quando disponível, FPS, banda, RTT e latência visual. Meça a latência filmando as duas telas com um cronômetro visível na fonte. Use uma janela sem dados pessoais. O RTT sozinho não inclui captura, codificação, decodificação e exibição.

1. Mantenha uma sessão por uma hora. Repita amostras de 30 segundos no início e a cada dez minutos. Compare memória, taxa de quadros e latência.
2. Interrompa a rede do espectador por 15 segundos após autorizar controle. Restaure a conexão. Confirme a nova aprovação antes do primeiro quadro e a ausência de controle até uma nova autorização. Remova esse espectador e verifique que não volta automaticamente.
3. Desconecte e reconecte a saída de som e o microfone de teste separadamente. Verifique se o vídeo permanece disponível e registre qualquer falha na saída ou necessidade de reativar a faixa. Confira que nenhuma fonte de áudio diferente foi habilitada.
4. Defina as metas por classe de hardware a partir dos resultados. Compare a mediana e o percentil 95 da latência e o consumo ao longo da sessão. Repita a matriz com a mesma versão em ambos os PCs após corrigir regressões.
