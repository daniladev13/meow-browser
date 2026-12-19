//! CSS Syntax Level 3 parsing using Servo's cssparser tokenizer/rule machinery.
use cssparser::{
    AtRuleParser, CowRcStr, DeclarationParser, Delimiter, ParseError, Parser, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser, Token, parse_important,
};

pub(super) type Declaration=(String,String,bool);
#[derive(Debug)]
pub(super) enum Item {
    Declaration(Declaration),
    Style { selector:String, body:String },
    At { name:String, prelude:String, body:Option<String> },
}

fn raw(input:&mut Parser<'_>)->String{
    let start=input.position();
    while input.next_including_whitespace_and_comments().is_ok(){}
    input.slice_from(start).trim().to_owned()
}

fn strip_comments(value:&str)->String{
    let mut result=String::with_capacity(value.len());
    let mut chars=value.char_indices().peekable();
    let mut quote=None;let mut escaped=false;
    while let Some((i,c))=chars.next(){
        if escaped{result.push(c);escaped=false;continue}
        if c=='\\'{result.push(c);escaped=true;continue}
        if let Some(q)=quote{result.push(c);if c==q{quote=None}continue}
        if matches!(c,'\''|'"'){quote=Some(c);result.push(c);continue}
        if c=='/'&&value[i..].starts_with("/*"){
            chars.next();
            let mut last=' ';
            while let Some((_,next))=chars.next(){if last=='*'&&next=='/'{break}last=next}
            result.push(' ');
        }else{result.push(c);}
    }
    result
}

struct CssParser{nested:bool}
impl<'i> DeclarationParser<'i> for CssParser {
    type Declaration=Item;
    type Error=();
    fn parse_value(&mut self,name:CowRcStr<'i>,input:&mut Parser<'i>,_:&ParserState)->Result<Item,ParseError<()>>{
        let name=if name.starts_with("--"){name.to_string()}else{name.to_ascii_lowercase()};
        if name.len()>80{return Err(ParseError::unexpected_token())}
        let value=input.parse_until_before(Delimiter::Bang,|value|{
            let start=value.position();
            while let Ok(token)=value.next_including_whitespace_and_comments(){
                if matches!(token,Token::BadString(_)|Token::BadUrl(_)){return Err(ParseError::unexpected_token())}
            }
            Ok(strip_comments(value.slice_from(start)).trim().to_owned())
        })?;
        let important=input.try_parse(parse_important).is_ok();
        input.expect_exhausted()?;
        let cap=if name.starts_with("background")||name.starts_with("--"){64*1024}else{512};
        if value.len()>cap||value.is_empty()&&!name.starts_with("--"){return Err(ParseError::unexpected_token())}
        Ok(Item::Declaration((name,value,important)))
    }
}
impl<'i> QualifiedRuleParser<'i> for CssParser {
    type Prelude=String;type QualifiedRule=Item;type Error=();
    fn parse_prelude(&mut self,input:&mut Parser<'i>)->Result<String,ParseError<()>>{
        let selector=strip_comments(&raw(input));
        if selector.trim().is_empty()||selector.len()>4096{return Err(ParseError::unexpected_token())}
        Ok(selector)
    }
    fn parse_block(&mut self,selector:String,_:&ParserState,input:&mut Parser<'i>)->Result<Item,ParseError<()>>{
        Ok(Item::Style{selector,body:raw(input)})
    }
}
impl<'i> AtRuleParser<'i> for CssParser {
    type Prelude=(String,String);type AtRule=Item;type Error=();
    fn parse_prelude(&mut self,name:CowRcStr<'i>,input:&mut Parser<'i>)->Result<Self::Prelude,ParseError<()>>{
        Ok((name.to_ascii_lowercase(),strip_comments(&raw(input))))
    }
    fn rule_without_block(&mut self,(name,prelude):Self::Prelude,_:&ParserState)->Result<Item,()>{
        Ok(Item::At{name,prelude,body:None})
    }
    fn parse_block(&mut self,(name,prelude):Self::Prelude,_:&ParserState,input:&mut Parser<'i>)->Result<Item,ParseError<()>>{
        Ok(Item::At{name,prelude,body:Some(raw(input))})
    }
}
impl<'i> RuleBodyItemParser<'i,Item,()> for CssParser {
    fn parse_declarations(&self)->bool{true}
    fn parse_qualified(&self)->bool{self.nested}
}
pub(super) fn stylesheet(css:&str)->Vec<Item>{
    let mut input=Parser::new(css);let mut parser=CssParser{nested:false};
    StyleSheetParser::new(&mut input,&mut parser).take(4096).filter_map(Result::ok).collect()
}
pub(super) fn body(css:&str,nested:bool)->Vec<Item>{
    let mut input=Parser::new(css);let mut parser=CssParser{nested};
    RuleBodyParser::new(&mut input,&mut parser).take(512).filter_map(Result::ok).collect()
}
pub(super) fn declarations(css:&str)->Vec<Declaration>{
    body(css,false).into_iter().filter_map(|item|if let Item::Declaration(value)=item{Some(value)}else{None}).take(160).collect()
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn declaration_tokens_and_important(){
        let values=declarations(r#"color:red ! important; background-image:url("A;B/*C*/.png"); --Foo: rgb(1 2 3 / 50%); color: blue;"#);
        assert_eq!(values[0],("color".into(),"red".into(),true));
        assert_eq!(values[1].1,r#"url("A;B/*C*/.png")"#);
        assert_eq!(values[2].0,"--Foo");
        assert_eq!(values.len(),4);
    }
}
