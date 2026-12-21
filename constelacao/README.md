# Telei · Constelação

Abra **Telei-Constelacao-02.exe** no Windows. A edição 02 começa no Início, com a chamada Black Hole ativa na comunidade Órbita. Clique em **Voltar à chamada** para ver os seis mundos em movimento. O símbolo do Telei e a casa levam ao Início. Em uma janela compacta, abra o menu no canto superior esquerdo. A edição anterior continua em `Telei-Constelacao.exe`.

## Como explorar a edição 02

- No Início, abra um perfil pelos personagens em órbita. Em Amigos, use o ponteiro ou Tab para ver a atividade e o mundo de cada pessoa. O filtro **Online** e a pesquisa funcionam juntos.
- O ingresso em Convites e o destaque nas conversas com Luna e em **#geral** abrem a transmissão de Horizonte. A imagem do jogo e o toca-discos de Nebulosa são cenas animadas da demonstração.
- No estúdio, clique em uma etapa concluída ou no lápis da prévia para revisar uma escolha. A tela flutuante acompanha a fonte selecionada. Em janelas estreitas, a identificação da fonte permanece no topo.
- O mouse e o teclado se iluminam separadamente no painel de permissões. A ilustração acompanha a seleção. Somente a confirmação aplica a mudança à sessão simulada.

A demonstração mantém as alterações apenas até fechar o aplicativo. As vozes gravadas começam sem som. O áudio do mixer, a captura, os nomes de aplicativos, a transmissão, os convites e o controle remoto são simulados. O botão **Copiar** coloca somente um código de demonstração na área de transferência.

O microfone começa desligado. **Ativar teste local** abre a entrada padrão do Windows e pausa as vozes gravadas. Só o personagem local reage ao sinal. O teste termina ao desligar, sair da chamada ou da página da chamada, pausar, interromper a conexão ou fechar o aplicativo. O áudio fica em memória e não é salvo nem enviado. A faixa de microfone do mixer é independente e simulada.

## Percursos para experimentar

1. Clique em **Transmitir tela**. Selecione uma tela ou uma janela, escolha os limites de resolução e quadros, ajuste a taxa de bits e abra o mixer. Ativar o áudio geral desliga os aplicativos e vice-versa. Confira a prévia e inicie a transmissão.
2. Clique em **Analisar** para aceitar Luna como espectadora. Em **Permissões**, escolha mouse, teclado ou ambos e confirme. O controle é exclusivo de uma pessoa. Desative uma opção e confirme para revogá-la, ou pressione **F8** para revogar tudo com o Telei em foco. Encerrar a transmissão mantém a chamada.
3. No **Início**, escolha **Assistir**. Também é possível abrir **Usar convite** e preencher o código de Luna. Peça controle e aguarde a resposta simulada. **Usar mouse** mostra o cursor sobre a transmissão. Esc pausa o controle.
4. Abra **Amigos**, pesquise, aceite um pedido em **Convites** ou envie uma mensagem. O botão **+** da barra lateral cria uma comunidade. Os botões **+** das seções criam canais. Cada conversa mantém seu próprio rascunho.
5. Em **Configurações**, altere o perfil ou o movimento reduzido. Com uma sala ativa, abra **Conexão** e escolha **Simular falha**. A reconexão mantém os acessos revogados.

| Atalho | Ação |
| --- | --- |
| Ctrl + Home | Início |
| Ctrl + B | Navegação lateral |
| Ctrl + vírgula | Configurações |
| Ctrl + M | Abrir o teste local ou desligar o microfone |
| Ctrl + D | Alternar o som das vozes gravadas |
| 1 a 6 | Focar um dos participantes presentes |
| Espaço | Pausar ou retomar a cena quando nenhum controle tem foco |
| Tab e Shift + Tab | Navegar entre os controles |
| Enter | Acionar o controle ou enviar a mensagem |
| F8 | Revogar o controle na janela ativa |
| F11 | Tela cheia |
| Esc | Voltar, fechar ou pausar o controle de acordo com a tela |

## Compilação e verificação

Execute na pasta `Telei/constelacao` com Rust estável para Windows. A renderização usa wgpu com Vulkan ou DirectX 12. A aplicação incorpora as imagens dos personagens e as faixas de voz. O código das vozes é referenciado diretamente no protótipo preservado em `../design/movimento/src/audio.rs`. O executável compilado pode ser aberto sozinho.

```powershell
cargo fmt --check
cargo clippy --release --all-targets --locked -- -D warnings
cargo test --release --locked
cargo build --release --locked
cargo run --release --locked -- --fluxos
cargo run --release --locked -- --qa
```

O modo `--fluxos` envia eventos de ponteiro e teclado à fila local do egui e confere o estado após as interações. Ele abre e cancela o diálogo do microfone sem ativar a entrada. O modo `--qa` mede 180 quadros na chamada e salva as capturas nativas em `previas/`. Para reproduzir os tamanhos maiores, use uma área de trabalho que comporte 1600 × 990. A pasta de capturas e os executáveis ficam fora do Git.

O modo opcional `--filme` executa um percurso guiado a 60 fps e grava `Constelacao-02.mp4` na pasta de trabalho, substituindo o arquivo com esse nome. O percurso usa apenas os quadros da janela do Telei e tem relógio próprio. A exportação requer FFmpeg com libx264 no PATH. O aplicativo funciona sem o codificador.

## Onde integrar o backend

| Camada | Responsabilidade |
| --- | --- |
| `src/demo.rs` | Pessoas, comunidades, mensagens e dados iniciais que serão substituídos |
| `src/model.rs` | Estado da sessão, ações, transições, convites, mixer e direitos por pessoa |
| `src/main.rs` | Entrada, despacho de ações, áudio local e ciclo de atualização |
| `src/shell.rs`, `social.rs`, `call.rs`, `dialogs.rs` | Navegação, páginas, participantes, visualização e formulários |
| `src/studio.rs` | Fonte, qualidade, mixagem e prévia da transmissão |
| `src/paint.rs`, `motion.rs`, `illustration.rs` | Tipografia, componentes, foco, ilustrações vetoriais, iluminação e animação interrompível |
| `src/qa.rs`, `reel.rs` | Testes interativos, capturas da superfície gráfica e exportação do vídeo |
| `src/sky.rs`, `shader.rs` | Cenas procedurais por componente, com shaders escritos em Rust via rusSL |

A aplicação original continua em `../src` e não é carregada nesta build. A integração deverá ligar as ações aos contratos abaixo e atualizar o estado com respostas reais.

- `capture.rs` enumera monitores. O caminho atual recebe `Display`. A captura de uma janela individual ainda exige um novo tipo de origem. A prévia e o vídeo de demonstração devem ser substituídos pelos quadros da sessão.
- `codec.rs` e `audio.rs` recebem os parâmetros de vídeo e as faixas por processo. A seleção local deve ser resolvida para entradas reais de `Source` e `Track`.
- `session.rs` coordena `Live::host`, `Live::join`, `Access` e `Room`. A interface deve refletir o estado confirmado pelo anfitrião. A admissão como espectador precede qualquer liberação de controle.
- `control.rs` trata as capacidades de `Grant`, a época de autorização e a liberação dos dispositivos. Na demonstração, F8 é local à janela. A implementação existente do anfitrião monitora a tecla de emergência na sessão real.
- `net.rs` aceita convites reais pelo contrato de `Ticket`. Os códigos locais `TELEI-DEMO-LUNA` e `TELEI-DEMO-SALA` pertencem somente à demonstração. Perfis, amizades, comunidades, presença, mensagens, chamadas de grupo e persistência precisarão dos respectivos serviços.
