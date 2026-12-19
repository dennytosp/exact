function controlNumber(value,step,min,max){
const trim=s=>s?.replace(/^\p{space}+|\p{space}+$/gu,'');
const number=(s,f)=>/^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i.test(s)&&Number.isFinite(+s)?+s:f;
const lo=number(trim(min),0),hi=Math.max(lo,number(trim(max),100)),clamped=Math.min(hi,Math.max(lo,Number(value)));
step=trim(step);if(step?.toLowerCase()==='any')return clamped;
const size=number(step)>0?+step:1;
let snapped=lo+Math.floor((clamped-lo)/size+0.5)*size;
if(snapped-hi>2**-50*Math.max(-lo,hi))snapped-=size;
const tidy=Math.round(Math.abs(snapped)*1e9)/1e9*Math.sign(snapped);
return Math.min(hi,Math.max(lo,tidy));
}
