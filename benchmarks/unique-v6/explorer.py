"""Build an offline QuarkFold benchmark dashboard from the verified summary CSV."""
import argparse
import csv
import json
import math
import re
from pathlib import Path

METHODS = {
    "qfold": ["QFold v6", "Balanced"],
    "qfold-old": ["QFold v6 · prior", "Balanced"],
    "7z": ["7-Zip", "Normal · LZMA2 5"],
    "7z-type": ["7-Zip sorted", "Normal · LZMA2 5"],
    "rar": ["RAR", "Normal · 3"],
    "zip": ["ZIP", "7-Zip · Deflate 5"],
    "zstd": ["TAR.Zstd", "Zstandard 3"],
    "gzip": ["TAR.Gzip", "Gzip 6"],
    "lz4": ["TAR.LZ4", "LZ4 1"],
    "snappy": ["TAR.Snappy", "QuarkFold · Balanced"],
    "brotli": ["TAR.Brotli", "Brotli 5"],
    "bzip2": ["TAR.Bzip2", "Bzip2 6"],
    "ppmd": ["7-Zip PPMd", "Sorted · PPMd 5"],
    "xz": ["TAR.XZ", "XZ 6"],
    "7z-ultra": ["7-Zip Ultra", "Sorted · LZMA2 9"],
    "rar-best": ["RAR Best", "Level 5"],
    "xz-extreme": ["TAR.XZ Extreme", "XZ 9e"],
}

LOGO = (Path(__file__).resolve().parents[2] / "assets/quarkfold.svg").read_text(encoding="utf-8")

