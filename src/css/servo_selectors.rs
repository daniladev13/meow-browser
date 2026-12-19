//! Adapter from CatEngine's bounded DOM to Servo's standards-based selectors.
use crate::html::{Element, Node};
use cssparser::{CowRcStr, ParseError, Parser, ToCss};
use precomputed_hash::PrecomputedHash;
use selectors::{
    Element as SelectorElement, OpaqueElement,
    attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint},
    bloom::BloomFilter,
    context::{MatchingForInvalidation, MatchingMode, NeedsSelectorFlags, QuirksMode, SelectorCaches},
    matching::{ElementSelectorFlags, MatchingContext, matches_selector_list},
    parser::{Component, NonTSPseudoClass, ParseRelative, PseudoElement, SelectorImpl, SelectorList, SelectorParseErrorKind},
};
use std::{borrow::Borrow, cell::Cell, fmt};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Atom(String);
impl From<&str> for Atom {
    fn from(value: &str) -> Self { Self(value.to_owned()) }
}
impl Borrow<str> for Atom { fn borrow(&self) -> &str { &self.0 } }
impl AsRef<str> for Atom { fn as_ref(&self) -> &str { &self.0 } }
impl ToCss for Atom {
    fn to_css<W:fmt::Write>(&self,w:&mut W)->fmt::Result { cssparser::serialize_identifier(&self.0,w) }
}
impl PrecomputedHash for Atom {
    fn precomputed_hash(&self)->u32 {
        self.0.bytes().fold(2166136261u32,|hash,byte|(hash^u32::from(byte)).wrapping_mul(16777619))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Pseudo {
    Link, Visited, Enabled, Disabled, Checked, Required, Optional,
    ReadOnly, ReadWrite, PlaceholderShown, Focus, FocusVisible, FocusWithin, Hover, Active,
    Lang(String), Dir(String),
}
impl ToCss for Pseudo {
    fn to_css<W:fmt::Write>(&self,w:&mut W)->fmt::Result{
        match self{
            Self::Lang(value)=>write!(w,":lang({value})"),
            Self::Dir(value)=>write!(w,":dir({value})"),
            _=>write!(w,":{}",match self{
                Self::Link=>"link",Self::Visited=>"visited",Self::Enabled=>"enabled",Self::Disabled=>"disabled",
                Self::Checked=>"checked",Self::Required=>"required",Self::Optional=>"optional",
                Self::ReadOnly=>"read-only",Self::ReadWrite=>"read-write",Self::PlaceholderShown=>"placeholder-shown",
                Self::Focus=>"focus",Self::FocusVisible=>"focus-visible",Self::FocusWithin=>"focus-within",Self::Hover=>"hover",Self::Active=>"active",
                Self::Lang(_)|Self::Dir(_)=>unreachable!(),
            })
        }
    }
}
impl NonTSPseudoClass for Pseudo {
    fn is_active_or_hover(&self)->bool{matches!(self,Self::Active|Self::Hover)}
    fn is_user_action_state(&self)->bool{matches!(self,Self::Active|Self::Hover|Self::Focus|Self::FocusVisible|Self::FocusWithin)}
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct KnownPseudoElement(String);
impl ToCss for KnownPseudoElement {fn to_css<W:fmt::Write>(&self,w:&mut W)->fmt::Result{write!(w,"::{}",self.0)}}
impl PseudoElement for KnownPseudoElement{}

#[derive(Clone, Debug)]
struct CatSelector;
impl SelectorImpl for CatSelector {
    type ExtraMatchingData<'a>=();
    type AttrValue=Atom;
    type Identifier=Atom;
    type LocalName=Atom;
    type NamespaceUrl=Atom;
    type NamespacePrefix=Atom;
    type BorrowedNamespaceUrl=str;
    type BorrowedLocalName=str;
    type NonTSPseudoClass=Pseudo;
    type PseudoElement=KnownPseudoElement;
}

struct SelectorParser;
impl<'i> selectors::parser::Parser<'i> for SelectorParser {
    type Impl=CatSelector;
    type Error=SelectorParseErrorKind;
    fn parse_is_and_where(&self)->bool{true}
    fn parse_has(&self)->bool{true}
    fn parse_nth_child_of(&self)->bool{true}
    fn parse_non_ts_pseudo_class(&self,name:CowRcStr<'i>)->Result<Pseudo,ParseError<Self::Error>>{
        let pseudo=match name.to_ascii_lowercase().as_str(){
            "link"|"any-link"=>Pseudo::Link,"visited"=>Pseudo::Visited,"enabled"=>Pseudo::Enabled,
            "disabled"=>Pseudo::Disabled,"checked"=>Pseudo::Checked,"required"=>Pseudo::Required,"optional"=>Pseudo::Optional,
            "read-only"=>Pseudo::ReadOnly,"read-write"=>Pseudo::ReadWrite,"placeholder-shown"=>Pseudo::PlaceholderShown,
            "focus"=>Pseudo::Focus,"focus-visible"=>Pseudo::FocusVisible,"focus-within"=>Pseudo::FocusWithin,
            "hover"=>Pseudo::Hover,"active"=>Pseudo::Active,
            _=>return Err(ParseError::custom(SelectorParseErrorKind::UnsupportedPseudoClassOrElement)),
        };
        Ok(pseudo)
    }
    fn parse_non_ts_functional_pseudo_class(&self,name:CowRcStr<'i>,input:&mut Parser<'i>,_:bool)->Result<Pseudo,ParseError<Self::Error>>{
        let value=input.expect_ident_or_string()?.to_ascii_lowercase();
        input.expect_exhausted()?;
        match name.to_ascii_lowercase().as_str(){
            "lang"=>Ok(Pseudo::Lang(value)),"dir"=>Ok(Pseudo::Dir(value)),
            _=>Err(ParseError::custom(SelectorParseErrorKind::UnsupportedPseudoClassOrElement)),
        }
    }
    fn parse_pseudo_element(&self,name:CowRcStr<'i>)->Result<KnownPseudoElement,ParseError<Self::Error>>{
        let name=name.to_ascii_lowercase();
        match name.as_str(){
            "before"|"after"|"first-line"|"first-letter"|"marker"|"selection"|"placeholder"|"file-selector-button"|"backdrop"|
            "-webkit-scrollbar"|"-webkit-scrollbar-thumb"|"-webkit-scrollbar-track"=>{
                Ok(KnownPseudoElement(name))
            }
            _=>Err(ParseError::custom(SelectorParseErrorKind::UnsupportedPseudoClassOrElement)),
        }
    }
    fn namespace_for_prefix(&self,prefix:&Atom)->Option<Atom>{
        match prefix.as_ref(){
            "html"=>Some(Atom::from("http://www.w3.org/1999/xhtml")),
            "svg"=>Some(Atom::from("http://www.w3.org/2000/svg")),
            "math"=>Some(Atom::from("http://www.w3.org/1998/Math/MathML")),
            "xlink"=>Some(Atom::from("http://www.w3.org/1999/xlink")),
            "xml"=>Some(Atom::from("http://www.w3.org/XML/1998/namespace")),
            _=>None
        }
    }
}

#[derive(Clone)]
struct DomElement<'a>{
    element:&'a Element,
    ancestors:Vec<&'a Element>,
    budget:&'a Cell<usize>,
}
impl fmt::Debug for DomElement<'_>{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{
        f.debug_struct("DomElement").field("tag",&self.element.tag).finish()
    }
}
impl<'a> DomElement<'a>{
    fn step(&self)->bool{
        let left=self.budget.get();
        if left==0{return false}
        self.budget.set(left-1);true
    }
    fn sibling(&self,next:bool)->Option<Self>{
        let parent=self.ancestors.last()?;
        if parent.tag=="template"||!self.step(){return None}
        let index=parent.children.iter().position(|node|matches!(node,Node::Element(el) if std::ptr::eq(el,self.element)))?;
        let element=if next{
            parent.children[index+1..].iter().find_map(as_element)
        }else{
            parent.children[..index].iter().rev().find_map(as_element)
        }?;
        Some(Self{element,ancestors:self.ancestors.clone(),budget:self.budget})
    }
    fn ns(&self)->&'static str{
        for element in std::iter::once(self.element).chain(self.ancestors.iter().rev().copied()){
            match element.tag.as_str(){
                "svg"=>return "http://www.w3.org/2000/svg",
                "math"=>return "http://www.w3.org/1998/Math/MathML",
                "foreignobject"=>return if std::ptr::eq(element,self.element){"http://www.w3.org/2000/svg"}else{"http://www.w3.org/1999/xhtml"},
                _=>{}
            }
        }
        "http://www.w3.org/1999/xhtml"
    }
    fn disabled(&self)->bool{
        if self.element.attr("disabled").is_some(){return true}
        self.ancestors.iter().any(|parent|parent.tag=="fieldset"&&parent.attr("disabled").is_some())
    }
    fn control(&self)->bool{
        matches!(self.element.tag.as_str(),"button"|"input"|"select"|"textarea"|"option"|"optgroup"|"fieldset")
    }
}
fn as_element(node:&Node)->Option<&Element>{if let Node::Element(element)=node{Some(element)}else{None}}

