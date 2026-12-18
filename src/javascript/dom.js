// Evaluated once per document. Only JSON crosses the renderer boundary.
((input,address="",styleInput="[]") => {
  // QuickJS builds used by older packaged runtimes do not expose every ES2022
  // helper. Install small spec-compatible fallbacks before page code runs.
  if (!Array.prototype.at) Object.defineProperty(Array.prototype,"at",{
    configurable:true,writable:true,value(index){
      const length=this.length>>>0;
      let offset=Number(index);
      if(Number.isNaN(offset))offset=0;
      else if(offset!==0&&Number.isFinite(offset))offset=Math.trunc(offset);
      return this[offset<0?length+offset:offset];
    }
  });
  if (!String.prototype.replaceAll) Object.defineProperty(String.prototype,"replaceAll",{
    configurable:true,writable:true,value(search,replacement){
      const text=String(this);
      if(search instanceof RegExp){
        if(!search.global)throw new TypeError("replaceAll requires a global RegExp");
        return text.replace(search,replacement);
      }
      const needle=String(search);
      const pattern=needle===""?new RegExp("(?:)","g"):new RegExp(needle.replace(/[.*+?^${}()|[\]\\]/g,"\\$&"),"g");
      return text.replace(pattern,replacement);
    }
  });
  if (!Object.hasOwn) Object.defineProperty(Object,"hasOwn",{
    configurable:true,writable:true,value(object,key){return Object.prototype.hasOwnProperty.call(object,key)}
  });
  const logs = [], ids = new WeakMap();
  let serial = 0, activeButtons = new Map();
  const networkQueue = [], networkPending = new Map();
  let networkSerial = 0, networkTotal = 0;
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
          case "not":if(!arg||splitSelector(arg,c=>c===",").some(selector=>compoundMatches(el,selector)))return false;break;
          case "is":case "where":if(!arg||!splitSelector(arg,c=>c===",").some(selector=>compoundMatches(el,selector)))return false;break;
          case "required":if(!el.hasAttribute("required"))return false;break;
          case "optional":if(el.hasAttribute("required"))return false;break;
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
  const observers = new Set();
  let styleVersion=0, sheetVersion=0, compiledStyleVersion=-1, compiledStyleRules=[], computedStyleCache=new WeakMap();
  let externalStyleEntries=[];
  try{externalStyleEntries=JSON.parse(String(styleInput||"[]"))}catch{}
  if(!Array.isArray(externalStyleEntries))externalStyleEntries=[];
  function scheduleMutation(observer){
    if(observer.scheduled)return;
    observer.scheduled=true;
    Promise.resolve().then(()=>{
      observer.scheduled=false;
      const records=observer.records.splice(0,256);
      if(records.length){try{observer.callback(records,observer.api)}catch(error){log("MutationObserver",error?.message||error)}}
      if(observer.records.length)scheduleMutation(observer);
    });
  }
  function notifyMutation(target,type,detail={}){
    styleVersion++;
    computedStyleCache=new WeakMap();
    const isSheetNode=node=>{
      if(!node)return false;
      if(node.localName==="style")return true;
      if(node.localName==="link"&&String(node.attrs?.rel||"").toLowerCase().split(/\s+/).includes("stylesheet"))return true;
      return Array.isArray(node.childNodes)&&node.childNodes.some(isSheetNode);
    };
    if(type==="characterData"&&target.parentNode?.localName==="style")sheetVersion++;
    else if(type==="attributes"&&((target.localName==="style"&&["media","disabled","type"].includes(detail.attributeName))||(target.localName==="link"&&["rel","href","media","disabled"].includes(detail.attributeName))))sheetVersion++;
    else if(type==="childList"&&(target.localName==="style"||[...(detail.addedNodes||[]),...(detail.removedNodes||[])].some(isSheetNode)))sheetVersion++;
    for(const observer of observers){
      for(let node=target;node;node=node.parentNode){
        const options=observer.targets.get(node);
        if(!options)continue;
        if(node!==target&&!options.subtree)continue;
        if(!options[type])continue;
        if(type==="attributes"&&options.attributeFilter&&!options.attributeFilter.has(detail.attributeName))continue;
        const record={type,target,addedNodes:detail.addedNodes||[],removedNodes:detail.removedNodes||[],
          previousSibling:detail.previousSibling||null,nextSibling:detail.nextSibling||null,
          attributeName:detail.attributeName||null,attributeNamespace:null,
          oldValue:options[type+"OldValue"]?detail.oldValue??null:null};
        if(observer.records.length<256)observer.records.push(record);
        scheduleMutation(observer);
        break;
      }
    }
  }
  class Text extends Events {
    constructor(s){super();this._text=String(s);this.parentNode=null}
    get textContent(){return this._text}
    set textContent(value){const old=this._text;this._text=String(value??"");if(old!==this._text)notifyMutation(this,"characterData",{oldValue:old})}
    get data(){return this.textContent} set data(v){this.textContent=v}
    get nodeValue(){return this.textContent} set nodeValue(v){this.textContent=v}
    get length(){return this.textContent.length}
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
    get lang(){return this.getAttribute("lang")||""} set lang(v){this.setAttribute("lang",v)}
    get dir(){return this.getAttribute("dir")||""} set dir(v){this.setAttribute("dir",v)}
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
    setAttribute(k,v){k=String(k).toLowerCase();const old=this.attrs[k]??null;const value=String(v);this.attrs[k]=value;if(old!==value)notifyMutation(this,"attributes",{attributeName:k,oldValue:old})}
    removeAttribute(k){k=String(k).toLowerCase();if(Object.prototype.hasOwnProperty.call(this.attrs,k)){const old=this.attrs[k];delete this.attrs[k];notifyMutation(this,"attributes",{attributeName:k,oldValue:old})}}
    toggleAttribute(k,force){const has=this.hasAttribute(k),next=force===undefined?!has:!!force;if(next)this.setAttribute(k,"");else this.removeAttribute(k);return next}
    appendChild(node){
      if(!(node instanceof Element || node instanceof Text))throw TypeError("Expected a node");
      for(let p=this;p;p=p.parentNode)if(p===node)throw Error("Cyclic tree");
      const previous=this.lastChild;node.remove();node.parentNode=this;this.childNodes.push(node);
      notifyMutation(this,"childList",{addedNodes:[node],previousSibling:previous,nextSibling:null});return node;
    }
    append(...nodes){for(const n of nodes)this.appendChild(typeof n==="string"?new Text(n):n)}
    prepend(...nodes){for(const n of [...nodes].reverse())this.insertBefore(typeof n==="string"?new Text(n):n,this.firstChild)}
    before(...nodes){if(this.parentNode)for(const n of nodes)this.parentNode.insertBefore(typeof n==="string"?new Text(n):n,this)}
    after(...nodes){if(this.parentNode){let ref=this.nextSibling;for(const n of nodes)this.parentNode.insertBefore(typeof n==="string"?new Text(n):n,ref)}}
    replaceChildren(...nodes){const removed=this.childNodes.slice();for(const n of removed)n.parentNode=null;this.childNodes=[];if(removed.length)notifyMutation(this,"childList",{removedNodes:removed,previousSibling:null,nextSibling:null});this.append(...nodes)}
    insertBefore(node,reference){
      if(reference===null||reference===undefined)return this.appendChild(node);
      if(!(node instanceof Element||node instanceof Text))throw TypeError("Expected a node");
      if(!this.childNodes.includes(reference))throw Error("Reference is not a child");
      if(node===reference)return node;
      node.remove();const i=this.childNodes.indexOf(reference),previous=this.childNodes[i-1]||null;
      node.parentNode=this;this.childNodes.splice(i,0,node);
      notifyMutation(this,"childList",{addedNodes:[node],previousSibling:previous,nextSibling:reference});return node;
    }
    replaceChild(node,old){
      if(node===old)return old;if(!this.childNodes.includes(old))throw Error("Not a child");
      if(!(node instanceof Element||node instanceof Text))throw TypeError("Expected a node");
      node.remove();const i=this.childNodes.indexOf(old),previous=this.childNodes[i-1]||null,next=this.childNodes[i+1]||null;
      this.childNodes[i]=node;node.parentNode=this;old.parentNode=null;
      notifyMutation(this,"childList",{addedNodes:[node],removedNodes:[old],previousSibling:previous,nextSibling:next});return old;
    }
    removeChild(n){const i=this.childNodes.indexOf(n);if(i<0)throw Error("Not a child");const previous=this.childNodes[i-1]||null,next=this.childNodes[i+1]||null;this.childNodes.splice(i,1);n.parentNode=null;
      notifyMutation(this,"childList",{removedNodes:[n],previousSibling:previous,nextSibling:next});return n}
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
  doc.createElementNS=(namespace,tag)=>{const el=new Element(tag);el.namespaceURI=String(namespace||"");return el};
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
  const inheritedCss=new Set(["color","font-family","font-size","font-style","font-variant","font-weight","line-height","letter-spacing","text-align","text-indent","text-transform","visibility","white-space","word-spacing","cursor"]);
  const cssCamel=name=>String(name).replace(/-([a-z])/g,(_,c)=>c.toUpperCase());
  const cssKebab=name=>String(name).replace(/[A-Z]/g,c=>"-"+c.toLowerCase());
  function splitCss(value,delimiter){
    const parts=[];let start=0,depth=0,quote="";
    for(let i=0;i<value.length;i++){
      const c=value[i];if(quote){if(c===quote&&value[i-1]!=="\\")quote="";continue}
      if(c==='"'||c==="'"){quote=c;continue}
      if(c==="("||c==="[")depth++;else if(c===")"||c==="]")depth=Math.max(0,depth-1);
      else if(c===delimiter&&!depth){parts.push(value.slice(start,i).trim());start=i+1}
    }
    parts.push(value.slice(start).trim());return parts.filter(Boolean);
  }
  function cssDeclarations(value){
    const out=[];
    for(const item of splitCss(String(value),';').slice(0,160)){
      const i=item.indexOf(":");if(i<=0)continue;
      const name=item.slice(0,i).trim().toLowerCase();let v=item.slice(i+1).trim();
      if(!/^(--[\w-]+|[a-z][\w-]*)$/.test(name)||v.length>512)continue;
      const important=/\s*!important\s*$/i.test(v);if(important)v=v.replace(/\s*!important\s*$/i,"").trim();
      out.push([name,v,important]);
    }
    return out;
  }
  function cssMediaMatches(query){
    const q=String(query||"").trim().toLowerCase();if(!q||q==="all"||q==="screen")return true;
    if(/\bprint\b/.test(q)&&! /\bscreen\b/.test(q))return false;
    // CatEngine defaults to light color scheme and no reduced-motion request.
    // Do not report an unknown preference query as a match: that made pages
    // incorrectly assume the user had requested reduced motion.
    if(/prefers-reduced-motion:\s*reduce/.test(q))return false;
    if(/prefers-reduced-motion:\s*no-preference/.test(q))return true;
    if(/\(orientation:\s*portrait\)/.test(q)&&innerWidth>innerHeight)return false;
    if(/\(orientation:\s*landscape\)/.test(q)&&innerWidth<innerHeight)return false;
    const min=q.match(/\(min-width:\s*([\d.]+)px\)/);if(min&&innerWidth<Number(min[1]))return false;
    const max=q.match(/\(max-width:\s*([\d.]+)px\)/);if(max&&innerWidth>Number(max[1]))return false;
    const minH=q.match(/\(min-height:\s*([\d.]+)px\)/);if(minH&&innerHeight<Number(minH[1]))return false;
    const maxH=q.match(/\(max-height:\s*([\d.]+)px\)/);if(maxH&&innerHeight>Number(maxH[1]))return false;
    if(/prefers-color-scheme:\s*dark/.test(q))return false;
    return true;
  }
  function cssSupports(query){
    const q=String(query||"").trim().toLowerCase();
    if(q.startsWith("not "))return !cssSupports(q.slice(4));
    if(q.includes(" and "))return q.split(" and ").every(cssSupports);
    const m=q.match(/^\(?\s*([\w-]+)\s*:\s*([^)]*)\)?$/);if(!m)return false;
    return ["display","position","color","background-color","font","font-size","font-family","font-weight","width","height","min-width","max-width","margin","padding","gap","border","border-radius","box-sizing","overflow","text-align","white-space","opacity","flex","flex-direction","flex-wrap","flex-grow","flex-shrink","justify-content","align-items","grid-template-columns","transform"].includes(m[1])&&!!m[2].trim();
  }
  function addCssRules(source,rules,depth=0){
    if(depth>8||rules.length>=4096)return;
    const text=String(source||"").slice(0,2*1024*1024).replace(/\/\*[\s\S]*?\*\//g,"");
    let cursor=0;
    while(cursor<text.length&&rules.length<4096){
      const open=text.indexOf("{",cursor);if(open<0)break;
      const header=text.slice(cursor,open).trim();let level=1,quote="",close=open+1;
      for(;close<text.length;close++){
        const c=text[close];if(quote){if(c===quote&&text[close-1]!=="\\")quote="";continue}
        if(c==='"'||c==="'"){quote=c;continue}
        if(c==="{")level++;else if(c==="}"&&--level===0)break;
      }
      if(close>=text.length)break;
      const body=text.slice(open+1,close),at=header.toLowerCase();
      if(at.startsWith("@media")){if(cssMediaMatches(header.slice(6)))addCssRules(body,rules,depth+1)}
      else if(at.startsWith("@supports")){if(cssSupports(header.slice(9)))addCssRules(body,rules,depth+1)}
      else if(at.startsWith("@layer")||at.startsWith("@container")){addCssRules(body,rules,depth+1)}
      else if(!header.startsWith("@")){
        const declarations=cssDeclarations(body);
        if(declarations.length){
          for(const selector of splitCss(header,',').slice(0,24)){
            if(selector.length>256||rules.length>=4096)continue;
            const ids=(selector.match(/#[\w-]+/g)||[]).length;
            const classes=(selector.match(/[.\[:][\w-]+/g)||[]).length;
            const tags=(selector.match(/(?:^|[\s>+~])([a-z][\w-]*)/gi)||[]).length;
            rules.push({selector,declarations,rank:[ids,classes,tags],order:rules.length});
          }
        }
      }
      cursor=close+1;
    }
  }
  function ensureCssRules(){
    if(compiledStyleVersion===sheetVersion)return;
    const rules=[];const used=new Set();
    const byUrl=new Map(externalStyleEntries.filter(v=>Array.isArray(v)&&v.length===2).map(v=>[String(v[0]),String(v[1])]));
    for(const node of doc.descendants()){
      if(node.localName==="style"){
        if(!node.hasAttribute("disabled")&&cssMediaMatches(node.getAttribute("media")||"all"))addCssRules(node.textContent,rules);
      }else if(node.localName==="link"&&String(node.getAttribute("rel")||"").toLowerCase().split(/\s+/).includes("stylesheet")){
        const href=node.getAttribute("href");if(!href)continue;
        let target="";try{target=new URL(href,location.href).href}catch{}
        if(target&&byUrl.has(target)){
          used.add(target);
          if(!node.hasAttribute("disabled")&&cssMediaMatches(node.getAttribute("media")||"all"))addCssRules(byUrl.get(target),rules);
        }
      }
    }
    // Includes imported sheets and sources whose <link> has been rewritten by the page.
    for(const [url,css] of byUrl)if(!used.has(url))addCssRules(css,rules);
    compiledStyleRules=rules;compiledStyleVersion=sheetVersion;computedStyleCache=new WeakMap();
  }
  function defaultCssValue(el,name){
    const block=new Set(["html","body","div","main","section","article","header","footer","nav","aside","form","fieldset","legend","ul","ol","li","p","pre","blockquote","h1","h2","h3","h4","h5","h6","hr","table","thead","tbody","tfoot","tr","td","th","dl","dt","dd","address","figure","figcaption"]);
    if(name==="display")return ["head","script","style","title","meta","link","base","template","noscript"].includes(el.localName)?"none":el.localName==="li"?"list-item":block.has(el.localName)?"block":"inline";
    const defaults={position:"static",visibility:"visible",opacity:"1",color:"rgb(0, 0, 0)","font-family":"sans-serif","font-size":"16px","font-style":"normal","font-weight":"400","line-height":"normal","box-sizing":"content-box",width:"auto",height:"auto","min-width":"auto","max-width":"none","min-height":"auto","max-height":"none",margin:"0px",padding:"0px",overflow:"visible","text-align":"start",gap:"normal",cursor:"auto","z-index":"auto","background-color":"rgba(0, 0, 0, 0)"};
    return defaults[name]??"";
  }
  function computedStyle(el){
    if(!(el instanceof Element))return styleFor(new Element("div"));
    const cached=computedStyleCache.get(el);if(cached&&cached.version===styleVersion)return cached.value;
    ensureCssRules();
    const chosen=new Map();let order=0;
    const set=(name,value,important,rank,inline=false)=>{
      const score=[important?1:0,inline?1:0,rank[0]||0,rank[1]||0,rank[2]||0,order++];
      const old=chosen.get(name);if(!old||score.some((v,i)=>v>old.score[i]&&score.slice(0,i).every((x,j)=>x===old.score[j]))||score.every((v,i)=>v===old.score[i]))chosen.set(name,{value,score});
    };
    for(const rule of compiledStyleRules){
      let match=false;try{match=matches(el,rule.selector)}catch{}
      if(match)for(const [name,value,important] of rule.declarations)set(name,value,important,rule.rank);
    }
    for(const [name,value,important] of cssDeclarations(el.getAttribute("style")||""))set(name,value,important,[0,0,0],true);
    const values=new Map();for(const [name,item] of chosen)values.set(name,item.value);
    const parent=el.parentElement?computedStyle(el.parentElement):null;
    const resolve=(name,depth=0)=>{
      if(depth>8)return "";
      let value=values.get(name);
      if(value==="inherit"||value==="unset"&&inheritedCss.has(name))return parent?.getPropertyValue(name)||defaultCssValue(el,name);
      if(value==="initial"||value==="unset")return defaultCssValue(el,name);
      if(value===undefined&&inheritedCss.has(name)&&parent)return parent.getPropertyValue(name);
      if(value===undefined)value=defaultCssValue(el,name);
      if(value&&value.includes("var(")){
        value=value.replace(/var\(\s*(--[\w-]+)\s*(?:,\s*([^)]*))?\)/g,(_m,key,fallback)=>{
          const own=values.get(key);const inherited=parent?.getPropertyValue(key)||"";
          return own||inherited||(fallback?resolveVarFallback(fallback,depth+1):"");
        });
      }
      return value||"";
    };
    const props=new Set([...values.keys(),"display","position","visibility","opacity","color","font-family","font-size","font-style","font-weight","line-height","box-sizing","width","height","min-width","max-width","min-height","max-height","margin","padding","overflow","text-align","gap","cursor","z-index","background-color"]);
    function resolveVarFallback(value,depth){return depth>8?"":String(value).trim()}
    const declaration={
      getPropertyValue:name=>resolve(String(name).toLowerCase()),
      getPropertyPriority:name=>chosen.get(String(name).toLowerCase())?.score[0]?"important":"",
      item:index=>[...props][Number(index)]||"",
      get length(){return props.size},
      get cssText(){return [...props].map(k=>k+":"+resolve(k)).join("; ")},
      parentRule:null,
      setProperty(){},removeProperty(){return ""},
      [Symbol.iterator]:function*(){yield* props.values()}
    };
    const value=new Proxy(declaration,{get:(target,key)=>{
      if(key in target)return target[key];if(typeof key==="string")return resolve(cssKebab(key));return undefined;
    }});
    computedStyleCache.set(el,{version:styleVersion,value});return value;
  }
  globalThis.getComputedStyle=(el)=>computedStyle(el);
  globalThis.matchMedia=query=>{
    const media=String(query),listeners=new Set();
    return {media,get matches(){return cssMediaMatches(media)},get onchange(){return null},set onchange(_fn){},addListener(fn){if(typeof fn==="function")listeners.add(fn)},removeListener(fn){listeners.delete(fn)},addEventListener(type,fn){if(type==="change"&&typeof fn==="function")listeners.add(fn)},removeEventListener(type,fn){if(type==="change")listeners.delete(fn)},dispatchEvent(){return true}};
  };
  globalThis.CSS={supports:(property,value)=>cssSupports(`(${String(property).trim()}:${String(value).trim()})`),escape:value=>String(value).replace(/[^a-zA-Z0-9_-]/g,c=>`\\${c.codePointAt(0).toString(16)} `)};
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
  class Headers {
    constructor(init={}){this._values=new Map();if(init instanceof Headers){for(const [k,v] of init)this.append(k,v)}else if(Array.isArray(init)){for(const pair of init)this.append(pair[0],pair[1])}else if(init&&typeof init==="object"){for(const [k,v] of Object.entries(init))this.append(k,v)}}
    append(k,v){k=String(k).toLowerCase();this._values.set(k,this._values.has(k)?this._values.get(k)+", "+String(v):String(v))}
    set(k,v){this._values.set(String(k).toLowerCase(),String(v))}
    get(k){return this._values.get(String(k).toLowerCase())??null}
    has(k){return this._values.has(String(k).toLowerCase())}
    delete(k){this._values.delete(String(k).toLowerCase())}
    forEach(fn,thisArg){for(const [k,v] of this._values)fn.call(thisArg,v,k,this)}
    *entries(){yield* this._values.entries()} *keys(){yield* this._values.keys()} *values(){yield* this._values.values()}
    [Symbol.iterator](){return this.entries()}
  }
  globalThis.Headers=Headers;
  function enqueueNetwork(url,method,resolve,reject){
    if(networkTotal>=16||networkPending.size>=8){reject(new TypeError("CatEngine network request limit exceeded"));return 0}
    let target;
    try{target=new URL(String(url),location.href).href}catch(error){reject(new TypeError("Invalid request URL"));return 0}
    if(target.length>8192){reject(new TypeError("Request URL is too long"));return 0}
    const id=++networkSerial;networkTotal++;
    networkPending.set(id,{resolve,reject});networkQueue.push({id,url:target,method:String(method||"GET").toUpperCase()});
    return id;
  }
  class PageResponse {
    constructor(reply){this.ok=!!reply.ok;this.status=Number(reply.status)||0;this.statusText=this.status===200?"OK":this.status===204?"No Content":this.status?"HTTP Error":"";this.url=reply.url||"";this.type="basic";this.redirected=false;this.bodyUsed=false;this.headers=new Headers({"content-type":reply.content_type||""});this._body=String(reply.body||"")}
    text(){this.bodyUsed=true;return Promise.resolve(this._body)}
    json(){this.bodyUsed=true;return Promise.resolve().then(()=>JSON.parse(this._body))}
    blob(){this.bodyUsed=true;return Promise.resolve({size:this._body.length,type:this.headers.get("content-type")||"",text:()=>Promise.resolve(this._body)})}
    clone(){return new PageResponse({ok:this.ok,status:this.status,url:this.url,content_type:this.headers.get("content-type"),body:this._body})}
  }
  globalThis.Response=PageResponse;
  globalThis.Request=class Request {
    constructor(input,init={}){
      const source=input instanceof Request?input:null;
      this.url=new URL(source?source.url:String(input),location.href).href;
      this.method=String(init.method||source?.method||"GET").toUpperCase();
      this.headers=new Headers(init.headers||source?.headers||{});
      this.credentials=init.credentials||source?.credentials||"same-origin";
      this.mode=init.mode||source?.mode||"same-origin";
      this.signal=init.signal||source?.signal||null;
    }
    clone(){return new Request(this)}
  };
  globalThis.fetch=(input,init={})=>new Promise((resolve,reject)=>{
    let request;
    try{request=input instanceof Request&&!Object.keys(init).length?input:new Request(input,init)}catch(error){reject(error);return}
    if(request.method!=="GET"){reject(new TypeError("CatEngine currently supports GET requests only"));return}
    if(request.signal?.aborted){reject(new TypeError("The operation was aborted"));return}
    enqueueNetwork(request.url,request.method,(reply)=>resolve(new PageResponse(reply)),reject);
  });
  globalThis.XMLHttpRequest=class XMLHttpRequest extends Events {
    constructor(){super();this.readyState=0;this.status=0;this.statusText="";this.responseText="";this.response=null;this.responseType="";this.timeout=0;this.withCredentials=false;this._method="GET";this._url="";this._headers=new Headers();this._responseHeaders=new Headers();this._requestId=0;this._sent=false}
    open(method,url,async=true){if(async===false)throw new TypeError("Synchronous XHR is disabled in CatEngine");this._method=String(method||"GET").toUpperCase();if(this._method!=="GET")throw new TypeError("CatEngine currently supports GET requests only");this._url=new URL(String(url),location.href).href;this._sent=false;this.readyState=1;this.dispatchEvent(new Event("readystatechange"))}
    setRequestHeader(name,value){if(this.readyState!==1||this._sent)throw new Error("InvalidStateError");this._headers.append(name,value)}
    getResponseHeader(name){return this.readyState<2?null:this._responseHeaders.get(name)}
    getAllResponseHeaders(){let out="";this._responseHeaders.forEach((v,k)=>{out+=k+": "+v+"\r\n"});return out}
    send(){if(this.readyState!==1||this._sent)throw new Error("InvalidStateError");this._sent=true;this._requestId=enqueueNetwork(this._url,this._method,reply=>{
      this.status=Number(reply.status)||0;this.statusText=this.status===200?"OK":this.status?"HTTP Error":"";this.responseURL=reply.url||"";this.responseText=String(reply.body||"");this._responseHeaders=new Headers({"content-type":reply.content_type||""});
      this.readyState=2;this.dispatchEvent(new Event("readystatechange"));
      this.readyState=3;this.dispatchEvent(new Event("readystatechange"));
      this.response=this.responseType==="json"?(reply.status?(()=>{try{return JSON.parse(this.responseText)}catch{return null}})():null):this.responseText;
      this.readyState=4;this.dispatchEvent(new Event("readystatechange"));
      if(this.status)this.dispatchEvent(new Event("load"));else this.dispatchEvent(new Event("error"));
      this.dispatchEvent(new Event("loadend"));
    },error=>{this.status=0;this.readyState=4;this.dispatchEvent(new Event("readystatechange"));this.dispatchEvent(new Event("error"));this.dispatchEvent(new Event("loadend"))})}
    abort(){if(this._requestId)networkPending.delete(this._requestId);this._requestId=0;this.readyState=0;this.status=0;this.dispatchEvent(new Event("abort"))}
    overrideMimeType(){}
  };
  function completeNetwork(payload){
    let replies;try{replies=JSON.parse(String(payload||"[]"))}catch(error){log("Network response",error?.message||error);return}
    if(!Array.isArray(replies))return;
    for(const reply of replies){const pending=networkPending.get(Number(reply.id));if(!pending)continue;networkPending.delete(Number(reply.id));
      if(!reply.status){pending.reject(new TypeError(String(reply.error||"Network request failed")))}else pending.resolve(reply);
    }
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
  globalThis.MutationObserver=class {
    constructor(callback){if(typeof callback!=="function")throw TypeError("MutationObserver callback must be a function");this.callback=callback;this.targets=new Map();this.records=[];this.scheduled=false;this.api=this;observers.add(this)}
    observe(target,options={}){
      if(!(target instanceof Element||target instanceof Text))throw TypeError("MutationObserver target must be a node");
      const attributes=options.attributes??(!!options.attributeOldValue||!!options.attributeFilter);
      const characterData=options.characterData??!!options.characterDataOldValue;
      const normalized={childList:!!options.childList,attributes:!!attributes,characterData:!!characterData,
        subtree:!!options.subtree,attributeOldValue:!!options.attributeOldValue,characterDataOldValue:!!options.characterDataOldValue,
        attributeFilter:Array.isArray(options.attributeFilter)?new Set(options.attributeFilter.map(v=>String(v).toLowerCase())):null};
      if(!normalized.childList&&!normalized.attributes&&!normalized.characterData)throw TypeError("At least one mutation type must be observed");
      if(normalized.attributeOldValue&&!normalized.attributes)throw TypeError("attributeOldValue requires attributes");
      if(normalized.characterDataOldValue&&!normalized.characterData)throw TypeError("characterDataOldValue requires characterData");
      this.targets.set(target,normalized);observers.add(this);
    }
    disconnect(){this.targets.clear();this.records.length=0;observers.delete(this)}
    takeRecords(){return this.records.splice(0,256)}
  };
  globalThis.AbortController=class {constructor(){this.signal={aborted:false,reason:undefined,addEventListener(){},removeEventListener(){}}}abort(reason){this.signal.aborted=true;this.signal.reason=reason}};
  function pack(el,depth=0){
    if(depth>32)throw Error("DOM depth exceeded");
    const attrs={...el.attrs};delete attrs["data-meow-event"];
    if(el.localName==="button"){const id=ids.get(el);activeButtons.set(id,el);attrs["data-meow-event"]=String(id)}
    return {tag:el.localName,attrs,children:el.childNodes.map(c=>c instanceof Text?{Text:String(c.textContent)}:{Element:pack(c,depth+1)})}
  }
  return (action,elapsed=now,networkPayload="")=>{
    now=elapsed;
    if(action===0){
      doc.readyState="interactive";doc.dispatchEvent(new Event("DOMContentLoaded"));
      doc.readyState="complete";win.dispatchEvent(new Event("load"));globalThis.onload?.();
    }else if(action>0){activeButtons.get(action)?.click()}
    else if(action===-3){fireTimer()}
    else if(action===-4){completeNetwork(networkPayload)}
    else if(action===-2){return nextDelay()}
    else {activeButtons=new Map();return JSON.stringify({root:pack(doc),logs,requests:networkQueue.splice(0,4)})}
  };
})