HTML = r'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>QuarkFold · Balanced v6 benchmarks</title>
<style>
:root{color-scheme:light;--bg:#f3f6fb;--paper:#fff;--line:#d8e0ec;--ink:#10223e;--muted:#4e637e;--accent:#1358c8;--tint:#eaf2ff;--win:#006642;--mint:#d7fae9;--track:#e6ecf5;--bar:#7d9ed8;--soft:#f7f9fc}
:root.dark{color-scheme:dark;--bg:#101620;--paper:#192332;--line:#303e52;--ink:#ebf2ff;--muted:#abbdd5;--accent:#90c0ff;--tint:#223959;--win:#71f2b9;--mint:#103e34;--track:#344256;--bar:#638ac8;--soft:#151e2b}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--ink);font:14px/1.5 "Segoe UI",system-ui,sans-serif;font-variant-numeric:tabular-nums}
button,select{font:inherit;color:inherit;cursor:pointer;border-radius:8px;background:transparent;border:none}
button:focus-visible,select:focus-visible,input:focus-visible,summary:focus-visible,.scroll:focus-visible{outline:3px solid var(--accent);outline-offset:2px}
button:hover,select:hover{background:var(--tint)}select,#theme{background:var(--paper);border:1px solid var(--line);padding:7px 11px;height:38px}
header{background:var(--paper);border-bottom:1px solid var(--line)}header div,main{width:min(1360px,94vw);margin:auto}
header div,.line,.settings,.brand,.check{display:flex;align-items:center;gap:10px;flex-wrap:wrap}
header div{min-height:62px;justify-content:space-between}.brand{font-size:18px;letter-spacing:-.5px;font-weight:650}.brand svg{width:34px;height:34px}.brand small{font-size:13px;letter-spacing:0;font-weight:400;border-left:1px solid var(--line);padding-left:14px;margin-left:5px}
main{padding:24px 0 46px}h1{font-size:clamp(23px,3vw,30px);line-height:1.25;margin:0;letter-spacing:-.8px}p{margin:5px 0}small,.muted,p,summary+div{color:var(--muted)}.line{justify-content:space-between}.settings{gap:16px;align-items:flex-end}.settings label:not(.check){display:grid;gap:3px}.settings label{font-weight:550;font-size:13px}
#dataset{min-width:155px}.check{margin-bottom:8px;cursor:pointer;gap:6px}input{width:17px;height:17px;accent-color:var(--accent);margin:0}
[hidden]{display:none!important}
#cards{display:grid;grid-template-columns:repeat(4,1fr);gap:12px;margin:21px 0 16px}
#restore{padding:12px 16px;border-left:3px solid var(--accent);border-radius:5px;background:var(--tint);margin:0 0 16px;line-height:1.6}
#cards button{padding:14px 17px;text-align:left;background:var(--paper);border:1px solid var(--line);border-radius:13px;min-width:0}
#cards button:hover,#cards button[aria-pressed="true"]{border-color:var(--accent)}
#cards span,#cards b{display:block}#cards b{font-weight:650;font-size:clamp(17px,1.8vw,23px);letter-spacing:-.7px;margin:4px 0}
#cards small{font-size:13px;font-weight:550;letter-spacing:0}#cards .leader{color:var(--win);font-weight:600;font-size:13px}
.sheet{border:1px solid var(--line);border-radius:14px;overflow:hidden;background:var(--paper)}
.sheet>.line{padding:13px 18px;border-bottom:1px solid var(--line);font-size:13px}.scroll{overflow:auto;max-height:72vh;outline-offset:-3px!important}
table{width:100%;border-collapse:separate;border-spacing:0;white-space:nowrap;text-align:right}
th,td{padding:8px 14px;border-bottom:1px solid var(--line);vertical-align:middle}
th:first-child,td:first-child{text-align:left;position:sticky;left:0;background:var(--paper);z-index:1}
thead th,thead th:first-child{position:sticky;top:0;background:var(--soft);z-index:2;color:var(--muted);font-size:13px}
thead th:first-child{z-index:3}thead button{display:block;width:100%;text-align:inherit;padding:4px 0;font-weight:600}thead th[aria-sort]{color:var(--accent)}
tbody tr:last-child>*{border-bottom:0}tbody tr:hover>*{background:var(--soft)}
tbody th{font-weight:600}tbody tr.focus th{color:var(--accent);box-shadow:inset 3px 0 var(--accent)}
td small,th small{display:block;font-size:12px;font-weight:400}.winner{color:var(--win);background:var(--mint);border-radius:6px;padding:3px 6px;font-weight:650;display:inline-block}
.track{height:4px;overflow:hidden;background:var(--track);margin-top:6px;border-radius:2px}.track i{display:block;height:100%;background:var(--bar)}.track.win i{background:var(--win)}
.badge{color:var(--win);font-weight:600}.hint{font-size:13px;margin:13px 2px}
details{border-top:1px solid var(--line);margin-top:18px;padding:15px 0}summary{cursor:pointer;font-weight:600;color:var(--accent)}
.notes{display:grid;grid-template-columns:1fr 1fr;gap:6px 30px;margin-top:12px}.notes b{color:var(--ink)}
@media(max-width:1000px){#cards{grid-template-columns:repeat(2,1fr)}th,td{padding:7px 10px}}
@media(max-width:650px){main{padding-top:15px}.settings{gap:9px}.brand small{display:none}#cards{gap:8px;margin:13px 0}#cards button{padding:10px}#cards b{font-size:16px}.notes{grid-template-columns:1fr}.check{margin:3px 0}table{font-size:13px}td small,th small{font-size:11px}.sheet>.line{padding:10px}thead th{font-size:12px}}
@media print{.scroll{max-height:none;overflow:visible}button#theme,.hint,.check{display:none}th,td{padding:5px;font-size:10px}tr{break-inside:avoid}}
</style></head>
<body>
<header><div><span class="brand">@@LOGO@@ QuarkFold <small>Created by La2o</small></span><button id="theme" type="button">Change theme</button></div></header>
<main><div class="line"><div><h1>Balanced v6 benchmarks</h1><p id="meta" aria-live="polite"></p></div>
<div class="settings"><label id="trial">Run<select id="batch"><option value="main">All settings</option><option value="check">Six repeats</option></select></label><label>Dataset<select id="dataset"></select></label><label>CPU limit<select id="cpus"></select></label>
<label class="check"><input type="checkbox" id="strong" checked>Include stronger modes</label>
<label class="check"><input type="checkbox" id="prior">Compare prior QFold</label></div></div>
<section id="cards" aria-label="Best results for the visible methods"></section>
<p id="restore" aria-live="polite" hidden></p>
<section class="sheet" aria-label="Measurements"><div class="line"><span class="badge" id="verified"></span><span id="sort" class="muted" aria-live="polite"></span></div>
<div class="scroll" tabindex="0" role="region" aria-label="Measurements. Scroll horizontally for all columns."><table aria-label="Archive results. Use column headers to sort.">
<thead><tr id="heads"></tr></thead><tbody id="rows"></tbody></table></div></section>
<p class="hint">Green checks mark the best visible result in each category. Select any column to sort. Lower times and smaller archives are better. Higher rates are faster.</p>
<p class="hint">* Peak RSS is the median process peak. For TAR with external filters, GNU time reports a per-process peak, so memory across processes can be higher. TAR.Snappy runs in QuarkFold.</p>
<details open><summary>How to read these results</summary><div class="notes">
<p><b>Matched settings.</b> Development build @@CANDIDATE@@ uses QFold v6 Balanced. Its prior build is @@PRIOR@@. Balanced, 7-Zip Normal and RAR Normal target general use. Normal 7-Zip uses solid LZMA2 with type sorting off. The sorted variant turns it on. ZIP uses 7-Zip Deflate. PPMd is a separate solid 7-Zip method.</p>
<p id="strongNotes"><b>Stronger settings.</b> 7-Zip Ultra, RAR Best and XZ Extreme spend more effort on size. Use the stronger modes checkbox to exclude them. Presets and CPU use differ across tools. Only methods measured for this selection appear.</p>
<p><b>Full extraction.</b> Commands ran under Linux in WSL on a Ryzen 7 9800X3D with RAM-backed storage. The CPU limit is an affinity cap. 7-Zip 26.06 and the Linux RAR 7.30 CLI were used. Each restore was checked byte for byte outside the timer.</p>
<p><b>Timing.</b> One warmup per method is excluded. Timed pairs reverse the order. Medians include CLI startup. Each rate uses input MiB divided by median wall seconds. The main one-CPU tests shared the host with other datasets. The six repeats compare both builds with TAR.Snappy, one dataset at a time. The eight-CPU tests ran one dataset at a time. Small differences can reflect run-to-run variation.</p>
<p><b>Space saved per second.</b> For each run, subtract the archive size from the input size in MiB and divide by creation seconds. The table reports the median. Negative results mean the archive grew.</p>
<p><b>Archive size.</b> Size is the measured median. A byte range appears when sizes varied. Bars show the percentage of input size saved, with no bar when an archive grows. The main datasets use distinct files. Single-file tests of Mozilla and Webster reuse members of Silesia. Results describe this workload and machine.</p>
</div></details>
<noscript>This offline report needs JavaScript to select datasets and sort results.</noscript></main>
<script>
'use strict';
const main=@@DATA@@, check=@@CHECK@@, names=@@METHODS@@, restores=@@RESTORES@@;
let data=main;
const $=id=>document.getElementById(id), fmt=(n,d=2)=>n.toLocaleString('en-US',{minimumFractionDigits:d,maximumFractionDigits:d});
const signed=n=>n<0?'−'+fmt(-n):fmt(n);
const unit=n=>n>=1048576?fmt(n/1048576)+' MiB':fmt(n/1024)+' KiB';
const bytes=n=>fmt(n,Number.isInteger(n)?0:1);
const labels={mixed:'Mixed files',backup:'Backup',silesia:'Silesia',source:'Source and markup',calgary:'Calgary subset',canterbury:'Canterbury',photos:'Photos',tables:'CSV tables',documents:'PDFs',binaries:'Binaries',mozilla:'Mozilla (Silesia)',webster:'Webster (Silesia)',holdout:'Held-out data'};
const stronger=['7z-ultra','rar-best','xz-extreme'];
const dataset=$('dataset'),cpu=$('cpus'),prior=$('prior'),strong=$('strong');
const cols=[['method','Method'],['archive_bytes','Archive size'],['packed_pct','Space saved'],['create_mib_s','Create'],['extract_mib_s','Extract'],['median_saved_mib_s','Saved / s'],['create_kib','Create peak'],['extract_kib','Extract peak']];
const cards=[['archive_bytes','Smallest archive'],['create_mib_s','Fastest creation'],['extract_mib_s','Fastest extraction'],['median_saved_mib_s','Most saved / s']];
let key='create_mib_s',asc=false;
function theme(dark){
 document.documentElement.classList.toggle('dark',dark);
 $('theme').textContent=dark?'☀  Light mode':'☾  Dark mode';
}
theme(matchMedia('(prefers-color-scheme:dark)').matches);
$('theme').onclick=()=>theme(!document.documentElement.classList.contains('dark'));
function options(el,values,selected,label){
 el.replaceChildren(...values.map(v=>new Option(label(v),String(v))));
 if(values.includes(selected))el.value=String(selected);
 el.disabled=values.length===1;
}
function order(k,force){
 asc=key===k&&!force?!asc:!k.endsWith('_mib_s')&&k!=='packed_pct';
 key=k;render();
}
function value(row,k){
 return k==='method'?names[row.method][0]:k==='packed_pct'?100-row[k]:row[k];
}
function rate(n){return signed(n)+' <small>MiB/s</small>'}
for(const [k,label] of cols){
 const th=document.createElement('th'),btn=document.createElement('button');
 th.scope='col';th.id='col-'+k;
 btn.onclick=()=>order(k,false);th.append(btn);$('heads').append(th);
}
for(const [k,title] of cards){
 const btn=document.createElement('button');btn.id='card-'+k;btn.onclick=()=>order(k,true);$('cards').append(btn);
}
function render(){
 const all=data.filter(r=>r.dataset===dataset.value&&r.cpus===+cpu.value);
 const fixed=restores.filter(r=>r.dataset===dataset.value&&r.cpus===+cpu.value);
 const a=fixed.find(r=>r.method==='qfold-old'), b=fixed.find(r=>r.method==='qfold');
 $('restore').hidden=!(a&&b);
 if(a&&b){
  const change=100*(a.restore_ms/b.restore_ms-1);
  $('restore').textContent='Separate restore test · '+b.runs+' timed runs each  |  '+names['qfold-old'][0]+' '+fmt(a.restore_ms)+' ms → '+names.qfold[0]+' '+fmt(b.restore_ms)+' ms  |  Throughput '+(change>0?'+':'')+signed(change)+'%';
 }
 prior.disabled=!all.some(r=>r.method==='qfold-old');strong.disabled=!all.some(r=>stronger.includes(r.method));
 const visible=all.filter(r=>(prior.checked||r.method!=='qfold-old')&&(strong.checked||!stronger.includes(r.method)));
 if(!visible.length){$('rows').replaceChildren();$('meta').textContent='No results for these filters';$('verified').textContent='';$('sort').textContent='';$('cards').hidden=true;$('cards').style.display='none';return}
 $('cards').hidden=false;$('cards').style.display='';
 const base=visible[0],runs=[...new Set(visible.map(r=>r.runs))].sort((a,b)=>a-b);
 $('meta').textContent=fmt(base.files,0)+(base.files===1?' file':' files')+'  ·  '+unit(base.input_bytes)+' input  ·  '+runs.join(' or ')+' timed runs per method';
 $('verified').textContent='✓  '+visible.length+' methods shown · all restores verified';
 for(const [k,title] of cols){
  const th=$('col-'+k),active=key===k;
  if(active)th.setAttribute('aria-sort',asc?'ascending':'descending');else th.removeAttribute('aria-sort');
  th.firstChild.textContent=title+(active?(asc?' ↑':' ↓'):' ↕');
  th.firstChild.setAttribute('aria-label','Sort by '+title);
 }
 $('sort').textContent='Sorted by '+cols.find(([k])=>k===key)[1]+' · '+(asc?'ascending':'descending');
 const best={};
 for(const [k,title] of cards){
  const low=k==='archive_bytes',v=(low?Math.min:Math.max)(...visible.map(r=>r[k]));
  best[k]=v;
  const titleList=visible.filter(r=>r[k]===v).map(r=>names[r.method][0]).join(' / ');
  const btn=$('card-'+k);btn.setAttribute('aria-pressed',String(k===key&&asc===low));
  btn.innerHTML='<span class="muted">'+title+'</span><b>'+(low?unit(v):rate(v))+'</b><span class="leader">✓ '+titleList+'</span>';
 }

 visible.sort((a,b)=>{
  const l=value(a,key),r=value(b,key);
  return (asc?1:-1)*(typeof l==='string'?l.localeCompare(r):l-r);
 });
 $('rows').innerHTML=visible.map(r=>{
  const [name,info]=names[r.method],star=name.startsWith('TAR.')&&r.method!=='snappy'?'*':'';
  const win=(k,text)=>r[k]===best[k]?'<span class="winner" title="Best visible result">✓ '+text+'</span>':text;
  const range=r.min_bytes===r.max_bytes?bytes(r.archive_bytes):bytes(r.min_bytes)+'–'+bytes(r.max_bytes);
  const clock=phase=>'<td>'+win(phase+'_mib_s',signed(r[phase+'_mib_s'])+' MiB/s')+'<small>'+fmt(r[phase+'_ms'])+' ms</small></td>';
  const peak=phase=>'<td title="Highest recorded peak '+fmt(r['max_'+phase+'_kib']/1024)+' MiB">'+fmt(r[phase+'_kib']/1024)+' MiB'+star+'</td>';
  return '<tr class="'+(r.method==='qfold'?'focus':'')+'"><th scope="row">'+name+'<small>'+info+'</small></th>'+
   '<td>'+win('archive_bytes',unit(r.archive_bytes))+'<small>'+range+' B</small></td>'+
   '<td>'+signed(100-r.packed_pct)+'%<div class="track '+(r.archive_bytes===best.archive_bytes?'win':'')+'"><i style="width:'+Math.max(0,100-r.packed_pct)+'%"></i></div></td>'+
   clock('create')+clock('extract')+'<td>'+win('median_saved_mib_s',signed(r.median_saved_mib_s)+' MiB/s')+'</td>'+peak('create')+peak('extract')+'</tr>';
 }).join('');
 document.querySelector('.scroll').scrollTop=0;
}
function switchSet(){
 const limits=[...new Set(data.filter(r=>r.dataset===dataset.value).map(r=>r.cpus))].sort((a,b)=>a-b);
 const wanted=+cpu.value||8;
 options(cpu,limits,limits.includes(wanted)?wanted:limits.at(-1),n=>n+(n===1?' CPU':' CPUs'));render();
}
$('trial').hidden=check.length===0;
function loadBatch(){
 const repeat=$('batch').value==='check';
 data=repeat?check:main;
 const values=[...new Set(data.map(r=>r.dataset))].sort();
 options(dataset,values,dataset.value||(restores.length?'backup':'mixed'),n=>Object.hasOwn(labels,n)?labels[n]:n);
 prior.checked=repeat;
 switchSet();
}
$('batch').onchange=loadBatch;
$('strongNotes').hidden=strong.parentElement.hidden=![...main,...check].some(r=>stronger.includes(r.method));
dataset.onchange=switchSet;cpu.onchange=prior.onchange=strong.onchange=render;loadBatch();
</script>
</body></html>
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("summary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--repeats", type=Path)
    parser.add_argument("--restores", type=Path, help="Optional fixed-archive restore medians")
    parser.add_argument("--candidate", default="282a419", help="candidate commit ID")
    parser.add_argument("--prior", default="f19dd20", help="prior commit ID")
    args = parser.parse_args()
    if not all(re.fullmatch(r"[0-9a-f]{7,40}", v) for v in (args.candidate, args.prior)):
        parser.error("provide hexadecimal commit IDs")
    if args.output.resolve() in {p.resolve() for p in (args.summary, args.repeats, args.restores) if p}:
        parser.error("choose a separate output path")
    page = HTML.replace("@@LOGO@@", LOGO).replace("@@METHODS@@", json.dumps(METHODS))
    page = page.replace("@@CANDIDATE@@", args.candidate).replace("@@PRIOR@@", args.prior)
    for key, path in (("@@DATA@@", args.summary), ("@@CHECK@@", args.repeats),
                      ("@@RESTORES@@", args.restores)):
        rows = read_rows(path, parser) if path else []
        if key == "@@RESTORES@@" and any(
            row["method"] not in ("qfold", "qfold-old") or row.get("restore_ms", 0) <= 0 or
            row.get("runs", 0) <= 0 for row in rows
        ):
            parser.error("invalid fixed-archive restore summary")
        page = page.replace(key, json.dumps(rows, allow_nan=False).replace("<", "\\u003c"))
    args.output.write_text(page, encoding="utf-8")


def read_rows(path, parser):
    seen = set()
    with path.open(encoding="utf-8-sig", newline="") as stream:
        rows = list(csv.DictReader(stream))
    if not rows:
        parser.error("empty summary")
    for row in rows:
        if row["method"] not in METHODS or row["verified"] != "yes" or not re.fullmatch("[a-zA-Z0-9_-]+",row["dataset"]):
            parser.error("unexpected method, dataset or verification flag")
        for field in row.keys() - {"method", "dataset", "verified"}:
            row[field] = float(row[field])
            if not math.isfinite(row[field]):
                parser.error("invalid metric")
        group = (row["dataset"], row["cpus"], row["method"])
        if group in seen:
            parser.error(f"duplicate {group}")
        seen.add(group)
    return rows


if __name__ == "__main__":
    main()
