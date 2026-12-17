// Meow display-list compositor. No website DOM, CSS, script, navigation or network.
'use strict'
class MeowSurface {
 constructor(){
  this.node=document.createElement('canvas')
  this.node.className='engine-surface';this.node.tabIndex=0
  this.node.setAttribute('aria-label','Страница Meow Engine')
  this.gl=this.node.getContext('webgl2',{alpha:false,antialias:false,preserveDrawingBuffer:true,depth:false,stencil:false})
  this.textures=new Map()
  this.node.addEventListener('webglcontextlost',e=>{e.preventDefault();this.glLost=true})
  this.node.addEventListener('webglcontextrestored',()=>{this.glLost=false;this.init();window.meowDesktop?.resetEngine()})
  if(this.gl){try{this.init()}catch{this.gl=null}}
 }
 init(){
  const gl=this.gl;this.textures.clear()
  const shader=(type,src)=>{const s=gl.createShader(type);gl.shaderSource(s,src);gl.compileShader(s);if(!gl.getShaderParameter(s,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(s));return s}
  const p=gl.createProgram()
  gl.attachShader(p,shader(gl.VERTEX_SHADER,`#version 300 es
  layout(location=0) in vec2 pos;layout(location=1) in vec2 uv;layout(location=2) in vec4 color;
  uniform vec2 viewport;out vec2 vUV;out vec4 vColor;
  void main(){gl_Position=vec4(pos/viewport*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);vUV=uv;vColor=color;}`))
  gl.attachShader(p,shader(gl.FRAGMENT_SHADER,`#version 300 es
  precision mediump float;uniform sampler2D atlas;in vec2 vUV;in vec4 vColor;out vec4 result;
  void main(){result=vColor*texture(atlas,vUV);}`))
  gl.linkProgram(p);if(!gl.getProgramParameter(p,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(p))
  this.program=p;this.viewport=gl.getUniformLocation(p,'viewport')
  this.vertices=gl.createBuffer();this.indices=gl.createBuffer()
  gl.useProgram(p);gl.uniform1i(gl.getUniformLocation(p,'atlas'),0)
  gl.enable(gl.BLEND);gl.blendFunc(gl.ONE,gl.ONE_MINUS_SRC_ALPHA)
  gl.pixelStorei(gl.UNPACK_ALIGNMENT,1)
 }
 reset(){
  if(!this.gl||this.glLost)return
  for(const tex of this.textures.values())this.gl.deleteTexture(tex)
  this.textures.clear();this.clear()
 }
 clear(){
  if(!this.gl||this.glLost)return
  const gl=this.gl;gl.disable(gl.SCISSOR_TEST);gl.clearColor(1,1,1,1);gl.clear(gl.COLOR_BUFFER_BIT)
 }
 bytes(input){
  if(typeof input!=='string')throw Error('Invalid display data')
  if(typeof Uint8Array.fromBase64==='function')return Uint8Array.fromBase64(input)
  const data=atob(input),out=new Uint8Array(data.length);for(let i=0;i<data.length;i++)out[i]=data.charCodeAt(i);return out
 }
 frame(frame,visible){
  if(!this.gl||this.glLost)return
  const gl=this.gl
  for(const d of frame.set){
   const [w,h]=d.size
   if(!Number.isInteger(w)||!Number.isInteger(h)||w<=0||h<=0||w>gl.getParameter(gl.MAX_TEXTURE_SIZE)||h>gl.getParameter(gl.MAX_TEXTURE_SIZE))throw Error('Invalid texture size')
   const bytes=this.bytes(d.data)
   if(bytes.length!==w*h*4)throw Error('Invalid texture data')
   let tex=this.textures.get(d.id)
   if(!tex){tex=gl.createTexture();this.textures.set(d.id,tex)}
   gl.bindTexture(gl.TEXTURE_2D,tex)
   gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR)
   gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR)
   gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE)
   gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE)
   if(d.pos)gl.texSubImage2D(gl.TEXTURE_2D,0,d.pos[0],d.pos[1],w,h,gl.RGBA,gl.UNSIGNED_BYTE,bytes)
   else gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,w,h,0,gl.RGBA,gl.UNSIGNED_BYTE,bytes)
  }
  if(visible){
   const [w,h]=frame.size;if(this.node.width!==w)this.node.width=w;if(this.node.height!==h)this.node.height=h
   gl.viewport(0,0,w,h);this.clear();gl.useProgram(this.program);gl.uniform2f(this.viewport,w,h)
   gl.enable(gl.SCISSOR_TEST);gl.bindBuffer(gl.ARRAY_BUFFER,this.vertices);gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,this.indices)
   for(const [i,n,mode,offset] of [[0,2,gl.FLOAT,0],[1,2,gl.FLOAT,8],[2,4,gl.UNSIGNED_BYTE,16]]){
    gl.enableVertexAttribArray(i);gl.vertexAttribPointer(i,n,mode,i===2,20,offset)
   }
   for(const mesh of frame.meshes){
    const tex=this.textures.get(mesh.texture);if(!tex)continue
    const [l,t,r,b]=mesh.clip
    const left=Math.max(0,Math.floor(l)),right=Math.min(w,Math.ceil(r)),top=Math.max(0,Math.floor(t)),bottom=Math.min(h,Math.ceil(b))
    if(left>=right||top>=bottom)continue
    gl.scissor(left,h-bottom,right-left,bottom-top);gl.bindTexture(gl.TEXTURE_2D,tex)
    const vertices=this.bytes(mesh.vertices),indices=this.bytes(mesh.indices)
    if(vertices.byteLength%20||indices.byteLength%4)throw Error('Invalid mesh')
    gl.bufferData(gl.ARRAY_BUFFER,vertices,gl.STREAM_DRAW);gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,indices,gl.STREAM_DRAW)
    gl.drawElements(gl.TRIANGLES,indices.byteLength/4,gl.UNSIGNED_INT,0)
   }
   gl.disable(gl.SCISSOR_TEST);gl.flush()
  }
  for(const id of frame.free){const tex=this.textures.get(id);if(tex){gl.deleteTexture(tex);this.textures.delete(id)}}
 }
}
