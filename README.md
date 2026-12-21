# Telei

O Telei é um aplicativo em Rust para compartilhar a tela com amigos no Windows. Na interface **Constelação**, o anfitrião escolhe um monitor ou uma janela, configura o áudio e envia um convite privado. Cada espectador precisa de aprovação para receber a transmissão.

**Versão de teste para Windows x64.** É possível transmitir sem conta ou hospedar um servidor social privado para reunir amigos. Use `--demo` para explorar os personagens e conversas fictícios. Ainda falta validar a mesma versão em dois computadores físicos, na rede local e pela internet.

## Estado das cinco fases

| Fase | Implementado e testado localmente | O que falta validar |
| --- | --- | --- |
| 1. Integração | Captura de monitor e janela, aprovação e revogação de controle | Inverter os papéis em dois PCs na rede local e pela internet e [registrar os resultados em CSV](constelacao/TESTE-DOIS-PCS.txt) |
| 2. Usuários | Cadastro, presença, perfis e amizades preservados após reiniciar o servidor e os clientes | Repetir o teste em dois PCs e conferir as mudanças de presença em cada um |
| 3. Comunicação | Mensagens, canais, permissões, convites e transporte de voz com áudio sintético | Ouvir chamadas individuais e em grupo com dispositivos reais e testar a remoção de um membro |
| 4. Desempenho | Ajuste de bitrate e reconexão com nova aprovação após interromper o vídeo | [Medir latência e consumo](DESEMPENHO.md), comparar codecs e definir metas com um, três e seis espectadores |
| 5. Distribuição | Preferências, diagnósticos e integridade do ZIP, do MSIX sem assinatura e do descritor de atualização | [Executar a automação de versão](constelacao/DISTRIBUICAO.md), assinar, publicar e testar instalação, atualização e desinstalação em um PC limpo |

**Resultado local** — 37 testes passaram na execução completa e o modo de demonstração concluiu 61 etapas. A execução sem captura cobre 33 desses testes. Os quatro restantes exigem uma sessão interativa do Windows.

