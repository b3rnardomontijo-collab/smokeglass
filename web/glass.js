// Refração do modelo Smoke Glass. O fundo e as bordas ficam estáticos entre trocas de tela.
const canvas=document.querySelector('canvas'),ctx=canvas.getContext('2d',{alpha:false})
function glow(v){return Math.exp(-v*v)}
let w,h,bg,out
function build(width,height){
 w=width; h=height
canvas.width=w;canvas.height=h
bg=ctx.createImageData(w,h); out=ctx.createImageData(w,h)
for(let x=0;x<w;x++){
 let u=x/w,a=.6+.175*Math.sin(5.8*u+.7)-.33*u,b=.84+.23*Math.sin(5.1*u-2.7)-.37*u,c=.25+.28*Math.sin(4*u+1.8)
 for(let y=0;y<h;y++){
 let v=y/h,i=4*(y*w+x),f=glow((v-a)/.15),r=glow((v-a)/.018),t=glow((v-b)/.065),g=glow((v-c)/.26),p=glow((u-.88)/.34)*glow((v-.26)/.34),z=glow((v-a+.065)/.045),l=glow((v-b-.035)/.009)
 const grey=11+f*44+r*19+t*34+g*17+p*16+z*10+l*10
 bg.data.set([grey,grey+2,grey+4,255],i)
 }}
}
let last=''
export function glass(){
 const main=canvas.getBoundingClientRect()
 if(!main.width||!main.height)return
 const tag=String(document.body.classList.contains('nowPlaying'))+document.body.dataset.tab+'-'+main.width+'-'+main.height
 if(tag===last)return
 last=tag
 const scale=Math.min(1,1024/Math.max(main.width,main.height))
 const width=Math.round(main.width*scale),height=Math.round(main.height*scale)
 if(w!==width||h!==height)build(width,height)
 const k=w/main.width,ky=h/main.height
 out.data.set(bg.data)
 for(const el of document.querySelectorAll('.pane,.keys button,nav .active')){
 let rect=el.getBoundingClientRect(); if(!rect.width)continue
 let X=(rect.left-main.left)*k,Y=(rect.top-main.top)*ky,A=rect.width*k/2,B=rect.height*ky/2,R=Math.min(A,B,parseFloat(getComputedStyle(el).borderTopLeftRadius)*k),key=el.tagName==='BUTTON'
 for(let y=Math.ceil(Y);y<Math.min(h,Y+2*B);y++)for(let x=Math.ceil(X);x<Math.min(w,X+2*A);x++){
 let dx=x-X-A,dy=y-Y-B,q=Math.abs(dx)-A+R,s=Math.abs(dy)-B+R,m=Math.max(0,q),n=Math.max(0,s),len=Math.sqrt(m*m+n*n),d=R-len-Math.min(0,Math.max(q,s))
 if(d<0)continue
 let nx=Math.sign(dx)*(len?m/len:+(q>s)),ny=Math.sign(dy)*(len?n/len:+(s>=q)),edge=glow(d/5),shine=glow((d-2)/1.9)*(.47+.45*Math.sin(6*nx+4*ny)),i=(y*w+x)*4
 for(let j=0;j<3;j++){
 let shift=edge*12,px=Math.max(0,Math.min(w-1,Math.round(x-nx*shift))),py=Math.max(0,Math.min(h-1,Math.round(y-ny*shift)))
 out.data[i+j]=bg.data[4*(py*w+px)+j]*(.21+edge*.24)+(key?24:9)+shine*21+edge*4
 }
 }}
 ctx.putImageData(out,0,0)
}
function reflect(e){let b=e.target.closest('button');if(!b)return;let r=b.getBoundingClientRect();b.style.setProperty('--x',e.clientX-r.left+'px');b.style.setProperty('--y',e.clientY-r.top+'px')}
document.addEventListener('pointerdown',reflect);document.addEventListener('pointermove',e=>{if(e.buttons)reflect(e)})
new ResizeObserver(glass).observe(canvas);
