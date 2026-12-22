// Versão para conferir o layout e os favoritos sem executar o servidor.
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
const project=path.join(path.dirname(fileURLToPath(import.meta.url)),'..');
const read=s=>fs.readFileSync(path.join(project,'web',s),'utf8');
const scripts=['icons','glass','connection','sites','player','panel'].map(s=>read(s+'.js').replace(/^import .*$/gm,'').replace(/^export /gm,'')).join('\n;\n');
const html=read('index.html').replace(/ *<link .*?>/g,'').replace(/<script .*?><\/script>/,'<style>'+read('style.css')+'</style>');
const head=html.replace('</body>',()=>'<script type="module">'+scripts.replace(/^if \("serviceWorker".*$/m,'')+'\n</script></body>');
const page=head.replace('$("#pair").hidden = !!token;', '$("#pair").hidden = true;')
.replaceAll('Conectar PC','Modo local').replace('Digite o código temporário exibido no PC e aprove a conexão no Windows.', 'Para controlar o PC, abra o endereço exibido pelo SmokeGlass.exe. Os favoritos deste arquivo ficam neste navegador.');
fs.writeFileSync(path.join(project,'Painel-local.html'),page);
