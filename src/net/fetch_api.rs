//! HTTP operations on behalf of the isolated JavaScript worker.
 //! Unlike navigation, every hop is checked against the document's CSP and
 //! origin policy. CORS preflight responses are never exposed to page code.
use super::{allowed,cookies,pool};
use std::collections::BTreeSet;
use ureq::http::{HeaderMap,HeaderName,HeaderValue,Method,Request};
use url::Url;

#[derive(Debug,Default)]
pub struct Options {
    pub method:String,
    pub mode:String,
    pub credentials:String,
    pub headers:Vec<(String,String)>,
    pub body:Vec<u8>,
}

#[derive(Debug)]
pub struct Reply {
    pub status:u16,
    pub url:String,
    pub mime:String,
    pub headers:Vec<(String,String)>,
    pub bytes:Vec<u8>,
    pub response_type:&'static str,
    pub redirected:bool,
}

fn local_address(url:&Url)->bool {
    match url.host(){
        Some(url::Host::Domain(host))=>host=="localhost"||host.ends_with(".localhost")||host.ends_with(".local"),
        Some(url::Host::Ipv4(ip))=>ip.is_loopback()||ip.is_private()||ip.is_link_local()||ip.is_unspecified()||ip.is_multicast(),
        Some(url::Host::Ipv6(ip))=>ip.is_loopback()||ip.is_unique_local()||ip.is_unicast_link_local()||ip.is_unspecified()||ip.is_multicast()||ip.to_ipv4_mapped().is_some_and(|ip|ip.is_loopback()||ip.is_private()||ip.is_link_local()),
        None=>true,
    }
}

