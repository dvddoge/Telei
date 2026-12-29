# Telei

O Telei é um aplicativo em Rust para conversar por voz e compartilhar a tela nos canais de um servidor no Windows. Os participantes do canal podem assistir diretamente. O controle de mouse e teclado requer autorização de quem transmite.

**Versão de teste para Windows x64.** Entre com sua conta Telei ou use um servidor privado. O modo `--demo` preserva o protótipo histórico com personagens e conversas fictícias. Ainda falta validar a mesma versão em dois computadores físicos, na rede local e pela internet.

## Conta Telei na Constelação

Use **Criar conta** e digite o código recebido por e-mail. No painel do Supabase, o modelo de confirmação deve conter `{{ .Token }}`. O Supabase conecta perfis, amizades, servidores e canais. A voz usa uma conexão Iroh por par de participantes. A opção **Servidor privado** da tela de entrada mantém dados independentes.

Para gerar o ZIP com o endereço e a chave publicável do projeto, execute `./constelacao/compilar-social.ps1` na raiz. O script lê o arquivo local descrito abaixo. O executável usa os valores incorporados quando não há substituição por ambiente ou arquivo. Nunca inclua credenciais SMTP no cliente.

A [migração social](supabase/migrations/20261221170000_social.sql) cria oito tabelas privadas com RLS e a função `public.telei_social_v1`. A identidade vem do Auth. [Teste de isolamento](supabase/social-test.sql) usa três identidades temporárias em uma transação revertida. Execute em banco de teste. Não reaplique a migração sobre o esquema existente.

Marque **Manter-me conectado** somente em um PC pessoal. Na próxima abertura, o Telei troca o token de renovação por uma nova sessão de acesso. A senha e o JWT de acesso ficam apenas na memória. O Windows protege o token de renovação com DPAPI do usuário atual em `%LOCALAPPDATA%\Telei\Auth\session.dat`. A sessão fica vinculada ao projeto Supabase. Só uma instância pode renovar a sessão salva por vez. Quem tiver acesso ao mesmo perfil do Windows poderá abrir o aplicativo com a conta salva.

**Fechar a janela** encerra a presença e preserva a sessão quando a opção está marcada. **Sair da conta** apaga o token salvo e solicita ao Supabase a revogação da sessão atual. Sem rede, **Esquecer sessão neste PC** apaga apenas a cópia local. Falhas temporárias permitem nova tentativa. Restaurar o login não restaura canais de voz, transmissões ou autorizações de controle.

O cliente tenta renovar o token com até 60 segundos de antecedência e consulta atualizações a cada 1 a 4 segundos. A validade efetiva do JWT e a política de rotação são definidas no Supabase. Recomenda-se validade de 3.600 segundos e rotação habilitada. O último login assume a presença da conta. Após 30 segundos sem resposta a presença expira. Os canais de voz comportam até oito participantes.

## Supabase opcional

Esta seção trata exclusivamente da função legada de cópia manual de preferências e perfil em Configurações.

Na Constelação, abra **Configurações → Sincronização opcional**. A transmissão, o login no servidor de amigos e as preferências locais continuam funcionando sem Supabase. A demonstração e a interface original não usam a sincronização.

O diagnóstico e a [interface](constelacao/src/online/cloud.rs) usam `telei::supabase::Supabase::load()`. O arquivo local fica em `%LOCALAPPDATA%\Telei\supabase.env`, na pasta de dados do usuário do Windows. O caminho independe da pasta de trabalho, tanto pelo Cargo quanto ao abrir o executável. A interface lê a configuração somente ao tentar entrar no Supabase.

### Conta e sincronização manual

1. Com o projeto configurado, use **Entrar no Supabase** com e-mail e senha de uma conta existente. O [cliente](src/supabase/account.rs) autentica essa conta separadamente do perfil do Windows. O cadastro fica na página inicial. A sessão fica em memória e exige novo login após expirar. **Sair do Supabase neste PC** descarta a sessão local. Sair do servidor de amigos também limpa a sessão e as prévias. A saída não revoga tokens no servidor nem desfaz envios já iniciados.
2. **Enviar preferências** salva resolução, FPS, taxa de vídeo, volume, ganhos do sistema e do microfone e movimento reduzido. **Consultar preferências** exibe uma prévia. Fora de uma transmissão, **Aplicar neste PC** usa a validação e a persistência local existentes. A operação não liga fontes nem concede acesso.
3. Com um perfil conectado ao servidor de amigos, **Enviar perfil** copia o nome, o avatar e o campo Sobre mim em edição. **Consultar perfil** permite conferir a cópia e preencher o rascunho. Use **Salvar perfil** para publicar no servidor de amigos, sujeito às regras de nome desse servidor.