impl SelectorElement for DomElement<'_>{
    type Impl=CatSelector;
    fn opaque(&self)->OpaqueElement{OpaqueElement::new(self.element)}
    fn parent_element(&self)->Option<Self>{
        if !self.step(){return None}
        let mut ancestors=self.ancestors.clone();
        let element=ancestors.pop()?;
        if element.tag=="#document"||element.tag=="template"{return None}
        Some(Self{element,ancestors,budget:self.budget})
    }
    fn parent_node_is_shadow_root(&self)->bool{false}
    fn containing_shadow_host(&self)->Option<Self>{None}
    fn is_pseudo_element(&self)->bool{false}
    fn prev_sibling_element(&self)->Option<Self>{self.sibling(false)}
    fn next_sibling_element(&self)->Option<Self>{self.sibling(true)}
    fn first_element_child(&self)->Option<Self>{
        if !self.step()||self.element.tag=="template"{return None}
        let element=self.element.children.iter().find_map(as_element)?;
        let mut ancestors=self.ancestors.clone();ancestors.push(self.element);
        Some(Self{element,ancestors,budget:self.budget})
    }
    fn is_html_element_in_html_document(&self)->bool{self.ns()=="http://www.w3.org/1999/xhtml"}
    fn has_local_name(&self,name:&str)->bool{
        self.element.tag.eq_ignore_ascii_case(name)
    }
    fn has_namespace(&self,ns:&str)->bool{self.ns()==ns}
    fn is_same_type(&self,other:&Self)->bool{self.element.tag==other.element.tag&&self.ns()==other.ns()}
    fn attr_matches(&self,namespace:&NamespaceConstraint<&Atom>,name:&Atom,operation:&AttrSelectorOperation<&Atom>)->bool{
        if !self.step(){return false}
        let name=name.as_ref();
        self.element.attrs.iter().any(|(key,value)|{
            let (prefix,local)=key.split_once(':').unwrap_or(("",key));
            let ns=match prefix{"xlink"=>"http://www.w3.org/1999/xlink","xml"=>"http://www.w3.org/XML/1998/namespace",_=>""};
            let namespace_matches=match namespace{NamespaceConstraint::Any=>true,NamespaceConstraint::Specific(expected)=>expected.as_ref()==ns};
            namespace_matches&&local.eq_ignore_ascii_case(name)&&operation.eval_str(value)
        })
    }
    fn match_non_ts_pseudo_class(&self,pseudo:&Pseudo,context:&mut MatchingContext<CatSelector>)->bool{
        if !self.step(){return false}
        let el=self.element;
        match pseudo{
            Pseudo::Link=>self.is_link(),Pseudo::Visited=>false,
            Pseudo::Disabled=>self.control()&&self.disabled(),
            Pseudo::Enabled=>self.control()&&!self.disabled(),
            Pseudo::Checked=>el.attr("checked").is_some()||el.attr("selected").is_some(),
            Pseudo::Required=>self.control()&&el.attr("required").is_some(),
            Pseudo::Optional=>self.control()&&el.attr("required").is_none(),
            Pseudo::ReadWrite=>el.attr("contenteditable").is_some_and(|v|v!="false")||matches!(el.tag.as_str(),"input"|"textarea")&&!self.disabled()&&el.attr("readonly").is_none(),
            Pseudo::ReadOnly=>!self.match_non_ts_pseudo_class(&Pseudo::ReadWrite,context),
            Pseudo::PlaceholderShown=>matches!(el.tag.as_str(),"input"|"textarea")&&el.attr("placeholder").is_some()&&el.attr("value").unwrap_or("").is_empty(),
            Pseudo::Lang(lang)=>std::iter::once(el).chain(self.ancestors.iter().rev().copied()).find_map(|e|e.attr("lang").or_else(||e.attr("xml:lang"))).is_some_and(|value|{
                let value=value.to_ascii_lowercase();value==*lang||value.strip_prefix(lang).is_some_and(|tail|tail.starts_with('-'))
            }),
            Pseudo::Dir(dir)=>std::iter::once(el).chain(self.ancestors.iter().rev().copied()).find_map(|e|e.attr("dir")).unwrap_or("ltr").eq_ignore_ascii_case(dir),
            Pseudo::Focus|Pseudo::FocusVisible|Pseudo::FocusWithin|Pseudo::Hover|Pseudo::Active=>false,
        }
    }
    fn match_pseudo_element(&self,_:&KnownPseudoElement,_:&mut MatchingContext<CatSelector>)->bool{false}
    fn apply_selector_flags(&self,_:ElementSelectorFlags){}
    fn is_link(&self)->bool{matches!(self.element.tag.as_str(),"a"|"area"|"link")&&self.element.attr("href").is_some()}
    fn is_html_slot_element(&self)->bool{self.element.tag=="slot"}
    fn has_id(&self,id:&Atom,case:CaseSensitivity)->bool{
        self.step()&&self.element.attr("id").is_some_and(|value|case.eq(value.as_bytes(),id.0.as_bytes()))
    }
    fn has_class(&self,class:&Atom,case:CaseSensitivity)->bool{
        self.step()&&self.element.attr("class").is_some_and(|value|value.split_ascii_whitespace().any(|token|case.eq(token.as_bytes(),class.0.as_bytes())))
    }
    fn has_custom_state(&self,_:&Atom)->bool{false}
    fn imported_part(&self,_:&Atom)->Option<Atom>{None}
    fn is_part(&self,_:&Atom)->bool{false}
    fn is_empty(&self)->bool{
        self.element.children.iter().all(|node|matches!(node,Node::Text(t) if t.is_empty())||matches!(node,Node::Comment(_)))
    }
    fn is_root(&self)->bool{self.element.tag=="html"&&self.ancestors.last().is_some_and(|e|e.tag=="#document")}
    fn add_element_unique_hashes(&self,_:&mut BloomFilter)->bool{false}
}

