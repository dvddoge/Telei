# Telei · Constelação

Entre na conta Telei ou crie uma. **Amigos** reúne os perfis e pedidos de amizade. O proprietário de cada servidor gerencia o acesso e cria canais de voz para até oito participantes. A voz e o compartilhamento de tela ficam nesses canais. O servidor privado opcional usa contas próprias. Veja o [guia de conta e compilação](../README.md#conta-telei-na-constelação).

## Como executar

Na versão padrão, **Configurações → Sincronização opcional** permite usar uma conta Supabase existente para copiar o perfil e as preferências manualmente. Veja [configuração, limites e preparação das tabelas](../README.md#supabase-opcional). O login no servidor de amigos e o uso local continuam independentes.

Use o PowerShell na raiz do repositório com Rust estável para Windows MSVC (1.92 ou superior), as ferramentas C++ do Visual Studio e o SDK do Windows. A Constelação usa DirectX 12 ou Vulkan.

```powershell
cargo run --release --locked --manifest-path constelacao/Cargo.toml --target-dir target
```

Com esse comando, o executável fica em `target\release\telei-constelacao.exe`. A interface original continua disponível com `cargo run --release --locked` na raiz.

## Testar em dois computadores

Use o mesmo pacote nos dois PCs. O [roteiro de teste](TESTE-DOIS-PCS.txt) descreve o que verificar na rede local e pela internet. Para recriar o ZIP, execute na raiz do projeto com PowerShell e o ambiente de compilação instalado.

```powershell
.\constelacao\empacotar.ps1
```

O script cria um ZIP em `dist` com o executável, a DLL `vcruntime140.dll`, o roteiro e o utilitário de registro CSV, verifica o conteúdo e imprime o SHA-256 do executável. No outro PC, extraia os quatro arquivos juntos e abra o aplicativo. Evite misturar versões.

## Compartilhar ou assistir

1. Em **Amigos → Adicionar amigo**, procure pelo nome público. A outra pessoa aceita em **Pedidos**.
2. Use **Criar servidor** e, como proprietário, **Convidar ao servidor**. O acesso é liberado imediatamente. Cada pessoa escolhe quando entrar no canal de voz. O microfone começa desligado.
3. Entrem no mesmo canal. Clique em **Transmitir tela**, escolha uma janela ou monitor e confira a prévia. A faixa **Sistema** envia todo o som do PC, inclusive ao compartilhar uma janela.
4. Clique em **Iniciar transmissão**. No outro PC, use **Assistir** no cartão de quem transmite. A conexão pode usar um retransmissor.
5. A entrada é direta. Para um pedido de controle, confira o código por voz e selecione mouse, teclado ou ambos no aviso antes de permitir. Recusar mantém a visualização. Compartilhar uma janela permite somente visualização. Ao transmitir o monitor, o controle remoto exige autorização separada. **F8** revoga o controle.
6. Encerre a transmissão para continuar apenas com a voz. Sair do canal encerra a transmissão.

### Presets de transmissão

Após a primeira transmissão, **Transmitir tela** exibe a última configuração. Clique em **Usar** para ir à prévia e em **Iniciar transmissão** para publicar. **Criar preset** abre as etapas de configuração. Escolha o nome na prévia e salve sem entrar ao vivo. Use **Editar** para alterar um preset.

O arquivo local `%LOCALAPPDATA%\Telei\presets-v1.json` guarda os nomes, a identificação da fonte, o vídeo e as faixas de áudio, incluindo aplicativos selecionados. Nenhuma autorização de controle é salva. Se a fonte não estiver disponível, selecione outra.

### Janelas e conexão

A prévia e a transmissão mantêm o mesmo objeto de captura do Windows. Se uma janela estática deixar de gerar quadros, o Telei renova a sessão nesse objeto. Redimensionar a janela preserva a proporção dentro do vídeo negociado. Minimizar, ocultar ou fechar a fonte encerra a captura. Para retomá-la, restaure a janela, escolha a fonte e inicie outra transmissão. A aplicação não troca automaticamente para uma tela inteira.

Novos espectadores podem entrar durante o controle remoto. Só uma pessoa por vez pode controlar a tela. Ao encerrar a transmissão, todas as faixas do mixer desligam e os ganhos configurados são mantidos. Se a saída do espectador falhar, o Telei tenta reabrir a saída padrão a cada dois segundos. Na chamada social, uma falha na saída também desliga o microfone. Confira o dispositivo e clique em **Ouvir** para retomar a escuta. Ative o microfone novamente quando quiser falar.

No PC que assiste, abra **Conexão** para conferir rota, RTT, resolução e quadros recebidos. No anfitrião, **Ver espectadores** mostra a rota de cada conexão. **Conexão** dá acesso às estatísticas de envio e ao alvo de bitrate. Se a rede cair, o espectador pode reconectar automaticamente, mas o anfitrião precisará autorizar novamente o controle.

## Demonstração local

O modo `--demo` preserva o protótipo histórico. As conversas e os convites fictícios abaixo só aparecem nesse modo. Para conferir as telas atuais com dados de exemplo, use `--qa-conta`.

Para explorar os dados fictícios e as cenas animadas sem transmitir, use o modo de demonstração. Os modos `--qa`, `--fluxos` e `--filme` também usam a demonstração.

```powershell
cargo run --release --locked --manifest-path constelacao/Cargo.toml --target-dir target -- --demo
```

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

## Integração com o núcleo

O pacote da raiz expõe uma biblioteca em `../src/lib.rs`. A aplicação original e a Constelação compartilham captura, codec H.264, áudio WASAPI, transporte Iroh, controle e sessões. Em `src/bridge.rs`, as ações do estúdio e do espectador são convertidas em operações de `Live`. O estado de cada espectador é atualizado a partir de `Room`. Os dados sociais de `src/demo.rs` não autorizam espectadores.

Os testes abaixo devem ser executados na raiz, em uma sessão interativa do Windows. Os testes marcados como ignorados usam uma janela branca temporária ou capturam um monitor. Os testes de transmissão do monitor incluem áudio do sistema. Usam clientes na mesma máquina, com relay e reprodução desativados. A mídia fica em memória.

```powershell
cargo test --locked
cargo test --locked --manifest-path constelacao/Cargo.toml --target-dir target
cargo test --locked --lib loopback -- --ignored --nocapture
cargo test --locked --manifest-path constelacao/Cargo.toml --target-dir target -- --ignored --test-threads=1
```

Os convites de demonstração só são válidos em `--demo`. A presença da tela é anunciada dentro do canal. O código `social1-` dá acesso ao servidor privado opcional. Consulte os [testes de desempenho](../DESEMPENHO.md) e as [instruções de distribuição](DISTRIBUICAO.md).