Cada conta Supabase tem uma cópia de cada tipo, compartilhada entre os computadores e servidores sociais em que for usada. O último envio bem-sucedido substitui a cópia daquele tipo. Não há mesclagem, fila offline, reenvio automático ou sincronização em segundo plano. Se um envio perder a resposta, consulte a cópia antes de repeti-lo. Amigos, conversas, convites, códigos, mídia, permissões e identidades privadas permanecem fora dessas cópias.

### Configuração e diagnóstico

Em outro computador, se o arquivo ainda não existir, crie a pasta e copie o [modelo vazio](supabase.env.example) para esse caminho com o nome `supabase.env`. Edite somente a cópia local em UTF-8. Insira os valores após o sinal de igual, sem aspas. Linhas vazias e comentários iniciados por `#` são aceitos.

| Variável | Valor esperado |
| --- | --- |
| `SUPABASE_URL` | URL HTTPS da raiz do projeto, sem `/rest/v1` |
| `SUPABASE_PUBLISHABLE_KEY` | Chave publicável existente com prefixo `sb_publishable_` |

Se as duas variáveis estiverem definidas no processo, elas têm prioridade e o arquivo não é aberto. Se apenas uma estiver definida, a configuração falha. Se nenhuma estiver definida, o cliente consulta o arquivo. Arquivo ausente ou com ambos os campos vazios deixa o Supabase desativado. Preencher apenas um campo gera erro. Reinicie o diagnóstico após editar. O método `from_env()` continua disponível para ler exclusivamente o ambiente.

O arquivo local é texto simples fora do repositório. O Git também ignora arquivos chamados `supabase.env` dentro do projeto. Não preencha o modelo versionável nem inclua o arquivo local no instalador. Para uso temporário, deixe o arquivo vazio e forneça as duas variáveis ao processo. Nunca use chaves secretas.

Para verificar a disponibilidade do Supabase Auth após configurar o arquivo ou o ambiente, execute o comando abaixo na raiz do Telei. O modo `--offline` limita apenas o Cargo. **O exemplo usa a rede.**

```powershell
cargo run --release --locked --offline --example supabase_check
```

O exemplo chama `Supabase::check()`, que envia apenas `GET /auth/v1/health` por HTTPS com a chave publicável no cabeçalho `apikey`. Uma resposta 2xx indica que o serviço Auth respondeu. **O teste não valida a chave, o acesso a tabelas, as permissões ou as políticas de RLS.**

A raiz OpenAPI (`GET /rest/v1/`) exige uma chave secreta. O erro `401 UNAUTHORIZED_INVALID_API_KEY_TYPE` nessa rota indica incompatibilidade do tipo de chave com o endpoint. Mantenha apenas a chave publicável no cliente.

### Testes offline e preparação do banco

Consulte o [roteiro de aplicação e validação com duas contas](supabase/VALIDACAO.md). Ele separa o teste da interface do teste de isolamento no PostgreSQL.

Os testes abaixo usam dados fictícios e arquivos temporários. Não leem a configuração real do Supabase nem enviam requisições.

```powershell
cargo test --release --locked --offline --lib supabase::
cargo test --release --locked --offline --manifest-path constelacao/Cargo.toml --target-dir target -- online:: local::tests accounts_and_requests_only_change_with_authorization
```

O [SQL proposto](supabase/drafts/telei_sync.sql) está fora do diretório de migrações automáticas. A aplicação não executa DDL. Antes de usar a sincronização em um ambiente autorizado, revise conflitos de nomes, o login por e-mail e senha, a exposição das tabelas pela Data API, os privilégios e as políticas de RLS. O arquivo cria duas tabelas novas. Excluir uma conta Auth remove suas cópias em cascata.

