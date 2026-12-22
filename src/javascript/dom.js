// Evaluated once per document. Only JSON crosses the renderer boundary.
((input,address="",styleInput="[]",recoverErrors=false,initialCookies="",httpOnlyCookies=[],colorScheme="light",parseHTML,randomBytes,resolveURL,parseDocument,parseCssDeclarations,parseCssRules,queryCssDOM,initialStorage="{}",encodeBinary,decodeBinary) => {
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
  const alphabet="ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  globalThis.btoa=value=>{
    const input=String(value);let output="";
    for(let i=0;i<input.length;i+=3){
      const a=input.charCodeAt(i),b=input.charCodeAt(i+1)||0,c=input.charCodeAt(i+2)||0;
      if(a>255||b>255||c>255)throw new DOMException("Invalid character","InvalidCharacterError");
      output+=alphabet[a>>2]+alphabet[((a&3)<<4)|(b>>4)]+(i+1<input.length?alphabet[((b&15)<<2)|(c>>6)]:"=")+(i+2<input.length?alphabet[c&63]:"=");
    }return output;
  };
  globalThis.atob=value=>{
    const input=String(value).replace(/[\t\n\f\r ]/g,"");
    if(input.length%4===1||!/^[A-Za-z0-9+/]*={0,2}$/.test(input)||input.includes("=")&&input.length%4!==0)throw new DOMException("Invalid base64","InvalidCharacterError");
    let out="",bits=0,count=0;
    for(const c of input.replace(/=+$/,"")){bits=(bits<<6)|alphabet.indexOf(c);count+=6;if(count>=8){count-=8;out+=String.fromCharCode((bits>>count)&255)}}
    return out;
  };
  globalThis.TextEncoder=class TextEncoder{
    get encoding(){return "utf-8"}
    encode(value=""){const out=[];for(const c of String(value)){let n=c.codePointAt(0);if(n>=0xd800&&n<=0xdfff)n=0xfffd;if(n<=127)out.push(n);else if(n<=2047)out.push(192|(n>>6),128|(n&63));else if(n<=65535)out.push(224|(n>>12),128|((n>>6)&63),128|(n&63));else out.push(240|(n>>18),128|((n>>12)&63),128|((n>>6)&63),128|(n&63));}return Uint8Array.from(out)}
    encodeInto(value,destination){let read=0,written=0;for(const c of String(value)){const bytes=this.encode(c);if(written+bytes.length>destination.length)break;destination.set(bytes,written);written+=bytes.length;read+=c.length}return {read,written}}
  };
  globalThis.TextDecoder=class TextDecoder{
    constructor(label="utf-8",options={}){if(!["utf-8","utf8","unicode-1-1-utf-8"].includes(String(label).trim().toLowerCase()))throw RangeError("Unsupported encoding");this.fatal=!!options.fatal;this.ignoreBOM=!!options.ignoreBOM;this.pending=[];this.started=false}
    get encoding(){return "utf-8"}
    decode(input=new Uint8Array(),options={}){
      const bytes=ArrayBuffer.isView(input)?new Uint8Array(input.buffer,input.byteOffset,input.byteLength):new Uint8Array(input);
      const data=this.pending.concat(Array.from(bytes));this.pending=[];let result="";
      const invalid=()=>{if(this.fatal)throw TypeError("Invalid UTF-8");result+="\ufffd"};
      for(let i=0;i<data.length;){
        const a=data[i++];if(a<128){result+=String.fromCharCode(a);continue}
        const size=a>=194&&a<=223?2:a>=224&&a<=239?3:a>=240&&a<=244?4:0;
        if(!size){invalid();continue}
        let code=a&((1<<(7-size))-1),valid=true;
        for(let j=1;j<size;j++){
          if(i>=data.length){if(options.stream){this.pending=data.slice(i-j);valid=false;break}invalid();valid=false;break}
          const b=data[i];
          if((b&192)!==128||j===1&&(a===224&&b<160||a===237&&b>=160||a===240&&b<144||a===244&&b>=144)){invalid();valid=false;break}
          code=(code<<6)|(b&63);i++;
        }
        if(valid)result+=String.fromCodePoint(code);
      }
      if(!this.started&&result){this.started=true;if(!this.ignoreBOM&&result.charCodeAt(0)===0xfeff)result=result.slice(1)}
      if(!options.stream){this.pending=[];this.started=false}return result;
    }
  };
  globalThis.crypto={
    getRandomValues(array){
      if(!ArrayBuffer.isView(array)||array instanceof DataView||array instanceof Float32Array||array instanceof Float64Array)throw TypeError("Expected an integer TypedArray");
      if(array.byteLength>65536)throw new DOMException("Random byte limit","QuotaExceededError");
      const data=randomBytes(array.byteLength);if(data.length!==array.byteLength)throw new DOMException("Random generator unavailable","OperationError");
      new Uint8Array(array.buffer,array.byteOffset,array.byteLength).set(data);return array;
    },
    randomUUID(){const b=this.getRandomValues(new Uint8Array(16));b[6]=(b[6]&15)|64;b[8]=(b[8]&63)|128;const h=Array.from(b,v=>v.toString(16).padStart(2,"0")).join("");return [h.slice(0,8),h.slice(8,12),h.slice(12,16),h.slice(16,20),h.slice(20)].join("-")}
  };
  const logs = [], ids = new WeakMap();
  const darkColorScheme=String(colorScheme).toLowerCase()==="dark";
  const stringify=JSON.stringify.bind(JSON);
  let serial = 0, activeButtons = new Map();
  const networkQueue = [], networkPending = new Map();
  const mediaOps=[];let mediaBytes=0,mediaSerial=0,mediaTrackSerial=0;
  const cookieWrites=[];
  const storageWrites=[];
  let pendingNavigation=null;
  let documentReady=false;const insertedScripts=new WeakSet();
  const customDefinitions=new Map(),customWaiters=new Map(),customUpgraded=new WeakSet(),customConnected=new WeakSet(),constructionStack=[],shadowRoots=new WeakMap();
  let networkSerial = 0, networkTotal = 0;
  // Time comes from Rust's monotonic clock. A timer never owns a native thread.
  let now = 0, timerSerial = 0, runningTimer = null;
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
  const timeOrigin=Date.now();
  const navigationTiming={name:String(address||""),entryType:"navigation",startTime:0,duration:0,type:"navigate",redirectCount:0,
    fetchStart:0,responseStart:0,responseEnd:0,domInteractive:0,domContentLoadedEventStart:0,domContentLoadedEventEnd:0,domComplete:0,loadEventStart:0,loadEventEnd:0};
  const performanceEntries=[];
  const performanceObservers=new Set();
  function performanceEntry(entry){
    performanceEntries.push(entry);if(performanceEntries.length>256)performanceEntries.shift();
    for(const observer of performanceObservers)observer._record(entry);
    return entry;
  }
  globalThis.performance={now:()=>now,timeOrigin,get timing(){return {navigationStart:timeOrigin,responseStart:timeOrigin,responseEnd:timeOrigin,domInteractive:navigationTiming.domInteractive?timeOrigin+navigationTiming.domInteractive:0,domContentLoadedEventStart:navigationTiming.domContentLoadedEventStart?timeOrigin+navigationTiming.domContentLoadedEventStart:0,loadEventEnd:navigationTiming.loadEventEnd?timeOrigin+navigationTiming.loadEventEnd:0}},
    getEntries(){return [{...navigationTiming},...performanceEntries]},
    getEntriesByType(type){return this.getEntries().filter(entry=>entry.entryType===String(type))},
    getEntriesByName(name,type){return this.getEntries().filter(entry=>entry.name===String(name)&&(type===undefined||entry.entryType===type))},
    mark(name,options={}){return performanceEntry({name:String(name),entryType:"mark",startTime:Math.max(0,Number(options.startTime??now)),duration:0,detail:options.detail??null})},
    measure(name,start,end){const point=(value,fallback)=>{if(value===undefined)return fallback;if(typeof value==="number")return value;const entry=performance.getEntriesByName(value,"mark").at(-1);if(!entry)throw new DOMException("Unknown performance mark","SyntaxError");return entry.startTime};let from,to,detail=null;if(start&&typeof start==="object"){from=point(start.start,0);to=point(start.end,start.duration===undefined?now:from+Number(start.duration));detail=start.detail??null}else{from=point(start,0);to=point(end,now)}return performanceEntry({name:String(name),entryType:"measure",startTime:from,duration:Math.max(0,to-from),detail})},
    clearMarks(name){for(let i=performanceEntries.length-1;i>=0;i--)if(performanceEntries[i].entryType==="mark"&&(name===undefined||performanceEntries[i].name===String(name)))performanceEntries.splice(i,1)},
    clearMeasures(name){for(let i=performanceEntries.length-1;i>=0;i--)if(performanceEntries[i].entryType==="measure"&&(name===undefined||performanceEntries[i].name===String(name)))performanceEntries.splice(i,1)},
    clearResourceTimings(){},setResourceTimingBufferSize(){},toJSON(){return {timeOrigin}}
  };
  globalThis.queueMicrotask = fn => {
    if(typeof fn !== "function") throw TypeError("Expected a microtask callback");
    Promise.resolve().then(fn);
  };
  globalThis.PerformanceObserver=class PerformanceObserver{
    static get supportedEntryTypes(){return ["navigation","mark","measure"]}
    constructor(callback){if(typeof callback!=="function")throw TypeError("Expected observer callback");this.callback=callback;this.entryTypes=new Set();this.pending=[];this.scheduled=false}
    observe(options={}){this.entryTypes=new Set(options.entryTypes||[options.type].filter(Boolean));if(performanceObservers.size>=32&&!performanceObservers.has(this))throw RangeError("Observer limit");performanceObservers.add(this);if(options.buffered)for(const entry of performance.getEntries())this._record(entry)}
    disconnect(){performanceObservers.delete(this);this.pending.length=0}
    takeRecords(){return this.pending.splice(0)}
    _record(entry){if(!this.entryTypes.has(entry.entryType)||this.pending.length>=128)return;this.pending.push({...entry});if(!this.scheduled){this.scheduled=true;queueMicrotask(()=>{this.scheduled=false;const entries=this.takeRecords();if(entries.length)safely(()=>this.callback({getEntries:()=>entries.slice(),getEntriesByType:t=>entries.filter(e=>e.entryType===t),getEntriesByName:n=>entries.filter(e=>e.name===n)},this))})}}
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
    runningTimer=chosen;
    t.fn.apply(globalThis,t.animation ? [now] : t.args);
    runningTimer=null;
  }
  function nextDelay(){
    let next = Infinity;
    for(const t of timers.values()) next = Math.min(next,t.due);
    if(networkQueue.length||mediaOps.length)return 16;
    return next === Infinity ? 4294967295 : Math.max(16,Math.min(2147483647,Math.ceil(next-now)));
  }
  function log(...args) {
    if(logs.length === 32) logs.shift();
    logs.push(args.map(x => String(x).slice(0,256)).join(" ").slice(0,512));
  }
  globalThis.console = {log, info:log, warn:log, error:log};
  globalThis.window = globalThis;globalThis.self=globalThis;globalThis.top=globalThis;globalThis.parent=globalThis;
  function reportError(error){log("JavaScript:",error?.message||error)}
  function safely(fn){try{return fn()}catch(error){if(!recoverErrors)throw error;reportError(error)}}
  class Events {
    #listeners = null;
    addEventListener(name, fn, opts) {
      if(typeof fn!=="function"&&typeof fn?.handleEvent!=="function")return;
      name=String(name);const capture=typeof opts==="boolean"?opts:!!opts?.capture;
      this.#listeners??=new Map();
      if(!this.#listeners.has(name))this.#listeners.set(name,[]);
      const listeners=this.#listeners.get(name);
      if(!listeners.some(item=>item.fn===fn&&item.capture===capture))listeners.push({fn,capture,once:!!opts?.once});
    }
    removeEventListener(name, fn, opts){
      const capture=typeof opts==="boolean"?opts:!!opts?.capture;
      const listeners=this.#listeners?.get(String(name));
      if(listeners)this.#listeners.set(String(name),listeners.filter(item=>item.fn!==fn||item.capture!==capture));
    }
    #invoke(e,capture){
      const current=this===win?globalThis:this;
      e.currentTarget=current;
      for(const item of [...(this.#listeners?.get(e.type)||[])]){
        if(item.capture!==capture||e.immediateStopped)continue;
        if(item.once)this.removeEventListener(e.type,item.fn,capture);
        safely(()=>typeof item.fn==="function"?item.fn.call(current,e):item.fn.handleEvent(e));
      }
      if(!capture&&!e.immediateStopped){
        const handler=current["on"+e.type];
        if(typeof handler==="function"&&safely(()=>handler.call(current,e))===false)e.preventDefault();
      }
    }
    dispatchEvent(e) {
      if(!(e instanceof Event))throw TypeError("Expected an Event");
      e.target=this===win?globalThis:this;
      const path=[];
      for(let parent=this.parentNode;parent;parent=parent.parentNode)path.push(parent);
      if(path.at(-1)===doc||this===doc)path.push(win);
      e._path=[e.target,...path.map(node=>node===win?globalThis:node)];
      e.eventPhase=1;
      for(let i=path.length-1;i>=0&&!e.cancelBubble;i--)path[i].#invoke(e,true);
      if(!e.cancelBubble){e.eventPhase=2;this.#invoke(e,true);if(!e.immediateStopped)this.#invoke(e,false)}
      if(e.bubbles){e.eventPhase=3;for(const parent of path){if(e.cancelBubble)break;parent.#invoke(e,false)}}
      e.eventPhase=0;e.currentTarget=null;
      return !e.defaultPrevented;
    }
  }
  globalThis.EventTarget=Events;
  globalThis.Event = class Event {
    constructor(type,opts={}){this.type=String(type);this.target=null;this.currentTarget=null;this.eventPhase=0;this.cancelBubble=false;this.bubbles=!!opts.bubbles;this.cancelable=!!opts.cancelable;this.composed=!!opts.composed;this.defaultPrevented=false;this.timeStamp=now}
    composedPath(){return (this._path||[]).slice()}
    preventDefault(){if(this.cancelable)this.defaultPrevented=true}
    stopPropagation(){this.cancelBubble=true}
    stopImmediatePropagation(){this.immediateStopped=true;this.cancelBubble=true}
  };
  Object.assign(Event,{NONE:0,CAPTURING_PHASE:1,AT_TARGET:2,BUBBLING_PHASE:3});
  globalThis.CustomEvent=class CustomEvent extends Event {constructor(type,opts={}){super(type,opts);this.detail=opts.detail??null}};
  globalThis.MessageEvent=class MessageEvent extends Event {constructor(type,opts={}){super(type,opts);this.data=opts.data??null;this.origin=String(opts.origin||"");this.lastEventId=String(opts.lastEventId||"");this.source=opts.source??null;this.ports=Array.from(opts.ports||[])}}
  globalThis.MouseEvent=class MouseEvent extends Event {constructor(type,opts={}){super(type,opts);Object.assign(this,{button:opts.button||0,buttons:opts.buttons||0,clientX:opts.clientX||0,clientY:opts.clientY||0,screenX:opts.screenX||0,screenY:opts.screenY||0,ctrlKey:!!opts.ctrlKey,shiftKey:!!opts.shiftKey,altKey:!!opts.altKey,metaKey:!!opts.metaKey})}};
  globalThis.KeyboardEvent=class KeyboardEvent extends Event {constructor(type,opts={}){super(type,opts);Object.assign(this,{key:opts.key||"",code:opts.code||"",keyCode:opts.keyCode||0,which:opts.which||opts.keyCode||0,ctrlKey:!!opts.ctrlKey,shiftKey:!!opts.shiftKey,altKey:!!opts.altKey,metaKey:!!opts.metaKey,repeat:!!opts.repeat})}};
  globalThis.InputEvent=class InputEvent extends Event {constructor(type,opts={}){super(type,opts);this.data=opts.data??null;this.inputType=opts.inputType||"";this.isComposing=!!opts.isComposing}};
  const win = new Events();
  globalThis.addEventListener = win.addEventListener.bind(win);
  globalThis.removeEventListener = win.removeEventListener.bind(win);
  globalThis.dispatchEvent = win.dispatchEvent.bind(win);
  function cloneMessage(value){
    const seen=new Map();let budget=0,bytes=0;
    const charge=size=>{bytes+=size;if(bytes>2*1024*1024)throw new DOMException("Message too large","DataCloneError")};
    function clone(v,depth){
      if(depth>64||++budget>100000)throw new DOMException("Message too large","DataCloneError");
      if(v===null||["undefined","boolean","number","bigint","string"].includes(typeof v)){if(typeof v==="string")charge(v.length*2);return v}
      if(typeof v!=="object")throw new DOMException("Unsupported clone value","DataCloneError");
      if(seen.has(v))return seen.get(v);
      if(v instanceof ArrayBuffer){charge(v.byteLength);const copy=v.slice(0);seen.set(v,copy);return copy}
      if(ArrayBuffer.isView(v)){const buffer=clone(v.buffer,depth+1),copy=v instanceof DataView?new DataView(buffer,v.byteOffset,v.byteLength):new v.constructor(buffer,v.byteOffset,v.length);seen.set(v,copy);return copy}
      if(v instanceof Date)return new Date(v.getTime());if(v instanceof RegExp)return new RegExp(v.source,v.flags);
      if(v instanceof Map){const copy=new Map();seen.set(v,copy);for(const [k,val] of v)copy.set(clone(k,depth+1),clone(val,depth+1));return copy}
      if(v instanceof Set){const copy=new Set();seen.set(v,copy);for(const val of v)copy.add(clone(val,depth+1));return copy}
      if(!Array.isArray(v)&&Object.getPrototypeOf(v)!==Object.prototype&&Object.getPrototypeOf(v)!==null)throw new DOMException("Unsupported clone object","DataCloneError");
      const copy=Array.isArray(v)?[]:{};seen.set(v,copy);for(const key of Object.keys(v))Object.defineProperty(copy,key,{value:clone(v[key],depth+1),writable:true,enumerable:true,configurable:true});return copy;
    }return clone(value,0)
  }
  globalThis.structuredClone=(value,options={})=>{if(options.transfer?.length)throw new DOMException("Transfer is unavailable","DataCloneError");return cloneMessage(value)};
  globalThis.MessagePort=class MessagePort extends Events{
    constructor(){super();this._peer=null;this._queue=[];this._started=false;this._closed=false;this._timer=null;this._handler=null}
    get onmessage(){return this._handler}set onmessage(fn){this._handler=typeof fn==="function"?fn:null;this.start()}
    start(){if(this._closed)return;this._started=true;this._schedule()}
    close(){this._closed=true;this._queue.length=0;if(this._timer!==null)clearTimer(this._timer);this._timer=null;this._peer=null}
    postMessage(value,transfer=[]){if(transfer?.length)throw new DOMException("Transfer is unavailable","DataCloneError");const peer=this._peer;if(!peer||this._closed||peer._closed)return;if(peer._queue.length>=128)throw new DOMException("Message queue limit","QuotaExceededError");peer._queue.push(cloneMessage(value));peer._schedule()}
    _schedule(){if(!this._started||this._closed||!this._queue.length||this._timer!==null)return;this._timer=addTimer(()=>{this._timer=null;if(!this._closed)this.dispatchEvent(new MessageEvent("message",{data:this._queue.shift()}));this._schedule()},0,false,[])}
  };
  globalThis.MessageChannel=class MessageChannel{constructor(){this.port1=new MessagePort();this.port2=new MessagePort();this.port1._peer=this.port2;this.port2._peer=this.port1}};
  globalThis.postMessage=(value,targetOrigin="*")=>{const origin=location.origin;if(typeof targetOrigin==="object")targetOrigin=targetOrigin.targetOrigin??"/";if(!["*","/",origin].includes(String(targetOrigin)))return;const data=cloneMessage(value);addTimer(()=>win.dispatchEvent(new MessageEvent("message",{data,origin,source:globalThis})),0,false,[])};
  function styleFor(node){
    let previous=null,parsed=new Map();
    const fields=()=>{
      const raw=node.getAttribute("style")||"";
      if(raw!==previous){parsed=new Map();for(const [name,value,important] of cssDeclarations(raw)){if(important||!parsed.get(name)?.important)parsed.set(name,{value,important})}previous=raw}
      return parsed;
    };
    const key=k=>String(k).startsWith("--")?String(k):String(k).replace(/[A-Z]/g,c=>"-"+c.toLowerCase());
    const serialise=map=>[...map].map(([name,item])=>name+":"+item.value+(item.important?" !important":"")).join("; ");
    const api={
      get cssText(){return serialise(fields())},
      set cssText(v){node.setAttribute("style",String(v??""))},
      get length(){return fields().size},
      item(i){return [...fields().keys()][Number(i)]||""},
      getPropertyValue(k){return fields().get(key(k))?.value||""},
      getPropertyPriority(k){return fields().get(key(k))?.important?"important":""},
      setProperty(k,v,priority=""){
        k=key(k);const map=fields();
        if(v===""||v==null)map.delete(k);
        else{
          if(priority!==""&&String(priority).toLowerCase()!=="important")return;
          const declaration=cssDeclarations(k+":"+String(v)+(priority?" !important":""));
          if(declaration.length!==1||declaration[0][0]!==k)return;
          map.set(k,{value:declaration[0][1],important:declaration[0][2]});
        }
        node.setAttribute("style",serialise(map));
      },
      removeProperty(k){const value=api.getPropertyValue(k);api.setProperty(k,"");return value},
      [Symbol.iterator](){return fields().keys()}
    };
    return new Proxy(api,{
      get:(o,k)=>k in o?o[k]:typeof k==="string"?api.getPropertyValue(k):undefined,
      set:(o,k,v)=>{if(k in o){Reflect.set(o,k,v);return true}api.setProperty(k,v);return true}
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
        if(kind==="#"?el.id!==m[0]:!el.className.split(/\s+/).includes(m[0]))return false;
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
  const selectorCache=new Map();
  function selectorParts(selector){
    selector=String(selector);
    if(selector.length>4096)return [];
    if(selectorCache.has(selector))return selectorCache.get(selector);
    const groups=splitSelector(selector,c=>c===",").map(group=>{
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
      return {parts,relations};
    }).filter(({parts,relations})=>parts.length&&relations.length===parts.length-1);
    if(selectorCache.size>=256)selectorCache.clear();
    selectorCache.set(selector,groups);return groups;
  }
  function matches(el,selector){
    return selectorParts(selector).some(({parts,relations})=>{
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
  let nativeQueryVersion=-1,nativeQueryTree="",nativeQueryNodes=[],nativeQueryCache=new Map();
  function nativeQuery(selector){
    if(!/:has\(|:nth-(?:last-)?child\([^)]*\bof\b|:is\(|:where\(|:not\(|\\/.test(selector)||selector.includes(":scope"))return null;
    if(nativeQueryVersion!==styleVersion){
      nativeQueryVersion=styleVersion;nativeQueryCache.clear();nativeQueryNodes=[];
      const root={tag:"#document",attrs:{},children:[]},stack=[[doc,root,0]];
      while(stack.length&&nativeQueryNodes.length<30000){
        const [node,out,depth]=stack.pop();nativeQueryNodes.push(node);
        if(depth>=32)continue;
        // Push in reverse order, but attach children in document order.
        const pending=[];
        for(const child of node.childNodes||[]){
          if(child instanceof Text){out.children.push({Text:child.data?" ": ""});continue}
          if(!(child instanceof Element))continue;
          const element={tag:child.localName,attrs:child.attrs,children:[]};out.children.push({Element:element});pending.push([child,element,depth+1]);
        }
        for(let i=pending.length-1;i>=0;i--)stack.push(pending[i]);
      }
      // Do not use a partially indexed tree if the node count was exceeded.
      nativeQueryTree=stack.length?"":JSON.stringify(root);
      if(nativeQueryTree.length>2*1024*1024)nativeQueryTree="";
    }
    if(!nativeQueryTree)return null;
    if(nativeQueryCache.has(selector))return nativeQueryCache.get(selector);
    const response=queryCssDOM(nativeQueryTree,selector);
    if(response==null)return null;
    const nodes=JSON.parse(response).map(index=>nativeQueryNodes[index]).filter(Boolean);
    if(nativeQueryCache.size>=128)nativeQueryCache.clear();nativeQueryCache.set(selector,nodes);return nodes;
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
    if(!documentReady)return;
    if(type==="childList"){
      for(const node of detail.removedNodes||[])customConnection(node,false);
      for(const node of detail.addedNodes||[])customConnection(node,node.isConnected);
    }
    if(type==="attributes"&&customUpgraded.has(target)){
      const ctor=customDefinitions.get(target.localName);
      if(ctor&&Array.from(ctor.observedAttributes||[]).includes(detail.attributeName)&&typeof target.attributeChangedCallback==="function")
        safely(()=>target.attributeChangedCallback(detail.attributeName,detail.oldValue??null,target.getAttribute(detail.attributeName)));
    }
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
  class Node extends Events {
    get ownerDocument(){return this.nodeType===9?null:doc}
    get isConnected(){return this.getRootNode({composed:true})===doc}
    getRootNode(options={}){let node=this;while(node.parentNode)node=node.parentNode;return options.composed&&node instanceof ShadowRoot?node.host.getRootNode(options):node}
    contains(other){for(let node=other;node;node=node.parentNode)if(node===this)return true;return false}
    hasChildNodes(){return !!this.childNodes?.length}
    get parentElement(){return this.parentNode instanceof Element?this.parentNode:null}
    isSameNode(other){return this===other}
    compareDocumentPosition(other){
      if(!(other instanceof Node))throw TypeError("Expected Node");if(this===other)return 0;
      if(this.contains(other))return 4|16;if(other.contains(this))return 2|8;
      const a=[],b=[];for(let n=this;n;n=n.parentNode)a.unshift(n);for(let n=other;n;n=n.parentNode)b.unshift(n);
      if(a[0]!==b[0])return 1|32|4;
      let i=0;while(a[i]===b[i])i++;const siblings=a[i-1].childNodes;return siblings.indexOf(a[i])<siblings.indexOf(b[i])?4:2;
    }
    cloneNode(deep=false){
      if(this instanceof Text)return new Text(this.data);
      if(this instanceof Comment)return new Comment(this.data);
      const copy=this.nodeType===11?new DocumentFragment():createElement(this.localName,this.attrs,this.namespaceURI);
      if(deep){const source=this.localName==="template"?this.content:this;const target=copy.localName==="template"?copy.content:copy;for(const child of source.childNodes)target.appendChild(child.cloneNode(true));}
      return copy;
    }
  }
  const nodeConstants={ELEMENT_NODE:1,TEXT_NODE:3,CDATA_SECTION_NODE:4,PROCESSING_INSTRUCTION_NODE:7,
    COMMENT_NODE:8,DOCUMENT_NODE:9,DOCUMENT_TYPE_NODE:10,DOCUMENT_FRAGMENT_NODE:11,
    DOCUMENT_POSITION_DISCONNECTED:1,DOCUMENT_POSITION_PRECEDING:2,DOCUMENT_POSITION_FOLLOWING:4,
    DOCUMENT_POSITION_CONTAINS:8,DOCUMENT_POSITION_CONTAINED_BY:16,DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC:32};
  Object.assign(Node,nodeConstants);Object.assign(Node.prototype,nodeConstants);
  globalThis.Node=Node;
  class NodeList extends Array {item(index){return this[Number(index)]??null}}
  class HTMLCollection extends NodeList {namedItem(name){return this.find(node=>node.id===String(name)||node.name===String(name))??null}}
  globalThis.NodeList=NodeList;globalThis.HTMLCollection=HTMLCollection;
  class CharacterData extends Node {
    constructor(s){super();this._text=String(s);this.parentNode=null}
    get textContent(){return this._text}
    set textContent(value){const old=this._text;this._text=String(value??"");if(old!==this._text)notifyMutation(this,"characterData",{oldValue:old})}
    get data(){return this.textContent} set data(v){this.textContent=v}
    get nodeValue(){return this.textContent} set nodeValue(v){this.textContent=v}
    get length(){return this.textContent.length}
    get nextSibling(){const a=this.parentNode?.childNodes||[];return a[a.indexOf(this)+1]||null}
    get previousSibling(){const a=this.parentNode?.childNodes||[];return a[a.indexOf(this)-1]||null}
    _offset(value){const offset=Number(value)>>>0;if(offset>this.length)throw new DOMException("Invalid text offset","IndexSizeError");return offset}
    substringData(offset,count){return this.data.slice(this._offset(offset),this._offset(offset)+(Number(count)>>>0))}
    appendData(value){this.data+=String(value)}
    insertData(offset,value){this.replaceData(offset,0,value)}
    deleteData(offset,count){this.replaceData(offset,count,"")}
    replaceData(offset,count,value){offset=this._offset(offset);this.data=this.data.slice(0,offset)+String(value)+this.data.slice(offset+(Number(count)>>>0))}
    before(...nodes){if(this.parentNode)for(const n of nodes)this.parentNode.insertBefore(n instanceof Node?n:new Text(String(n)),this)}
    after(...nodes){const parent=this.parentNode;if(parent){const next=this.nextSibling;for(const n of nodes)parent.insertBefore(n instanceof Node?n:new Text(String(n)),next)}}
    replaceWith(...nodes){this.before(...nodes);this.remove()}
    remove(){this.parentNode?.removeChild(this)}
  }
  class Text extends CharacterData {
    constructor(s=""){super(s)}
    get nodeType(){return 3}get nodeName(){return "#text"}
    splitText(offset){offset=this._offset(offset);const rest=new Text(this.data.slice(offset));this.data=this.data.slice(0,offset);if(this.parentNode)this.parentNode.insertBefore(rest,this.nextSibling);return rest}
    get wholeText(){let node=this,text=this.data;while(node.previousSibling instanceof Text){node=node.previousSibling;text=node.data+text}node=this;while(node.nextSibling instanceof Text){node=node.nextSibling;text+=node.data}return text}
  }
  class ParentNode extends Node {
    constructor(tag,attrs={}){
      super();this.localName=String(tag).toLowerCase();this.tagName=this.localName.toUpperCase();
      this.attrs=Object.assign(Object.create(null),attrs);this.childNodes=new NodeList();this.parentNode=null;
      ids.set(this,++serial);
    }
    get style(){return this._style??=styleFor(this)}
    get classList(){
      if(this._classList)return this._classList;
      const node=this;
      const names=()=>new Set(this.className.split(/\s+/).filter(Boolean));
      return this._classList={
        contains:k=>names().has(k),
        item:i=>[...names()][Number(i)]??null,
        replace:(old,next)=>{const set=names();if(!set.delete(old))return false;set.add(next);this.className=[...set].join(" ");return true},
        get value(){return node.className},
        get length(){return names().size},
        [Symbol.iterator]:()=>names().values(),
        add:(...keys)=>{const s=names();keys.forEach(k=>s.add(k));this.className=[...s].join(" ")},
        remove:(...keys)=>{const s=names();keys.forEach(k=>s.delete(k));this.className=[...s].join(" ")},
        toggle:(k,force)=>{const on=force===undefined?!names().has(k):!!force;this.classList[on?"add":"remove"](k);return on}
      };
    }
    get children(){return HTMLCollection.from(this.childNodes.filter(n=>n instanceof Element))}
    get firstChild(){return this.childNodes[0]||null}
    get lastChild(){return this.childNodes.at(-1)||null}
    get nextSibling(){const a=this.parentNode?.childNodes||[];return a[a.indexOf(this)+1]||null}
    get previousSibling(){const a=this.parentNode?.childNodes||[];return a[a.indexOf(this)-1]||null}
    get textContent(){return this.childNodes.filter(n=>!(n instanceof Comment)).map(n=>n.textContent).join("")}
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
    get href(){const value=this.getAttribute("href");return value===null?"":new URL(value,doc.baseURI).href} set href(v){this.setAttribute("href",v)}
    get src(){const value=this.getAttribute("src");return value===null?"":new URL(value,doc.baseURI).href} set src(v){this.setAttribute("src",v)}
    get alt(){return this.getAttribute("alt")||""} set alt(v){this.setAttribute("alt",v)}
    get placeholder(){return this.getAttribute("placeholder")||""} set placeholder(v){this.setAttribute("placeholder",v)}
    get parentElement(){return this.parentNode instanceof Element?this.parentNode:null}
    get firstElementChild(){return this.children[0]||null}
    get lastElementChild(){return this.children.at(-1)||null}
    get childElementCount(){return this.children.length}
    get nextElementSibling(){const a=this.parentElement?.children||[];return a[a.indexOf(this)+1]||null}
    get previousElementSibling(){const a=this.parentElement?.children||[];return a[a.indexOf(this)-1]||null}
    get nodeType(){return 1} get nodeName(){return this.tagName}
    get dataset(){return new Proxy({}, {get:(_,k)=>this.getAttribute("data-"+String(k).replace(/[A-Z]/g,c=>"-"+c.toLowerCase())),set:(_,k,v)=>{this.setAttribute("data-"+String(k).replace(/[A-Z]/g,c=>"-"+c.toLowerCase()),v);return true},deleteProperty:(_,k)=>{this.removeAttribute("data-"+String(k).replace(/[A-Z]/g,c=>"-"+c.toLowerCase()));return true}})}
    get innerHTML(){return this.childNodes.map(n=>n instanceof Text?escapeHTML(n.textContent):n.outerHTML).join("")}
    set innerHTML(v){this.replaceChildren(...parseFragment(String(v??""),this))}
    get outerHTML(){const attrs=Object.entries(this.attrs).map(([k,v])=>" "+k+"=\""+escapeHTML(String(v)).replaceAll("\"","&quot;")+"\"").join("");return "<"+this.localName+attrs+">"+(voidElements.has(this.localName)?"":this.innerHTML+"</"+this.localName+">")}
    getAttribute(k){return this.attrs[String(k).toLowerCase()]??null}
    hasAttribute(k){return this.getAttribute(k)!==null}
    setAttribute(k,v){k=String(k).toLowerCase();const old=this.attrs[k]??null;const value=String(v);this.attrs[k]=value;if(old!==value)notifyMutation(this,"attributes",{attributeName:k,oldValue:old});if(k==="src"){scheduleInsertedScripts(this);if(this instanceof HTMLMediaElement)attachMediaSource(this,value)}}
    removeAttribute(k){k=String(k).toLowerCase();if(Object.prototype.hasOwnProperty.call(this.attrs,k)){const old=this.attrs[k];delete this.attrs[k];notifyMutation(this,"attributes",{attributeName:k,oldValue:old})}}
    toggleAttribute(k,force){const has=this.hasAttribute(k),next=force===undefined?!has:!!force;if(next)this.setAttribute(k,"");else this.removeAttribute(k);return next}
    appendChild(node){
      if(node instanceof DocumentFragment){for(const child of [...node.childNodes])this.appendChild(child);return node}
      if(!(node instanceof Node)||node.nodeType===9)throw TypeError("Expected a node");
      for(let p=this;p;p=p.parentNode)if(p===node)throw Error("Cyclic tree");
      const previous=this.lastChild;node.remove();node.parentNode=this;this.childNodes.push(node);
      notifyMutation(this,"childList",{addedNodes:[node],previousSibling:previous,nextSibling:null});scheduleInsertedScripts(node);return node;
    }
    append(...nodes){for(const n of nodes)this.appendChild(typeof n==="string"?new Text(n):n)}
    prepend(...nodes){for(const n of [...nodes].reverse())this.insertBefore(typeof n==="string"?new Text(n):n,this.firstChild)}
    before(...nodes){if(this.parentNode)for(const n of nodes)this.parentNode.insertBefore(typeof n==="string"?new Text(n):n,this)}
    after(...nodes){if(this.parentNode){let ref=this.nextSibling;for(const n of nodes)this.parentNode.insertBefore(typeof n==="string"?new Text(n):n,ref)}}
    replaceChildren(...nodes){const removed=this.childNodes.slice();for(const n of removed)n.parentNode=null;this.childNodes=new NodeList();if(removed.length)notifyMutation(this,"childList",{removedNodes:removed,previousSibling:null,nextSibling:null});this.append(...nodes)}
    insertBefore(node,reference){
      if(reference===null||reference===undefined)return this.appendChild(node);
      if(node instanceof DocumentFragment){for(const child of [...node.childNodes])this.insertBefore(child,reference);return node}
      if(!(node instanceof Node)||node.nodeType===9)throw TypeError("Expected a node");
      for(let p=this;p;p=p.parentNode)if(p===node)throw Error("Cyclic tree");
      if(!this.childNodes.includes(reference))throw Error("Reference is not a child");
      if(node===reference)return node;
      node.remove();const i=this.childNodes.indexOf(reference),previous=this.childNodes[i-1]||null;
      node.parentNode=this;this.childNodes.splice(i,0,node);
      notifyMutation(this,"childList",{addedNodes:[node],previousSibling:previous,nextSibling:reference});scheduleInsertedScripts(node);return node;
    }
    replaceChild(node,old){
      if(node===old)return old;if(!this.childNodes.includes(old))throw Error("Not a child");
      if(node instanceof DocumentFragment){this.insertBefore(node,old);this.removeChild(old);return old}
      if(!(node instanceof Node)||node.nodeType===9)throw TypeError("Expected a node");
      for(let p=this;p;p=p.parentNode)if(p===node)throw Error("Cyclic tree");
      node.remove();const i=this.childNodes.indexOf(old),previous=this.childNodes[i-1]||null,next=this.childNodes[i+1]||null;
      this.childNodes[i]=node;node.parentNode=this;old.parentNode=null;
      notifyMutation(this,"childList",{addedNodes:[node],removedNodes:[old],previousSibling:previous,nextSibling:next});scheduleInsertedScripts(node);return old;
    }
    removeChild(n){const i=this.childNodes.indexOf(n);if(i<0)throw Error("Not a child");const previous=this.childNodes[i-1]||null,next=this.childNodes[i+1]||null;this.childNodes.splice(i,1);n.parentNode=null;
      notifyMutation(this,"childList",{removedNodes:[n],previousSibling:previous,nextSibling:next});return n}
    remove(){this.parentNode?.removeChild(this)}
    replaceWith(...nodes){if(this.parentNode){this.before(...nodes);this.remove()}}
    *descendants(){
      const pending=[...this.children].reverse();
      while(pending.length){const child=pending.pop();yield child;for(let i=child.childNodes.length-1;i>=0;i--){const nested=child.childNodes[i];if(nested instanceof Element)pending.push(nested)}}
    }
    matches(s){const native=this.getRootNode()===doc?nativeQuery(String(s)):null;return native?native.includes(this):matches(this,s)}
    closest(s){for(let p=this;p instanceof Element;p=p.parentNode)if(p.matches(s))return p;return null}
    contains(node){for(let p=node;p;p=p.parentNode)if(p===this)return true;return false}
    getElementsByTagName(tag){tag=String(tag).toLowerCase();return HTMLCollection.from([...this.descendants()].filter(n=>tag==="*"||n.localName===tag))}
    getElementsByClassName(names){const wanted=String(names).trim().split(/\s+/).filter(Boolean);return HTMLCollection.from([...this.descendants()].filter(n=>wanted.every(c=>n.classList.contains(c))))}
    querySelectorAll(s){const native=this.getRootNode()===doc?nativeQuery(String(s)):null;return NodeList.from(native?native.filter(n=>n!==this&&this.contains(n)):[...this.descendants()].filter(n=>matches(n,s)))}
    querySelector(s){const native=this.getRootNode()===doc?nativeQuery(String(s)):null;if(native)return native.find(n=>n!==this&&this.contains(n))||null;for(const n of this.descendants())if(matches(n,s))return n;return null}
    insertAdjacentHTML(position,html){const nodes=parseFragment(String(html),["beforebegin","afterend"].includes(position)?this.parentElement:this);if(position==="beforeend")this.append(...nodes);else if(position==="afterbegin")this.prepend(...nodes);else if(position==="beforebegin")this.before(...nodes);else if(position==="afterend")this.after(...nodes);else throw TypeError("Invalid position")}
    focus(){doc.activeElement=this;this.dispatchEvent(new Event("focus"))}
    blur(){if(doc.activeElement===this)doc.activeElement=doc.body;this.dispatchEvent(new Event("blur"))}
    click(){if(!this.disabled)this.dispatchEvent(new MouseEvent("click",{bubbles:true,cancelable:true}))}
  }
  class Element extends ParentNode {
    get attributes(){return Object.entries(this.attrs).map(([name,value])=>({name,value,nodeName:name,nodeValue:value,ownerElement:this}))}
    getAttributeNames(){return Object.keys(this.attrs)}
    hasAttributes(){return Object.keys(this.attrs).length>0}
    getAttributeNS(_namespace,name){return this.getAttribute(name)}
    setAttributeNS(_namespace,name,value){this.setAttribute(name,value)}
    removeAttributeNS(_namespace,name){this.removeAttribute(name)}
    hasAttributeNS(_namespace,name){return this.hasAttribute(name)}
    get baseURI(){return doc.baseURI}
    attachShadow(options={}){
      if(shadowRoots.has(this)||!["open","closed"].includes(options.mode))throw new DOMException("Invalid shadow root","NotSupportedError");
      const root=new ShadowRoot(this,options.mode,!!options.delegatesFocus);shadowRoots.set(this,root);return root;
    }
    get shadowRoot(){const root=shadowRoots.get(this);return root?.mode==="open"?root:null}
    get clientWidth(){return elementSize(this,"width")}
    get clientHeight(){return elementSize(this,"height")}
    get offsetWidth(){return this.clientWidth} get offsetHeight(){return this.clientHeight}
    get scrollWidth(){return this.clientWidth} get scrollHeight(){return this.clientHeight}
    get offsetTop(){return 0} get offsetLeft(){return 0}
    getBoundingClientRect(){return new DOMRect(0,0,this.clientWidth,this.clientHeight)}
    getClientRects(){return this.clientWidth&&this.clientHeight?[this.getBoundingClientRect()]:[]}
    scrollIntoView(){}
    get tabIndex(){return Number(this.getAttribute("tabindex")??-1)}
    set tabIndex(value){this.setAttribute("tabindex",value)}
    get scrollTop(){return this._scrollTop||0} set scrollTop(value){this._scrollTop=Number(value)||0}
    get scrollLeft(){return this._scrollLeft||0} set scrollLeft(value){this._scrollLeft=Number(value)||0}
  }
  class HTMLElement extends Element {
    constructor(tag,attrs={}){
      const existing=constructionStack.at(-1);
      if(existing){
        super(existing.localName,existing.attrs);constructionStack.pop();return existing;
      }
      super(tag||"div",attrs);
    }
  }
  class SVGElement extends Element {}
  class DocumentFragment extends ParentNode {
    constructor(){super("#fragment")}
    get nodeType(){return 11} get nodeName(){return "#document-fragment"}
  }
  class HTMLTemplateElement extends HTMLElement{
    constructor(attrs={}){super("template",attrs);this.content=new DocumentFragment()}
    get innerHTML(){return this.content.innerHTML}
    set innerHTML(value){this.content.innerHTML=String(value)}
  }
  class ShadowRoot extends DocumentFragment{
    constructor(host,mode,delegatesFocus){super();this.host=host;this.mode=mode;this.delegatesFocus=delegatesFocus;this.localName="#shadow-root"}
  }
  class Document extends ParentNode {
    constructor(){super("#document")}
    get nodeType(){return 9} get nodeName(){return "#document"}
    get ownerDocument(){return null}
  }
  class HTMLDocument extends Document {}
  class Comment extends CharacterData {
    constructor(value=""){super(value)}
    get nodeType(){return 8} get nodeName(){return "#comment"}
    get outerHTML(){return "<!--"+this.data+"-->"}
  }
  const htmlNamespace="http://www.w3.org/1999/xhtml",svgNamespace="http://www.w3.org/2000/svg";
  function upgradeCustom(element){
    const ctor=customDefinitions.get(element.localName);
    if(!ctor||customUpgraded.has(element))return;
    customUpgraded.add(element);
    const original=Object.getPrototypeOf(element),depth=constructionStack.length;
    try{
      Object.setPrototypeOf(element,ctor.prototype);constructionStack.push(element);
      const result=new ctor();
      if(result!==element)throw TypeError("Invalid custom element constructor");
      for(const name of ctor.observedAttributes||[]){if(element.hasAttribute(name)&&typeof element.attributeChangedCallback==="function")element.attributeChangedCallback(name,null,element.getAttribute(name))}
    }catch(error){Object.setPrototypeOf(element,original);customUpgraded.delete(element);reportError(error)}
    finally{constructionStack.length=depth}
  }
  function customConnection(root,connected){
    if(!(root instanceof Element))return;
    for(const element of [root,...root.descendants()]){
      if(connected){upgradeCustom(element);if(customUpgraded.has(element)&&!customConnected.has(element)){customConnected.add(element);if(typeof element.connectedCallback==="function")safely(()=>element.connectedCallback())}}
      else if(customConnected.has(element)){customConnected.delete(element);if(typeof element.disconnectedCallback==="function")safely(()=>element.disconnectedCallback())}
      const shadow=shadowRoots.get(element);if(shadow)for(const child of shadow.children)customConnection(child,connected);
    }
  }
  globalThis.CustomElementRegistry=class CustomElementRegistry{
    define(name,ctor,options={}){
      name=String(name);
      if(!/^[a-z][.0-9_a-z-]*-[.0-9_a-z-]*$/.test(name)||typeof ctor!=="function")throw new DOMException("Invalid custom element definition","SyntaxError");
      if(options.extends)throw new DOMException("Customized built-in elements are unsupported","NotSupportedError");
      if(customDefinitions.has(name)||[...customDefinitions.values()].includes(ctor)||customDefinitions.size>=512)throw new DOMException("Definition unavailable","NotSupportedError");
      customDefinitions.set(name,ctor);
      for(const element of doc.getElementsByTagName(name))customConnection(element,element.isConnected);
      customWaiters.get(name)?.forEach(resolve=>resolve(ctor));customWaiters.delete(name);
    }
    get(name){return customDefinitions.get(String(name))}
    whenDefined(name){name=String(name);if(customDefinitions.has(name))return Promise.resolve(customDefinitions.get(name));return new Promise(resolve=>{if(customWaiters.size>=512)throw RangeError("Custom element limit");const list=customWaiters.get(name)||[];list.push(resolve);customWaiters.set(name,list)})}
    upgrade(root){if(root instanceof Element)upgradeCustom(root);for(const element of root.descendants?.()||[])upgradeCustom(element)}
  };
  globalThis.customElements=new CustomElementRegistry();
  class HTMLMediaElement extends HTMLElement{
    constructor(tag,attrs={}){super(tag,attrs);this._volume=1;this._time=0;this.playbackRate=1}
    get paused(){return true} get ended(){return false} get duration(){return NaN}
    get readyState(){return 0} get networkState(){return this.src?1:0} get currentSrc(){return this.src||this.querySelector("source[src]")?.src||""}
    get controls(){return this.hasAttribute("controls")}set controls(v){this.toggleAttribute("controls",!!v)}
    get autoplay(){return this.hasAttribute("autoplay")}set autoplay(v){this.toggleAttribute("autoplay",!!v)}
    get loop(){return this.hasAttribute("loop")}set loop(v){this.toggleAttribute("loop",!!v)}
    get muted(){return this.hasAttribute("muted")}set muted(v){this.toggleAttribute("muted",!!v)}
    get volume(){return this._volume}set volume(v){v=Number(v);if(!(v>=0&&v<=1))throw new DOMException("Volume out of range","IndexSizeError");this._volume=v}
    get currentTime(){return this._time}set currentTime(v){this._time=Math.max(0,Number(v)||0)}
    get buffered(){return {length:0,start(){throw RangeError("No buffered range")},end(){throw RangeError("No buffered range")}}}
    canPlayType(type){return /^(video\/(mp4|webm|ogg)|audio\/(mpeg|mp4|webm|ogg|wav|aac))(;|$)/i.test(String(type))?"maybe":""}
    load(){this._time=0;this.dispatchEvent(new Event("loadstart"))}
    play(){return Promise.reject(new DOMException("Use the native media playback control","NotSupportedError"))}
    pause(){}
  }
  class HTMLVideoElement extends HTMLMediaElement{constructor(attrs={}){super("video",attrs)}get poster(){return this.getAttribute("poster")||""}set poster(v){this.setAttribute("poster",v)}get videoWidth(){return 0}get videoHeight(){return 0}}
  class HTMLAudioElement extends HTMLMediaElement{constructor(attrs={}){super("audio",attrs)}}
  for(const [name,value] of Object.entries({NETWORK_EMPTY:0,NETWORK_IDLE:1,NETWORK_LOADING:2,NETWORK_NO_SOURCE:3,HAVE_NOTHING:0,HAVE_METADATA:1,HAVE_CURRENT_DATA:2,HAVE_FUTURE_DATA:3,HAVE_ENOUGH_DATA:4})){HTMLMediaElement[name]=value;HTMLMediaElement.prototype[name]=value}
  Object.assign(globalThis,{ShadowRoot,HTMLMediaElement,HTMLVideoElement,HTMLAudioElement,HTMLTemplateElement});
  const constructors=new Map();
  for(const [tag,name] of Object.entries({html:"HTMLHtmlElement",head:"HTMLHeadElement",body:"HTMLBodyElement",div:"HTMLDivElement",span:"HTMLSpanElement",p:"HTMLParagraphElement",a:"HTMLAnchorElement",area:"HTMLAreaElement",img:"HTMLImageElement",input:"HTMLInputElement",textarea:"HTMLTextAreaElement",button:"HTMLButtonElement",form:"HTMLFormElement",select:"HTMLSelectElement",option:"HTMLOptionElement",script:"HTMLScriptElement",style:"HTMLStyleElement",link:"HTMLLinkElement",meta:"HTMLMetaElement",iframe:"HTMLIFrameElement",canvas:"HTMLCanvasElement",table:"HTMLTableElement",ul:"HTMLUListElement",ol:"HTMLOListElement",li:"HTMLLIElement"})){
    const Constructor=class extends HTMLElement {constructor(attrs={}){super(tag,attrs)}};
    Object.defineProperty(Constructor,"name",{value:name});
    constructors.set(tag,Constructor);globalThis[name]=Constructor;
  }
  function createElement(tag,attrs={},namespace=htmlNamespace){
    tag=String(tag).toLowerCase();
    const Constructor=tag==="video"?HTMLVideoElement:tag==="audio"?HTMLAudioElement:tag==="template"?HTMLTemplateElement:constructors.get(tag);
    const element=namespace===svgNamespace?new SVGElement(tag,attrs):Constructor?new Constructor(attrs):new HTMLElement(tag,attrs);
    element.namespaceURI=namespace;if(namespace===htmlNamespace&&customDefinitions.has(tag))upgradeCustom(element);return element;
  }
  Object.assign(globalThis,{Element,HTMLElement,SVGElement,Document,HTMLDocument,DocumentFragment,CharacterData,Text,Comment});
  globalThis.DOMRect=class DOMRect {
    constructor(x=0,y=0,width=0,height=0){Object.assign(this,{x,y,width,height})}
    get top(){return Math.min(this.y,this.y+this.height)}get left(){return Math.min(this.x,this.x+this.width)}
    get right(){return Math.max(this.x,this.x+this.width)}get bottom(){return Math.max(this.y,this.y+this.height)}
    toJSON(){return {x:this.x,y:this.y,width:this.width,height:this.height,top:this.top,left:this.left,right:this.right,bottom:this.bottom}}
  };
  function elementSize(el,axis){
    if(el===doc.body||el===doc.documentElement)return axis==="width"?innerWidth:innerHeight;
    const style=computedStyle(el);if(style.display==="none")return 0;
    const value=style.getPropertyValue(axis)||el.getAttribute(axis)||"";
    if(/^\d+(?:\.\d+)?(px)?$/.test(value))return Number.parseFloat(value);
    if(value.endsWith("%"))return (axis==="width"?innerWidth:innerHeight)*Number.parseFloat(value)/100;
    return axis==="width"?(style.display==="block"?innerWidth:Math.min(innerWidth,el.textContent.length*8)):el.textContent?20:0;
  }
  const voidElements=new Set(["area","base","br","col","embed","hr","img","input","link","meta","param","source","track","wbr"]);
  function escapeHTML(text){return String(text).replaceAll("&","&amp;").replaceAll("<","&lt;").replaceAll(">","&gt;")}
  function parseFragment(html,context){
    const root=inflate({children:JSON.parse(parseHTML(html,context?.localName||"body",context?.namespaceURI===svgNamespace))},context?.namespaceURI||htmlNamespace);
    for(const script of root.getElementsByTagName("script"))insertedScripts.add(script);
    return [...root.childNodes];
  }
  function inflate(raw,namespace=htmlNamespace){
    const root=new HTMLDocument(),pending=[[raw,root,namespace]];
    while(pending.length){
      const [input,parent,inherited]=pending.pop();
      for(const child of input.children){
        if(child.Element){
          const entry=child.Element,ns=entry.tag==="svg"?svgNamespace:inherited;
          const node=createElement(entry.tag,entry.attrs,ns);
          node.parentNode=parent;parent.childNodes.push(node);pending.push([entry,node.localName==="template"?node.content:node,ns]);
        }else{const node=child.Comment!==undefined?new Comment(child.Comment):new Text(child.Text);node.parentNode=parent;parent.childNodes.push(node)}
      }
    }
    return root;
  }
  const doc=globalThis.document=inflate(JSON.parse(input));
  globalThis.DOMParser=class DOMParser{
    parseFromString(input,type){if(type!=="text/html")throw TypeError("Unsupported document type");const raw=JSON.parse(parseDocument(String(input)));if(!raw.children)throw RangeError("Document size limit");const parsed=inflate(raw);Object.defineProperties(parsed,{body:{get:()=>parsed.querySelector("body")},head:{get:()=>parsed.querySelector("head")},documentElement:{get:()=>parsed.querySelector("html")},title:{get:()=>parsed.querySelector("title")?.textContent||""}});parsed.getElementById=id=>{for(const n of parsed.descendants())if(n.id===String(id))return n;return null};return parsed}
  };
  doc.createElement=tag=>createElement(tag);
  doc.createElementNS=(namespace,tag)=>createElement(tag,{},String(namespace||""));
  doc.createDocumentFragment=()=>new DocumentFragment();
  doc.createTextNode=s=>new Text(s);
  doc.createComment=s=>new Comment(s);
  doc.importNode=(node,deep=false)=>node.cloneNode(deep);
  doc.adoptNode=node=>{node.remove();return node};
  globalThis.NodeFilter={FILTER_ACCEPT:1,FILTER_REJECT:2,FILTER_SKIP:3,SHOW_ALL:0xffffffff,SHOW_ELEMENT:1,SHOW_ATTRIBUTE:2,SHOW_TEXT:4,SHOW_CDATA_SECTION:8,SHOW_PROCESSING_INSTRUCTION:64,SHOW_COMMENT:128,SHOW_DOCUMENT:256,SHOW_DOCUMENT_TYPE:512,SHOW_DOCUMENT_FRAGMENT:1024};
  function traversable(node,mask,filter){
    if(!(mask&(1<<(node.nodeType-1))))return NodeFilter.FILTER_SKIP;
    if(filter)return typeof filter==="function"?filter(node):filter.acceptNode(node);
    return NodeFilter.FILTER_ACCEPT;
  }
  function traversalNext(node,root,skip=false){
    if(!skip&&node.firstChild)return node.firstChild;
    while(node!==root){if(node.nextSibling)return node.nextSibling;node=node.parentNode;if(!node)return null}return null;
  }
  globalThis.TreeWalker=class TreeWalker{
    constructor(root,mask=0xffffffff,filter=null){if(!(root instanceof Node))throw TypeError("Expected Node");this.root=root;this.currentNode=root;this.whatToShow=Number(mask)>>>0;this.filter=filter}
    _accept(node){return traversable(node,this.whatToShow,this.filter)}
    nextNode(){let n=traversalNext(this.currentNode,this.root);while(n){const action=this._accept(n);if(action===1)return this.currentNode=n;n=traversalNext(n,this.root,action===2)}return null}
    previousNode(){let n=this.root,previous=null;while(n&&n!==this.currentNode){const action=this._accept(n);if(action===1)previous=n;n=traversalNext(n,this.root,n!==this.root&&action===2)}if(previous)this.currentNode=previous;return previous}
    parentNode(){for(let n=this.currentNode;n!==this.root;){n=n.parentNode;if(!n)return null;if(this._accept(n)===1)return this.currentNode=n}return null}
    _child(node,reverse){const children=Array.from(node.childNodes||[]);if(reverse)children.reverse();for(const child of children){const action=this._accept(child);if(action===1)return child;if(action!==2){const found=this._child(child,reverse);if(found)return found}}return null}
    firstChild(){const n=this._child(this.currentNode,false);if(n)this.currentNode=n;return n}
    lastChild(){const n=this._child(this.currentNode,true);if(n)this.currentNode=n;return n}
    _sibling(reverse){const origin=this.currentNode;for(let parent=origin.parentNode,node=origin;parent&&node!==this.root;node=parent,parent=parent.parentNode){for(let n=reverse?node.previousSibling:node.nextSibling;n;n=reverse?n.previousSibling:n.nextSibling){const action=this._accept(n);if(action===1)return this.currentNode=n;if(action!==2){const found=this._child(n,reverse);if(found)return this.currentNode=found}}if(parent===this.root||this._accept(parent)===1)break}return null}
    nextSibling(){return this._sibling(false)}previousSibling(){return this._sibling(true)}
  };
  globalThis.NodeIterator=class NodeIterator{
    constructor(root,mask=0xffffffff,filter=null){if(!(root instanceof Node))throw TypeError("Expected Node");this.root=root;this.referenceNode=root;this.pointerBeforeReferenceNode=true;this.whatToShow=Number(mask)>>>0;this.filter=filter}
    nextNode(){let n=this.pointerBeforeReferenceNode?this.referenceNode:traversalNext(this.referenceNode,this.root);while(n){if(traversable(n,this.whatToShow,this.filter)===1){this.referenceNode=n;this.pointerBeforeReferenceNode=false;return n}n=traversalNext(n,this.root)}return null}
    previousNode(){let n=this.root,previous=null;while(n){if(n===this.referenceNode){if(!this.pointerBeforeReferenceNode&&traversable(n,this.whatToShow,this.filter)===1)previous=n;break}if(traversable(n,this.whatToShow,this.filter)===1)previous=n;n=traversalNext(n,this.root)}if(previous){this.referenceNode=previous;this.pointerBeforeReferenceNode=true}return previous}
    detach(){}
  };
  Document.prototype.createTreeWalker=function(root,mask,filter){return new TreeWalker(root,mask,filter)};
  Document.prototype.createNodeIterator=function(root,mask,filter){return new NodeIterator(root,mask,filter)};
  doc.getElementById=id=>{id=String(id);for(const node of doc.descendants())if(node.id===id)return node;return null};
  doc.getElementsByName=name=>NodeList.from([...doc.descendants()].filter(x=>x.name===String(name)));
  doc.createEvent=type=>type==="MouseEvent"?new MouseEvent(""):new Event("");
  Event.prototype.initEvent=function(type,bubbles=false,cancelable=false){this.type=String(type);this.bubbles=!!bubbles;this.cancelable=!!cancelable};
  doc.activeElement=null;
  doc.visibilityState="visible";doc.hidden=false;doc.compatMode="CSS1Compat";doc.referrer="";doc.characterSet="UTF-8";doc.defaultView=globalThis;
  doc.readyState="loading";doc.currentScript=null;
  Object.defineProperties(doc,{
    body:{get:()=>doc.querySelector("body")||doc},
    head:{get:()=>doc.querySelector("head")},
    documentElement:{get:()=>doc.querySelector("html")||doc},
    forms:{get:()=>doc.getElementsByTagName("form")},
    images:{get:()=>doc.getElementsByTagName("img")},
    links:{get:()=>HTMLCollection.from([...doc.getElementsByTagName("a"),...doc.getElementsByTagName("area")].filter(x=>x.hasAttribute("href")))},
    scripts:{get:()=>doc.getElementsByTagName("script")},
    baseURI:{get:()=>{const base=doc.querySelector("base[href]")?.getAttribute("href");return base?new URL(base,location.href).href:location.href}},
    title:{get:()=>doc.querySelector("title")?.textContent||"",set:v=>{
      let el=doc.querySelector("title");if(!el){el=createElement("title");(doc.head||doc).append(el)}el.textContent=v;
    }}
  });
  const parserScripts=[...doc.scripts];
  globalThis.Image=function(width,height){const image=createElement("img");if(width!==undefined)image.setAttribute("width",width);if(height!==undefined)image.setAttribute("height",height);return image};
  Image.prototype=globalThis.HTMLImageElement.prototype;
  const makeStorage=()=>{
    const values=new Map();return {get length(){return values.size},key:i=>[...values.keys()][Number(i)]??null,
      getItem:k=>values.has(String(k))?values.get(String(k)):null,
      setItem:(k,v)=>{k=String(k);v=String(v);values.set(k,v);if(storageWrites.length<64)storageWrites.push(["set",k,v])},
      removeItem:k=>{k=String(k);values.delete(k);if(storageWrites.length<64)storageWrites.push(["remove",k,""])},
      clear:()=>{values.clear();if(storageWrites.length<64)storageWrites.push(["clear","",""])}};
  };
  let localValues={};try{localValues=JSON.parse(initialStorage)||{}}catch(e){localValues={}}
  const localStorage=makeStorage();for(const [key,value] of Object.entries(localValues)){if(typeof value==="string")localStorage.setItem(key,value);storageWrites.length=0}
  const sessionStorage=makeStorage();
  globalThis.localStorage=localStorage;globalThis.sessionStorage=sessionStorage;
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
  const declarationCache=new Map();
  function cssDeclarations(value){
    value=String(value);
    if(declarationCache.has(value))return declarationCache.get(value);
    const result=JSON.parse(parseCssDeclarations(value));
    if(value.length<8192){if(declarationCache.size>=512)declarationCache.clear();declarationCache.set(value,result)}
    return result;
  }
  function cssMediaMatches(query){
    const q=String(query||"").trim().toLowerCase();if(!q||q==="all"||q==="screen")return true;
    if(/\bprint\b/.test(q)&&! /\bscreen\b/.test(q))return false;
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
    if(/prefers-color-scheme:\s*dark/.test(q))return darkColorScheme;
    if(/prefers-color-scheme:\s*light/.test(q))return !darkColorScheme;
    return true;
  }
  function cssSupports(query){
    const q=String(query||"").trim().toLowerCase();
    if(q.startsWith("not "))return !cssSupports(q.slice(4));
    if(q.includes(" and "))return q.split(" and ").every(cssSupports);
    const m=q.match(/^\(?\s*([\w-]+)\s*:\s*([^)]*)\)?$/);if(!m)return false;
    return ["display","position","color","background-color","font","font-size","font-family","font-weight","width","height","min-width","max-width","margin","padding","gap","border","border-radius","box-sizing","overflow","text-align","white-space","opacity","flex","flex-direction","flex-wrap","flex-grow","flex-shrink","justify-content","align-items","grid-template-columns","transform"].includes(m[1])&&!!m[2].trim();
  }
  function addCssRules(source,rules,base=doc.baseURI){
    if(rules.length>=4096)return;
    const parsed=JSON.parse(parseCssRules(String(source||""),String(base),innerWidth,innerHeight));
    for(const [selector,declarations,rank] of parsed){
      if(rules.length>=4096)break;
      rules.push({selector,declarations,rank,order:rules.length});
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
          if(!node.hasAttribute("disabled")&&cssMediaMatches(node.getAttribute("media")||"all"))addCssRules(byUrl.get(target),rules,target);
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
  const locationParts={href:"",protocol:"",host:"",hostname:"",port:"",pathname:"/",search:"",hash:"",origin:""};
  globalThis.location={};
  for(const key of ["href","protocol","host","hostname","port","pathname","search","hash","origin"])
    Object.defineProperty(location,key,{enumerable:true,get:()=>locationParts[key],set:key==="href"?value=>requestNavigation(value,"visit"):undefined});
  location.assign=url=>requestNavigation(url,"visit");
  location.replace=url=>requestNavigation(url,"replace");
  location.reload=()=>requestNavigation("","reload");
  function requestNavigation(url,kind){
    if(kind==="reload"){pendingNavigation={kind,url:locationParts.href};return}
    if(pendingNavigation)return;
    try{pendingNavigation={kind,url:new URL(String(url),locationParts.href).href}}
    catch(error){log("Navigation:",error?.message||error)}
  }
  function updateLocation(address){
    const value=String(address||"");locationParts.href=value;
    const m=value.match(/^([a-z][\w+.-]*:)\/\/([^/?#]*)([^?#]*)(\?[^#]*)?(#.*)?$/i);
    if(m){locationParts.protocol=m[1];locationParts.host=m[2];locationParts.hostname=m[2].split(":")[0].replace(/^.*@/,"");locationParts.port=m[2].includes(":")?m[2].split(":").at(-1):"";locationParts.pathname=m[3]||"/";locationParts.search=m[4]||"";locationParts.hash=m[5]||"";locationParts.origin=m[1]+"//"+m[2]}
  }
  function updateHistoryUrl(url,kind){
    const target=new URL(String(url),locationParts.href).href;
    const current=new URL(locationParts.href);
    const next=new URL(target);
    if(current.origin!==next.origin)throw new DOMException("History URL must have the same origin","SecurityError");
    updateLocation(target);doc.URL=target;doc.documentURI=target;
    requestNavigation(target,kind);
  }
  globalThis.history={length:1,state:null,
    pushState(state,_title,url){this.state=state;if(url!==undefined&&url!==null)updateHistoryUrl(url,"push_state")},
    replaceState(state,_title,url){this.state=state;if(url!==undefined&&url!==null)updateHistoryUrl(url,"replace_state")},
    back(){},forward(){},go(){}};
  updateLocation(address);doc.URL=location.href;doc.documentURI=location.href;doc.location=location;
  const cookieValues=new Map(String(initialCookies).split(/;\s*/).filter(Boolean).map(pair=>{const i=pair.indexOf("=");return i<1?["", ""]:[pair.slice(0,i),pair.slice(i+1)]}).filter(pair=>pair[0]));
  const blockedCookieNames=new Set(Array.isArray(httpOnlyCookies)?httpOnlyCookies.map(String):[]);
  Object.defineProperty(doc,"cookie",{configurable:true,enumerable:true,
    get(){return [...cookieValues].map(([name,value])=>name+"="+value).join("; ")},
    set(value){
      const raw=String(value).slice(0,4096),pair=raw.split(";",1)[0].trim(),i=pair.indexOf("=");
      if(i<1||cookieWrites.length>=32)return;
      const name=pair.slice(0,i).trim(),cookieValue=pair.slice(i+1).trim();
      if(blockedCookieNames.has(name)||!name||/[;\s,=\\"]/.test(name)||/[\x00-\x08\x0a-\x1f\x7f;]/.test(cookieValue))return;
      cookieWrites.push(raw);
      cookieValues.set(name,cookieValue);
    }
  });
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
    globalThis.URL=class URL {
      constructor(input,base){this._set(input,base===undefined?"":String(base))}
      _set(input,base=""){const result=resolveURL(String(input),base);if(!result)throw TypeError("Invalid URL");this._parts=JSON.parse(result);this._params=null}
      get href(){return this._parts.href} set href(value){this._set(value)}
      get origin(){return this._parts.origin}
      get protocol(){return this._parts.protocol} get host(){return this._parts.host} get hostname(){return this._parts.hostname} get port(){return this._parts.port}
      get username(){return this._parts.username} get password(){return this._parts.password}
      get pathname(){return this._parts.pathname} set pathname(value){this._set(this.origin+String(value).replace(/^\/?/,"/")+this.search+this.hash)}
      get search(){return this._parts.search} set search(value){const prefix=this.href.split(/[?#]/)[0];this._set(prefix+(value?"?"+String(value).replace(/^\?/,""):"")+this.hash)}
      get hash(){return this._parts.hash} set hash(value){this._set(this.href.split("#")[0]+(value?"#"+String(value).replace(/^#/,""):""))}
      get searchParams(){if(!this._params){const params=new URLSearchParams(this.search);for(const method of ["append","delete","set","sort"]){const original=params[method];params[method]=(...args)=>{original.apply(params,args);this.search=params.toString();this._params=params}}this._params=params}return this._params}
      toString(){return this.href} toJSON(){return this.href}
      static canParse(input,base){try{new URL(input,base);return true}catch{return false}}
      static parse(input,base){try{return new URL(input,base)}catch{return null}}
    }
  }
  class Headers {
    constructor(init={}){this._values=new Map();if(init instanceof Headers){for(const [k,v] of init)this.append(k,v)}else if(Array.isArray(init)){for(const pair of init)this.append(pair[0],pair[1])}else if(init&&typeof init==="object"){for(const [k,v] of Object.entries(init))this.append(k,v)}}
    _name(k){k=String(k).toLowerCase();if(!k||!/^[!#$%&'*+.\^_\`|~0-9a-z-]+$/.test(k))throw TypeError("Invalid header name");return k}
    _value(v){v=String(v).trim();if(/[\r\n\0]/.test(v))throw TypeError("Invalid header value");return v}
    append(k,v){k=this._name(k);v=this._value(v);this._values.set(k,this._values.has(k)?this._values.get(k)+", "+v:v)}
    set(k,v){this._values.set(this._name(k),this._value(v))}
    get(k){return this._values.get(String(k).toLowerCase())??null}
    has(k){return this._values.has(String(k).toLowerCase())}
    delete(k){this._values.delete(String(k).toLowerCase())}
    forEach(fn,thisArg){for(const [k,v] of this._values)fn.call(thisArg,v,k,this)}
    *entries(){yield* this._values.entries()} *keys(){yield* this._values.keys()} *values(){yield* this._values.values()}
    [Symbol.iterator](){return this.entries()}
  }
  globalThis.Headers=Headers;
  function enqueueNetwork(url,method,resolve,reject,purpose="fetch",options={}){
    if(networkTotal>=256||networkPending.size>=8){reject(new TypeError("CatEngine network request limit exceeded"));return 0}
    let target;
    try{target=new URL(String(url),doc.baseURI).href}catch(error){reject(new TypeError("Invalid request URL"));return 0}
    if(target.length>8192){reject(new TypeError("Request URL is too long"));return 0}
    const id=++networkSerial;networkTotal++;
    networkPending.set(id,{resolve,reject});networkQueue.push({id,url:target,method:String(method||"GET").toUpperCase(),purpose,...options});
    return id;
  }
  function scheduleInsertedScripts(node){
    if(!documentReady||!(node instanceof ParentNode)||!node.isConnected)return;
    const scripts=node.localName==="script"?[node]:node.getElementsByTagName("script");
    for(const script of scripts){
      const source=script.getAttribute("src");
      if(!source||insertedScripts.has(script))continue;
      if(!["","text/javascript","application/javascript","text/ecmascript","application/ecmascript"].includes((script.getAttribute("type")||"").trim().toLowerCase()))continue;
      insertedScripts.add(script);
      const failed=()=>script.dispatchEvent(new Event("error"));
      if(script.hasAttribute("integrity")){queueMicrotask(failed);continue}
      enqueueNetwork(source,"GET",reply=>{
        if(!reply.ok){failed();return}
        const previous=doc.currentScript;doc.currentScript=script;
        try{(0,eval)(reply.body);script.dispatchEvent(new Event("load"))}
        catch(error){reportError(error);failed()}
        finally{doc.currentScript=previous}
      },failed,"script");
    }
  }
  const utf8Encoder=new TextEncoder(),utf8Decoder=new TextDecoder();
  function concatBytes(parts){
    const size=parts.reduce((n,p)=>n+p.byteLength,0);if(size>16*1024*1024)throw RangeError("Body too large");
    const result=new Uint8Array(size);let offset=0;
    for(const part of parts){result.set(part,offset);offset+=part.byteLength}return result;
  }
  function bytesOf(value){
    if(value instanceof Blob)return value._bytes.slice();
    if(value instanceof ArrayBuffer)return new Uint8Array(value.slice(0));
    if(ArrayBuffer.isView(value))return new Uint8Array(value.buffer,value.byteOffset,value.byteLength).slice();
    return utf8Encoder.encode(String(value));
  }
  function toBase64(bytes){
    return encodeBinary(bytes);
  }
  function fromBase64(value){
    return decodeBinary(String(value));
  }
  globalThis.Blob=class Blob{
    constructor(parts=[],options={}){this._bytes=concatBytes(Array.from(parts,bytesOf));this.type=String(options.type||"").toLowerCase().replace(/[^ -~]/g,"")}
    get size(){return this._bytes.length}
    text(){return Promise.resolve(utf8Decoder.decode(this._bytes))}
    arrayBuffer(){return Promise.resolve(this._bytes.slice().buffer)}
    slice(start=0,end=this.size,type=""){return new Blob([this._bytes.slice(start,end)],{type})}
  };
  globalThis.File=class File extends Blob{
    constructor(parts,name,options={}){super(parts,options);this.name=String(name);this.lastModified=Number(options.lastModified??Date.now())}
  };
  globalThis.FormData=class FormData{
    constructor(form){this._entries=[];if(form)for(const field of form.querySelectorAll("input,select,textarea")){if(field.name&&!field.disabled&&(!["checkbox","radio"].includes(field.type)||field.checked)&&!["submit","button","file"].includes(field.type))this.append(field.name,field.value)}}
    append(name,value,filename){this._entries.push([String(name),value instanceof Blob?(value instanceof File&&filename===undefined?value:new File([value],filename??"blob",{type:value.type})):String(value)])}
    set(name,value,filename){this.delete(name);this.append(name,value,filename)}
    delete(name){this._entries=this._entries.filter(([k])=>k!==String(name))}
    get(name){return this._entries.find(([k])=>k===String(name))?.[1]??null}
    getAll(name){return this._entries.filter(([k])=>k===String(name)).map(([,v])=>v)}
    has(name){return this._entries.some(([k])=>k===String(name))}
    *entries(){yield* this._entries} *keys(){for(const [k] of this)yield k} *values(){for(const [,v] of this)yield v}
    [Symbol.iterator](){return this.entries()} forEach(fn,thisArg){for(const [k,v] of this)fn.call(thisArg,v,k,this)}
  };
  const blobUrls=new Map(),mediaUrls=new Map();
  let blobUrlBytes=0;
  class SourceBuffer extends Events{
    constructor(source,mime){super();this._source=source;this._track=++mediaTrackSerial;this._mime=mime;this.updating=false;this.mode="segments";this.timestampOffset=0;this.appendWindowStart=0;this.appendWindowEnd=Infinity;mediaOps.push({op:"add",source:source._id,track:this._track,mime})}
    get buffered(){return {length:0,start(){throw RangeError("No decoded ranges yet")},end(){throw RangeError("No decoded ranges yet")}}}
    appendBuffer(input){
      if(this.updating||this._source.readyState!=="open")throw new DOMException("Invalid source buffer state","InvalidStateError");
      const bytes=bytesOf(input);
      if(bytes.length>2*1024*1024||mediaBytes+bytes.length>48*1024*1024||mediaOps.length+Math.ceil(bytes.length/(256*1024))>64)throw new DOMException("Media buffer quota","QuotaExceededError");
      this.updating=true;mediaBytes+=bytes.length;this.dispatchEvent(new Event("updatestart"));
      for(let i=0;i<bytes.length;i+=256*1024)mediaOps.push({op:"append",source:this._source._id,track:this._track,data:toBase64(bytes.subarray(i,i+256*1024))});
      queueMicrotask(()=>{this.updating=false;this.dispatchEvent(new Event("update"));this.dispatchEvent(new Event("updateend"))});
    }
    abort(){this.updating=false;this.dispatchEvent(new Event("abort"));this.dispatchEvent(new Event("updateend"))}
    remove(){throw new DOMException("Removing decoded ranges is not yet supported","NotSupportedError")}
  }
  globalThis.SourceBuffer=SourceBuffer;
  globalThis.MediaSource=class MediaSource extends Events{
    constructor(){super();if(mediaSerial>=4)throw RangeError("Media source limit");this._id=++mediaSerial;this.readyState="closed";this.sourceBuffers=new NodeList();this.activeSourceBuffers=this.sourceBuffers;this.duration=NaN}
    static isTypeSupported(type){return /^(video|audio)\/(mp4|webm)(;|$)/i.test(String(type))}
    addSourceBuffer(type){type=String(type);if(this.readyState!=="open")throw new DOMException("MediaSource is closed","InvalidStateError");if(!MediaSource.isTypeSupported(type)||this.sourceBuffers.length>=4)throw new DOMException("Unsupported media type","NotSupportedError");
      const buffer=new SourceBuffer(this,type);this.sourceBuffers.push(buffer);return buffer}
    endOfStream(){if(this.readyState!=="open"||this.sourceBuffers.some(buffer=>buffer.updating))throw new DOMException("Invalid source state","InvalidStateError");
      this.readyState="ended";mediaOps.push({op:"end",source:this._id});this.dispatchEvent(new Event("sourceended"))}
  };
  function attachMediaSource(element,url){
    const source=mediaUrls.get(String(url));if(!source)return;
    element._mediaSource=source;
    if(source.readyState==="closed"){source.readyState="open";queueMicrotask(()=>source.dispatchEvent(new Event("sourceopen")))}
  }
  URL.createObjectURL=object=>{
    const url="blob:"+location.origin+"/"+crypto.randomUUID();
    if(object instanceof MediaSource){mediaUrls.set(url,object);return url}
    if(!(object instanceof Blob))throw TypeError("Expected Blob or MediaSource");
    if(blobUrls.size>=64||blobUrlBytes+object.size>2*1024*1024)throw RangeError("Object URL storage limit");
    blobUrls.set(url,object);blobUrlBytes+=object.size;return url;
  };
  URL.revokeObjectURL=url=>{url=String(url);const blob=blobUrls.get(url);if(blob){blobUrlBytes-=blob.size;blobUrls.delete(url)}mediaUrls.delete(url)};
  function encodeBody(body,headers){
    if(body===null||body===undefined)return new Uint8Array();
    let type="",bytes;
    if(body instanceof FormData){
      const boundary="----Meow"+crypto.randomUUID(),parts=[];
      const quote=value=>String(value).replace(/\r/g,"%0D").replace(/\n/g,"%0A").replace(/"/g,"%22");
      for(const [name,value] of body){
        let disposition='--'+boundary+'\r\nContent-Disposition: form-data; name="'+quote(name)+'"';
        if(value instanceof Blob)disposition+='; filename="'+quote(value.name||"blob")+'"\r\nContent-Type: '+(value.type||"application/octet-stream");
        parts.push(utf8Encoder.encode(disposition+"\r\n\r\n"),bytesOf(value),utf8Encoder.encode("\r\n"));
      }
      parts.push(utf8Encoder.encode("--"+boundary+"--\r\n"));
      bytes=concatBytes(parts);type="multipart/form-data; boundary="+boundary;
    }else{bytes=bytesOf(body);if(body instanceof URLSearchParams)type="application/x-www-form-urlencoded;charset=UTF-8";else if(body instanceof Blob)type=body.type;else if(typeof body==="string")type="text/plain;charset=UTF-8";}
    if(type&&!headers.has("content-type"))headers.set("content-type",type);
    return bytes;
  }
  function consume(object,fn){
    if(object.bodyUsed)return Promise.reject(TypeError("Body already consumed"));
    object.bodyUsed=true;return Promise.resolve().then(()=>fn(object._bytes));
  }
  class BodyMethods{
    text(){return consume(this,bytes=>utf8Decoder.decode(bytes))}
    json(){return this.text().then(JSON.parse)}
    arrayBuffer(){return consume(this,bytes=>bytes.slice().buffer)}
    bytes(){return consume(this,bytes=>bytes.slice())}
    blob(){return consume(this,bytes=>new Blob([bytes],{type:this.headers.get("content-type")||""}))}
  }
  class PageResponse extends BodyMethods{
    constructor(body=null,init={}){
      super();this.status=Number(init.status??200);this.statusText=String(init.statusText||"");this.headers=new Headers(init.headers||{});
      this._bytes=encodeBody(body,this.headers);this.bodyUsed=false;this.url="";this.type="default";this.redirected=false;
    }
    get ok(){return this.status>=200&&this.status<300}
    static fromReply(reply){
      const response=new PageResponse(null,{status:Number(reply.status)||0,headers:reply.headers||{"content-type":reply.content_type||""}});
      response._bytes=reply.body_base64!==undefined?fromBase64(reply.body_base64):utf8Encoder.encode(String(reply.body||""));
      response.url=reply.url||"";response.type=reply.response_type||"basic";response.redirected=!!reply.redirected;
      response.statusText=response.status===200?"OK":response.status===204?"No Content":"";return response;
    }
    clone(){if(this.bodyUsed)throw TypeError("Body already consumed");const copy=new PageResponse(this._bytes,{status:this.status,statusText:this.statusText,headers:this.headers});copy.url=this.url;copy.type=this.type;copy.redirected=this.redirected;return copy}
  }
  globalThis.Response=PageResponse;
  globalThis.Request=class Request extends BodyMethods{
    constructor(input,init={}){
      super();const source=input instanceof Request?input:null;
      this.url=new URL(source?source.url:String(input),doc.baseURI).href;
      this.method=String(init.method||source?.method||"GET").toUpperCase();
      this.headers=new Headers(init.headers||source?.headers||{});
      this.credentials=init.credentials||source?.credentials||"same-origin";
      this.mode=init.mode||source?.mode||"cors";
      this.signal=init.signal||source?.signal||null;
      this._bytes=init.body!==undefined?encodeBody(init.body,this.headers):source?source._bytes.slice():new Uint8Array();
      if(["GET","HEAD"].includes(this.method)&&this._bytes.length)throw TypeError("GET/HEAD cannot have a body");
      if(this._bytes.length>256*1024)throw RangeError("Request body too large");
      this.bodyUsed=false;
    }
    clone(){if(this.bodyUsed)throw TypeError("Body already consumed");return new Request(this)}
  };
  function requestOptions(request){
    return {mode:request.mode,credentials:request.credentials,headers:[...request.headers],body_base64:toBase64(request._bytes)};
  }
  function cancelNetwork(id){networkPending.delete(id);const index=networkQueue.findIndex(item=>item.id===id);if(index>=0)networkQueue.splice(index,1)}
  globalThis.fetch=(input,init={})=>new Promise((resolve,reject)=>{
    let request;
    try{request=input instanceof Request&&!Object.keys(init).length?input:new Request(input,init)}catch(error){reject(error);return}
    if(request.bodyUsed){reject(TypeError("Body already consumed"));return}
    if(request.signal?.aborted){reject(new DOMException("The operation was aborted","AbortError"));return}
    if(request._bytes.length)request.bodyUsed=true;
    const id=enqueueNetwork(request.url,request.method,reply=>resolve(PageResponse.fromReply(reply)),reject,"fetch",requestOptions(request));
    if(id&&request.signal)request.signal.addEventListener("abort",()=>{if(networkPending.has(id)){cancelNetwork(id);reject(new DOMException("The operation was aborted","AbortError"))}},{once:true});
  });
  globalThis.XMLHttpRequest=class XMLHttpRequest extends Events {
    constructor(){super();this.readyState=0;this.status=0;this.statusText="";this.responseText="";this.response=null;this.responseType="";this.timeout=0;this.withCredentials=false;this._method="GET";this._url="";this._headers=new Headers();this._responseHeaders=new Headers();this._requestId=0;this._sent=false}
    open(method,url,async=true){if(async===false)throw TypeError("Synchronous XHR is disabled in CatEngine");if(this._requestId)cancelNetwork(this._requestId);this._method=String(method||"GET").toUpperCase();this._url=new URL(String(url),doc.baseURI).href;this._headers=new Headers();this._sent=false;this.readyState=1;this.dispatchEvent(new Event("readystatechange"))}
    setRequestHeader(name,value){if(this.readyState!==1||this._sent)throw new DOMException("Invalid state","InvalidStateError");this._headers.append(name,value)}
    getResponseHeader(name){return this.readyState<2?null:this._responseHeaders.get(name)}
    getAllResponseHeaders(){let out="";this._responseHeaders.forEach((v,k)=>{out+=k+": "+v+"\r\n"});return out}
    send(body=null){
      if(this.readyState!==1||this._sent)throw new DOMException("Invalid state","InvalidStateError");
      const request=new Request(this._url,{method:this._method,headers:this._headers,body:["GET","HEAD"].includes(this._method)?null:body,credentials:this.withCredentials?"include":"same-origin"});
      this._sent=true;
      const done=event=>{clearTimeout(this._timeoutId);this._requestId=0;this.readyState=4;this.dispatchEvent(new Event("readystatechange"));this.dispatchEvent(new Event(event));this.dispatchEvent(new Event("loadend"))};
      this._requestId=enqueueNetwork(this._url,this._method,reply=>{
        const response=PageResponse.fromReply(reply);this.status=response.status;this.statusText=response.statusText;this.responseURL=response.url;this._responseHeaders=response.headers;
        this.readyState=2;this.dispatchEvent(new Event("readystatechange"));
        this.readyState=3;this.dispatchEvent(new Event("readystatechange"));
        const text=utf8Decoder.decode(response._bytes);this.responseText=text;
        if(this.responseType==="json"){try{this.response=JSON.parse(text)}catch{this.response=null}}
        else if(this.responseType==="arraybuffer")this.response=response._bytes.slice().buffer;
        else if(this.responseType==="blob")this.response=new Blob([response._bytes],{type:response.headers.get("content-type")||""});
        else this.response=text;
        done("load");
      },()=>{this.status=0;done("error")},"fetch",requestOptions(request));
      if(this.timeout>0&&this._requestId)this._timeoutId=setTimeout(()=>{if(this._requestId){cancelNetwork(this._requestId);this.status=0;done("timeout")}},this.timeout);
    }
    abort(){if(this._requestId){cancelNetwork(this._requestId);this._requestId=0;clearTimeout(this._timeoutId);this.status=0;this.readyState=4;this.dispatchEvent(new Event("readystatechange"));this.dispatchEvent(new Event("abort"));this.dispatchEvent(new Event("loadend"))}this.readyState=0}
    overrideMimeType(){}
  };
  function completeNetwork(payload){
    let replies;try{replies=JSON.parse(String(payload||"[]"))}catch(error){log("Network response",error?.message||error);return}
    if(!Array.isArray(replies))return;
    for(const reply of replies){const pending=networkPending.get(Number(reply.id));if(!pending)continue;networkPending.delete(Number(reply.id));
      if(!reply.status&&reply.response_type!=="opaque"){pending.reject(new TypeError(String(reply.error||"Network request failed")))}else pending.resolve(reply);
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
  globalThis.AbortSignal=class AbortSignal extends Events {
    constructor(){super();this.aborted=false;this.reason=undefined;this.onabort=null}
    throwIfAborted(){if(this.aborted)throw this.reason}
    static abort(reason){const controller=new AbortController();controller.abort(reason);return controller.signal}
  };
  globalThis.AbortController=class {constructor(){this.signal=new AbortSignal()}abort(reason){if(this.signal.aborted)return;this.signal.aborted=true;this.signal.reason=reason??new Error("AbortError");this.signal.dispatchEvent(new Event("abort"))}};
  globalThis.DOMException=class DOMException extends Error {constructor(message="",name="Error"){super(message);this.name=name}};
  globalThis.screen={width:innerWidth,height:innerHeight,availWidth:innerWidth,availHeight:innerHeight,colorDepth:24,pixelDepth:24};
  globalThis.getSelection=()=>({toString:()=>"",rangeCount:0,isCollapsed:true});
  globalThis.isSecureContext=location.protocol==="https:";
  function pack(root){
    const result={tag:root.localName,attrs:Object.assign(Object.create(null),root.attrs),children:[]};
    const pending=[[root,result,0,null]];let count=1,truncated=false;
    while(pending.length){
      const [el,snapshot,depth,context]=pending.pop();
      if(depth>=38){if(el.childNodes.length)truncated=true;continue}
      delete snapshot.attrs["data-meow-event"];
      if(el.localName==="button"){const id=ids.get(el);activeButtons.set(id,el);snapshot.attrs["data-meow-event"]=String(id)}
      // Script text is never consumed by the native layout tree. Keeping it in
      // worker memory only avoids copying large bundles on every frame.
      if(el.localName==="script")continue;
      delete snapshot.attrs["data-meow-shadow-host"];delete snapshot.attrs["data-meow-shadow-style"];delete snapshot.attrs["data-meow-media-source"];
      if(el instanceof HTMLMediaElement){const source=el._mediaSource||mediaUrls.get(snapshot.attrs.src);if(source)snapshot.attrs["data-meow-media-source"]=String(source._id);}

      for(const attr of ["src","poster"]){
        const blob=blobUrls.get(snapshot.attrs[attr]);
        if(blob&&blob.size<=128*1024&&/^image\/(png|jpeg|gif|webp|svg\+xml)$/.test(blob.type))snapshot.attrs[attr]="data:"+blob.type+";base64,"+toBase64(blob._bytes);
      }
      const shadow=shadowRoots.get(el);
      let children=el.childNodes,shadowContext=context;
      if(shadow){
        const id=String(ids.get(el));snapshot.attrs["data-meow-shadow-host"]=id;
        shadowContext={host:el,id,assigned:new Set()};children=shadow.childNodes;
      }
      if(el.localName==="style"&&context)snapshot.attrs["data-meow-shadow-style"]=context.id;
      if(el.localName==="slot"&&context){
        const name=el.getAttribute("name")||"";
        const slotted=context.host.childNodes.filter(child=>!context.assigned.has(child)&&(child instanceof Element?child.getAttribute("slot")||"":"")===name);
        if(slotted.length){for(const child of slotted)context.assigned.add(child);children=slotted;shadowContext=null}
      }
      for(const child of children){
        if(child instanceof Comment)continue;
        if(child instanceof Text){snapshot.children.push({Text:child.data});continue}
        if(count>=30000){truncated=true;continue}
        count++;
        const next={tag:child.localName,attrs:Object.assign(Object.create(null),child.attrs),children:[]};
        snapshot.children.push({Element:next});pending.push([child,next,depth+1,shadowContext]);
      }
    }
    if(truncated&&logs.at(-1)!=="DOM: nested or oversized branch omitted")log("DOM: nested or oversized branch omitted");
    return result;
  }
  documentReady=true;
  return (action,elapsed=now,networkPayload="")=>{
    now=elapsed;
    if(action===0){
      doc.currentScript=null;doc.readyState="interactive";navigationTiming.domInteractive||=now;navigationTiming.domContentLoadedEventStart=now;doc.dispatchEvent(new Event("readystatechange"));doc.dispatchEvent(new Event("DOMContentLoaded",{bubbles:true}));navigationTiming.domContentLoadedEventEnd=now;
      doc.readyState="complete";navigationTiming.domComplete=now;navigationTiming.loadEventStart=now;doc.dispatchEvent(new Event("readystatechange"));win.dispatchEvent(new Event("load"));navigationTiming.loadEventEnd=now;navigationTiming.duration=now;for(const observer of performanceObservers)observer._record(navigationTiming);
    }else if(action>0){activeButtons.get(action)?.click()}
    else if(action===-3){safely(fireTimer)}
    else if(action===-4){completeNetwork(networkPayload)}
    else if(action===-2){return nextDelay()}
    else if(action===-5){log("JavaScript:",networkPayload)}
    else if(action===-6){doc.currentScript=parserScripts[Number(networkPayload)]||null}
    else if(action===-7){doc.currentScript=null;doc.readyState="interactive";navigationTiming.domInteractive=now}
    else if(action===-8){return !!pendingNavigation&&["visit","replace","reload"].includes(pendingNavigation.kind)}
    else if(action===-9){if(runningTimer!==null)timers.delete(runningTimer);runningTimer=null}
    else {
      activeButtons=new Map();
      const snapshot={root:pack(doc),logs,requests:networkQueue.splice(0,4),media_ops:mediaOps.splice(0,4),cookie_writes:cookieWrites.splice(0,32),storage_writes:storageWrites.splice(0,64),document_url:locationParts.href};
      if(pendingNavigation){snapshot.navigation=pendingNavigation;pendingNavigation=null}
      return stringify(snapshot);
    }
  };
})
