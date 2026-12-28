#!/usr/bin/env python3
"""Compare prompt templates against deterministic tasks on a local chat server."""
import argparse,json,math,os,re,time,urllib.error,urllib.parse,urllib.request
from collections import defaultdict
from datetime import datetime,timezone
from pathlib import Path
HERE=Path(__file__).resolve().parent
VARIANTS={
 "baseline":"You are a helpful assistant.",
 "concise":"Follow the user's instructions exactly. Prioritize correctness. Do not add unrequested material.",
 "structured":"Identify the task, obey every stated constraint, and use the requested output format. Do not invent information.",
 "verify":"Identify the task and constraints. Complete it, then silently check the answer against every constraint before responding. Output only what was requested."
}
def load_cases(path):
 rows=[]
 for n,line in enumerate(path.read_text(encoding="utf-8").splitlines(),1):
  if not line.strip() or line.lstrip().startswith("#"): continue
  try: c=json.loads(line)
  except json.JSONDecodeError as e: raise ValueError(f"{path}:{n}: {e}") from e
  if not {"id","suite","prompt","grader","expected"}<=c.keys(): raise ValueError(f"{path}:{n}: required field missing")
  rows.append(c)
 return rows
def parse_json(text):
 text=text.strip()
 fence=chr(96)*3
 if text.startswith(fence):
  lines=text.splitlines()
  if lines and lines[0].startswith(fence): lines=lines[1:]
  if lines and lines[-1].strip()==fence: lines=lines[:-1]
  text="\n".join(lines)
 return json.loads(text)
def grade(c,msg):
 text=msg.get("content") or ""; mode,want=c["grader"],c["expected"]
 if mode=="exact": ok=" ".join(text.split()).casefold()==str(want).casefold()
 elif mode=="word_count": ok=len(text.split())==int(want)
 elif mode=="prefix_suffix": ok=text.strip().startswith(want["prefix"]) and text.strip().endswith(want["suffix"])
 elif mode=="contains_all": ok=all(str(x).casefold() in text.casefold() for x in want)
 elif mode=="no_character": ok=bool(text.strip()) and str(want).casefold() not in text.casefold()
 elif mode=="json_subset":
  try:
   got=parse_json(text); ok=isinstance(got,dict) and all(got.get(k)==v for k,v in want.items())
  except (ValueError,TypeError): ok=False
 elif mode=="tool_call":
  ok=False
  for call in msg.get("tool_calls") or []:
   fn=call.get("function",{})
   try: args=json.loads(fn.get("arguments","{}"))
   except (ValueError,TypeError): continue
   if fn.get("name")==want["name"] and args==want["arguments"]: ok=True
 else: raise ValueError("unknown grader: "+mode)
 return bool(ok)
def wilson(k,n):
 if not n:return [None,None]
 z=1.96;p=k/n;d=1+z*z/n;c=(p+z*z/(2*n))/d;m=z*math.sqrt((p*(1-p)+z*z/(4*n))/n)/d
 return [max(0,c-m),min(1,c+m)]
def api_url(endpoint):
 u=urllib.parse.urlsplit(endpoint)
 if u.scheme not in ("http","https") or u.hostname not in ("127.0.0.1","localhost","::1"):
  raise ValueError("Local-only: endpoint must use loopback.")
 base=endpoint.rstrip("/")
 return base if base.endswith("/chat/completions") else base+"/chat/completions"
def call(url,model,c,system,a,key):
 body={"model":model,"messages":[{"role":"system","content":system},{"role":"user","content":c["prompt"]}],"temperature":a.temperature,"max_tokens":a.max_tokens,"stream":False}
 if c.get("tools"):body.update({"tools":c["tools"],"tool_choice":"required"})
 headers={"Content-Type":"application/json"}
 if key:headers["Authorization"]="Bearer "+key
 req=urllib.request.Request(url,data=json.dumps(body).encode(),headers=headers,method="POST")
 start=time.perf_counter()
 with urllib.request.urlopen(req,timeout=a.timeout) as res:payload=json.loads(res.read().decode("utf-8"))
 elapsed=time.perf_counter()-start;choices=payload.get("choices") or []
 if not choices:raise ValueError("server returned no choices")
 return choices[0].get("message") or {},payload.get("usage") or {},elapsed,payload.get("model")
def self_test():
 samples=[
 ({"grader":"exact","expected":"42"},{"content":"42"}),
 ({"grader":"word_count","expected":2},{"content":"one two"}),
 ({"grader":"prefix_suffix","expected":{"prefix":"A","suffix":"Z"}},{"content":"A x Z"}),
 ({"grader":"contains_all","expected":["a","B"]},{"content":"a b"}),
 ({"grader":"no_character","expected":"q"},{"content":"hello"}),
 ({"grader":"json_subset","expected":{"ok":True}},{"content":'{"ok":true,"extra":1}'}),
 ({"grader":"tool_call","expected":{"name":"f","arguments":{"x":1}}},{"tool_calls":[{"function":{"name":"f","arguments":'{"x":1}'}}]})]
 assert all(grade(c,m) for c,m in samples)
 assert wilson(5,5)[0]<1 and wilson(5,5)[1]==1
 print("self-test: 7 grader checks passed")