Em um banco de teste separado, valide leitura, inserção e atualização com duas contas fictícias. Cada uma deve poder inserir e substituir sua própria cópia, sem consultar ou atualizar a da outra nem transferir a propriedade. Verifique também a rejeição de acessos sem sessão, exclusões pelo cliente e campos fora dos limites. Os testes Rust não executam SQL nem validam a autorização do servidor.

## Estado das cinco fases

| Fase | Implementado e testado localmente | O que falta validar |
| --- | --- | --- |
| 1. Integração | Captura de monitor e janela, aprovação e revogação de controle | Inverter os papéis em dois PCs na rede local e pela internet e [registrar os resultados em CSV](constelacao/TESTE-DOIS-PCS.txt) |
| 2. Usuários | Cadastro, presença, perfis e amizades preservados após reiniciar o servidor e os clientes | Repetir o teste em dois PCs e conferir as mudanças de presença em cada um |
| 3. Comunicação | Canais de voz, descoberta da tela e remoção de um membro durante uma chamada | Ouvir a chamada em grupo com dispositivos reais |
| 4. Desempenho | Ajuste de bitrate, reconexão com nova aprovação, carga com um, três e seis espectadores e comparação de codecs | [Medir latência e consumo](DESEMPENHO.md) entre PCs, testar sessões longas e troca de dispositivos |
| 5. Distribuição | Preferências, diagnósticos e integridade do ZIP, do MSIX sem assinatura e do descritor de atualização | [Executar a automação de versão](constelacao/DISTRIBUICAO.md), assinar, publicar e testar instalação, atualização e desinstalação em um PC limpo |

**Resultado local** — Os 40 testes passaram em release, incluindo quatro que exigem captura em uma sessão interativa do Windows. O executável extraído do ZIP concluiu as 61 etapas da demonstração.

