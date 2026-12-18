// Evaluated once per document. Only JSON crosses the renderer boundary.
((input,address="") => {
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
  globalThis.EventTarget=Events;
  globalThis.Event = class Event {
    constructor(type,opts={}){this.type=type;this.bubbles=!!opts.bubbles;this.cancelable=!!opts.cancelable;this.composed=!!opts.composed;this.defaultPrevented=false;this.timeStamp=now}
    preventDefault(){if(this.cancelable)this.defaultPrevented=true}
    stopPropagation(){this.cancelBubble=true}
    stopImmediatePropagation(){this.immediateStopped=true;this.cancelBubble=true}
  };
  globalThis.CustomEvent=class CustomEvent extends Event {constructor(type,opts={}){super(type,opts);this.detail=opts.detail??null}};
  globalThis.MouseEvent=class MouseEvent extends Event {constructor(type,opts={}){super(type,opts);Object.assign(this,{button:opts.button||0,buttons:opts.buttons||0,clientX:opts.clientX||0,clientY:opts.clientY||0,screenX:opts.screenX||0,screenY:opts.screenY||0,ctrlKey:!!opts.ctrlKey,shiftKey:!!opts.shiftKey,altKey:!!opts.altKey,metaKey:!!opts.metaKey})}};
  globalThis.KeyboardEvent=class KeyboardEvent extends Event {constructor(type,opts={}){super(type,opts);Object.assign(this,{key:opts.key||"",code:opts.code||"",keyCode:opts.keyCode||0,which:opts.which||opts.keyCode||0,ctrlKey:!!opts.ctrlKey,shiftKey:!!opts.shiftKey,altKey:!!opts.altKey,metaKey:!!opts.metaKey,repeat:!!opts.repeat})}};
  globalThis.InputEvent=class InputEvent extends Event {constructor(type,opts={}){super(type,opts);this.data=opts.data??null;this.inputType=opts.inputType||"";this.isComposing=!!opts.isComposing}};
  const win = new Events();
  globalThis.addEventListener = win.addEventListener.bind(win);
  globalThis.removeEventListener = win.removeEventListener.bind(win);
  globalThis.dispatchEvent = win.dispatchEvent.bind(win);
  function styleFor(node){
    const fields=()=>new Map((node.getAttribute("style")||"").split(";").filter(v=>v.includes(":")).map(v=>{
      const i=v.indexOf(":");return [v.slice(0,i).trim().toLowerCase(),v.slice(i+1).trim()];
    }));
    const key=k=>k.replace(/[A-Z]/g,c=>"-"+c.toLowerCase());
    const api={
      get cssText(){return node.getAttribute("style")||""},
      set cssText(v){node.setAttribute("style",String(v??""))},
      get length(){return fields().size},
      item(i){return [...fields().keys()][Number(i)]||""},
      getPropertyValue(k){return fields().get(k)||""},
      setProperty(k,v){const m=fields();if(v===""||v==null)m.delete(k);else m.set(k,String(v));node.setAttribute("style",[...m].map(([a,b])=>a+":"+b).join(";"))},
      removeProperty(k){const v=api.getPropertyValue(k);api.setProperty(k,"");return v}
    };
    return new Proxy(api,{
      get:(o,k)=>k in o?o[k]:api.getPropertyValue(key(k)),
      set:(o,k,v)=>{if(k in o){Reflect.set(o,k,v);return true}api.setProperty(key(k),v);return true}
    });
  }
  function splitSelector(selector, delimiter) {
    const out=[];let start=0,brackets=0,parens=0,quote="";
    for(let i=0;i<selector.length;i++){
      const c=selector[i];
      if(quote){if(c===quote&&selector[i-1]!=="\\")quote="";continue}
      if(c==='"'||c==="'"){quote=c;continue}
      if(c==="[")brackets++;else if(c==="]")brackets=Math.max(0,brackets-1);
      else if(c==="(")parens++;else if(c===")")parens=Math.max(0,parens-1);
      else if(!brackets&&!parens&&delimiter(c,i,selector)){
        out.push(selector.slice(start,i).trim());start=i+1;
      }
    }
    out.push(selector.slice(start).trim());return out.filter(Boolean);
  }
  function compoundMatches(el,selector){
    let i=0;const tag=selector.match(/^([a-zA-Z][\w-]*|\*)/);
    if(tag){if(tag[1]!=="*"&&el.localName!==tag[1].toLowerCase())return false;i=tag[0].length}
    while(i<selector.length){
      const kind=selector[i++];
      if(kind==="#"||kind==="."){
        const m=selector.slice(i).match(/^[\w-]+/);if(!m)return false;i+=m[0].length;
        if(kind==="#"?el.id!==m[0]:!el.classList.contains(m[0]))return false;
      }else if(kind==="["){
        const end=selector.indexOf("]",i);if(end<0)return false;
        const raw=selector.slice(i,end).trim();i=end+1;
        const m=raw.match(/^([\w:-]+)\s*(?:(~=|\|=|\^=|\$=|\*=|=)\s*(?:"([^"]*)"|'([^']*)'|([^\s]+))\s*(i)?)?$/i);
        if(!m)return false;const actual=el.getAttribute(m[1]);if(actual===null)return false;
        if(m[2]){
          let a=actual,b=m[3]??m[4]??m[5]??"";if(m[6]){a=a.toLowerCase();b=b.toLowerCase()}
          const ok=m[2]==="="?a===b:m[2]==="~="?a.split(/\s+/).includes(b):m[2]==="|="?(a===b||a.startsWith(b+"-")):m[2]==="^="?a.startsWith(b):m[2]==="$="?a.endsWith(b):m[2]==="*="?a.includes(b):false;
          if(!ok)return false;
        }
      }else if(kind===":"){
        const m=selector.slice(i).match(/^([\w-]+)/);if(!m)return false;i+=m[0].length;let arg=null;
        if(selector[i]==="("){const end=selector.indexOf(")",i+1);if(end<0)return false;arg=selector.slice(i+1,end).trim();i=end+1}
        const parent=el.parentNode, siblings=parent?.children||[],index=siblings.indexOf(el)+1;
        switch(m[0].toLowerCase()){
          case "not":if(!arg||compoundMatches(el,arg))return false;break;
          case "first-child":if(index!==1)return false;break;
          case "last-child":if(index!==siblings.length)return false;break;
          case "nth-child":{
            if(!arg)return false;
            let ok=false;
            if(arg==="odd")ok=index%2===1;else if(arg==="even")ok=index%2===0;
            else if(/^[-+]?\d+$/.test(arg))ok=Number(arg)===index;
            else {const m=arg.replace(/\s+/g,"").match(/^([+-]?\d*)n(?:([+-]\d+))?$/);if(m){const a=m[1]===""||m[1]==="+"?1:m[1]==="-"?-1:Number(m[1]),b=Number(m[2]||0);ok=a===0?index===b:(index-b)/a>=0&&Number.isInteger((index-b)/a)}}
            if(!ok)return false;break;
          }
          case "checked":if(!el.checked&&!el.hasAttribute("checked")&&!el.hasAttribute("selected"))return false;break;
          case "disabled":if(!el.disabled)return false;break;
          case "enabled":if(el.disabled)return false;break;
          case "empty":if(el.childNodes.length!==0)return false;break;
          case "root":if(el.localName!=="html")return false;break;
          case "first-of-type":if(siblings.filter(x=>x.localName===el.localName)[0]!==el)return false;break;
          case "last-of-type":if(siblings.filter(x=>x.localName===el.localName).at(-1)!==el)return false;break;
          default:return false;
        }
      }else return false;
    }
    return !!tag||selector.length>0;
  }
  function matches(el,selector){
    const groups=splitSelector(String(selector),c=>c===",");
    return groups.some(group=>{
      const parts=[],relations=[];let token="",brackets=0,parens=0,quote="",pending=null;
      const flush=()=>{
        if(!token.trim())return;
        if(parts.length)relations.push(pending||" ");
        parts.push(token.trim());token="";pending=null;
      };
      for(let i=0;i<group.length;i++){
        const c=group[i];
        if(quote){token+=c;if(c===quote&&group[i-1]!=="\\")quote="";continue}
        if(c==='"'||c==="'"){quote=c;token+=c;continue}
        if(c==="[")brackets++;else if(c==="]")brackets--;
        else if(c==="(")parens++;else if(c===")")parens--;
        if(!brackets&&!parens&&(c===">"||c==="+"||c==="~"||/\s/.test(c))){
          flush();if(c===">"||c==="+"||c==="~")pending=c;else if(pending===null&&parts.length)pending=" ";
        }else token+=c;
      }
      flush();
      if(!parts.length||relations.length!==parts.length-1)return false;
      const visit=(node,index)=>{
        if(!(node instanceof Element)||!compoundMatches(node,parts[index]))return false;
        if(index===0)return true;
        if(relations[index-1]===">")return visit(node.parentNode,index-1);
        if(relations[index-1]==="+")return visit(node.previousElementSibling,index-1);
        if(relations[index-1]==="~"){for(let p=node.previousElementSibling;p;p=p.previousElementSibling)if(visit(p,index-1))return true;return false}
        for(let p=node.parentNode;p;p=p.parentNode)if(visit(p,index-1))return true;
        return false;
      };
      return visit(el,parts.length-1);
    });
  }
  class Text extends Events {
    constructor(s){super();this.textContent=String(s);this.parentNode=null}
    get nodeType(){return 3} get nodeName(){return "#text"} get nextSibling(){const a=this.parentNode?.childNodes||[];return a[a.indexOf(this)+1]||null}
    get previousSibling(){const a=this.parentNode?.childNodes||[];return a[a.indexOf(this)-1]||null}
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
    get nextSibling(){const a=this.parentNode?.childNodes||[];return a[a.indexOf(this)+1]||null}
    get previousSibling(){const a=this.parentNode?.childNodes||[];return a[a.indexOf(this)-1]||null}
    get textContent(){return this.childNodes.map(n=>n.textContent).join("")}
    set textContent(v){this.replaceChildren(String(v??""))}
    get innerText(){return this.textContent}
    set innerText(v){this.textContent=v}
    get id(){return this.attrs.id||""} set id(v){this.setAttribute("id",v)}
    get className(){return this.attrs.class||""} set className(v){this.setAttribute("class",v)}
    get hidden(){return this.hasAttribute("hidden")} set hidden(v){v?this.setAttribute("hidden",""):this.removeAttribute("hidden")}
    get disabled(){return this.hasAttribute("disabled")} set disabled(v){v?this.setAttribute("disabled",""):this.removeAttribute("disabled")}
    get value(){return this._value??(this.localName==="textarea"?this.textContent:(this.getAttribute("value")??""))} set value(v){this._value=String(v??"")}
    get checked(){return this._checked??this.hasAttribute("checked")} set checked(v){this._checked=!!v}
    get name(){return this.getAttribute("name")||""} set name(v){this.setAttribute("name",v)}
    get type(){return this.getAttribute("type")||""} set type(v){this.setAttribute("type",v)}
    get href(){return this.getAttribute("href")||""} set href(v){this.setAttribute("href",v)}
    get src(){return this.getAttribute("src")||""} set src(v){this.setAttribute("src",v)}
    get alt(){return this.getAttribute("alt")||""} set alt(v){this.setAttribute("alt",v)}
    get placeholder(){return this.getAttribute("placeholder")||""} set placeholder(v){this.setAttribute("placeholder",v)}
    get parentElement(){return this.parentNode instanceof Element?this.parentNode:null}
    get firstElementChild(){return this.children[0]||null}
    get lastElementChild(){return this.children.at(-1)||null}
    get childElementCount(){return this.children.length}
    get nextElementSibling(){const a=this.parentElement?.children||[];return a[a.indexOf(this)+1]||null}
    get previousElementSibling(){const a=this.parentElement?.children||[];return a[a.indexOf(this)-1]||null}
    get nodeType(){return 1} get nodeName(){return this.tagName} get isConnected(){for(let p=this;p;p=p.parentNode)if(p===doc)return true;return false}
    get dataset(){return new Proxy({}, {get:(_,k)=>this.getAttribute("data-"+String(k).replace(/[A-Z]/g,c=>"-"+c.toLowerCase())),set:(_,k,v)=>{this.setAttribute("data-"+String(k).replace(/[A-Z]/g,c=>"-"+c.toLowerCase()),v);return true},deleteProperty:(_,k)=>{this.removeAttribute("data-"+String(k).replace(/[A-Z]/g,c=>"-"+c.toLowerCase()));return true}})}
    get innerHTML(){return this.childNodes.map(n=>n instanceof Text?n.textContent:n.outerHTML).join("")}
    set innerHTML(v){this.replaceChildren(...parseFragment(String(v??"")))}
    get outerHTML(){const attrs=Object.entries(this.attrs).map(([k,v])=>" "+k+"=\""+String(v).replaceAll("\"","&quot;")+"\"").join("");return "<"+this.localName+attrs+">"+this.innerHTML+"</"+this.localName+">"}
    getAttribute(k){return this.attrs[String(k).toLowerCase()]??null}
    hasAttribute(k){return this.getAttribute(k)!==null}
    setAttribute(k,v){this.attrs[String(k).toLowerCase()]=String(v)}
    removeAttribute(k){delete this.attrs[String(k).toLowerCase()]}
    toggleAttribute(k,force){const has=this.hasAttribute(k),next=force===undefined?!has:!!force;if(next)this.setAttribute(k,"");else this.removeAttribute(k);return next}
    appendChild(node){
      if(!(node instanceof Element || node instanceof Text))throw TypeError("Expected a node");
      for(let p=this;p;p=p.parentNode)if(p===node)throw Error("Cyclic tree");
      node.remove();node.parentNode=this;this.childNodes.push(node);return node;
    }
    append(...nodes){for(const n of nodes)this.appendChild(typeof n==="string"?new Text(n):n)}
    prepend(...nodes){for(const n of [...nodes].reverse())this.insertBefore(typeof n==="string"?new Text(n):n,this.firstChild)}
    before(...nodes){if(this.parentNode)for(const n of nodes)this.parentNode.insertBefore(typeof n==="string"?new Text(n):n,this)}
    after(...nodes){if(this.parentNode){let ref=this.nextSibling;for(const n of nodes)this.parentNode.insertBefore(typeof n==="string"?new Text(n):n,ref)}}
    replaceChildren(...nodes){for(const n of this.childNodes)n.parentNode=null;this.childNodes=[];this.append(...nodes)}
    insertBefore(node,reference){if(reference===null||reference===undefined)return this.appendChild(node);const i=this.childNodes.indexOf(reference);if(i<0)throw Error("Reference is not a child");if(node===reference)return node;node.remove();node.parentNode=this;this.childNodes.splice(this.childNodes.indexOf(reference),0,node);return node}
    replaceChild(node,old){if(node===old)return old;if(!this.childNodes.includes(old))throw Error("Not a child");node.remove();const i=this.childNodes.indexOf(old);this.childNodes[i]=node;node.parentNode=this;old.parentNode=null;return old}
    removeChild(n){const i=this.childNodes.indexOf(n);if(i<0)throw Error("Not a child");this.childNodes.splice(i,1);n.parentNode=null;return n}
    remove(){this.parentNode?.removeChild(this)}
    *descendants(){for(const c of this.children){yield c;yield* c.descendants()}}
    matches(s){return matches(this,s)}
    closest(s){for(let p=this;p instanceof Element;p=p.parentNode)if(p.matches(s))return p;return null}
    contains(node){for(let p=node;p;p=p.parentNode)if(p===this)return true;return false}
    getElementsByTagName(tag){tag=String(tag).toLowerCase();return [...this.descendants()].filter(n=>tag==="*"||n.localName===tag)}
    getElementsByClassName(names){const wanted=String(names).trim().split(/\s+/).filter(Boolean);return [...this.descendants()].filter(n=>wanted.every(c=>n.classList.contains(c)))}
    querySelectorAll(s){return [...this.descendants()].filter(n=>matches(n,s))}
    querySelector(s){return this.querySelectorAll(s)[0]||null}
    insertAdjacentHTML(position,html){const nodes=parseFragment(String(html));if(position==="beforeend")this.append(...nodes);else if(position==="afterbegin")this.prepend(...nodes);else if(position==="beforebegin")this.before(...nodes);else if(position==="afterend")this.after(...nodes);else throw TypeError("Invalid position")}
    focus(){doc.activeElement=this;this.dispatchEvent(new Event("focus"))}
    blur(){if(doc.activeElement===this)doc.activeElement=doc.body;this.dispatchEvent(new Event("blur"))}
    click(){if(!this.disabled)this.dispatchEvent(new Event("click",{bubbles:true}))}
  }
  function parseFragment(html){
    const root=new Element("#fragment"),stack=[root];
    const voids=new Set(["area","base","br","col","embed","hr","img","input","link","meta","source","track","wbr"]);
    const tokens=String(html).match(/<!--[\s\S]*?-->|<\/?[A-Za-z][^>]*>|[^<]+|</g)||[];
    for(const token of tokens){
      if(token.startsWith("<!--"))continue;
      if(token.startsWith("</")){
        const name=(token.match(/^<\/\s*([\w-]+)/)||[])[1]?.toLowerCase();
        if(name){for(let i=stack.length-1;i>0;i--)if(stack[i].localName===name){stack.length=i;break}}
      }else if(token[0]==="<"&&/^<[A-Za-z]/.test(token)){
        const tag=(token.match(/^<([\w-]+)/)||[])[1];if(!tag)continue;
        const el=new Element(tag);
        const tail=token.slice(tag.length+1).replace(/\/?\s*>$/," ");
        for(const attr of tail.matchAll(/([^\s=/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g)){
          const key=attr[1].toLowerCase();if(key!==tag.toLowerCase())el.setAttribute(key,attr[2]??attr[3]??attr[4]??"");
        }
        stack.at(-1).appendChild(el);
        if(!voids.has(el.localName)&&!token.endsWith("/>"))stack.push(el);
      }else if(token==="<")stack.at(-1).appendChild(new Text("<"));
      else stack.at(-1).appendChild(new Text(token.replace(/&amp;/g,"&").replace(/&lt;/g,"<").replace(/&gt;/g,">").replace(/&quot;/g,'"').replace(/&#39;/g,"'")));
    }
    return root.childNodes;
  }
  globalThis.Element=Element;globalThis.HTMLElement=Element;
  function inflate(raw){
    const el=new Element(raw.tag,raw.attrs);
    for(const c of raw.children)el.appendChild(c.Element?inflate(c.Element):new Text(c.Text));
    return el
  }
  const doc=globalThis.document=inflate(JSON.parse(input));
  doc.createElement=tag=>new Element(tag);
  doc.createTextNode=s=>new Text(s);
  doc.getElementById=id=>[...doc.descendants()].find(x=>x.id===String(id))||null;
  doc.getElementsByTagName=Element.prototype.getElementsByTagName.bind(doc);
  doc.getElementsByClassName=Element.prototype.getElementsByClassName.bind(doc);
  doc.forms=doc.getElementsByTagName("form");doc.images=doc.getElementsByTagName("img");
  doc.links=[...doc.getElementsByTagName("a"),...doc.getElementsByTagName("area")].filter(x=>x.href);
  doc.scripts=doc.getElementsByTagName("script");doc.activeElement=null;
  doc.visibilityState="visible";doc.hidden=false;doc.compatMode="CSS1Compat";doc.referrer="";doc.characterSet="UTF-8";doc.defaultView=globalThis;
  doc.readyState="loading";
  Object.defineProperties(doc,{
    body:{get:()=>doc.querySelector("body")||doc},
    head:{get:()=>doc.querySelector("head")},
    documentElement:{get:()=>doc.querySelector("html")||doc},
    title:{get:()=>doc.querySelector("title")?.textContent||"",set:v=>{
      let el=doc.querySelector("title");if(!el){el=new Element("title");(doc.head||doc).append(el)}el.textContent=v;
    }}
  });
  const makeStorage=()=>{
    const values=new Map();return {get length(){return values.size},key:i=>[...values.keys()][Number(i)]??null,
      getItem:k=>values.has(String(k))?values.get(String(k)):null,
      setItem:(k,v)=>values.set(String(k),String(v)),removeItem:k=>values.delete(String(k)),clear:()=>values.clear()};
  };
  globalThis.localStorage=makeStorage();globalThis.sessionStorage=makeStorage();
  globalThis.navigator={userAgent:"MeowBrowser CatEngine",appName:"MeowBrowser",platform:"CatEngine",language:"en-US",languages:["en-US"],onLine:true,cookieEnabled:false};
  globalThis.devicePixelRatio=1;globalThis.innerWidth=1280;globalThis.innerHeight=800;
  globalThis.getComputedStyle=el=>el?.style||styleFor(new Element("div"));
  globalThis.matchMedia=query=>({media:String(query),matches:false,addListener(){},removeListener(){},addEventListener(){},removeEventListener(){},dispatchEvent(){return true}});
  globalThis.requestIdleCallback=fn=>addTimer(()=>fn({didTimeout:false,timeRemaining:()=>8}),1,false,[]);
  globalThis.cancelIdleCallback=clearTimer;
  globalThis.history={length:1,state:null,pushState(state,_title,url){this.state=state;if(url)globalThis.location.href=String(url)},replaceState(state,_title,url){this.state=state;if(url)globalThis.location.href=String(url)},back(){},forward(){},go(){}};
  globalThis.location={href:"",protocol:"",host:"",hostname:"",port:"",pathname:"/",search:"",hash:"",origin:"",assign(url){this.href=String(url)},replace(url){this.href=String(url)},reload(){}};
  function updateLocation(address){
    const value=String(address||"");globalThis.location.href=value;
    const m=value.match(/^([a-z][\w+.-]*:)\/\/([^/?#]*)([^?#]*)(\?[^#]*)?(#.*)?$/i);
    if(m){location.protocol=m[1];location.host=m[2];location.hostname=m[2].split(":")[0].replace(/^.*@/,"");location.port=m[2].includes(":")?m[2].split(":").at(-1):"";location.pathname=m[3]||"/";location.search=m[4]||"";location.hash=m[5]||"";location.origin=m[1]+"//"+m[2]}
  }
  updateLocation(address);doc.URL=location.href;doc.documentURI=location.href;doc.location=location;
  const decodePart=value=>{try{return decodeURIComponent(String(value).replace(/\+/g," "))}catch{return String(value)}};
  const encodePart=value=>encodeURIComponent(String(value)).replace(/%20/g,"+");
  if(typeof globalThis.URLSearchParams==="undefined"){
    globalThis.URLSearchParams=class URLSearchParams {
      constructor(init=""){
        this.pairs=[];
        if(typeof init==="string")for(const pair of String(init).replace(/^\?/,"").split("&")){if(!pair)continue;const i=pair.indexOf("=");this.pairs.push([decodePart(i<0?pair:pair.slice(0,i)),decodePart(i<0?"":pair.slice(i+1))])}
        else if(init&&typeof init[Symbol.iterator]==="function")for(const pair of init)this.append(pair[0],pair[1]);
        else if(init&&typeof init==="object")for(const [key,value] of Object.entries(init))this.append(key,value);
      }
      append(k,v){this.pairs.push([String(k),String(v)])}
      delete(k){this.pairs=this.pairs.filter(p=>p[0]!==String(k))}
      get(k){return this.pairs.find(p=>p[0]===String(k))?.[1]??null}
      getAll(k){return this.pairs.filter(p=>p[0]===String(k)).map(p=>p[1])}
      has(k){return this.pairs.some(p=>p[0]===String(k))}
      set(k,v){k=String(k);v=String(v);const first=this.pairs.findIndex(p=>p[0]===k);this.delete(k);this.pairs.splice(first<0?this.pairs.length:first,0,[k,v])}
      sort(){this.pairs.sort((a,b)=>a[0].localeCompare(b[0]))}
      forEach(fn,thisArg){for(const [k,v] of this.pairs)fn.call(thisArg,v,k,this)}
      *entries(){yield* this.pairs} *keys(){for(const p of this.pairs)yield p[0]} *values(){for(const p of this.pairs)yield p[1]}
      [Symbol.iterator](){return this.entries()}
      toString(){return this.pairs.map(([k,v])=>encodePart(k)+"="+encodePart(v)).join("&")}
      get size(){return this.pairs.length}
    };
  }
  if(typeof globalThis.URL==="undefined"){
    const normalizePath=path=>{
      const stack=[];for(const part of String(path||"/").split("/")){if(!part||part===".")continue;if(part==="..")stack.pop();else stack.push(part)}
      return "/"+stack.join("/")+(String(path).endsWith("/")&&stack.length?"/":"");
    };
    const resolveUrl=(input,base)=>{
      let value=String(input).trim();if(/^[a-z][\w+.-]*:/i.test(value))return value;
      const b=String(base||location.href),m=b.match(/^([a-z][\w+.-]*:)\/\/([^/?#]*)([^?#]*)(\?[^#]*)?(#.*)?$/i);
      if(!m)return value;
      const origin=m[1]+"//"+m[2],protocol=m[1];
      if(value.startsWith("//"))return protocol+value;
      const path=m[3]||"/",search=m[4]||"";
      if(value.startsWith("#"))return origin+path+search+value;
      if(value.startsWith("?"))return origin+path+value;
      const hash=value.indexOf("#"),fragment=hash>=0?value.slice(hash):"";if(hash>=0)value=value.slice(0,hash);
      const query=value.indexOf("?"),nextSearch=query>=0?value.slice(query):"";if(query>=0)value=value.slice(0,query);
      const nextPath=value.startsWith("/")?normalizePath(value):normalizePath(path.slice(0,path.lastIndexOf("/")+1)+value);
      return origin+nextPath+nextSearch+fragment;
    };
    globalThis.URL=class URL {
      constructor(input,base){this.href=resolveUrl(input,base)}
      _parts(){const m=this.href.match(/^([a-z][\w+.-]*:)(?:\/\/([^/?#]*))?([^?#]*)(\?[^#]*)?(#.*)?$/i)||[];const authority=m[2]||"";const host=authority.replace(/^.*@/,"");const ipv6=host.startsWith("[");const hostname=ipv6?(host.match(/^\[[^\]]+\]/)||[host])[0]:(host.split(":")[0]||"");const port=ipv6?host.slice(host.indexOf("]")+2):host.includes(":")?host.slice(host.lastIndexOf(":")+1):"";return {protocol:m[1]||"",host,hostname,port,pathname:m[3]||"",search:m[4]||"",hash:m[5]||"",origin:authority?(m[1]+"//"+authority):"null"}}
      get origin(){return this._parts().origin} get protocol(){return this._parts().protocol} get host(){return this._parts().host} get hostname(){return this._parts().hostname} get port(){return this._parts().port} get pathname(){return this._parts().pathname} get search(){return this._parts().search} get hash(){return this._parts().hash}
      set search(v){const p=this._parts();this.href=p.origin+p.pathname+(String(v).startsWith("?")?v:String(v)?"?"+v:"")+p.hash}
      set hash(v){const p=this._parts();this.href=p.origin+p.pathname+p.search+(String(v).startsWith("#")?v:String(v)?"#"+v:"")}
      get searchParams(){return new globalThis.URLSearchParams(this.search)} toString(){return this.href} toJSON(){return this.href}
    };
  }
  globalThis.scrollX=0;globalThis.scrollY=0;globalThis.scrollTo=globalThis.scroll=()=>{};
  globalThis.IntersectionObserver=class {
    constructor(callback,options={}){this.callback=callback;this.root=options.root||null;this.rootMargin=options.rootMargin||"0px";this.thresholds=options.threshold||[0];this.targets=new Set()}
    observe(target){this.targets.add(target);queueMicrotask(()=>this.callback([...this.targets].map(target=>({target,isIntersecting:true,intersectionRatio:1,time:now,boundingClientRect:{x:0,y:0,width:innerWidth,height:innerHeight},intersectionRect:{x:0,y:0,width:innerWidth,height:innerHeight},rootBounds:null})),this))}
    unobserve(target){this.targets.delete(target)} disconnect(){this.targets.clear()} takeRecords(){return []}
  };
  globalThis.ResizeObserver=class {
    constructor(callback){this.callback=callback;this.targets=new Set()}
    observe(target){this.targets.add(target);queueMicrotask(()=>this.callback([...this.targets].map(target=>({target,contentRect:{x:0,y:0,width:innerWidth,height:innerHeight},contentBoxSize:[{inlineSize:innerWidth,blockSize:innerHeight}],borderBoxSize:[{inlineSize:innerWidth,blockSize:innerHeight}]})),this))}
    unobserve(target){this.targets.delete(target)} disconnect(){this.targets.clear()} takeRecords(){return []}
  };
  globalThis.MutationObserver=class {constructor(callback){this.callback=callback}observe(){}disconnect(){}takeRecords(){return []}};
  globalThis.AbortController=class {constructor(){this.signal={aborted:false,reason:undefined,addEventListener(){},removeEventListener(){}}}abort(reason){this.signal.aborted=true;this.signal.reason=reason}};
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
