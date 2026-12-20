//! Bounded storage for fragmented media emitted by the isolated worker.
 //! The actual decoder is in the trusted desktop media player.
use base64::{Engine as _,engine::general_purpose::STANDARD};
use std::{collections::BTreeMap,sync::Arc};

#[derive(Debug,Clone,serde::Deserialize)]
#[serde(tag="op",rename_all="snake_case")]
pub enum MediaOp{
    Add{source:u32,track:u32,mime:String},
    Append{source:u32,track:u32,data:String},
    End{source:u32},
}
#[derive(Debug,Clone,Default)]
pub struct Track{pub mime:String,pub chunks:Vec<Arc<str>>}
#[derive(Debug,Clone,Default)]
pub struct Asset{pub tracks:BTreeMap<u32,Track>,pub ended:bool}
#[derive(Debug,Clone,Default)]
pub struct MediaStore{pub assets:BTreeMap<u32,Asset>,bytes:usize}
fn supported_mime(mime:&str)->bool{
    mime.len()<=200&&mime.is_ascii()&&!mime.chars().any(char::is_control)&&matches!(mime.split(';').next().unwrap_or("").trim(),"video/mp4"|"audio/mp4"|"video/webm"|"audio/webm")
}
impl MediaStore{
    pub fn apply(&mut self,operations:Vec<MediaOp>)->Result<(),String>{
        if operations.len()>16{return Err("Too many media operations".into())}
        for op in operations{match op{
            MediaOp::Add{source,track,mime}=>{
                if source==0||track==0||(!self.assets.contains_key(&source)&&self.assets.len()>=4)||!supported_mime(&mime){return Err("Invalid media track".into())}
                let asset=self.assets.entry(source).or_default();
                if asset.ended||asset.tracks.len()>=4||asset.tracks.contains_key(&track){return Err("Media track limit".into())}
                asset.tracks.insert(track,Track{mime,chunks:Vec::new()});
            }
            MediaOp::Append{source,track,data}=>{
                if data.len()>350_000{return Err("Media chunk too large".into())}
                let size=STANDARD.decode(&data).map_err(|_|"Invalid media data")?.len();
                if self.bytes.saturating_add(size)>12*1024*1024{return Err("Media buffer limit".into())}
                let asset=self.assets.get_mut(&source).ok_or("Unknown media source")?;
                if asset.ended{return Err("Media source ended".into())}
                let track=asset.tracks.get_mut(&track).ok_or("Unknown media track")?;
                if track.chunks.len()>=1024{return Err("Media chunk limit".into())}
                self.bytes+=size;track.chunks.push(Arc::from(data));
            }
            MediaOp::End{source}=>{self.assets.get_mut(&source).ok_or("Unknown media source")?.ended=true;}
        }}
        Ok(())
    }
}
