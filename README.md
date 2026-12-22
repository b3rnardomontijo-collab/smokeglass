<p align="center">
  <img src="docs/images/cover.svg" width="100%" alt="SmokeGlass Liquid Glass: dock móvel com seis atalhos, volume, player compacto e touchpad remoto." />
</p>

<p align="center">
  <a href="https://github.com/b3rnardomontijo-collab/smokeglass/releases/download/v0.7.2-beta/SmokeGlass-v7.2-Windows.zip"><img src="https://img.shields.io/badge/Baixar_para_Windows_x64-0.7.2_beta-9FE6D1?style=for-the-badge&labelColor=173634" alt="Baixar Smoke Glass v0.7.2 beta para Windows x64" /></a>
</p>

<p align="center">
  <a href="https://github.com/b3rnardomontijo-collab/smokeglass/actions/workflows/windows.yml"><img alt="Compilação e testes no Windows" src="https://github.com/b3rnardomontijo-collab/smokeglass/actions/workflows/windows.yml/badge.svg?branch=main" /></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-2021-263333?logo=rust&logoColor=white" alt="Rust 2021" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/Licen%C3%A7a-MIT-263333" alt="Licença MIT" /></a>
</p>

<p align="center">
  <a href="#instalar">Instalação</a> · <a href="#personalizar">Temas</a> · <a href="#editor">Editor</a> · <a href="#guia">Guia técnico</a> · <a href="https://github.com/b3rnardomontijo-collab/smokeglass/releases">Versões</a>
</p>

# Smoke Glass

Silencie o microfone, grave uma partida ou pule uma música sem sair do jogo. O Smoke Glass transforma seu Android ou iPad em um painel de atalhos para Windows. O áudio continua no fone conectado ao PC.

O serviço em Rust roda na bandeja do Windows. O painel abre no navegador do dispositivo pela rede local. Você pode editar as teclas em qualquer uma das telas.

<a id="instalar"></a>
**[Novidades da v7](releases/v0.7.2-beta.md)** · Spotify Connect, player ampliado, playlists e seleção de aplicativos.

## Comece pelo PC

