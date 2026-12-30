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