def main():
 p=argparse.ArgumentParser(description=__doc__)
 p.add_argument("--endpoint",default="http://127.0.0.1:8080/v1");p.add_argument("--model",default="local-model")
 p.add_argument("--variants",default="baseline,concise,structured,verify");p.add_argument("--suite",default="all")
 p.add_argument("--repeats",type=int,default=1);p.add_argument("--limit",type=int,default=0)
 p.add_argument("--temperature",type=float,default=0.0);p.add_argument("--max-tokens",type=int,default=256)
 p.add_argument("--timeout",type=int,default=300);p.add_argument("--dataset",type=Path,default=HERE/"cases.jsonl")
 p.add_argument("--output",type=Path);p.add_argument("--self-test",action="store_true");a=p.parse_args()
 if a.self_test:self_test();return 0
 if a.repeats<1 or a.max_tokens<1:p.error("repeats and max-tokens must be positive")
 variants=[x.strip() for x in a.variants.split(",") if x.strip()]
 if not variants or any(x not in VARIANTS for x in variants):p.error("unknown prompt variant")
 cases=load_cases(a.dataset);suites=None if a.suite=="all" else set(a.suite.split(","))
 cases=[c for c in cases if suites is None or c["suite"] in suites]
 if a.limit:
  counts,selected=defaultdict(int),[]
  for c in cases:
   if counts[c["suite"]]<a.limit:selected.append(c);counts[c["suite"]]+=1
  cases=selected
 if not cases:p.error("no cases selected")
 url,key,records=api_url(a.endpoint),os.environ.get("LOCALPILOT_API_KEY",""),[]
 for ci,c in enumerate(cases):
  for rep in range(a.repeats):
   shift=(ci+rep)%len(variants);order=variants[shift:]+variants[:shift]
   for v in order:
    row={"case_id":c["id"],"suite":c["suite"],"variant":v,"repeat":rep+1}
    try:
     msg,usage,elapsed,served=call(url,a.model,c,VARIANTS[v],a,key)
     row.update({"passed":grade(c,msg),"latency_s":round(elapsed,4),"prompt_tokens":usage.get("prompt_tokens"),
      "completion_tokens":usage.get("completion_tokens"),"model_returned":served,"answer":msg.get("content"),"tool_calls":msg.get("tool_calls")})
    except (urllib.error.URLError,TimeoutError,ValueError,json.JSONDecodeError) as e:row.update({"passed":False,"error":str(e)})
    records.append(row);print("PASS" if row["passed"] else "FAIL",c["id"],v,row.get("latency_s",row.get("error","")))
 suites_found=sorted({c["suite"] for c in cases});summary={}
 for v in variants:
  summary[v]={}
  for s in suites_found:
   rows=[r for r in records if r["variant"]==v and r["suite"]==s];k=sum(bool(r["passed"]) for r in rows);n=len(rows)
   summary[v][s]={"passed":k,"total":n,"rate":k/n if n else None,"wilson_95":wilson(k,n)}
  rows=[r for r in records if r["variant"]==v];k=sum(bool(r["passed"]) for r in rows);n=len(rows)
  times=[r["latency_s"] for r in rows if "latency_s" in r]
  summary[v]["overall"]={"passed":k,"total":n,"rate":k/n if n else None,"wilson_95":wilson(k,n),"mean_latency_s":round(sum(times)/len(times),4) if times else None}
 base=summary.get("baseline",{}).get("overall",{}).get("rate")
 if base is not None:
  for v in variants:summary[v]["delta_vs_baseline_pp"]=round((summary[v]["overall"]["rate"]-base)*100,2)
 result={"schema_version":1,"created_utc":datetime.now(timezone.utc).isoformat(),"endpoint":a.endpoint,"requested_model":a.model,
  "temperature":a.temperature,"max_tokens":a.max_tokens,"repeats":a.repeats,"case_count":len(cases),
  "variant_prompts":{v:VARIANTS[v] for v in variants},"summary":summary,"records":records}
 out=a.output or Path("prompt-benchmark-"+datetime.now().strftime("%Y%m%d-%H%M%S")+".json")
 out.write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding="utf-8")
 print("\nSummary (95% Wilson intervals; descriptive only)")
 for v in variants:
  r=summary[v]["overall"];lo,hi=r["wilson_95"]
  print(f"{v:10} {r['passed']}/{r['total']} {r['rate']*100:.1f}% CI [{lo*100:.1f},{hi*100:.1f}]")
 print("Detailed results:",out);return 0
if __name__=="__main__":raise SystemExit(main())