**Próximo teste** — use o mesmo ZIP nos dois PCs e siga o [roteiro de transmissão](#teste-entre-dois-computadores). Depois, com o servidor social ativo, repita o compartilhamento no mesmo canal de voz. O pacote para testes é o ZIP. A atualização automática ainda depende de um canal HTTPS publicado com assinatura válida.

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
- [x] Conectar os participantes pelo canal de voz usando Iroh, com rota direta ou por servidor intermediário (*relay*).
- [x] Permitir que o anfitrião aceite, recuse e remova espectadores. A sala admite até seis conexões de espectadores, incluindo pedidos pendentes.
- [x] Autorizar mouse e teclado separadamente para uma pessoa por vez no compartilhamento de monitor. O espectador pausa com **Esc** e o anfitrião revoga com **F8**.
- [x] Validar localmente a transmissão de monitor e janela, a aprovação de espectadores, a revogação e o encerramento da sessão.
- [x] Renovar a captura de uma janela estática sem mudar a fonte, admitir espectadores durante o controle exclusivo e desligar as faixas do mixer ao encerrar.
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

1. Em um dos PCs, clique em **Servidor privado → Hospedar servidor** e aguarde **Servidor ativo**. Use **Copiar código** e envie o código `social1-…` em particular. Deixe o Telei aberto nesse PC. O código permite cadastrar contas e pode incluir endereços de rede.
2. No outro PC, cole o código do servidor. No anfitrião, o campo é preenchido automaticamente. Em cada cliente escolha um identificador local, um nome público e um avatar. Clique em **Cadastrar e entrar**. Duas instâncias no mesmo Windows precisam de identificadores diferentes.
3. Em **Amigos**, procure a outra pessoa, envie o pedido e aceite na outra conta. Em **Perfil**, edite o nome, a descrição, o avatar ou marque-se como ausente. **Sair da conta** encerra a sessão social. Sair do canal também encerra o compartilhamento de tela.
4. Ao reabrir, hospede novamente no mesmo PC, obtenha o código atual e use o mesmo identificador local com **Entrar**. O nome público pode mudar. As chaves ficam vinculadas ao usuário do Windows por DPAPI. Ainda não há recuperação da conta em outro dispositivo.

O [servidor social](constelacao/src/hub.rs) aceita até 128 contas. O arquivo `%LOCALAPPDATA%\Telei\Social\social-v1.db` contém perfis, amizades e histórico. O operador do servidor pode ler os dados e encaminha o áudio das chamadas. Escolha um anfitrião de confiança. A transmissão de tela segue uma conexão própria com o anfitrião do vídeo.

### Fase 3 — Comunicação social

1. Em **Amigos → Adicionar amigo**, procure pelo nome público. A outra pessoa aceita em **Pedidos**.
2. Use **Criar servidor** e, como proprietário, **Convidar ao servidor**. O acesso é liberado imediatamente. Cada pessoa escolhe quando entrar no canal de voz. O microfone começa desligado.
3. Entrem no mesmo canal. Clique em **Transmitir tela**. Em um preset salvo, **Usar** transmite imediatamente e **Editar** permite revisar a configuração. Na configuração manual, escolha uma janela ou monitor e confira a prévia. A [transmissão de tela](docs/TESTE-WEBRTC.md) usa exclusivamente WebRTC P2P. A faixa **Sistema** envia todo o som do PC, inclusive ao compartilhar uma janela.
4. Clique em **Iniciar transmissão**. No outro PC, use **Assistir** no cartão de quem transmite. A conexão pode usar um retransmissor.
5. Confira a identificação do espectador antes de aprovar o pedido. Compartilhar uma janela permite somente visualização. Ao transmitir o monitor, o controle remoto exige autorização separada. **F8** revoga o controle.
6. Encerre a transmissão para continuar apenas com a voz. Sair do canal encerra a transmissão.

### Fase 4 — Desempenho e estabilidade

- [x] Exibir rota, RTT, resolução, FPS e estatísticas de envio ou recebimento conforme o papel na sessão.
- [x] Testar o codec, o áudio, os convites e a liberação do controle após a saída do espectador.
- [ ] Medir latência de ponta a ponta, consumo de CPU, GPU, memória e banda em diferentes PCs e com vários espectadores. O RTT mede apenas a ida e a volta dos dados na rede.
- [x] Ajustar automaticamente a taxa de bits conforme congestionamento. A taxa escolhida é o teto do codificador compartilhado.
- [x] Reconectar após interrupções de rede, exigindo nova aprovação para assistir e nova autorização para controlar.
- [x] Avaliar H.264 via NVENC e AMD AMF e áudio Opus com [fontes sintéticas no FFmpeg](constelacao/avaliar-codecs.ps1). O Intel Quick Sync não iniciou neste PC.
- [x] Definir metas locais provisórias com base nos resultados de vídeo sintético e testar a recusa do sétimo espectador.
- [ ] Validar as metas em outros PCs, sessões longas, instabilidade de rede e troca de dispositivos físicos.

O [relatório de desempenho](DESEMPENHO.md) traz as medições e como repeti-las. A versão 0.2.2 prioriza H.264 acelerado por hardware, com alternativa por software e áudio PCM. O teste em 1080p60 usa movimento contínuo, até seis espectadores locais e um limite opcional de banda por conexão. O FFmpeg só é necessário para a comparação externa de codecs e a exportação da demonstração.

**Para concluir a fase**, os testes devem demonstrar que o aplicativo atende às metas definidas e se recupera de falhas sem restaurar permissões antigas.

### Fase 5 — Distribuição

- [x] Gerar um ZIP para Windows x64 com o executável, a DLL vcruntime140.dll, o roteiro e o utilitário de registro CSV. O [script de empacotamento](constelacao/empacotar.ps1) verifica os quatro arquivos.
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

Entre em um canal de voz nos dois PCs e siga o [roteiro de teste entre dois PCs](constelacao/TESTE-DOIS-PCS.txt) para verificar imagem, áudio, permissões e desconexão. Use [registrar-teste.ps1](constelacao/registrar-teste.ps1) para anotar os resultados em CSV.

### Testes automatizados

O modo `--qa-conta` gera capturas das telas de conta, amigos, servidores e voz com dados fictícios. O modo `--fluxos` percorre a demonstração histórica.

O teste integrado de janela abre dois clientes locais no mesmo canal, anuncia a tela e verifica a aprovação do espectador. Mantém a janela estática por 11 segundos, confere a imagem após o redimensionamento e encerra a transmissão ao fechar a fonte. O teste também verifica a troca de pacotes de áudio sintéticos nos dois sentidos.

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
