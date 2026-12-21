# Telei · Aplicação do SQL e teste com duas contas

Use primeiro um projeto Supabase de **homologação isolado**, sem usuários reais. O Telei usa uma conta Supabase por pessoa e uma cópia de cada tipo por conta. O login no servidor social privado continua separado. A sincronização é manual.

## 1. Conferir antes de aplicar

1. Confirme o nome e o identificador do projeto no painel. Tenha um ponto de restauração do ambiente antes de mudar o esquema. Confira se o projeto usa a Data API, se `public` está exposto e se o login por e-mail e senha está habilitado. Se o projeto usar um esquema diferente, pare e ajuste o contrato com o cliente antes de aplicar. Não exponha um esquema inteiro só para este teste.
2. No **SQL Editor**, abra uma consulta nova e execute [inspecao.sql](checks/inspecao.sql). Ela consulta metadados. Espere duas linhas com `existe = false`, `uso_public = true` e `aceita_acentos = true`. O último campo verifica um exemplo de nome com acento na localidade do banco. A classificação Unicode do PostgreSQL pode diferir da usada pelo Rust.
3. Se alguma tabela existir, compare a estrutura, as políticas e as concessões antes de qualquer alteração. Se já corresponder ao modelo, pule a criação. Em caso de divergência, prepare uma migração incremental. Não apague tabelas nem execute o script em partes.
4. Reserve duas contas Auth **exclusivas de teste**, A e B, com e-mails confirmados, senhas conhecidas pelos responsáveis e UUIDs diferentes. Ambas precisam estar sem cópias no Telei. Confira os UUIDs em **Authentication → Users**. Se essas contas ainda não existirem, a validação depende do provisionamento autorizado. O Telei e os scripts não as criam.

## 2. Aplicar o esquema uma única vez

1. No SQL Editor do projeto de homologação, revise e execute o arquivo [telei_sync.sql](drafts/telei_sync.sql) inteiro com o papel administrador do projeto. Este é um script manual, fora da pasta de migrações automáticas. Não aplique uma segunda vez pela CLI.
2. O script cria as duas tabelas, habilita RLS, redefine privilégios, cria seis políticas e pede atualização do cache de esquema da Data API. A transação termina com `COMMIT`. Se falhar, interrompa e reverta a transação aberta com `ROLLBACK` na mesma conexão, se necessário. O script não substitui tabelas existentes. Após o commit, o rollback do teste da etapa 3 não desfaz a instalação.
3. Execute [inspecao.sql](checks/inspecao.sql) novamente. Para **cada** tabela, exija `existe = true`, `rls = true`, três políticas, apenas `SELECT, INSERT, UPDATE` para `authenticated` e lista vazia para `anon`. Se os privilégios efetivos divergirem, interrompa antes de testar dados.
4. Confira as políticas no painel. Para cada tabela, a leitura usa `auth.uid() = user_id`, a inserção exige o mesmo dono e a atualização valida a linha antiga e a nova. A chave primária é `user_id`. O cliente usa essa chave para inserir ou substituir a cópia. Excluir a conta Auth exclui as duas cópias por cascata. O Telei não oferece exclusão pela Data API.

## 3. Provar o isolamento antes de gravar pela interface

Um administrador pode ignorar RLS. A interface filtra por conta, portanto visualizar apenas a própria cópia no aplicativo também não prova a proteção do banco.

1. Abra [isolamento.sql](checks/isolamento.sql) em uma nova consulta no SQL Editor da homologação. Substitua apenas `UUID_CONTA_A` e `UUID_CONTA_B` na consulta pelos UUIDs das contas de teste. Mantenha as aspas. Não coloque e-mails, senhas, chaves ou tokens no SQL. O editor pode guardar o histórico.
2. Use o papel administrativo padrão com permissão para assumir `anon` e `authenticated`. Execute **todo o arquivo de uma vez**, inclusive `BEGIN` e `ROLLBACK`. O script assume os papéis dentro da transação e simula os identificadores JWT para `auth.uid()`. Ele não autentica senhas. Use somente as tabelas recém-revisadas, sem gatilhos externos que possam produzir efeitos fora da transação.
3. O resultado esperado é execução sem exceções e `isolamento = ok` antes do rollback. Alguns editores exibem apenas o sucesso do comando final. O script aborta se uma verificação falhar. Não remova as verificações para contornar erros. Em caso de falha, interrompa, reverta a transação aberta se necessário e confira os papéis e as políticas.
4. Confira a matriz abaixo. O script usa dados sintéticos e reverte as gravações. Pode ser repetido antes do teste no aplicativo. As contas que receberam cópias persistentes na etapa 4 deixam de atender à pré-condição.

