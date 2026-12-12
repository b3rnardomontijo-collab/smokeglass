const icons=[
'M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z',
'M9 18V5l12-2v13M9 18a3 3 0 1 1-3-3h3M21 16a3 3 0 1 1-3-3h3',
'M6 5h12q4 0 4 4v6q0 4-4 4H6q-4 0-4-4V9q0-4 4-4 M10 9l5 3-5 3z',
'M3 9h18v11H3z M3 9L2 5l18-3 1 4z M7 4l3 4m3-5 3 4',
'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0 M16 8l-2 6-6 2 2-6z',
'M9 6a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0z M5 11a7 7 0 0 0 14 0M12 18v4',
'M3 16v-4a9 9 0 0 1 18 0v4M3 13h4v7H5q-2 0-2-2zM21 13h-4v7h2q2 0 2-2z',
'M4 5h16v12H9l-5 4zM9 11h.2m5.6 0h.2',
'M3 10V4h6M15 4h6v6M3 14v6h6M15 20h6v-6M9 12h6',
'M5 3h14v18H5zM9 7h6m-6 5h6m-6 5h3',
'M4 5h16v12H4zM8 21h8m-4-4v4',
'M3 9h4l5-4v14l-5-4H3zM16 8q4 4 0 8M19 5q7 7 0 14',
'M6 5v14M18 5L8 12l10 7z','M8 5v14M16 5v14','M18 5v14M6 5l10 7-10 7z','M7 4l13 8-13 8z','M3 12h18M12 3v18','M5 12l5 5 9-10','M3 3l18 18M5 11a7 7 0 0 0 11 6M12 18v4M10 4q5-3 5 3v3']
export const icon=n=>'<svg aria-hidden="true" viewBox="0 0 24 24" fill="'+(n>=12&&n<=15?'currentColor':'none')+'" stroke="currentColor" stroke-width="'+(n===13?4:1.7)+'" stroke-linejoin="round" stroke-linecap="round"><path d="'+icons[n]+'"/></svg>'
icons.push('M4 6h16M4 12h16M4 18h16M8 4v4M16 10v4M10 16v4','M6 9l6 6 6-6','M6 18L18 6M6 6l12 12','M3 9h4l5-4v14l-5-4H3zM16 10l5 5M21 10l-5 5','M3 21l1-5L17 3l4 4L8 20zM14 6l4 4','M6 18L18 6M8 6h10v10','M12 20V4M5 11l7-7 7 7','M12 4v16M5 13l7 7 7-7');

icons.push(
  'M3 6h7l2 2h9v12H3z M3 11h18',
  'M12 6a8 8 0 1 1 0 16 8 8 0 0 1 0-16M10 2h4m-2 0v4m0 8 3-4',
  'M3 6h13v12H3z M16 10l5-3v10l-5-3z',
  'M4 4h16v16H4z M16 8h.1 M4 17l6-6 5 5 2-2 3 3',
  'M12 5a7 7 0 1 1 0 14 7 7 0 1 1 0-14 M12 10a2 2 0 1 1 0 4 2 2 0 1 1 0-4',
  'M3 6l18 12M3 18 21 6M6 6a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0M6 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0',
  'M4 10v4m4-8v12m4-15v18m4-14v10m4-7v4',
  'M4 9Q5 5 9 7h6q4-2 5 2l2 8q0 4-6-1H8q-6 5-6 1z M6 11h4m-2-2v4M15 12h.1M18 10h.1',
  'M12 5a7 7 0 1 1 0 14 7 7 0 1 1 0-14M2 12h6m8 0h6M12 2v6m0 8v6',
  'M12 2l8 3v6q0 7-8 11-8-4-8-11V5zM8 11l3 3 5-6',
  'M6 4h12v5q0 6-6 6T6 9zM6 6H2q0 6 5 6m11-6h4q0 6-5 6m-5 3v5m-4 1h8',
  'M5 14a7 7 0 1 1 14 0M4 20a10 10 0 1 1 16 0zM12 16l4-6'
);
export const glyphSets = [
  [0,4,5,6,7,8,9,10,11,27,28],
  [29,30,31,32,33,23,3,5,8],
  [1,2,3,6,11,12,13,14,15,22,33],
  [39,40,41,42,34,35,36,37,38,7,10,8],
  Array.from("ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
  Array.from({length:24},(_,i)=>"F"+(i+1))
];
export const glyphNames = ["Grade","Música","Vídeo","Cinema","Sites","Microfone","Fone","Conversa","Captura","Notas","Tela","Volume","Anterior","Pausa","Próxima","Reproduzir","Mais","Confirmar","Sem voz","Ajustes","Expandir","Fechar","Sem som","Desenhar","Abrir","Subir","Descer","Pasta","Timer","Câmera","Imagem","Gravar","Cortar","Áudio","Controle","Mira","Escudo","Troféu","Velocímetro","Minecraft","Forza Horizon 6","Fortnite","Roblox"];

icons.push(
 'M12 2 22 7v10l-10 5-10-5V7z M2 7l10 5 10-5M12 12v10 M2 11l4 2v-2l3 1.5v3L12 17m0-2 3-1.5v-2l3-1.5v3l4-2',
 'M2 6h15l-3 3H5zm4 6h6l-2 2H8zm15-2c-5 1-8 6-7 9 1 3 7 2 7-2 0-3-4-4-7-1',
 'M6 3l14-1-1 5-8 1v3l6-1-1 5-5 1v5l-6 1z',
 'M6 2l16 4-4 16L2 18z M10 9l5 1-1 5-5-1z'
);