fn safe_method(method:&Method)->bool {matches!(*method,Method::GET|Method::HEAD|Method::POST)}
fn forbidden_header(name:&str)->bool{
    matches!(name,"host"|"cookie"|"cookie2"|"origin"|"referer"|"content-length"|"connection"|"transfer-encoding"|"upgrade"|"keep-alive"|"te"|"trailer"|"expect"|"via"|"accept-encoding"|"access-control-request-method"|"access-control-request-headers"|"user-agent")
        ||name.starts_with("proxy-")||name.starts_with("sec-")
}
fn request_headers(raw:&[(String,String)])->Result<HeaderMap,String>{
    if raw.len()>32{return Err("Too many request headers".into())}
    let mut result=HeaderMap::new();
    for (name,value) in raw{
        let name=HeaderName::from_bytes(name.as_bytes()).map_err(|_|"Invalid header name")?;
        if forbidden_header(name.as_str()){continue}
        if value.len()>4096{return Err("Request header too long".into())}
        let value=HeaderValue::from_str(value).map_err(|_|"Invalid header value")?;
        result.append(name,value);
    }
    Ok(result)
}
fn safe_header(name:&str,value:&HeaderValue)->bool{
    let value=value.as_bytes();
    if value.len()>128{return false}
    let unsafe_byte=|b:u8| b<0x20&&b!=b'\t'||b==0x7f||b"\"():<>?@[\\]{}".contains(&b);
    match name{
        "accept"=>!value.iter().copied().any(unsafe_byte),
        "accept-language"|"content-language"=>value.iter().all(|b|b.is_ascii_alphanumeric()||b" *,-.;=".contains(b)),
        "range"=>std::str::from_utf8(value).is_ok_and(|v|v.strip_prefix("bytes=").and_then(|v|v.split_once('-')).is_some_and(|(a,b)|!a.is_empty()&&a.bytes().all(|b|b.is_ascii_digit())&&b.bytes().all(|b|b.is_ascii_digit()))),
        "content-type"=>!value.iter().copied().any(unsafe_byte)&&std::str::from_utf8(value).is_ok_and(|v|matches!(v.split(';').next().unwrap_or("").trim().to_ascii_lowercase().as_str(),"application/x-www-form-urlencoded"|"multipart/form-data"|"text/plain")),
        _=>false
    }
}
fn unsafe_headers(headers:&HeaderMap)->BTreeSet<String>{
    headers.iter().filter_map(|(name,value)|(!safe_header(name.as_str(),value)).then(||name.as_str().to_owned())).collect()
}
fn cors_check(headers:&HeaderMap,origin:&str,credentialed:bool)->bool{
    let mut origins=headers.get_all("access-control-allow-origin").iter();
    let Some(value)=origins.next().and_then(|v|v.to_str().ok())else{return false};
    if origins.next().is_some(){return false}
    if value=="*"&&!credentialed{return true}
    value==origin&&(!credentialed||headers.get("access-control-allow-credentials").is_some_and(|v|v=="true"))
}
fn header_tokens(headers:&HeaderMap,name:&str)->Vec<String>{
    headers.get_all(name).iter().filter_map(|v|v.to_str().ok()).flat_map(|v|v.split(',')).map(|v|v.trim().to_owned()).collect()
}
fn perform(url:&Url,method:&Method,headers:HeaderMap,body:&[u8])->Result<ureq::http::Response<ureq::Body>,String>{
    let mut builder=Request::builder().method(method.clone()).uri(url.as_str());
    *builder.headers_mut().ok_or("Invalid request")?=headers;
    let request=builder.body(body).map_err(|e|e.to_string())?;
    pool(matches!(url.host(),Some(url::Host::Domain("localhost")))||matches!(url.host(),Some(url::Host::Ipv4(ip)) if ip.is_loopback())||matches!(url.host(),Some(url::Host::Ipv6(ip)) if ip.is_loopback())).run(request).map_err(|e|format!("Network: {e}"))
}
fn preflight(url:&Url,method:&Method,names:&BTreeSet<String>,origin:&str,credentialed:bool)->Result<(),String>{
    let mut headers=HeaderMap::new();
    headers.insert("origin",HeaderValue::from_str(origin).map_err(|_|"Invalid origin")?);
    headers.insert("access-control-request-method",HeaderValue::from_str(method.as_str()).map_err(|_|"Invalid method")?);
    if !names.is_empty(){
        let list=names.iter().cloned().collect::<Vec<_>>().join(", ");
        headers.insert("access-control-request-headers",HeaderValue::from_str(&list).map_err(|_|"Invalid header list")?);
    }
    let response=perform(url,&Method::OPTIONS,headers,&[])?;
    let headers=response.headers();
    if !response.status().is_success()||!cors_check(headers,origin,credentialed){return Err("CORS preflight denied".into())}
    let methods=header_tokens(headers,"access-control-allow-methods");
    if !safe_method(method)&&!methods.iter().any(|v|v==method.as_str()||v=="*"&&!credentialed){return Err("CORS method denied".into())}
    let allowed=header_tokens(headers,"access-control-allow-headers");
    if names.iter().any(|name|!allowed.iter().any(|v|v.eq_ignore_ascii_case(name)||v=="*"&&!credentialed&&name!="authorization")){return Err("CORS header denied".into())}
    Ok(())
}
fn visible_headers(headers:&HeaderMap,cross:bool,credentialed:bool)->Vec<(String,String)>{
    let exposed=header_tokens(headers,"access-control-expose-headers");
    headers.iter().filter_map(|(name,value)|{
        let name=name.as_str();
        if matches!(name,"set-cookie"|"set-cookie2"){return None}
        if cross&&!matches!(name,"cache-control"|"content-language"|"content-length"|"content-type"|"expires"|"last-modified"|"pragma")
            &&!exposed.iter().any(|v|v.eq_ignore_ascii_case(name)||v=="*"&&!credentialed){return None}
        let value=value.to_str().ok()?;
        (value.len()<=4096).then(||(name.to_owned(),value.to_owned()))
    }).take(64).collect()
}
pub fn fetch(document:&Url,target:&str,options:Options,limit:u64,policy:impl Fn(&Url)->bool)->Result<Reply,String>{
    let mut target=allowed(target)?;
    target.set_fragment(None);
    let mut method=Method::from_bytes(options.method.as_bytes()).map_err(|_|"Invalid HTTP method")?;
    if !matches!(method,Method::GET|Method::HEAD|Method::POST|Method::PUT|Method::PATCH|Method::DELETE|Method::OPTIONS){return Err("Unsupported HTTP method".into())}
    let mode=if options.mode.is_empty(){"cors"}else{options.mode.as_str()};
    let credentials=if options.credentials.is_empty(){"same-origin"}else{options.credentials.as_str()};
    if !matches!(mode,"same-origin"|"cors"|"no-cors")||!matches!(credentials,"omit"|"same-origin"|"include"){return Err("Unsupported request mode".into())}
    if options.body.len()>256*1024||matches!(method,Method::GET|Method::HEAD)&&!options.body.is_empty(){return Err("Invalid or oversized request body".into())}
    let mut body=options.body;
    let mut custom=request_headers(&options.headers)?;
    let origin=document.origin().ascii_serialization();
    for hop in 0..=5{
        let cross=target.origin()!=document.origin();
        if !policy(&target)||document.scheme()=="https"&&target.scheme()!="https"||!local_address(document)&&local_address(&target){return Err("Request blocked by document policy".into())}
        if cross&&mode=="same-origin"{return Err("Cross-origin request blocked".into())}
        // The current cookie jar intentionally scopes subresource cookies to
        // the document origin, until SameSite/partitioned cookies are complete.
        if cross&&credentials=="include"{return Err("Cross-origin credentialed requests are not yet supported".into())}
        let credentialed=credentials!="omit"&&!cross;
        let names=unsafe_headers(&custom);
        if mode=="no-cors"&&(!safe_method(&method)||!names.is_empty()){return Err("Unsafe no-cors request".into())}
        if cross&&mode=="cors"&&(!safe_method(&method)||!names.is_empty()){preflight(&target,&method,&names,&origin,false)?}
        let mut headers=custom.clone();
        if cross||!matches!(method,Method::GET|Method::HEAD){headers.insert("origin",HeaderValue::from_str(&origin).map_err(|_|"Invalid origin")?);}
        if credentialed&&let Some(cookie)=cookies::header_for_subresource(&target,document){
            headers.insert("cookie",HeaderValue::from_str(&cookie).map_err(|_|"Invalid cookie header")?);
        }
        let mut response=perform(&target,&method,headers,&body)?;
        if cross&&mode=="cors"&&!cors_check(response.headers(),&origin,false){return Err("CORS response denied".into())}
        if credentialed{cookies::store_from_headers(&target,response.headers());}
        let status=response.status().as_u16();
        if matches!(status,301|302|303|307|308){
            let location=response.headers().get("location").and_then(|v|v.to_str().ok()).ok_or("Missing redirect target")?;
            let mut next=allowed(target.join(location).map_err(|e|e.to_string())?.as_str())?;
            if next.origin()!=target.origin(){return Err("Cross-origin redirect is not yet supported".into())}
            next.set_fragment(None);
            if status==303&&method!=Method::HEAD||matches!(status,301|302)&&method==Method::POST{
                method=Method::GET;body.clear();custom.remove("content-type");
            }
            target=next;continue;
        }
        if cross&&mode=="no-cors"{return Ok(Reply{status:0,url:String::new(),mime:String::new(),headers:Vec::new(),bytes:Vec::new(),response_type:"opaque",redirected:false})}
        let mime=response.headers().get("content-type").and_then(|v|v.to_str().ok()).unwrap_or("").to_owned();
        let headers=visible_headers(response.headers(),cross,false);
        let bytes=response.body_mut().with_config().limit(limit).read_to_vec().map_err(|e|format!("Response: {e}"))?;
        return Ok(Reply{status,url:target.into(),mime,headers,bytes,response_type:if cross{"cors"}else{"basic"},redirected:hop>0});
    }
    Err("Too many redirects".into())
}


