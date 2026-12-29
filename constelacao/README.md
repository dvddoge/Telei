# Telei · Constelação

Entre na conta Telei ou crie uma. **Amigos** reúne os perfis e pedidos de amizade. O proprietário de cada servidor gerencia o acesso e cria canais de voz para até oito participantes. A voz e o compartilhamento de tela ficam nesses canais. O servidor privado opcional usa contas próprias. Veja o [guia de conta e compilação](../README.md#conta-telei-na-constelação).

## Como executar

Na versão padrão, **Configurações → Conta** permite usar uma conta Supabase existente para copiar o perfil e as preferências manualmente. Veja [configuração, limites e preparação das tabelas](../README.md#supabase-opcional). O login no servidor de amigos e o uso local continuam independentes.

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

1. Em **Amigos → Adicionar**, procure pelo nome público. A outra pessoa aceita em **Pedidos**.
2. Crie um servidor pelo **+** ao lado dos símbolos e, como proprietário, use **Convidar amigos**. O acesso é liberado imediatamente. Um clique no nome da sala entra nela. O microfone começa desligado.
3. Clique em **Transmitir**. Fonte, qualidade e som ficam na mesma tela, em volta da prévia. A faixa **Sistema** envia todo o som do PC, inclusive ao compartilhar uma janela.
4. Clique em **Transmitir agora**. O botão só responde quando a prévia mostra a fonte escolhida.
5. A entrada de quem assiste é direta. Um pedido de controle aparece sobre a sala, com o código para conferir por voz e as opções **Mouse e teclado**, **Só o mouse** e **Recusar**. Compartilhar uma janela permite somente visualização. **F8** retira todo o controle.
6. Encerre a transmissão para continuar apenas com a voz. Sair da sala encerra a transmissão.

### Várias transmissões na mesma sala

Quando mais de uma pessoa transmite, o topo da sala mostra três modos:

- **Uma tela** preenche a janela com a transmissão escolhida. As outras ficam em **Ao vivo**, na barra lateral. Depois de três segundos sem mover o mouse, os controles saem da frente.
- **Lado a lado** mostra até quatro transmissões.
- **Pessoas** mostra só quem está na sala.

Nenhuma transmissão abre sozinha. O Telei baixa apenas as que estão visíveis e mantém a anterior por seis segundos, para uma troca rápida. O som vem de uma transmissão por vez. Trocar de tela devolve o controle remoto. Se uma conexão cair, use **Tentar de novo** no lugar da imagem.

### Presets de transmissão

Após a primeira transmissão, **Transmitir** exibe a última configuração no alto. Um clique nela transmite imediatamente. **Salvar como preset** guarda as escolhas atuais com um nome. O lápis carrega um preset para alterar. Se a fonte não estiver aberta, o Telei pede outra e não transmite.

O arquivo local `%LOCALAPPDATA%\Telei\presets-v1.json` guarda os nomes, a identificação da fonte, o vídeo e as faixas de áudio, incluindo aplicativos selecionados. Nenhuma autorização de controle é salva.

### Janelas e conexão

A prévia e a transmissão mantêm o mesmo objeto de captura do Windows. Se uma janela estática deixar de gerar quadros, o Telei renova a sessão nesse objeto. Redimensionar a janela preserva a proporção dentro do vídeo negociado. Minimizar, ocultar ou fechar a fonte encerra a captura. Para retomá-la, restaure a janela, escolha a fonte e inicie outra transmissão. A aplicação não troca automaticamente para uma tela inteira.

Novos espectadores podem entrar durante o controle remoto. Só uma pessoa por vez pode controlar a tela. Ao encerrar a transmissão, todas as faixas do mixer desligam e os ganhos configurados são mantidos. Se a saída do espectador falhar, o Telei tenta reabrir a saída padrão a cada dois segundos. Na chamada social, uma falha na saída também desliga o microfone. Confira o dispositivo e clique no botão do fone para retomar a escuta. Ative o microfone novamente quando quiser falar.

No PC que assiste, abra **⋯ → Conexão** para conferir rota, RTT, resolução e quadros recebidos. No anfitrião, **Transmitindo** mostra quem assiste e a rota de cada conexão, e **⋯ → Conexão** traz as estatísticas de envio. Se a rede cair, o espectador pode reconectar automaticamente, mas o anfitrião precisará autorizar novamente o controle.

### Atualizações

O Telei instalado consulta a última versão no GitHub ao abrir e a cada seis horas. Quando existe uma mais nova, a barra lateral mostra **Atualização disponível**. O download só começa depois do clique, e o arquivo precisa ter o tamanho e o SHA-256 informados pelo GitHub. Escolha **Reiniciar e atualizar** ou **Instalar ao fechar**. Durante uma chamada, o aviso não aparece. Em **Configurações → Geral** fica a versão em uso e a busca manual.

A edição portátil avisa e abre a página de download. Veja como publicar uma versão em [Distribuição](DISTRIBUICAO.md).

## Demonstração local

O modo `--demo` abre a mesma interface com pessoas, servidores e transmissões de exemplo. Nada é capturado nem enviado, e as alterações duram até fechar o aplicativo. As vozes gravadas tocam enquanto você está numa sala.

```powershell
cargo run --release --locked --manifest-path constelacao/Cargo.toml --target-dir target -- --demo
```

Um percurso para experimentar: entre em **Black Hole**, assista à tela de Luna, passe para **Lado a lado**, peça o controle e pause com Esc. Depois transmita uma das fontes de exemplo e espere o pedido de controle.

| Atalho | Ação |
| --- | --- |
| Ctrl + M | Ligar ou desligar o microfone |
| Ctrl + D | Parar ou voltar a ouvir |
| 1, 2 e 3 | Uma tela, lado a lado e pessoas |
| Ctrl + B | Barra lateral |
| Ctrl + Home | Início |
| Ctrl + vírgula | Configurações |
| Tab e Shift + Tab | Navegar entre os controles |
| F8 | Retirar todo o controle, com o Telei em foco |
| F11 ou dois cliques na tela | Tela cheia |
| Esc | Voltar, fechar ou pausar o controle |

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

O modo `--fluxos` percorre a demonstração com eventos de ponteiro e teclado na fila local do egui. Ele encontra cada botão pelo nome acessível e confere o estado após cada ação. O modo `--qa` grava as telas em `previas/`. Nomes depois do modo escolhem parte das telas, por exemplo `--qa servidor inicio`. O modo `--qa-conta` deixa de fora as telas de chamada. Para reproduzir os tamanhos maiores, use uma área de trabalho que comporte 1920 × 1000. A pasta de capturas e os executáveis ficam fora do Git.

## Integração com o núcleo

O pacote da raiz expõe uma biblioteca em `../src/lib.rs`. A aplicação original e a Constelação compartilham captura, codec H.264, áudio WASAPI, transporte Iroh, controle e sessões. Em `src/bridge.rs`, as ações do estúdio e do espectador são convertidas em operações de `Live`, com uma conexão por transmissão assistida. O estado de cada espectador é atualizado a partir de `Room`. A demonstração, em `src/online/fixtures.rs`, responde aos comandos localmente e não abre conexões.

Os testes abaixo devem ser executados na raiz, em uma sessão interativa do Windows. Os testes marcados como ignorados usam uma janela branca temporária ou capturam um monitor. Os testes de transmissão do monitor incluem áudio do sistema. Usam clientes na mesma máquina, com relay e reprodução desativados. A mídia fica em memória.

```powershell
cargo test --locked
cargo test --locked --manifest-path constelacao/Cargo.toml --target-dir target
cargo test --locked --lib loopback -- --ignored --nocapture
cargo test --locked --manifest-path constelacao/Cargo.toml --target-dir target -- --ignored --test-threads=1
```

A presença da tela é anunciada dentro do canal. O código `social1-` dá acesso ao servidor privado opcional. Consulte os [testes de desempenho](../DESEMPENHO.md) e as [instruções de distribuição](DISTRIBUICAO.md).

A fonte TikTok Sans segue a [SIL Open Font License 1.1](assets/OFL.txt).