#[derive(Debug)]
pub(super) struct Compiled {
    selectors:SelectorList<CatSelector>,
    pub key:String,
    pub specificity:(u16,u16,u16),
}
impl Compiled {
    pub fn new(value:&str)->Option<Self>{
        if value.len()>512{return None}
        let mut parser=Parser::new(value);
        let selectors=SelectorList::parse(&SelectorParser,&mut parser,ParseRelative::No).ok()?;
        parser.expect_exhausted().ok()?;
        let selector=selectors.slice().first()?;
        let raw=selector.specificity();
        let specificity=(((raw>>20)&1023) as u16,((raw>>10)&1023) as u16,(raw&1023) as u16);
        // Only index unconditional rightmost ids/classes/tags. Nested :is/:has
        // may match several keys and therefore use the shared candidate bucket.
        let mut key="*".to_owned();
        for component in selector.iter_raw_match_order(){
            match component{
                Component::Combinator(_)=>break,
                Component::ID(id)=>{key=format!("#{}",id.0);break},
                Component::Class(class) if key=="*"=>key=format!(".{}",class.0),
                Component::LocalName(name) if key=="*"=>key=name.lower_name.0.clone(),
                _=>{}
            }
        }
        Some(Self{selectors,key,specificity})
    }
    pub fn matches(&self,element:&Element,ancestors:&[&Element],budget:&Cell<usize>)->bool{
        if element.tag=="#document"||budget.get()==0{return false}
        budget.set(budget.get()-1);
        let dom=DomElement{element,ancestors:ancestors.to_vec(),budget};
        let mut caches=SelectorCaches::default();
        let mut context=MatchingContext::new(MatchingMode::Normal,None,&mut caches,QuirksMode::NoQuirks,NeedsSelectorFlags::No,MatchingForInvalidation::No);
        matches_selector_list(&self.selectors,&dom,&mut context)&&budget.get()>0
    }
}
