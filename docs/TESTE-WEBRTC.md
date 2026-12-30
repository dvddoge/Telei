# Telei — compartilhamento por WebRTC

Extraia a pasta inteira em cada PC e abra Telei.exe. Use a versão atual nos dois lados. A tela usa exclusivamente WebRTC P2P, com Supabase Realtime para sinalização e STUN da Cloudflare e do Google para descobrir rotas diretas. A chamada de voz continua usando Iroh e leva o anúncio da transmissão aos participantes.

## Como transmitir

- Entre em uma chamada e clique em **Transmitir tela**.
- **Usar** inicia imediatamente a transmissão do preset ou da última configuração. Confira a fonte e o áudio indicados na lista antes de clicar. A faixa Sistema transmite todo o áudio do computador.
- **Editar** abre o fluxo de ajustes de um preset salvo. Salvar não inicia a transmissão.
- **Configurar agora** mantém a prévia antes da publicação manual.
- Se o monitor ou a janela não estiver disponível, selecione uma nova fonte. Se faltar um aplicativo de áudio, revise o mixer.

## Verificação

1. Crie um preset a partir de uma janela de teste sem conteúdo privado. Verifique que o botão Usar inicia a transmissão sem exibir a confirmação. Confira que a janela é somente para visualização.
2. Pare de transmitir, edite a qualidade, salve e confira que o aplicativo não iniciou uma transmissão ao editar.
3. Feche a janela de teste e tente reutilizar o preset. Confirme que nenhuma outra janela ou monitor é publicado.
4. Para testar controle remoto, compartilhe um monitor e autorize explicitamente a pessoa. Teste a prioridade local, a pausa de dois segundos e F8 para revogar. Uma nova sessão exige nova autorização.
5. Confira a rota e o RTT em Conexão. Convites de tela antigos do Iroh não funcionam. Se não houver rota direta WebRTC, a transmissão não conecta. Esta versão não utiliza TURN nem relay para vídeo.

## Limites

O vídeo codificado, o áudio da transmissão em Opus e os comandos passam por três canais de dados WebRTC. O envio continua individual por espectador. O RTT mede a ida e volta pelo canal de controle. A negociação depende do acesso ao Supabase e de conectividade direta entre as duas redes.

## Diagnóstico de conexão a partir da 0.3.5

1. Atualizem o Telei nos dois PCs. Anotem o horário e quem vai transmitir primeiro.
2. Compartilhem uma tela com um espectador. Aguardem a conexão ou o erro final, incluindo a segunda tentativa automática. Depois, invertam os papéis.
3. Em cada PC, pressione Win + R e abra `%LOCALAPPDATA%\Telei`. Copie `webrtc.log` logo após o teste. Se o começo tiver saído do arquivo, consulte também `webrtc-anterior.log`. O arquivo gira ao atingir 256 KiB.
4. Separem os arquivos por PC e compartilhem apenas o trecho do teste. O registro é local e não inclui IPs, portas, credenciais, convites, nomes nem mídia.

Cada linha mostra versão, hora Unix em milissegundos, papel, contador local e tempo desde o início da tentativa. Os contadores são independentes em cada PC. Compare pela hora e pela ordem dos testes.

| Evento | O que verificar |
| --- | --- |
| `supabase=falha` | A sinalização não chegou a entrar no canal. |
| `resposta=timeout` | Procure `oferta_recebida` e `resposta_enviada` no transmissor. |
| `host4/host6` e `srflx4/srflx6` | Quantidades de candidatos de interface e descobertos via STUN, por família IP. Zero em srflx sozinho não prova bloqueio. |
| `coleta=timeout` | A negociação usou os candidatos disponíveis ao fim do prazo. |
| `pares`, `sucesso`, `falha`, `nomeados` | Estado dos pares ICE no momento da leitura. Alguns ainda podem estar em teste. |
| `canais=timeout` | Compare ICE, DTLS e os três canais. Se ICE conectou, investigue a abertura dos canais antes de atribuir a falha à rota. |
| `canais=abertos` | A negociação terminou. Falhas posteriores pertencem à sessão já aberta. |
