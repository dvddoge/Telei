# Telei · Constelação

Abra **Constelacao.exe** no Windows com uma GPU compatível com Vulkan ou DirectX 12. A prévia local reproduz seis faixas de voz sintética em português. A navegação lateral e os convites fazem parte da composição visual. Esta versão funciona sem rede.

Para experimentar sua voz, clique em um personagem e depois em **Testar microfone**. As faixas de demonstração param enquanto o microfone está ativo. A etiqueta **Local** identifica quem responde à sua voz. Você pode trocar de personagem sem desligar o microfone.

O microfone começa desligado. O aplicativo processa blocos de áudio na memória, sem salvar, transmitir ou reproduzir sua voz. **Desligar micro** encerra a captura e retoma a conversa.

| Controle | Atalho |
| --- | --- |
| Escolher personagem, da esquerda para a direita | 1 a 6 |
| Ligar ou desligar o microfone local | V |
| Silenciar ou ouvir a demonstração | M |
| Pausar ou retomar a cena | Espaço |
| Entrar ou sair da tela cheia | F11 |
| Encerrar a captura, sair da tela cheia ou limpar a seleção, nessa ordem | Esc |

Pausar também encerra a captura. O controle de volume da demonstração mantém as animações ativas mesmo com som desligado.

## Código

- `src/shader.rs` contém o céu procedural, o relevo em camadas, a iluminação e os seis modelos 3D definidos por campos de distância. Cada pixel dos capacetes usa quatro amostras. A macro Rust de rusSL gera WGSL na compilação.
- `src/gpu.rs` envia tempo, resolução e seis sinais de voz à GPU usando wgpu. A textura `assets/ui.png` contém a moldura, textos, ícones e miniaturas. A grade é desenhada pela GPU a cada quadro.
- `src/audio.rs` calcula a energia de cada faixa separadamente em blocos de 10 ms. Uma resposta rápida controla a boca e uma resposta lenta move a cabeça. O indicador continua aceso entre sílabas curtas. O áudio gravado é analisado ao carregar e segue o relógio WASAPI durante a reprodução. O microfone usa o mesmo cálculo em tempo real.
- `src/main.rs` contém a janela nativa, o mapeamento do ponteiro e os atalhos.

## Compilação e testes

Execute na pasta `design/movimento` com Rust estável para Windows.

```powershell
cargo build --locked --release --bin constelacao
cargo test --locked --release
cargo run --locked --release --bin constelacao -- --smoke
cargo run --locked --release --bin constelacao
```

O modo `--smoke` mede 180 quadros após 15 de aquecimento em uma janela oculta, com saída de áudio silenciosa. O resultado fica em `qa/smoke.log`. Use `--preview` para abrir a janela com som inicialmente desligado e medir a apresentação em `qa/preview-window.log`.

Os recursos já estão incorporados ao executável. Opcionalmente, `cargo run --release --bin falas` refaz as seis faixas com vozes em português instaladas no Windows. Para recriar a textura, execute `cargo run --release -- constelacao` e depois `cargo run --release -- plate` na pasta superior `design`.

## Vídeo

`cargo run --release --bin previa` exporta imagens de conferência para `qa`. Acrescente `-- --gravar` para renderizar os quadros na GPU e passar o resultado ao FFmpeg para a codificação do MP4. Essa etapa de exportação é a única que usa o FFmpeg. O aplicativo funciona de forma independente.
