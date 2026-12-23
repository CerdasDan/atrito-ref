# Atrito Ref

Boards de referência do Atrito Studio. Junte imagens e notas num canvas infinito,
organize em boards dentro de boards e ache tudo depois pela biblioteca, por tag ou por cor.
Portátil: não precisa instalar.

## Baixar

Na página [Releases](../../releases/latest), em **Assets**:
- **Windows**: o `.zip`. Descompacte onde quiser (Área de Trabalho, Documentos ou pendrive)
  e abra o `Atrito-Ref.exe`. Não coloque em "Arquivos de Programas".
- **Linux**: o `Atrito-Ref.AppImage`. Marque como executável e abra.

Tudo o que o app guarda fica na pasta `dados`, ao lado do programa. Copiou a pasta,
levou tudo. Quando houver versão nova, o app avisa e se atualiza com um clique.

## O que tem

- **Canvas**: arraste imagens do computador ou do navegador, ou cole com Ctrl+V.
  Mover, escalar, girar, recortar, espelhar e ver em cinza.
- **Texto**: notas que crescem com o texto, com títulos e subtítulos dentro (Ctrl+1, Ctrl+2),
  e títulos soltos no board (simples ou em faixa preta). Fonte à escolha, entre as do Atrito
  e as instaladas no computador.
- **Marcador livre**: caneta (P) e marca-texto (M), com cor e espessura. O traço feito em cima
  de uma imagem fica preso a ela e se move, escala, gira e espelha junto. Fora das imagens,
  vira um traço solto que dá para mover, escalar e apagar.
  Organizar compacto, em linha ou em coluna, e deixar com a mesma altura ou largura.
- **Tela de boards**: o app abre numa tela para escolher um board ou criar um novo, com os
  recentes e a busca. A nova aba (+) também abre nela.
- **Boards dentro de boards**: crie boards no canvas, arraste itens para cima deles
  para guardar lá dentro, navegue pela trilha no topo ou pela árvore. Abas para vários
  boards abertos.
- **Vídeo, música e documentos**: arraste ou adicione pelo menu. O card de vídeo é feito para
  estudar referência de animação: quadro a quadro (, e .), trecho A-B em repetição, velocidade
  de 0,1× a 2×, régua de quadros e contagem do trecho em 1s, 2s e 3s, com os quadros por segundo
  medidos sozinhos. Música com forma de onda e A-B. PDF folheável, com opção de espalhar as
  páginas no board. Texto, Markdown e roteiro (.fountain) aparecem no card; Word, planilhas e
  outros abrem no programa do computador. Pelo menu, vídeo e música ficam vinculados (sem copiar).
- **Biblioteca**: cada imagem fica guardada uma vez só e pode aparecer em vários boards.
  Tags, busca, paleta de cores de cada imagem (de 3 a 16 cores, com HEX e RGB) e busca por cor.
  **Conta-gotas** (E): clique em qualquer ponto de uma imagem ou vídeo para copiar a cor exata,
  que fica salva na imagem. Mostra onde cada imagem é usada.
- **Embutir ou vincular**: a imagem pode ficar dentro da biblioteca ou apontar para o
  arquivo no seu computador, e dá para trocar a qualquer hora.
- **Referência por cima**: janela sempre por cima das outras e opacidade de verdade (dá para
  ver o programa de trás). **Atravessar** (Ctrl+Shift+L, funciona de qualquer programa): os
  cliques passam para o programa de trás, para traçar por cima de uma referência. Esconder
  as barras (Tab), ver tudo espelhado ou em cinza.
- **Compartilhar**: empacotar um board (com os boards de dentro e as imagens) num arquivo
  `.atritoref`, abrir pacotes e exportar o board como PNG.

Os atalhos estão no menu ☰ › Atalhos de teclado.

## Créditos e licenças

- Fontes: Boldonse, Aleo e Courier Prime, sob a SIL Open Font License 1.1 (`src/fonts`).
- fontdb, sob a licença MIT, para listar as fontes do computador.
- JSZip, sob a licença MIT (`src/vendor`).
- PDF.js, sob a licença Apache 2.0 (`src/vendor/pdfjs`).
- O logo e o símbolo pertencem ao Atrito e não estão sob nenhuma licença aberta (`src/img/LEIA-ME.txt`).
- Feito com [Tauri](https://tauri.app).