**Próximo teste** — use o mesmo ZIP nos dois PCs e siga o [roteiro de transmissão](#teste-entre-dois-computadores). Depois, com o servidor social ativo, repita o compartilhamento a partir de uma conversa durante uma chamada. O pacote para testes é o ZIP. A atualização automática ainda depende de um canal HTTPS publicado com assinatura válida.

## Como executar

Se você recebeu o ZIP, extraia os arquivos e abra `telei-constelacao.exe`. Use o mesmo pacote nos dois computadores. O PC que executa o aplicativo não precisa do Rust.

Para compilar, use Windows x64, Rust estável 1.92 ou superior com MSVC, as ferramentas de C++ do Visual Studio e o SDK do Windows. A Constelação usa DirectX 12 ou Vulkan e os componentes de mídia do Windows.

No PowerShell, a partir da raiz do repositório, execute a Constelação com o comando abaixo.

```powershell
cargo run --release --locked --manifest-path constelacao/Cargo.toml --target-dir target
```

O executável fica em `target\release\telei-constelacao.exe`. Para explorar a interface sem transmitir, acrescente `-- --demo` ao comando. Para abrir a interface original, execute `cargo run --release --locked` na raiz.

## Plano de desenvolvimento

As caixas marcadas indicam entregas já implementadas. As caixas abertas incluem funcionalidades pendentes e verificações que ainda precisam ser feitas.

### Fase 1 — Integrar os dois projetos

O aplicativo original e a Constelação compartilham a [biblioteca do Telei](src/lib.rs). A [integração da Constelação](constelacao/src/bridge.rs) conecta os controles da interface às sessões reais de captura, transmissão e visualização.

- [x] Compartilhar o núcleo de transmissão entre as duas interfaces.
- [x] Listar monitores e janelas individuais, atualizar a lista e exibir a prévia real na Constelação.
- [x] Preservar a proporção ao redimensionar uma janela e encerrar a captura ao minimizar, ocultar ou fechar a fonte.
- [x] Codificar e decodificar vídeo H.264 com limites de 720p, 1080p ou 1440p, opções de 30 ou 60 FPS e um teto de bitrate compartilhado pela sala.
- [x] Integrar o mixer WASAPI com áudio do sistema, microfone e aplicativos compatíveis com a versão do Windows.
- [x] Conectar os participantes por convite temporário usando Iroh, com rota direta ou por servidor intermediário (*relay*).
- [x] Permitir que o anfitrião aceite, recuse e remova espectadores. A sala admite até seis conexões de espectadores, incluindo pedidos pendentes.
- [x] Autorizar mouse e teclado separadamente para uma pessoa por vez no compartilhamento de monitor. O espectador pausa com **Esc** e o anfitrião revoga com **F8**.
- [x] Validar localmente a transmissão de monitor e janela, a aprovação de espectadores, a revogação e o encerramento da sessão.
- [ ] Testar em dois computadores físicos na mesma rede e pela internet, invertendo os papéis de anfitrião e espectador.
- [ ] Registrar qualidade do vídeo e do áudio, rota, tempo de ida e volta (RTT), FPS e falhas de conexão. Repetir os cenários após corrigir os problemas encontrados.

**Limites atuais do compartilhamento**

| Fonte | Imagem compartilhada | Controle remoto |
| --- | --- | --- |
| Monitor | Todo o conteúdo visível na tela selecionada | Opcional, após autorização explícita |
| Janela | Apenas a janela selecionada | Somente visualização |

O mixer começa desligado. A faixa **Sistema** envia o som de todos os aplicativos, inclusive quando a imagem vem de uma única janela. O microfone do mixer envia a voz do anfitrião aos espectadores em uma direção. A entrada da chamada social é independente. Para evitar eco e retransmissão das vozes, use fones e deixe a faixa **Sistema** desligada durante chamadas.

### Fase 2 — Sistema de usuários

- [x] Criar telas de perfil, seleção de avatar, busca de amigos e pedidos de amizade com [dados de demonstração](constelacao/src/demo.rs).
- [x] Implementar cadastro, login, identidade única por servidor e gerenciamento de sessões de usuário.
- [x] Criar o banco de dados e salvar perfis, avatares e relações de amizade.
- [x] Conectar o envio, o aceite, a recusa e o cancelamento de pedidos a usuários reais.
- [x] Sincronizar os estados online, ausente e offline dos clientes conectados ao mesmo servidor.
- [ ] Confirmar em dois PCs que a amizade e os perfis persistem após o reinício e que cada cliente vê o outro alternar entre online, ausente e offline.

**Para usar o servidor social**

1. Em um dos PCs, clique em **Hospedar servidor social** e aguarde **Servidor ativo**. Use **Copiar código social** e envie o código `social1-…` em particular. Deixe o Telei aberto nesse PC. O código permite cadastrar contas e pode incluir endereços de rede.
2. No outro PC, cole o código do servidor. No anfitrião, o campo é preenchido automaticamente. Em cada cliente escolha um identificador local, um nome público e um avatar. Clique em **Cadastrar e entrar**. Duas instâncias no mesmo Windows precisam de identificadores diferentes.
3. Em **Amigos**, procure a outra pessoa, envie o pedido e aceite na outra conta. Em **Perfil**, edite o nome, a descrição, o avatar ou marque-se como ausente. **Sair da conta** encerra a sessão social. A transmissão por convite tem encerramento próprio.
4. Ao reabrir, hospede novamente no mesmo PC, obtenha o código atual e use o mesmo identificador local com **Entrar**. O nome público pode mudar. As chaves ficam vinculadas ao usuário do Windows por DPAPI. Ainda não há recuperação da conta em outro dispositivo.

O [servidor social](constelacao/src/hub.rs) aceita até 128 contas. O arquivo `%LOCALAPPDATA%\Telei\Social\social-v1.db` contém perfis, amizades e histórico. O operador do servidor pode ler os dados e encaminha o áudio das chamadas. Escolha um anfitrião de confiança. A transmissão de tela segue uma conexão própria com o anfitrião do vídeo.

### Fase 3 — Comunicação social

- [x] Criar a interface de conversas, comunidades, canais e chamadas com personagens animados.
- [x] Fazer o avatar local reagir ao teste de microfone. As demais vozes da demonstração são gravadas.
- [x] Implementar mensagens em tempo real, histórico persistente e notificações dentro do aplicativo.
- [x] Sincronizar comunidades, canais, membros e permissões de acesso.
- [x] Implementar chamadas de voz individuais e em grupo com áudio bidirecional.
- [x] Vincular os convites de transmissão às amizades e às conversas.
- [ ] Testar voz nos dois sentidos com microfones e fones reais. Durante uma chamada, enviar um convite, assistir à tela e confirmar que a voz continua após encerrar a transmissão.
- [ ] Remover um participante de uma chamada em grupo e confirmar que ele deixa de receber áudio e mensagens do canal.

Abra **Conversar** em um amigo ou crie uma comunidade e use **membros** para adicionar amigos. O proprietário controla a lista de membros e a criação de canais. Cada canal tem texto e voz. O servidor aceita até 64 comunidades e 24 canais por comunidade.

Os membros podem ler as últimas 100 mensagens por conversa, inclusive as anteriores à entrada. O limite por mensagem é de 2.048 bytes. O servidor reserva até 20 MiB para o histórico de todas as conversas. Ao atingir o limite, pode recusar novas mensagens.

Em **Entrar na chamada**, cada participante começa com o microfone desligado. Clique em **Enviar microfone** para falar. O áudio das chamadas usa WASAPI e PCM mono de 16 kHz em pacotes de 20 ms para até oito participantes. Não há cancelamento de eco. **Ctrl+M** desliga o microfone da chamada e **Ctrl+D** alterna a escuta.

Na conversa privada, clique em **Compartilhar tela**, conclua a prévia e inicie a transmissão. Feche o diálogo de convite e clique em **Enviar convite da tela**. O amigo abre o convite e solicita entrada. O convite é temporário e fica fora do histórico persistente. Confirme a identidade antes de aceitar. A amizade não concede visualização nem controle.

### Fase 4 — Desempenho e estabilidade

- [x] Exibir rota, RTT, resolução, FPS e estatísticas de envio ou recebimento conforme o papel na sessão.
- [x] Testar o codec, o áudio, os convites e a liberação do controle após a saída do espectador.
- [ ] Medir latência de ponta a ponta, consumo de CPU, GPU, memória e banda em diferentes PCs e com vários espectadores. O RTT mede apenas a ida e a volta dos dados na rede.
- [x] Ajustar automaticamente a taxa de bits conforme congestionamento. A taxa escolhida é o teto do codificador compartilhado.
- [x] Reconectar após interrupções de rede, exigindo nova aprovação para assistir e nova autorização para controlar.
- [ ] Avaliar codificação por hardware com NVENC, AMD AMF ou Intel Quick Sync e compressão de áudio com Opus.
- [ ] Definir metas de desempenho a partir das medições e ampliar os testes de sessões longas, instabilidade de rede e troca de dispositivos.

O [relatório de desempenho](DESEMPENHO.md) descreve o teste de queda e recuperação com vídeo sintético, o inventário local de codificadores e os cenários a repetir em outros PCs. O inventário encontrou duas entradas AMD H.264 e nenhuma entrada Opus no Media Foundation. A comparação de velocidade e qualidade continua pendente.

**Para concluir a fase**, os testes devem demonstrar que o aplicativo atende às metas definidas e se recupera de falhas sem restaurar permissões antigas.

### Fase 5 — Distribuição

- [x] Gerar um ZIP para Windows x64 com o executável, o roteiro e o utilitário de registro CSV. O [script de empacotamento](constelacao/empacotar.ps1) verifica os três arquivos.
- [x] Documentar a execução, os controles e os testes locais e entre computadores.
- [x] Gerar o instalador MSIX e o descritor de atualizações automáticas do App Installer.
- [x] Salvar resolução, FPS, teto da taxa de bits, volume, ganhos de sistema e microfone e movimento reduzido entre execuções.
- [x] Registrar em `%LOCALAPPDATA%\Telei\diagnostico.log` horário, versão e eventos de sessão. O registro exclui convites, nomes, mensagens, endereços e mídia.
- [x] Automatizar compilação, testes e geração de pacotes por tag de versão no [GitHub Actions](.github/workflows/windows.yml).
- [ ] Executar o fluxo remoto, assinar o pacote com certificado confiável e publicar o MSIX e o descritor por HTTPS.
- [ ] Validar instalação, atualização e desinstalação em um PC sem ambiente de desenvolvimento.

Para testar agora, use o ZIP. O MSIX sem assinatura e o arquivo `Telei-teste.appinstaller` servem para verificar a montagem do pacote. O canal de atualização só funciona após assinatura e publicação. O [guia de distribuição](constelacao/DISTRIBUICAO.md) explica a configuração e o teste com duas versões.

**Para concluir a fase**, uma pessoa deve conseguir instalar o Telei, iniciar uma transmissão e atualizar o aplicativo preservando suas preferências.

## Como validar a fase 1

### Teste entre dois computadores

Gere o pacote na raiz do projeto e procure o ZIP em `dist\`. Essa pasta fica fora do Git.

```powershell
.\constelacao\empacotar.ps1
```

1. **No PC A**, abra **Convidar → Transmitir tela**. Selecione uma janela de teste, comece com 720p, 30 FPS e 4 Mb/s e confira a prévia.
2. Clique em **Iniciar transmissão → Copiar convite**. Envie o código `telei1-…` em particular, pois ele contém endereços de rede.
3. **No PC B**, abra **Usar convite**, informe seu nome, cole o código e clique em **Entrar na sala**.
4. **No PC A**, abra **Ver espectadores** e confirme por voz o código de identificação exibido no PC B antes de aceitar.
5. Siga o [roteiro de teste entre dois PCs](constelacao/TESTE-DOIS-PCS.txt) para verificar imagem, áudio, permissões e desconexão. Use [registrar-teste.ps1](constelacao/registrar-teste.ps1) para anotar os resultados em CSV sem incluir o convite.

### Testes automatizados

Na última validação local em release, passaram **11 testes do núcleo e 26 da Constelação**, incluindo os que exigem captura real. O modo `--fluxos` concluiu as 61 etapas da interface de demonstração. Formatação e Clippy com `-D warnings` passaram nos dois projetos.

A verificação social abriu três clientes Iroh na mesma máquina, reiniciou o servidor e duas contas e conferiu a persistência de perfil, avatar, amizade e mensagens. O teste integrado enviou um convite real de tela em uma conversa durante uma chamada, verificou que o vídeo aguardou aprovação e confirmou a troca de pacotes de voz sintéticos nos dois sentidos após encerrar a transmissão.

Para repetir apenas os testes que dispensam captura, execute os comandos abaixo.

```powershell
cargo test --release --locked --lib
cargo test --release --locked --manifest-path constelacao/Cargo.toml --target-dir target
```

Para a validação completa, execute os comandos a seguir em uma sessão interativa do Windows. Os dois primeiros incluem os testes que capturam um monitor, o áudio do sistema ou uma janela temporária. A mídia fica em memória e os clientes de teste usam a mesma máquina, com relay e reprodução de áudio desativados.

```powershell
cargo test --release --locked --lib -- --include-ignored --test-threads=1
cargo test --release --locked --manifest-path constelacao/Cargo.toml --target-dir target -- --include-ignored --test-threads=1
cargo run --release --locked --manifest-path constelacao/Cargo.toml --target-dir target -- --fluxos
```

Consulte o [guia da Constelação](constelacao/README.md) para ver os atalhos, os modos de demonstração e os demais comandos de verificação.
