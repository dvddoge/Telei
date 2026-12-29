# Distribuição para Windows x64

## Publicar uma versão com atualização dentro do Telei

O Telei instalado procura versões em [Releases](https://github.com/dvddoge/Telei/releases). Para publicar:

1. Aumente `version` em `constelacao/Cargo.toml` e compile uma vez para atualizar o arquivo de lock.
2. Envie os commits ao `main`.
3. Escreva as novidades em um arquivo de texto, uma por linha, começando com `- `. As cinco primeiras aparecem no aviso.
4. Na raiz do repositório, rode o comando abaixo e confirme.

```powershell
.\constelacao\publicar.ps1 -Notas novidades.md
```

O script compila com a configuração do Supabase deste PC, cria o instalador, envia um rascunho, compara o SHA-256 e só então publica. O instalador contém a URL do projeto Supabase e a chave publicável, que passam a ser públicas. Ele não tem assinatura digital, então a primeira instalação pode mostrar o aviso do SmartScreen. A segurança das atualizações depende do acesso à conta do GitHub.

A tag criada também inicia o fluxo descrito em **Automação de versões**. Quem usa a versão 0.2.2 ou anterior precisa instalar manualmente uma vez uma versão a partir da 0.3.0.

O instalador aceita `/ATUALIZAR`, que espera até 30 segundos pelo fechamento do Telei, e `/REABRIR`, que abre o aplicativo no fim. Se a cópia falhar, a versão anterior volta ao lugar.

## Outros formatos

O ZIP serve para testes portáteis. Para instalar com atualizações automáticas, use o **Telei.appinstaller** publicado pelo responsável pela versão junto ao MSIX assinado. O Windows precisa do Instalador de Aplicativo, do Windows 10 build 19041 ou superior e de confiança no certificado do editor. O aplicativo precisa dos componentes de mídia do Windows e de DirectX 12 ou Vulkan.

## ZIP portátil para distribuição manual

Na raiz do Telei, use PowerShell 7. A primeira linha compila a versão normal com o cache local em uma saída separada. A segunda empacota o executável dessa saída, a DLL redistribuível e o guia de uso. Execute a segunda linha somente se a compilação for bem-sucedida.

```powershell
cargo build --release --frozen --offline --manifest-path constelacao/Cargo.toml --target-dir target/telei-conta-ativa --bin telei-constelacao
.\constelacao\zip-portatil.ps1 -DiretorioTarget target/telei-conta-ativa
```

O pacote e o arquivo de soma SHA-256 ficam em `dist\portatil`. O script não substitui um ZIP existente. O pacote não inclui credenciais, configuração de projeto, assinatura digital ou atualização automática.

## Compilar e verificar

Na raiz do repositório, use PowerShell 7, Rust MSVC estável, as ferramentas C++ x64 e os arquivos redistribuíveis do Visual Studio, além do SDK do Windows com MakeAppx e SignTool.

```powershell
.\constelacao\empacotar.ps1
.\constelacao\instalador.ps1
```

O primeiro script compila em modo release e compara o SHA-256 de cada arquivo do ZIP com o original. O ZIP leva o executável, a DLL vcruntime140.dll, o roteiro e o script de registro dos testes. Os dois pacotes usam o [mesmo runtime x64](runtime.ps1) da pasta de redistribuição do Visual Studio. O parâmetro `-SemCompilar` reaproveita o executável já compilado. Use-o somente depois de conferir que o binário corresponde ao código atual.

O segundo script usa o mesmo executável. Inclui a DLL `vcruntime140.dll` da pasta de redistribuição x64 do Visual Studio, gera os três tamanhos do ícone do Telei e usa o MakeAppx para montar e extrair o MSIX. Confere os hashes dos arquivos extraídos e a correspondência dos dados de identidade entre os dois manifestos. Mantenha o Visual Studio atualizado ao gerar novas versões com o [runtime local](https://learn.microsoft.com/en-us/cpp/windows/deployment-in-visual-cpp?view=msvc-170).

Sem certificado, os arquivos `dist\Telei-*-sem-assinatura.msix` e `dist\Telei-teste.appinstaller` são apenas resultados de validação. O endereço `example.invalid` não fornece atualizações. O ZIP continua utilizável independentemente da assinatura.

## Assinar e preparar atualizações

1. Atualize a versão de `constelacao/Cargo.toml` e seu arquivo de lock antes da compilação. A versão Cargo `X.Y.Z` vira `1.X.Y.Z` no pacote Windows. Por exemplo, `0.2.0` gera `1.0.2.0`. Cada publicação deve ter uma versão maior que a anterior.
2. Use um certificado de assinatura de código confiável nos PCs de destino, com chave privada acessível no repositório `Cert:\CurrentUser\My`. O script usa o assunto do certificado como `Publisher`. Mantenha o mesmo editor e a identidade `Telei.Constelacao` em todas as atualizações.
3. Defina os valores das variáveis do exemplo de acordo com seu provedor. `TELEI_BASE_URI` é a pasta HTTPS estável de distribuição, terminada em `/`. `TELEI_CERT_THUMBPRINT` é a impressão digital do certificado, com 40 dígitos hexadecimais. `TELEI_TIMESTAMP_URI` é a URL de um serviço de carimbo de tempo RFC 3161. O script verifica a assinatura com o SignTool antes de liberar os arquivos em `dist`.

```powershell
.\constelacao\instalador.ps1 -BaseUri $env:TELEI_BASE_URI -Certificado $env:TELEI_CERT_THUMBPRINT -CarimboUri $env:TELEI_TIMESTAMP_URI
```

4. Publique primeiro o **MSIX assinado e versionado** na pasta HTTPS e, quando ele estiver acessível, substitua **Telei.appinstaller** no mesmo endereço. Use os tipos de conteúdo `application/msix` e `application/appinstaller` e habilite requisições de intervalo de bytes. Não distribua o PFX ou sua senha.
5. Para vincular o canal de atualização, abra o arquivo **Telei.appinstaller** publicado. O [Instalador de Aplicativo do Windows](https://learn.microsoft.com/en-us/windows/msix/app-installer/how-to-create-appinstaller-file) valida a identidade do pacote. O descritor solicita a [verificação automática](https://learn.microsoft.com/en-us/windows/msix/app-installer/update-settings) a cada abertura e em segundo plano a cada oito horas. O ZIP e a instalação direta do MSIX não configuram esse canal.

## Automação de versões

O [fluxo Windows](../.github/workflows/windows.yml) roda no GitHub Actions sob demanda ou ao enviar uma tag `vX.Y.Z` correspondente à versão Cargo. Executa as suítes release com `--locked`, compila a Constelação e guarda ZIP, MSIX, descritor e `SHA256SUMS.txt` no artefato `Telei-Windows-x64`. Os testes que exigem captura interativa ficam fora do fluxo. A publicação em HTTPS é uma etapa separada.

Para assinar em CI, configure o ambiente `telei-release` com aprovação e acesso apenas por tags protegidas de versão. Use um executor hospedado e descartável. A etapa de assinatura só lê os segredos em tags com `TELEI_SIGN=true`. Se a assinatura estiver habilitada e algum valor faltar, a execução falha.

| Tipo | Nome | Valor |
| --- | --- | --- |
| Variável | `TELEI_SIGN` | `true` para ativar a assinatura nas tags |
| Variável | `TELEI_BASE_URI` | Pasta de publicação HTTPS |
| Variável | `TELEI_TIMESTAMP_URI` | Serviço RFC 3161 |
| Segredo | `TELEI_CERT_PFX` | PFX protegido por senha em Base64, com uma única identidade |
| Segredo | `TELEI_CERT_PASSWORD` | Senha do PFX |

Se o certificado só puder ser usado em hardware ou serviço remoto, assine com o provedor apropriado. Não exporte essa chave para o repositório.

## Aceite em PC sem ambiente de desenvolvimento

- [ ] Em uma conta de teste no Windows x64 sem Rust, Visual Studio ou SDK, abra o `Telei.appinstaller` publicado. Confira o editor e a versão oferecidos antes de instalar.
- [ ] Inicie pelo menu Iniciar, ajuste resolução, FPS, ganhos, volume e movimento reduzido. Feche, reabra e confira os ajustes. Confira também que a captura e o microfone começam desligados.
- [ ] Transmita uma janela de teste, aprove um espectador e encerre a sessão. Verifique a ausência de convites, mensagens e conteúdo da transmissão nos arquivos de diagnóstico.
- [ ] Publique uma segunda versão assinada e de número maior. Feche e reabra pelo menu Iniciar e confira a atualização com `Get-AppxPackage Telei.Constelacao | Select-Object Name, Version, Publisher`. Confira as preferências, a identidade social e as amizades, sem restaurar acessos remotos.
- [ ] Teste uma abertura sem rede e a recuperação após reconectar. Desinstale pelas Configurações do Windows e confirme que o comando acima não retorna o pacote. Use perfis descartáveis, pois a desinstalação pode remover dados do pacote.
- [ ] Registre versão do Windows, versões inicial e final do Telei, resultado de cada etapa e falhas observadas. Não inclua chaves, convites, mensagens ou mídia no relatório.
