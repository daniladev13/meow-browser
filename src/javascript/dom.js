// Evaluated once per document. Only JSON crosses the renderer boundary.
(input => {
  const logs = [], ids = new WeakMap();
  let serial = 0, activeButtons = new Map();
  // Time comes from Rust's monotonic clock. A timer never owns a native thread.
  let now = 0, timerSerial = 0;
  const timers = new Map();
  const addTimer = (fn, delay, repeat, args, animation = false) => {
    if(typeof fn !== "function") throw TypeError("Expected a timer callback");
    if(timers.size >= 64) throw RangeError("Timer limit (64)");
    const n = Number(delay);
    const ms = Math.max(16, Math.min(2147483647, Number.isFinite(n) ? Math.trunc(n) : 0));
    const id = ++timerSerial;
    timers.set(id, {fn, ms, due: now + ms, repeat, args, animation});
    return id;
  };
  const clearTimer = id => { timers.delete(Number(id)); };
  globalThis.setTimeout = (fn, delay, ...args) => addTimer(fn, delay, false, args);
  globalThis.setInterval = (fn, delay, ...args) => addTimer(fn, delay, true, args);
  globalThis.clearTimeout = globalThis.clearInterval = clearTimer;
  globalThis.requestAnimationFrame = fn => addTimer(fn, 16, false, [], true);
  globalThis.cancelAnimationFrame = clearTimer;
  globalThis.performance = {now: () => now};
  globalThis.queueMicrotask = fn => {
    if(typeof fn !== "function") throw TypeError("Expected a microtask callback");
    Promise.resolve().then(fn);
  };
  function fireTimer(){
    let chosen = null, due = Infinity;
    for(const [id,timer] of timers){
      if(timer.due <= now && timer.due < due){chosen=id;due=timer.due;}
    }
    if(chosen === null) return;
    const t=timers.get(chosen);
    if(t.repeat) t.due=now+t.ms;
    else timers.delete(chosen);
    t.fn.apply(globalThis,t.animation ? [now] : t.args);
  }
  function nextDelay(){
    let next = Infinity;
    for(const t of timers.values()) next = Math.min(next,t.due);
    return next === Infinity ? 4294967295 : Math.max(16,Math.min(2147483647,Math.ceil(next-now)));
  }
  function log(...args) {
    if(logs.length === 32) logs.shift();
    logs.push(args.map(x => String(x).slice(0,256)).join(" ").slice(0,512));
  }
  globalThis.console = {log, info:log, warn:log, error:log};
  globalThis.window = globalThis;
  class Events {
    #listeners = new Map();
    addEventListener(name, fn, opts) {
      if(typeof fn !== "function") return;
      if(!this.#listeners.has(name)) this.#listeners.set(name,new Map());
      this.#listeners.get(name).set(fn,!!opts?.once);
    }
    removeEventListener(name, fn){ this.#listeners.get(name)?.delete(fn); }
    dispatchEvent(e) {
      e.target ??= this;
      e.currentTarget = this;
      this["on"+e.type]?.call(this,e);
      for(const [fn,once] of [...(this.#listeners.get(e.type) || [])]){
        if(once) this.removeEventListener(e.type,fn);
        fn.call(this,e);
      }
      if(e.bubbles && !e.cancelBubble) this.parentNode?.dispatchEvent(e);
      return !e.defaultPrevented;
    }
  }
  globalThis.Event = class Event {
    constructor(type,opts={}){this.type=type;this.bubbles=!!opts.bubbles;this.defaultPrevented=false}
    preventDefault(){this.defaultPrevented=true}
    stopPropagation(){this.cancelBubble=true}
  };
  const win = new Events();
  globalThis.addEventListener = win.addEventListener.bind(win);
  globalThis.removeEventListener = win.removeEventListener.bind(win);
  function styleFor(node){
    const fields=()=>new Map((node.getAttribute("style")||"").split(";").filter(v=>v.includes(":")).map(v=>{
      const i=v.indexOf(":");return [v.slice(0,i).trim().toLowerCase(),v.slice(i+1).trim()];
    }));
    const key=k=>k.replace(/[A-Z]/g,c=>"-"+c.toLowerCase());
    const api={
      getPropertyValue(k){return fields().get(k)||""},
      setProperty(k,v){const m=fields();if(v===""||v==null)m.delete(k);else m.set(k,String(v));node.setAttribute("style",[...m].map(([a,b])=>a+":"+b).join(";"))},
      removeProperty(k){const v=api.getPropertyValue(k);api.setProperty(k,"");return v}
    };
    return new Proxy(api,{
      get:(o,k)=>k in o?o[k]:api.getPropertyValue(key(k)),
      set:(o,k,v)=>{api.setProperty(key(k),v);return true}
    });
  }
  function matches(el,sel){
    const tokens=sel.match(/^[\w-]+|\*|[.#][\w-]+/g);
    return !!tokens && tokens.join("")===sel && tokens.every(t=>t==="*" || (t[0]==="#"?el.id===t.slice(1):t[0]==="."?el.classList.contains(t.slice(1)):el.localName===t.toLowerCase()));
  }
  class Text extends Events {
    constructor(s){super();this.textContent=String(s);this.parentNode=null}
    remove(){this.parentNode?.removeChild(this)}
  }
  class Element extends Events {
    constructor(tag,attrs={}){
      super();this.localName=String(tag).toLowerCase();this.tagName=this.localName.toUpperCase();
      this.attrs=Object.assign(Object.create(null),attrs);this.childNodes=[];this.parentNode=null;
      ids.set(this,++serial);
      this.style=styleFor(this);
      const names=()=>new Set(this.className.split(/\s+/).filter(Boolean));
      this.classList={
        contains:k=>names().has(k),
        add:(...keys)=>{const s=names();keys.forEach(k=>s.add(k));this.className=[...s].join(" ")},
        remove:(...keys)=>{const s=names();keys.forEach(k=>s.delete(k));this.className=[...s].join(" ")},
        toggle:(k,force)=>{const on=force===undefined?!names().has(k):!!force;this.classList[on?"add":"remove"](k);return on}
      };
    }
    get children(){return this.childNodes.filter(n=>n instanceof Element)}
    get firstChild(){return this.childNodes[0]||null}
    get lastChild(){return this.childNodes.at(-1)||null}
    get textContent(){return this.childNodes.map(n=>n.textContent).join("")}
    set textContent(v){this.replaceChildren(String(v??""))}
    get innerText(){return this.textContent}
    set innerText(v){this.textContent=v}
    get id(){return this.attrs.id||""} set id(v){this.setAttribute("id",v)}
    get className(){return this.attrs.class||""} set className(v){this.setAttribute("class",v)}
    get hidden(){return this.hasAttribute("hidden")} set hidden(v){v?this.setAttribute("hidden",""):this.removeAttribute("hidden")}
    get disabled(){return this.hasAttribute("disabled")} set disabled(v){v?this.setAttribute("disabled",""):this.removeAttribute("disabled")}
    getAttribute(k){return this.attrs[String(k).toLowerCase()]??null}
    hasAttribute(k){return this.getAttribute(k)!==null}
    setAttribute(k,v){this.attrs[String(k).toLowerCase()]=String(v)}
    removeAttribute(k){delete this.attrs[String(k).toLowerCase()]}
    appendChild(node){
      if(!(node instanceof Element || node instanceof Text))throw TypeError("Expected a node");
      for(let p=this;p;p=p.parentNode)if(p===node)throw Error("Cyclic tree");
      node.remove();node.parentNode=this;this.childNodes.push(node);return node;
    }
    append(...nodes){for(const n of nodes)this.appendChild(typeof n==="string"?new Text(n):n)}
    replaceChildren(...nodes){for(const n of this.childNodes)n.parentNode=null;this.childNodes=[];this.append(...nodes)}
    removeChild(n){const i=this.childNodes.indexOf(n);if(i<0)throw Error("Not a child");this.childNodes.splice(i,1);n.parentNode=null;return n}
    remove(){this.parentNode?.removeChild(this)}
    *descendants(){for(const c of this.children){yield c;yield* c.descendants()}}
    matches(s){return matches(this,s)}
    querySelectorAll(s){
      const groups=String(s).split(",").map(v=>v.trim().split(/\s+/));
      return [...this.descendants()].filter(n=>groups.some(parts=>{
        if(!matches(n,parts.at(-1)))return false;
        let p=n.parentNode;
        for(let i=parts.length-2;i>=0;i--){
          while(p && !matches(p,parts[i]))p=p.parentNode;
          if(!p)return false;p=p.parentNode;
        }return true
      }));
    }
    querySelector(s){return this.querySelectorAll(s)[0]||null}
    click(){if(!this.disabled)this.dispatchEvent(new Event("click",{bubbles:true}))}
  }
  globalThis.Element=Element;
  function inflate(raw){
    const el=new Element(raw.tag,raw.attrs);
    for(const c of raw.children)el.appendChild(c.Element?inflate(c.Element):new Text(c.Text));
    return el
  }
  const doc=globalThis.document=inflate(JSON.parse(input));
  doc.createElement=tag=>new Element(tag);
  doc.createTextNode=s=>new Text(s);
  doc.getElementById=id=>[...doc.descendants()].find(x=>x.id===String(id))||null;
  doc.readyState="loading";
  Object.defineProperties(doc,{
    body:{get:()=>doc.querySelector("body")||doc},
    head:{get:()=>doc.querySelector("head")},
    documentElement:{get:()=>doc.querySelector("html")||doc},
    title:{get:()=>doc.querySelector("title")?.textContent||"",set:v=>{
      let el=doc.querySelector("title");if(!el){el=new Element("title");(doc.head||doc).append(el)}el.textContent=v;
    }}
  });
  function pack(el,depth=0){
    if(depth>32)throw Error("DOM depth exceeded");
    const attrs={...el.attrs};delete attrs["data-meow-event"];
    if(el.localName==="button"){const id=ids.get(el);activeButtons.set(id,el);attrs["data-meow-event"]=String(id)}
    return {tag:el.localName,attrs,children:el.childNodes.map(c=>c instanceof Text?{Text:String(c.textContent)}:{Element:pack(c,depth+1)})}
  }
  return (action,elapsed=now)=>{
    now=elapsed;
    if(action===0){
      doc.readyState="interactive";doc.dispatchEvent(new Event("DOMContentLoaded"));
      doc.readyState="complete";win.dispatchEvent(new Event("load"));globalThis.onload?.();
    }else if(action>0){activeButtons.get(action)?.click()}
    else if(action===-3){fireTimer()}
    else if(action===-2){return nextDelay()}
    else {activeButtons=new Map();return JSON.stringify({root:pack(doc),logs})}
  };
})