#[cfg(test)]
mod tests{
    use super::*;
    use std::{io::{BufRead,BufReader,Read,Write},net::TcpListener};
    #[test]
    fn cors_preflight_allows_post_and_filters_headers(){
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();
        let address=listener.local_addr().unwrap();
        let origin="http://127.0.0.1:12345";
        let server=std::thread::spawn(move||{
            for i in 0..2{
                let (mut stream,_)=listener.accept().unwrap();
                let mut reader=BufReader::new(&mut stream);let mut request=String::new();
                loop{let mut line=String::new();reader.read_line(&mut line).unwrap();if line=="\r\n"||line.is_empty(){break}request.push_str(&line);}
                if i==0{
                    assert!(request.starts_with("OPTIONS "));
                    write!(stream,"HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: {origin}\r\nAccess-Control-Allow-Methods: POST\r\nAccess-Control-Allow-Headers: content-type\r\nConnection: close\r\n\r\n").unwrap();
                }else{
                    assert!(request.starts_with("POST "));
                    let mut body=[0;7];reader.read_exact(&mut body).unwrap();assert_eq!(&body,b"{\"x\":1}");
                    write!(stream,"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nContent-Type: text/plain\r\nAccess-Control-Allow-Origin: {origin}\r\nAccess-Control-Expose-Headers: X-Visible\r\nX-Visible: yes\r\nX-Private: hidden\r\nSet-Cookie: secret=1\r\nConnection: close\r\n\r\nok").unwrap();
                }
            }
        });
        let reply=fetch(&Url::parse(origin).unwrap(),&format!("http://{address}/api"),Options{method:"POST".into(),headers:vec![("content-type".into(),"application/json".into())],body:b"{\"x\":1}".to_vec(),..Default::default()},64,|_|true).unwrap();
        assert_eq!(reply.response_type,"cors");
        assert_eq!(reply.bytes,b"ok");
        assert!(reply.headers.iter().any(|(name,_)|name=="x-visible"));
        assert!(!reply.headers.iter().any(|(name,_)|name=="x-private"||name=="set-cookie"));
        server.join().unwrap();
    }
}
