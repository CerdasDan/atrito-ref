# CLAUDE.md - Regras do Atrito Ref

App de boards de referência do Atrito Studio (parte do Atrito Suite), no lugar do
PureRef e do Milanote. Estas regras valem para assistentes de IA que trabalham aqui.

## Como trabalhar
- Primeiro conversar e decidir com o dono; só alterar e enviar depois do ok.
- Depois da primeira versão, toda mudança vai em uma branch separada, nunca direto na `main`.
- Uma função por vez. Só entra na `main` depois que o dono testar e aprovar.
- Quando um build do GitHub falhar, analisar o erro por conta própria. Não ficar
  acompanhando build em andamento: o dono avisa quando terminar.
- Para lançar uma versão: subir o número em `package.json`, `src-tauri/Cargo.toml`
  e `src-tauri/tauri.conf.json`, e enviar a etiqueta `vX.Y.Z`. O GitHub monta tudo.

## O que foi decidido
- Feito do zero, sem código de outros apps de referência.
- Portátil, sem instalador: `.zip` com o `.exe` no Windows e `.AppImage` no Linux.
- Tudo fica na pasta `dados/` ao lado do programa (no Linux, ao lado do AppImage):
  `biblioteca.json`, `boards/*.json`, `config.json`, `biblioteca/imagens`,
  `biblioteca/mini` e `navegador/` (dados do navegador interno). Não mudar esses
  nomes: quem já usa perderia os boards.
- Atualização própria: o app lê `versao.json` da última versão no GitHub, baixa o
  `Atrito-Ref.exe` ou `Atrito-Ref.AppImage` e troca o próprio arquivo
  (comando `aplicar_atualizacao` em `src-tauri/src/lib.rs`). Não usa o updater do Tauri.
- Sem integração com os outros apps do Suite.
- Plano: 0.1 canvas, boards dentro de boards, abas, biblioteca, tags e cor.
  0.2 extensão do Chrome sem conta, que manda a imagem para o app aberto no mesmo
  computador. 0.3 card de vídeo e GIF para animação (quadro a quadro, A-B, velocidade,
  régua de quadros).

## Estrutura
- Tudo do app está em `src/index.html` (um arquivo só), com fontes, logos e JSZip
  em `src/fonts`, `src/img` e `src/vendor`.
- Fora do app (sem `window.__TAURI__`), os arquivos ficam na memória: serve só para testar.
- Cada imagem existe uma vez na biblioteca (identificada pelo conteúdo) e os boards
  só apontam para ela. Imagem vinculada guarda o caminho em `vinc`.

## Visual
- Segue o Atrito Studio: temas Atrito Cinza e Atrito Grafite.
- Relevos dos anos 90, cantos retos, barras de título listradas.
- O amarelo #EDFF00 aparece só em detalhes, sempre sobre preto.
- Boldonse nos títulos, Aleo nos textos.
- Logo e símbolo: não alterar o desenho; as versões negativas só trocam preto por branco.

## O que não fazer
- Não gerar imagens para o dono: o app é uma ferramenta.
- Não colocar no repositório boards, imagens de referência, senhas ou chaves (ele é público).
