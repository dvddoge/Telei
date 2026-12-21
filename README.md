# Telei

O Telei é um aplicativo em Rust para compartilhar a tela com amigos no Windows. Na interface **Constelação**, o anfitrião escolhe um monitor ou uma janela, configura o áudio e envia um convite privado. Cada espectador precisa de aprovação para receber a transmissão.

**O projeto está na fase 1, em validação.** A transmissão funciona entre instâncias locais. O próximo passo é testar a mesma versão em dois computadores físicos, primeiro na mesma rede e depois pela internet. Perfis, amizades, mensagens, comunidades e chamadas em grupo ainda usam dados de demonstração.

## Estado das cinco fases

| Fase | Estado atual | Próximo resultado esperado |
| --- | --- | --- |
| 1. Integrar os dois projetos | Núcleo e Constelação integrados | Validar a transmissão entre dois PCs |
| 2. Sistema de usuários | Perfis e lista de amigos simulados | Manter identidade, amizades e presença entre sessões |
| 3. Comunicação social | Interface interativa com dados locais | Trocar mensagens e conversar por voz entre usuários reais |
| 4. Desempenho e estabilidade | Métricas e testes locais disponíveis | Medir o desempenho e recuperar sessões após falhas |
| 5. Distribuição | ZIP de teste para Windows x64 | Automatizar a instalação, as atualizações e as versões |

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
- [x] Codificar e decodificar vídeo H.264 com limites de 720p, 1080p ou 1440p, opções de 30 ou 60 FPS e taxa de bits configurável por espectador.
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

O mixer começa desligado. A faixa **Sistema** envia o som de todos os aplicativos, inclusive quando a imagem vem de uma única janela. O microfone do mixer envia a voz do anfitrião aos espectadores em uma direção. As chamadas de voz entre participantes pertencem à fase 3.

### Fase 2 — Sistema de usuários

- [x] Criar telas de perfil, seleção de avatar, busca de amigos e pedidos de amizade com [dados de demonstração](constelacao/src/demo.rs).
- [ ] Implementar cadastro, login, identidade única e gerenciamento de sessões de usuário.
- [ ] Criar o banco de dados e salvar perfis, avatares e relações de amizade.
- [ ] Conectar o envio, o aceite, a recusa e o cancelamento de pedidos a usuários reais.
- [ ] Sincronizar os estados online, ausente e offline entre dispositivos.

**Para concluir a fase**, duas contas devem conseguir adicionar uma à outra, reiniciar o aplicativo e reencontrar os perfis e a amizade salvos, com a presença atualizada.

### Fase 3 — Comunicação social

- [x] Criar a interface de conversas, comunidades, canais e chamadas com personagens animados.
- [x] Fazer o avatar local reagir ao teste de microfone. As demais vozes da demonstração são gravadas.
- [ ] Implementar mensagens em tempo real, histórico persistente e notificações.
- [ ] Sincronizar comunidades, canais, membros e permissões de acesso.
- [ ] Implementar chamadas de voz individuais e em grupo com áudio bidirecional.
- [ ] Vincular os convites de transmissão às amizades e às conversas.

**Para concluir a fase**, amigos devem conseguir conversar, entrar em uma chamada e compartilhar a tela a partir da conversa. O histórico deve continuar disponível após reconectar.

### Fase 4 — Desempenho e estabilidade

- [x] Exibir rota, RTT, resolução, FPS e estatísticas de envio ou recebimento conforme o papel na sessão.
- [x] Testar o codec, o áudio, os convites e a liberação do controle após a saída do espectador.
- [ ] Medir latência de ponta a ponta, consumo de CPU, GPU, memória e banda em diferentes PCs e com vários espectadores. O RTT mede apenas a ida e a volta dos dados na rede.
- [ ] Implementar ajuste automático da taxa de bits conforme a conexão.
- [ ] Implementar reconexão automática na sessão real, mantendo o controle remoto revogado até uma nova autorização.
- [ ] Avaliar codificação por hardware com NVENC, AMD AMF ou Intel Quick Sync e compressão de áudio com Opus.
- [ ] Definir metas de desempenho a partir das medições e ampliar os testes de sessões longas, instabilidade de rede e troca de dispositivos.

**Para concluir a fase**, os testes devem demonstrar que o aplicativo atende às metas definidas e se recupera de falhas sem restaurar permissões antigas.

### Fase 5 — Distribuição

- [x] Gerar um ZIP para Windows x64 com o executável e o roteiro de teste. O [script de empacotamento](constelacao/empacotar.ps1) verifica a integridade dos dois arquivos.
- [x] Documentar a execução, os controles e os testes locais e entre computadores.
- [ ] Criar um instalador para Windows e implementar atualizações automáticas.
- [ ] Salvar preferências locais de vídeo, áudio e interface entre execuções.
- [ ] Adicionar registros de diagnóstico que excluam convites e conteúdo das transmissões.
- [ ] Automatizar compilação, testes e geração de pacotes para cada versão.
- [ ] Validar instalação, atualização e desinstalação em um PC sem ambiente de desenvolvimento.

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
5. Siga o [roteiro de teste entre dois PCs](constelacao/TESTE-DOIS-PCS.txt) para verificar imagem, áudio, permissões e desconexão. Registre os resultados sem incluir o convite.

### Testes automatizados

Na última validação local, passaram **8 testes do núcleo e 17 da Constelação**, incluindo os que exigem captura real. O modo `--fluxos` também concluiu 61 etapas da interface em demonstração. A validação em computadores físicos distintos continua pendente.

Os dois primeiros comandos incluem os testes que normalmente ficam desativados. Execute-os em uma sessão interativa do Windows. Eles capturam um monitor, o áudio do sistema ou uma janela temporária. A mídia fica em memória e os clientes de teste usam a mesma máquina, com relay e reprodução de áudio desativados.

```powershell
cargo test --locked -- --include-ignored --test-threads=1
cargo test --release --locked --manifest-path constelacao/Cargo.toml --target-dir target -- --include-ignored --test-threads=1
cargo run --release --locked --manifest-path constelacao/Cargo.toml --target-dir target -- --fluxos
```

Consulte o [guia da Constelação](constelacao/README.md) para ver os atalhos, os modos de demonstração e os demais comandos de verificação.