| Operação verificada em ambas as tabelas | Resultado esperado |
| --- | --- |
| Consulta sem sessão como `anon` | Privilégio negado |
| A e B inserem e substituem suas próprias linhas | Sucesso, com os valores atualizados |
| Leitura sem filtro como A ou B | Exatamente uma linha, a da própria conta |
| Atualização da linha da outra conta | Zero linhas alteradas |
| Transferência da linha própria e upsert em nome da outra conta | Erro de permissão, SQLSTATE 42501 |
| Exclusão da própria linha pelo cliente | Erro de permissão, SQLSTATE 42501 |
| Nome com exclamação ou volume 101 | Violação de restrição, SQLSTATE 23514 |

O papel `anon` representa um pedido sem sessão. Se o projeto permitir usuários anônimos do Supabase Auth, eles também recebem o papel `authenticated` e podem acessar suas próprias linhas. Estas políticas não exigem um provedor de login específico. O cliente do Telei usa e-mail e senha.

## 4. Testar login e persistência no Telei

Esta etapa usa a rede e **grava dados de teste que permanecem após o logout**. Use um perfil Windows de teste com preferências fictícias. O arquivo local e as preferências do PC podem pertencer a outro ambiente. Evite enviar valores pessoais.

1. Use a URL da raiz HTTPS e a chave publicável do mesmo projeto de homologação. Siga a [configuração local](../README.md#configuração-e-diagnóstico). As duas variáveis do processo têm prioridade sobre o arquivo. Abra o executável a partir do mesmo processo que recebeu as variáveis temporárias. Não use uma chave secreta ou `service_role`. Não coloque a senha da conta no arquivo.
2. Abra `target\release\telei-constelacao.exe` em modo normal e vá para **Configurações → Sincronização opcional**. Entre com A. Espere a confirmação de conta conectada. O endpoint de saúde não comprova o login. Consulte as preferências antes de enviar. A conta nova deve estar sem cópia.
3. Ajuste o volume para **21%**, envie as preferências e depois altere para **22%** e envie novamente. Consulte e confirme a prévia com 22%. Isso exercita inserção e atualização. Para testar o perfil, conecte um perfil fictício a um servidor de amigos de teste. Preencha o nome **TesteA**, um avatar e um texto fictício em Sobre mim. Clique em **Enviar perfil**. Não é preciso publicar no servidor de amigos.
4. Clique em **Sair do Supabase neste PC**. Entre com B e consulte os dois tipos **antes de enviar**. Nenhuma cópia deve estar disponível. Os controles locais e o formulário do servidor de amigos podem continuar exibindo os valores anteriores. Avalie a resposta da consulta. Substitua os campos locais antes de enviar como B, por exemplo volume **73%**, nome **TesteB**, avatar e texto diferentes.
5. Volte para A e consulte os dois tipos. Espere **22%** e **TesteA**. Repita com B e confira **73%** e **TesteB**. Teste descartar a prévia e depois aplicar preferências fora de uma transmissão. Preencher o perfil altera apenas o rascunho até **Salvar perfil** no servidor social.
6. Saia e reinicie o aplicativo. A sessão Supabase deve pedir novo login. Confira que o modo local ainda funciona sem entrar. A saída descarta a sessão no PC e não revoga tokens já emitidos. Documente os resultados sem incluir dados de acesso. A limpeza de cópias persistentes exige uma operação administrativa separada e autorizada no ambiente de teste.

## Diagnóstico e verificação local

- Login falhou antes de conectar. Confira projeto, configuração completa, provedor de e-mail, confirmação da conta e senha. O cliente não implementa desafios de MFA ou CAPTCHA.
- Login aceito, mas envio falhou. Confira os privilégios, a exposição das duas tabelas, as políticas, o cache da Data API e os valores dos campos. Uma leitura vazia também pode decorrer de RLS. Inspecione códigos de erro sem copiar corpos de requisições ou cabeçalhos de autenticação.
- A vê ou altera dados de B. Suspenda o teste, confirme o papel ativo e revise todas as políticas e privilégios efetivos antes de prosseguir.

Na raiz do Telei, com as ferramentas já instaladas, execute os testes locais abaixo. O primeiro verifica estaticamente o contrato do SQL com o cliente. Os demais usam dados fictícios. Nenhum deles executa PostgreSQL ou valida uma sessão real.

```powershell
python -I -B supabase/checks/contrato.py
cargo test --release --locked --offline --lib supabase::
cargo test --release --locked --offline --manifest-path constelacao/Cargo.toml --target-dir target -- online:: local::tests accounts_and_requests_only_change_with_authorization
```

Referências oficiais do Supabase sobre [RLS](https://supabase.com/docs/guides/database/postgres/row-level-security), [privilégios da Data API](https://supabase.com/docs/guides/api/securing-your-api), [login por senha](https://supabase.com/docs/guides/auth/passwords) e [testes de banco](https://supabase.com/docs/guides/database/testing).
