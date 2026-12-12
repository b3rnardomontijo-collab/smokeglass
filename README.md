# Smoke Glass v5 • Windows x64, Android e iPad

Controle o Windows pelo celular ou tablet. Personalize atalhos, execute macros e controle a música com o áudio no PC.

**[Baixar a versão beta para Windows x64](https://github.com/b3rnardomontijo-collab/smokeglass/releases/tag/v0.5.0-beta)** · [Notas da versão](releases/v0.5.0-beta.md)

Escolha **SmokeGlass-v5-Windows.zip** na seção Assets. Não é preciso instalar Rust para usar o aplicativo.

Extraia o ZIP e abra SmokeGlass.exe. O programa procura o IPv4 da rede privada a cada início. Se o IP mudar, reinicie. Quando aparecer o aviso de novo certificado, remova a raiz antiga do Smoke Glass no dispositivo, confira a nova impressão e repita a instalação e o pareamento. Nenhum endereço pessoal vem no pacote.

No Android, use o Chrome. Confira a impressão do certificado no PC antes de instalar a CA local em Segurança. Se necessário, transfira SmokeGlass.cer por USB. Abra o segundo QR, adicione à tela inicial e faça o pareamento. Remova a CA nas configurações de segurança ao desinstalar.

## Monitor extra opcional

1. Instale o [spacedesk DRIVER e o Viewer](https://www.spacedesk.net/) respectivamente no Windows e no aparelho. Verifique os termos de uso. Ative senha e criptografia no driver. O pareamento do painel não protege o Viewer.
2. Abra Monitor extra na configuração do PC. Após instalar, clique em Encerrar monitor para parar o serviço e mudar sua inicialização para manual. Os dois botões alteram essa configuração global do spacedesk e pedem autorização do Windows.
3. Clique em Iniciar monitor e conecte o Viewer ao IP do PC. Use Win + P e escolha Estender. Ajuste a posição em Configurações de tela.
4. Desconecte e clique em Encerrar monitor. Fechar a aba mantém a sessão ativa. Ao escolher Sair na bandeja, confirme o pedido do Windows para parar o serviço iniciado pelo Smoke Glass. Se já estava ativo antes, se o aplicativo for encerrado à força ou se você recusar a permissão, confira o serviço no painel do spacedesk. O driver continua instalado. Para reverter, restaure a inicialização anterior em services.msc ou desinstale o spacedesk. Confira o modo manual após atualizar o driver.

## O que mudou na v5

O painel móvel recebe a revisão do layout pela conexão existente. O editor do PC ainda consulta o estado a cada três segundos. O serviço mantém o layout em memória. Reinicie o aplicativo se alterar layout.json manualmente. O limite total é de aproximadamente 3,5 MB, incluindo cópias dos ícones nas teclas. A consulta do Spotifast CLI tem tempo limite de dois segundos e reaproveita respostas por até 2,5 segundos.

## Aparência

Em Ajustes, escolha um dos 14 temas, use um fundo pronto ou carregue uma foto e ajuste a sombra. Nord, Catppuccin Mocha e Latte e Material inspiraram quatro paletas. Em Editar teclas, importe PNG, JPEG ou WebP. A coleção aceita até 32 imagens. Fotos e ícones são redimensionados no navegador e sincronizados com o PC.

## Código e distribuição

Para compilar no Windows, use Rust estável, ferramentas de C++ do Visual Studio e Node 22. Execute node --test tests/panel.mjs, node tests/browser.mjs (Edge ou Chromium definido em BROWSER_EXE), cargo test e cargo build --release --locked. O fluxo em .github/workflows também gera o executável. Distribua apenas o binário e a documentação, sem certificados, configurações ou dados pessoais.

## Editor nos dois aparelhos

Feche o aplicativo antigo pela bandeja. Extraia a versão nova e inicie SmokeGlass.exe. Abra primeiro o painel do iPad com o PC ligado. Feche e reabra o painel para atualizar o cache. Aguarde a indicação de sincronização nos ajustes antes de começar no PC.

No computador use Editar painel na página de configuração. Clique direto numa tecla para editar sem executar. Use os ajustes para perfis, tema e microfone. No iPad continue usando Editar teclas. A sincronização inclui perfis, ícones, tema, transparência, favoritos e endereço do OnlyFlix. Aguarde alguns segundos antes de fechar. Os ajustes ficam em layout.json na pasta de dados do PC. Se editar o mesmo conjunto de dados nos dois aparelhos em paralelo, escolha qual versão manter. Durante vídeos e edições abertas a atualização pode esperar até sair da tela.

Para criar uma ação no iPad, use Ajustes → Criar ação no dispositivo. Informe um passo por linha. No PC abra a configuração pela bandeja, revise o pedido e salve a ação. Depois atribua a ação à tecla desejada. Credenciais Spotify, fonte de música, autorização de ações e inicialização do Windows ficam no computador.

## Primeira vez no PC

1. Extraia o ZIP em uma pasta nova. O executável não requer Rust instalado.
2. Abra **SmokeGlass.exe** sem privilégios de administrador. Se o Windows solicitar acesso de rede, limite-o ao perfil privado da sua casa. Não abra portas no roteador. PC e iPad precisam se comunicar na mesma rede doméstica. O aplicativo requer IPv4 privado e uma rede classificada como privada pelo Windows.
3. A página de configuração abre no PC. Se fechar, use o ícone do Smoke Glass perto do relógio. Marque a inicialização automática apenas se quiser e deixe o executável no mesmo lugar.
4. Após configurar, feche a aba do PC. O serviço continua na bandeja. Spotify para Windows precisa ficar aberto para tocar no fone.

**Painel-local.html** permite testar o visual, os perfis, os favoritos e os links sem compilar. É uma página separada. Não controla o PC, não migra dados para o painel pareado e não substitui a instalação pelo Safari.

## Pareamento

- O primeiro QR oferece somente o certificado público por HTTP na porta 8764. Antes de instalar, compare toda a impressão digital SHA-256 nos detalhes do certificado com a exibida na tela do PC. Se não conseguir confirmar, cancele. Outra opção é transferir diretamente o arquivo SmokeGlass.cer da pasta de dados do PC por um meio confiável. Não compartilhe os demais arquivos da pasta de dados.
- Em Ajustes do iPad, abra o perfil baixado. Só depois da conferência instale a raiz Smoke Glass e ative a confiança para ela em Geral → Sobre → Ajustes de Confiança de Certificado. Isto concede confiança de sistema à raiz. O programa descarta a chave de assinatura após emitir o certificado do painel. [Orientação da Apple](https://support.apple.com/pt-br/102390).
- O segundo QR abre o endereço HTTPS do painel na porta 8765. Se aparecer um erro de confiança, não avance. Confira o certificado, o IP e o relógio dos dispositivos.
- No Safari, use Compartilhar → Adicionar à Tela de Início. Abra pelo ícone. Toque em **Conectar PC**, digite os seis dígitos e confirme na página do Windows em até 40 segundos. O código vale por cinco minutos ou cinco tentativas. Gere outro se precisar. Recuse qualquer pedido inesperado.
- Um pareamento substitui o anterior. O menu da bandeja permite pausar e revogar. A reconexão busca o estado atualizado e não reenvia comandos antigos. Se houver desconexão durante uma ação, confira o resultado no PC.
- Para evitar troca de endereço, use uma reserva DHCP para o PC no roteador. Em caso de múltiplas interfaces, grave apenas o IPv4 desejado em ip.txt na pasta de dados e reinicie. Se mudar o IP ou vencer o certificado de 180 dias, remova a raiz antiga e repita a instalação. Outro IP é uma origem diferente, sem os favoritos antigos.
- O cache do aplicativo permite reabrir a interface sem o PC depois de uma carga segura completa. Se o iPad apagar esse cache, conecte o PC novamente. Vídeos e sites ainda precisam de internet.

## Jogo e música

O microfone usa inicialmente a entrada padrão de comunicações. Em Ajustes escolha a entrada que o jogo e o Discord realmente usam. Silenciar uma entrada não silencia outras. Fone controla o mudo da saída multimídia padrão, e a barra ajusta o volume geral. Selecione o fone como saída no Windows. Discord, Notas e Área de trabalho mudam o foco. Captura usa Windows + Print Screen. Alguns jogos e aplicativos elevados podem ignorar teclas virtuais.

**Atualização para quem já usa.** Feche a versão anterior pelo menu da bandeja. Se usa início automático, desmarque-o antes de mover o programa. Extraia esta versão em uma pasta separada. Abra o novo executável. Feche todas as janelas antigas do painel no iPad, abra com o PC ligado, espere a atualização e feche e abra novamente. Com o mesmo endereço e perfil do Windows o pareamento deve ser mantido.

**Minhas ações no PC.** Abra a página pelo ícone na bandeja. Escolha um modelo ou dê nome a uma nova ação. Combine atalhos como ctrl+shift+f9, texto, teclas multimídia, pausas, abertura de aplicativos, arquivos, sites ou configurações, fechamento normal por nome de executável e webhook HTTPS GET. Use apenas destinos confiáveis. Cada ação pode ter uma segunda sequência para alternar. Limites de 100 ações, 20 passos por sequência e 8 segundos de pausas somadas. O estado da alternância reinicia com o serviço. Use uma etapa Enter depois do texto para enviá-lo. OBS e outros aplicativos precisam ter os mesmos atalhos configurados. O texto e as teclas vão para a janela ativa. Os passos ficam em shortcuts.json no PC em texto simples. Não armazene senhas.

**No iPad.** Em Editar teclas, escolha uma posição e atribua a ação criada no PC. Crie outros perfis nos ajustes, vincule o nome de um executável para ativação automática ou use um perfil como pasta. Há temporizadores locais, quatro temas, símbolos, letras e teclas F1 a F24. A biblioteca online usa Iconify para buscar Lucide e Simple Icons. Somente a consulta ao catálogo e as imagens solicitadas usam o serviço. A imagem escolhida é salva no navegador. Também é possível importar PNG, JPEG ou WebP. Consulte https://lucide.dev/license e https://simpleicons.org para licenças e marcas.

**Spotifast.** Inicie uma música no PC. Em Fonte de música na página do Windows, atualize a lista e escolha Automático, a sessão desejada ou Spotifast CLI. Clique em Salvar fonte. O modo CLI usa a instalação por usuário em Programs\Spotifast\spotifast.exe e consulta a música por meio do comando now-playing --raw. Pode consumir mais recursos que a sessão nativa.

**Spotify básico.** Abra o Spotify no Windows e inicie uma faixa. O painel usa a sessão de mídia identificada do Spotify. Se o aplicativo não expuser a sessão ou o recurso, os respectivos controles ficam indisponíveis.

**Spotify Premium.** Para acessar o modo avançado, configure um app pessoal no [Spotify for Developers](https://developer.spotify.com/dashboard) com Web API e retorno exato `http://127.0.0.1:8789/callback`. No PC abra Conectar Spotify e informe o Client ID, nunca o segredo. Autorize no navegador. No iPad abra Spotify → Escolher computador e confirme o dispositivo correto. O serviço pede uma nova confirmação após reiniciar. A busca mostra até 10 faixas e a lista até 50 playlists. Acesso depende das permissões e dos controles do dispositivo. Para desconectar, revogue o app na conta Spotify, encerre o serviço e remova spotify.dpapi da pasta de dados.

**YouTube, OnlyFlix e Sites.** Use links HTTPS. Na aba OnlyFlix, salve o endereço do site que você utiliza. O programa não adivinha o domínio. Para assistir no painel, cole o link na aba correspondente. Se o provedor bloquear a incorporação ou exigir login, abra o catálogo ou link direto no iPad. O miniplayer só fica disponível dentro do painel. Não há retransmissão de vídeo pelo PC.

## Verificação e desempenho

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

## Remoção

Desmarque Iniciar com o Windows, revogue o iPad e escolha Sair na bandeja. No iPad apague o app e remova o perfil Smoke Glass em Ajustes → Geral → VPN e Gerenciamento de Dispositivo. Revogue o acesso do Spotify. Se não precisar das configurações, remova a pasta do aplicativo e os dados em `%LOCALAPPDATA%\SmokeGlass`. O ambiente de compilação privado fica em `%LOCALAPPDATA%\SmokeGlassBuild` e pode ser removido separadamente. O serviço não precisa dele para rodar.