1. **[Baixe o ZIP para Windows x64](https://github.com/b3rnardomontijo-collab/smokeglass/releases/download/v0.7.2-beta/SmokeGlass-v7.2-Windows.zip)** e extraia a pasta inteira. Abra `SmokeGlass.exe`. Você só precisa do Rust se quiser compilar o projeto.
2. **Conecte os aparelhos à mesma rede privada.** Leia o primeiro QR para obter o certificado local. Compare a impressão SHA-256 completa com a exibida no PC antes de instalar. Se ela não coincidir, pare.
3. **Leia o segundo QR** no Chrome do Android ou no Safari do iPad. Adicione o painel à tela inicial, abra pelo ícone e toque em **Conectar PC**.
4. **Digite o código e confirme no Windows.** Para testar, ajuste o volume pelo celular.

> [!NOTE]
> Esta é uma beta pública. O executável ainda não tem assinatura digital. O [arquivo de verificação SHA-256](https://github.com/b3rnardomontijo-collab/smokeglass/releases/download/v0.7.2-beta/SHA256SUMS.txt) permite conferir o ZIP. A integração com Spotifast e a segunda tela ainda precisam de validação em aparelhos físicos.

<a id="personalizar"></a>
## Um painel para cada aplicativo

Vincule um perfil ao jogo e outro ao editor de vídeo. Quando a janela em foco mudar, o painel pode trocar as seis teclas automaticamente. Use uma tecla como pasta para chegar a outro conjunto de ações.

<p align="center">
  <img src="docs/images/themes.png" width="88%" alt="O mesmo painel de celular em três temas. Mocha em tons de lilás, Papel em creme e Terminal em verde sobre preto." />
</p>

Em **Ajustes → Aparência**, escolha entre 14 temas, carregue uma foto e regule o escurecimento do fundo. Em **Editar teclas**, importe ícones PNG, JPEG ou WebP.

### Ferramentas móveis

A aba **Ferramentas** inclui touchpad remoto com clique esquerdo/direito, ajuste de brilho em monitores compatíveis, envio de texto do clipboard do celular ao campo em foco no PC e histórico local de oito textos. A assinatura pode ser desenhada no celular e salva como PNG. Em **Ajustes → Computadores salvos**, informe o IPv4 privado de outro SmokeGlass para abrir o painel desse PC; cada host precisa ter seu certificado confiável e ser pareado separadamente.

<sub>Capturas da interface da v5 com dados de demonstração. A faixa, a capa do álbum e o estado da conexão são ilustrativos.</sub>

<a id="editor"></a>
## Da tecla ao comando

Para criar uma tecla de gravação, defina um atalho no OBS. No Smoke Glass, abra **Minhas ações**, dê o nome **Gravar no OBS** e informe a mesma combinação. Salve e associe a ação a uma tecla em **Editar painel**.

![Editor do Windows com a ação Gravar no OBS configurada para Ctrl + Shift + R](docs/images/panel.png)

| Para fazer isso | Use |
| --- | --- |
| Abrir um aplicativo e depois executar um atalho | Uma sequência de passos com uma pausa entre eles |
| Alternar entre dois comandos | **Alternar no próximo toque** |
| Controlar a música no PC | Os controles de mídia do Windows ou a integração opcional com Spotify Premium |
| Assistir no tablet | YouTube, favoritos e links HTTPS. Alguns sites exigem uma aba externa |
| Estender a área de trabalho | **Monitor extra** com o [spacedesk](https://www.spacedesk.net/) instalado separadamente |

<a id="guia"></a>
## Ações e aplicativos

No PC abra **Editar painel**. No Android ou iPad use **Editar teclas**. Procure um dos 131 modelos pelo nome ou use a sugestão do ícone. Confira o aplicativo selecionado e salve. Para pedidos enviados pelo celular ou tablet, revise e aprove os passos no Windows.

Para Minecraft, Forza Horizon 6, Fortnite e Roblox, selecione o atalho do jogo. Se só aparecer o launcher, crie um atalho do jogo na área de trabalho e atualize a lista. Para outros programas, use **Abrir aplicativo**. Para enviar um atalho a uma janela aberta, use **Enviar para**. Se houver várias janelas do mesmo executável, confira o foco antes de enviar texto.

## Guia técnico

<details>
<summary><strong>Monitor extra opcional</strong></summary>

1. Instale o [spacedesk DRIVER e o Viewer](https://www.spacedesk.net/) respectivamente no Windows e no aparelho. Verifique os termos de uso. Ative senha e criptografia no driver. O pareamento do painel não protege o Viewer.
2. Abra Monitor extra na configuração do PC. Após instalar, clique em Encerrar monitor para parar o serviço e mudar sua inicialização para manual. Os dois botões alteram essa configuração global do spacedesk e pedem autorização do Windows.
3. Clique em Iniciar monitor e conecte o Viewer ao IP do PC. Use Win + P e escolha Estender. Ajuste a posição em Configurações de tela.
4. Desconecte e clique em Encerrar monitor. Fechar a aba mantém a sessão ativa. Ao escolher Sair na bandeja, confirme o pedido do Windows para parar o serviço iniciado pelo Smoke Glass. Se já estava ativo antes, se o aplicativo for encerrado à força ou se você recusar a permissão, confira o serviço no painel do spacedesk. O driver continua instalado. Para reverter, restaure a inicialização anterior em services.msc ou desinstale o spacedesk. Confira o modo manual após atualizar o driver.

</details>

<details>
<summary><strong>O que mudou na v5</strong></summary>

O painel móvel recebe a revisão do layout pela conexão existente. O editor do PC ainda consulta o estado a cada três segundos. O serviço mantém o layout em memória. Reinicie o aplicativo se alterar layout.json manualmente. O limite total é de aproximadamente 3,5 MB, incluindo cópias dos ícones nas teclas. A consulta do Spotifast CLI tem tempo limite de dois segundos e reaproveita respostas por até 2,5 segundos.

</details>

<details>
<summary><strong>Aparência</strong></summary>

Em Ajustes, escolha um dos 14 temas, use um fundo pronto ou carregue uma foto e ajuste a sombra. Nord, Catppuccin Mocha e Latte e Material inspiraram quatro paletas. Em Editar teclas, importe PNG, JPEG ou WebP. A coleção aceita até 32 imagens. Fotos e ícones são redimensionados no navegador e sincronizados com o PC.

</details>

<details>
<summary><strong>Código e distribuição</strong></summary>

Para compilar no Windows, use Rust estável, ferramentas de C++ do Visual Studio e Node 22. Execute node --test tests/panel.mjs, node tests/browser.mjs (Edge ou Chromium definido em BROWSER_EXE), cargo test e cargo build --release --locked. O fluxo em .github/workflows também gera o executável. Distribua apenas o binário e a documentação, sem certificados, configurações ou dados pessoais.

</details>

<details>
<summary><strong>Editor nos dois aparelhos</strong></summary>

Feche o aplicativo antigo pela bandeja. Extraia a versão nova e inicie SmokeGlass.exe. Abra primeiro o painel do iPad com o PC ligado. Feche e reabra o painel para atualizar o cache. Aguarde a indicação de sincronização nos ajustes antes de começar no PC.

No computador use Editar painel na página de configuração. Clique direto numa tecla para editar sem executar. Use os ajustes para perfis, tema e microfone. No iPad continue usando Editar teclas. A sincronização inclui perfis, ícones, tema, transparência, favoritos e endereço do OnlyFlix. Aguarde alguns segundos antes de fechar. Os ajustes ficam em layout.json na pasta de dados do PC. Se editar o mesmo conjunto de dados nos dois aparelhos em paralelo, escolha qual versão manter. Durante vídeos e edições abertas a atualização pode esperar até sair da tela.

Para criar uma ação no iPad, use Ajustes → Criar ação no dispositivo. Informe um passo por linha. No PC abra a configuração pela bandeja, revise o pedido e salve a ação. Depois atribua a ação à tecla desejada. Credenciais Spotify, fonte de música, autorização de ações e inicialização do Windows ficam no computador.

</details>

<details>
<summary><strong>Primeira vez no PC</strong></summary>

1. Extraia o ZIP em uma pasta nova. O executável não requer Rust instalado.
2. Abra **SmokeGlass.exe** sem privilégios de administrador. Se o Windows solicitar acesso de rede, limite-o ao perfil privado da sua casa. Não abra portas no roteador. PC e iPad precisam se comunicar na mesma rede doméstica. O aplicativo requer um IPv4 privado ativo; perfis privados e autenticados por domínio têm prioridade, com fallback para outro adaptador ativo que tenha IPv4 privado.
3. A página de configuração abre no PC. Se fechar, use o ícone do Smoke Glass perto do relógio. Marque a inicialização automática apenas se quiser e deixe o executável no mesmo lugar.
4. Após configurar, feche a aba do PC. O serviço continua na bandeja. Spotify para Windows precisa ficar aberto para tocar no fone.

**Painel-local.html** permite testar o visual, os perfis, os favoritos e os links sem compilar. É uma página separada. Não controla o PC, não migra dados para o painel pareado e não substitui a instalação pelo Safari.

</details>

<details>
<summary><strong>Pareamento</strong></summary>

- O primeiro QR oferece somente o certificado público por HTTP na porta 8764. Antes de instalar, compare toda a impressão digital SHA-256 nos detalhes do certificado com a exibida na tela do PC. Se não conseguir confirmar, cancele. Outra opção é transferir diretamente o arquivo SmokeGlass.cer da pasta de dados do PC por um meio confiável. Não compartilhe os demais arquivos da pasta de dados.
- Em Ajustes do iPad, abra o perfil baixado. Só depois da conferência instale a raiz Smoke Glass e ative a confiança para ela em Geral → Sobre → Ajustes de Confiança de Certificado. Isto concede confiança de sistema à raiz. O programa descarta a chave de assinatura após emitir o certificado do painel. [Orientação da Apple](https://support.apple.com/pt-br/102390).
- O segundo QR abre o endereço HTTPS do painel na porta 8765. Se aparecer um erro de confiança, não avance. Confira o certificado, o IP e o relógio dos dispositivos.
- No Safari, use Compartilhar → Adicionar à Tela de Início. Abra pelo ícone. Toque em **Conectar PC**, digite os seis dígitos e confirme na página do Windows em até 40 segundos. O código vale por cinco minutos ou cinco tentativas. Gere outro se precisar. Recuse qualquer pedido inesperado.
- Um pareamento substitui o anterior. O menu da bandeja permite pausar e revogar. A reconexão busca o estado atualizado e não reenvia comandos antigos. Se houver desconexão durante uma ação, confira o resultado no PC.
- Para evitar troca de endereço, use uma reserva DHCP para o PC no roteador. Em caso de múltiplas interfaces, grave apenas o IPv4 desejado em ip.txt na pasta de dados e reinicie. Se mudar o IP ou vencer o certificado de 180 dias, remova a raiz antiga e repita a instalação. Outro IP é uma origem diferente, sem os favoritos antigos.
- O cache do aplicativo permite reabrir a interface sem o PC depois de uma carga segura completa. Se o iPad apagar esse cache, conecte o PC novamente. Vídeos e sites ainda precisam de internet.

</details>

<details>
<summary><strong>Jogo e música</strong></summary>

O microfone usa inicialmente a entrada padrão de comunicações. Em Ajustes escolha a entrada que o jogo e o Discord realmente usam. Silenciar uma entrada não silencia outras. Fone controla o mudo da saída multimídia padrão, e a barra ajusta o volume geral. Selecione o fone como saída no Windows. Discord, Notas e Área de trabalho mudam o foco. Captura usa Windows + Print Screen. Alguns jogos e aplicativos elevados podem ignorar teclas virtuais.

**Atualização para quem já usa.** Feche a versão anterior pelo menu da bandeja. Se usa início automático, desmarque-o antes de mover o programa. Extraia esta versão em uma pasta separada. Abra o novo executável. Feche todas as janelas antigas do painel no iPad, abra com o PC ligado, espere a atualização e feche e abra novamente. Com o mesmo endereço e perfil do Windows o pareamento deve ser mantido.

**Minhas ações no PC.** Abra a página pelo ícone na bandeja. Escolha um modelo ou dê nome a uma nova ação. Combine atalhos como ctrl+shift+f9, texto, teclas multimídia, pausas, abertura de aplicativos, arquivos, sites ou configurações, fechamento normal por nome de executável e webhook HTTPS GET. Use apenas destinos confiáveis. Cada ação pode ter uma segunda sequência para alternar. Limites de 100 ações, 20 passos por sequência e 8 segundos de pausas somadas. O estado da alternância reinicia com o serviço. Use uma etapa Enter depois do texto para enviá-lo. OBS e outros aplicativos precisam ter os mesmos atalhos configurados. O texto e as teclas vão para a janela ativa. Os passos ficam em shortcuts.json no PC em texto simples. Não armazene senhas.

**No iPad.** Em Editar teclas, escolha uma posição e atribua a ação criada no PC. Crie outros perfis nos ajustes, vincule o nome de um executável para ativação automática ou use um perfil como pasta. Há temporizadores locais, quatro temas, símbolos, letras e teclas F1 a F24. A biblioteca online usa Iconify para buscar Lucide e Simple Icons. Somente a consulta ao catálogo e as imagens solicitadas usam o serviço. A imagem escolhida é salva no navegador. Também é possível importar PNG, JPEG ou WebP. Consulte https://lucide.dev/license e https://simpleicons.org para licenças e marcas.

**Spotifast.** Inicie uma música no PC. Em Fonte de música na página do Windows, atualize a lista e escolha Automático, a sessão desejada ou Spotifast CLI. Clique em Salvar fonte. O modo CLI usa a instalação por usuário em Programs\Spotifast\spotifast.exe e consulta a música por meio do comando now-playing --raw. Pode consumir mais recursos que a sessão nativa.

**Spotify básico.** Abra o Spotify no Windows e inicie uma faixa. O painel usa a sessão de mídia identificada do Spotify. Se o aplicativo não expuser a sessão ou o recurso, os respectivos controles ficam indisponíveis.

**Spotify Premium.** Para acessar o modo avançado, configure um app pessoal no [Spotify for Developers](https://developer.spotify.com/dashboard) com Web API e retorno exato `http://127.0.0.1:8789/callback`. No PC abra Spotify Premium e informe o Client ID, nunca o segredo. Autorize no navegador. No painel abra Spotify → Escolher saída e confirme o dispositivo. Para usar a Alexa, vincule a mesma conta no app Alexa e peça para tocar Spotify antes de atualizar a lista. O serviço pede uma nova confirmação após reiniciar. Em Minhas playlists, abra uma lista e toque em uma faixa para continuar na sequência da playlist. Toque na capa ou no miniplayer para ampliar. O acesso às faixas e aos controles depende da API e do dispositivo. Para desconectar, revogue o app na conta Spotify, encerre o serviço e remova spotify.dpapi da pasta de dados.

**YouTube, OnlyFlix e Sites.** Use links HTTPS. Na aba OnlyFlix, salve o endereço do site que você utiliza. O programa não adivinha o domínio. Para assistir no painel, cole o link na aba correspondente. Se o provedor bloquear a incorporação ou exigir login, abra o catálogo ou link direto no iPad. O miniplayer só fica disponível dentro do painel. Não há retransmissão de vídeo pelo PC.

</details>

<details>
<summary><strong>Verificação e desempenho</strong></summary>

- Os testes de interface usam Node.js 22.12 ou mais recente e o comando `node --test tests/panel.mjs`. Para recriar a página independente use `node scripts/standalone.mjs`.
- Com Rust, rode `cargo test` e `cargo build --release --locked --bin SmokeGlass`. Para recompilar no Windows, também é possível usar Compilar.cmd. A pasta .github contém uma opção manual de compilação para Windows no GitHub Actions, caso este projeto seja usado na raiz de um repositório. Nenhum envio é automático.
- Confira a seleção de microfone, a troca de música, o retorno do bloqueio, a revogação com o painel aberto e a reconexão. Teste primeiro fora do jogo e depois em Fortnite e Assetto Corsa, sem partidas competitivas.
- Para medir, com o executável aberto, execute os comandos abaixo no PowerShell da pasta. Cada amostra leva cinco minutos. Comece sem o iPad, conecte-o antes da segunda e use os comandos durante a terceira. Resultados em medicoes. O último comando compara duas capturas externas do PresentMon da mesma cena e duração, filtradas para uma única cadeia de apresentação e com a coluna MsBetweenPresents.

```powershell
.\scripts\measure.ps1 -Scenario SemIPad
.\scripts\measure.ps1 -Scenario ComIPad
.\scripts\measure.ps1 -Scenario Atalhos
.\scripts\measure.ps1 -WithoutService .\sem.csv -WithService .\com.csv
```

As metas de 20 MB de memória privada e 0,5% de CPU em repouso ainda não foram medidas. A compilação consome mais recursos que o serviço.

</details>

<details>
<summary><strong>Remoção</strong></summary>

Desmarque Iniciar com o Windows, revogue o iPad e escolha Sair na bandeja. No iPad apague o app e remova o perfil Smoke Glass em Ajustes → Geral → VPN e Gerenciamento de Dispositivo. Revogue o acesso do Spotify. Se não precisar das configurações, remova a pasta do aplicativo e os dados em `%LOCALAPPDATA%\SmokeGlass`. O ambiente de compilação privado fica em `%LOCALAPPDATA%\SmokeGlassBuild` e pode ser removido separadamente. O serviço não precisa dele para rodar.

</details>

## Contribua

[Relate um problema](https://github.com/b3rnardomontijo-collab/smokeglass/issues/new) com a versão do Windows, o aparelho, o navegador e os passos para reproduzir a falha. Oculte códigos de pareamento, QR codes, endereços locais e credenciais das capturas.

[Licença MIT](LICENSE) · [Notas da versão](releases/v0.7.2-beta.md)
