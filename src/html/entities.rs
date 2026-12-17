#[path = "named_entities.rs"]
mod named;
use named::NAMED;

pub fn decode(s: &str) -> String { decode_inner(s,false) }
pub fn decode_attr(s: &str) -> String { decode_inner(s,true) }

fn numeric(s:&str)->Option<(usize,char)> {
    let n=s.strip_prefix('#')?;
    let (digits, radix, offset)=if let Some(n)=n.strip_prefix(['x','X']) {(n,16,2)} else {(n,10,1)};
    let count=digits.bytes().take_while(|b| if radix==16 {b.is_ascii_hexdigit()} else {b.is_ascii_digit()}).count();
    if count==0 {return None}
    let code=u32::from_str_radix(&digits[..count],radix).unwrap_or(u32::MAX);
    let code=match code {
        0=>0xfffd, 0x80=>0x20ac,0x82=>0x201a,0x83=>0x192,0x84=>0x201e,0x85=>0x2026,
        0x86=>0x2020,0x87=>0x2021,0x88=>0x2c6,0x89=>0x2030,0x8a=>0x160,0x8b=>0x2039,
        0x8c=>0x152,0x8e=>0x17d,0x91=>0x2018,0x92=>0x2019,0x93=>0x201c,0x94=>0x201d,
        0x95=>0x2022,0x96=>0x2013,0x97=>0x2014,0x98=>0x2dc,0x99=>0x2122,0x9a=>0x161,
        0x9b=>0x203a,0x9c=>0x153,0x9e=>0x17e,0x9f=>0x178,n=>n,
    };
    let len=offset+count;
    Some((len+usize::from(s.as_bytes().get(len)==Some(&b';')),char::from_u32(code).unwrap_or('\u{fffd}')))
}
fn decode_inner(s:&str,attr:bool)->String {
    if !s.contains('&') {return s.to_owned()}
    let mut out=String::with_capacity(s.len());
    let mut rest=s;
    while let Some(pos)=rest.find('&') {
        out.push_str(&rest[..pos]);rest=&rest[pos+1..];
        if let Some((len,c))=numeric(rest) {out.push(c);rest=&rest[len..];continue}
        let bytes=rest.as_bytes();
        let mut len=bytes.iter().take(32).take_while(|b|b.is_ascii_alphanumeric()).count();
        if bytes.get(len)==Some(&b';') {len+=1}
        let mut found=None;
        while len>0 {
            let key=&rest[..len];
            if let Ok(i)=NAMED.binary_search_by_key(&key,|&(name,_)|name) {
                let ambiguous=attr&&!key.ends_with(';')&&bytes.get(len).is_some_and(|b|b.is_ascii_alphanumeric()||*b==b'=');
                if !ambiguous { found=Some((len,NAMED[i].1)); }
                break
            }
            len-=1;
        }
        if let Some((len,value))=found {out.push_str(value);rest=&rest[len..]} else {out.push('&')}
    }
    out.push_str(rest);out
}
