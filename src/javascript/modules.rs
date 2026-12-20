use super::{Element,csp_allows_external,csp_allows_inline,integrity_matches};
use std::collections::{HashMap,HashSet,VecDeque};
use rquickjs::{Ctx,Error,Module,loader::{Loader,Resolver},module::Declared};
use url::Url;

#[derive(Debug,Clone,Default,serde::Serialize,serde::Deserialize)]
pub struct ModuleGraph {
    pub sources:HashMap<String,String>,
    pub aliases:HashMap<String,String>,
    pub imports:HashMap<String,String>,
    pub roots:HashMap<usize,String>,
}
pub fn is_module(element:&Element)->bool{
    element.tag=="script"&&element.attr("type").is_some_and(|v|v.trim().eq_ignore_ascii_case("module"))
}
pub fn inline_name(base:&str,index:usize)->String{
    let mut url=Url::parse(base).expect("document base URL");
    url.set_fragment(Some(&format!("meow-inline-module-{index}")));
    url.into()
}
fn specifier(base:&str,name:&str,imports:&HashMap<String,String>)->Option<String>{
    if name.len()>8192{return None}
    let base=Url::parse(base).ok()?;
    let url_name=if name.starts_with("./")||name.starts_with("../")||name.starts_with('/')||Url::parse(name).is_ok(){base.join(name).ok().map(String::from)}else{None};
    let key=url_name.as_deref().unwrap_or(name);
    if let Some(target)=imports.get(key){return Some(target.clone())}
    if let Some((prefix,target))=imports.iter().filter(|(prefix,_)|prefix.ends_with('/')&&key.starts_with(prefix.as_str())).max_by_key(|(prefix,_)|prefix.len()){
        let target=Url::parse(target).ok()?;
        let resolved=target.join(&key[prefix.len()..]).ok()?;
        if !resolved.as_str().starts_with(target.as_str()){return None}
        return Some(resolved.into())
    }
    url_name.filter(|name|Url::parse(name).is_ok_and(|u|matches!(u.scheme(),"http"|"https")))
}
fn imports_from_module(source:&str)->Vec<String>{
    let allocator=oxc_allocator::Allocator::default();
    let parsed=oxc_parser::Parser::new(&allocator,source,oxc_span::SourceType::mjs()).parse();
    if !parsed.errors.is_empty(){return Vec::new()}
    oxc_module_lexer::ModuleLexer::new().build(&parsed.program).imports.into_iter()
        .filter_map(|import|import.n.map(|name|name.to_string())).take(64).collect()
}
fn import_map(doc:&Element,base:&str,policies:&[String])->HashMap<String,String>{
    let mut imports=HashMap::new();
    let mut found=false;
    doc.visit_active(&mut |element|{
        if found||element.tag!="script"||element.attr("type")!=Some("importmap"){return}
        found=true;
        if !policies.iter().all(|policy|csp_allows_inline(policy,element)){return}
        let source=element.text();
        if source.len()>64*1024{return}
        let Ok(value)=serde_json::from_str::<serde_json::Value>(&source)else{return};
        let Some(entries)=value.get("imports").and_then(|value|value.as_object())else{return};
        let Ok(base)=Url::parse(base)else{return};
        for (key,target) in entries.iter().take(256){
            let Some(target)=target.as_str().and_then(|v|base.join(v).ok())else{continue};
            if !matches!(target.scheme(),"http"|"https")||key.ends_with('/')&&!target.path().ends_with('/'){continue}
            let key=if key.starts_with("./")||key.starts_with("../")||key.starts_with('/')||Url::parse(key).is_ok(){base.join(key).ok().map(String::from).unwrap_or_else(||key.clone())}else{key.clone()};
            imports.insert(key,target.into());
        }
    });
    imports
}
fn load_module(document:&Url,requested:&str,element:&Element,policies:&[String],limit:usize)->Result<(String,String,usize),String>{
    let target=crate::net::resolve_resource(document.as_str(),requested).ok_or("Invalid module URL")?;
    let options=crate::net::fetch_api::Options{method:"GET".into(),mode:"cors".into(),credentials:"same-origin".into(),..Default::default()};
    let response=crate::net::fetch_api::fetch(document,&target,options,limit.min(2*1024*1024) as u64,|url|policies.iter().all(|p|csp_allows_external(p,element,document,url)))?;
    if !(200..300).contains(&response.status)||!matches!(response.mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase().as_str(),"text/javascript"|"application/javascript"|"text/ecmascript"|"application/ecmascript"|"application/x-javascript"|"text/x-javascript"){
        return Err("Invalid module HTTP status or MIME type".into())
    }
    if !integrity_matches(element.attr("integrity"),&response.bytes){return Err("Module integrity mismatch".into())}
    let length=response.bytes.len();
    let source=String::from_utf8_lossy(&response.bytes).into_owned();
    Ok((response.url,source,length))
}
/// The trusted document loader fetches a bounded static graph (including literal
/// dynamic imports). QuickJS then resolves against memory only.
pub fn load_graph(doc:&Element,document_url:&str,base:&str,policies:&[String],limit:usize,should_stop:impl Fn()->bool)->ModuleGraph{
    let mut graph=ModuleGraph{imports:import_map(doc,base,policies),..Default::default()};
    let Ok(document)=Url::parse(document_url)else{return graph};
    let mut roots=Vec::new();
    let mut script_index=0;
    doc.visit_active(&mut |element|{
        if element.tag!="script"{return}
        let index=script_index;script_index+=1;
        if is_module(element)&&roots.len()<32{roots.push((index,element.clone()));}
    });
    let mut queue=VecDeque::new();
    let mut requests=0;
    let mut remaining=limit;
    for (index,element) in roots{
        if should_stop()||requests>=64||remaining==0{break}
        if let Some(source)=element.attr("src"){
            let Some(requested)=crate::net::resolve_resource(base,source)else{continue};
            requests+=1;
            if let Ok((url,source,length))=load_module(&document,&requested,&element,policies,remaining){
                remaining=remaining.saturating_sub(length);
                graph.aliases.insert(requested,url.clone());
                graph.roots.insert(index,url.clone());
                if !graph.sources.contains_key(&url){queue.push_back((url.clone(),source.clone()));graph.sources.insert(url,source);}
            }
        }else if policies.iter().all(|policy|csp_allows_inline(policy,&element)){
            queue.push_back((base.to_owned(),element.text()));
        }
    }
    let mut visited=HashSet::new();
    let dependency=Element{tag:"script".into(),attrs:Default::default(),children:Vec::new()};
    while let Some((base,source))=queue.pop_front(){
        if should_stop()||requests>=64||remaining==0{break}
        for name in imports_from_module(&source){
            let Some(requested)=specifier(&base,&name,&graph.imports)else{continue};
            if graph.sources.contains_key(&requested)||graph.aliases.contains_key(&requested)||!visited.insert(requested.clone()){continue}
            if requests>=64||remaining==0||should_stop(){break}
            requests+=1;
            if let Ok((url,source,length))=load_module(&document,&requested,&dependency,policies,remaining){
                remaining=remaining.saturating_sub(length);
                graph.aliases.insert(requested,url.clone());
                if !graph.sources.contains_key(&url){queue.push_back((url.clone(),source.clone()));graph.sources.insert(url,source);}
            }
        }
    }
    graph
}
pub struct MemoryResolver{imports:HashMap<String,String>,aliases:HashMap<String,String>}
impl Resolver for MemoryResolver{
    fn resolve<'js>(&mut self,_:&Ctx<'js>,base:&str,name:&str)->rquickjs::Result<String>{
        let resolved=specifier(base,name,&self.imports).ok_or_else(||Error::new_resolving(base,name))?;
        Ok(self.aliases.get(&resolved).cloned().unwrap_or(resolved))
    }
}
pub struct MemoryLoader{sources:HashMap<String,String>}
impl Loader for MemoryLoader{
    fn load<'js>(&mut self,ctx:&Ctx<'js>,name:&str)->rquickjs::Result<Module<'js,Declared>>{
        let code=self.sources.get(name).ok_or_else(||Error::new_loading_message(name,"Module was not preloaded"))?;
        let module=Module::declare(ctx.clone(),name,code.as_bytes())?;
        module.meta()?.set("url",name)?;
        Ok(module)
    }
}
impl ModuleGraph{
    pub fn install(&self,rt:&rquickjs::Runtime){
        rt.set_loader(MemoryResolver{imports:self.imports.clone(),aliases:self.aliases.clone()},MemoryLoader{sources:self.sources.clone()});
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn lexer_and_import_map_resolve_static_modules(){
        let imports=imports_from_module(r#"// import "unused"
            import {x} from "./a.js"; export {y} from "pkg/b.js"; import("./lazy.js"); const s="import 'ignored'";
        "#);
        assert_eq!(imports,vec!["./a.js","pkg/b.js","./lazy.js"]);
        let map=HashMap::from([("pkg/".into(),"https://example.org/lib/".into())]);
        assert_eq!(specifier("https://example.org/main.js","pkg/b.js",&map).as_deref(),Some("https://example.org/lib/b.js"));
        assert!(specifier("https://example.org/main.js","file:///tmp/secret",&map).is_none());
    }
}
